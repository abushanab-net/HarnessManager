//! Skills installed from GitHub: the download holds nobody up, and a repository with a symbolic link in it works.
//! One mock server for the file (`HRM_GITHUB_CODELOAD` is the whole process's), which answers by repository.

use std::io::{Read, Write};
use std::sync::{mpsc, Mutex, OnceLock};
use std::time::Duration;

use hrm_core::registry::ProjectAlias;
use hrm_core::{service, Ctx};

/// `slow` says it was asked and answers once the test lets it go; `linked` has symbolic links beside its skill, one of
/// them out of the repository: it is refused on every computer, as any link is for a Windows user without the right to make one.
/// `branches` has the branches `main` and `release/v2` only.
struct Server { asked: Mutex<mpsc::Receiver<()>>, go: Mutex<mpsc::Sender<()>> }

fn zip_of(links: &[(&str, &str)]) -> Vec<u8> {
    let mut buf = std::io::Cursor::new(Vec::new());
    let mut z = zip::ZipWriter::new(&mut buf);
    let o = zip::write::SimpleFileOptions::default();
    for (f, body) in [("repo-main/AGENTS.md", "rules"), ("repo-main/skills/pdf/SKILL.md", "---\nname: pdf\n---\nRead PDFs")] {
        z.start_file(f, o).unwrap();
        z.write_all(body.as_bytes()).unwrap();
    }
    for (from, to) in links { z.add_symlink(*from, *to, o).unwrap(); }
    z.finish().unwrap();
    buf.into_inner()
}

/// A repository that is one skill, at its top; `extra` empty files beside it.
fn zip_at_top(extra: usize) -> Vec<u8> {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let o = zip::write::SimpleFileOptions::default();
    z.start_file("repo-main/SKILL.md", o).unwrap();
    z.write_all(b"---\nname: x\n---").unwrap();
    for i in 0..extra { z.start_file(format!("repo-main/f/{i}"), o.compression_method(zip::CompressionMethod::Stored)).unwrap(); }
    z.finish().unwrap().into_inner()
}

fn server() -> &'static Server {
    static S: OnceLock<Server> = OnceLock::new();
    S.get_or_init(|| {
        let (asked_tx, asked) = mpsc::channel();
        let (go, go_rx) = mpsc::channel::<()>();
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        std::env::set_var("HRM_GITHUB_CODELOAD", format!("http://{}", l.local_addr().unwrap()));
        std::env::set_var("HRM_CRED_PREFIX", format!("HRMTEST-skills-{}", std::process::id()));
        let go_rx = std::sync::Arc::new(Mutex::new(go_rx));
        std::thread::spawn(move || for s in l.incoming().flatten() {
            let (asked_tx, go_rx) = (asked_tx.clone(), go_rx.clone());
            std::thread::spawn(move || {
                let mut s = s;
                let mut b = [0u8; 4096];
                let n = s.read(&mut b).unwrap_or(0);
                let asked = String::from_utf8_lossy(&b[..n]).into_owned();
                if asked.starts_with("GET /o/branches/") && !["/main ", "/release/v2 "].iter().any(|b| asked.contains(&format!("refs/heads{b}"))) {
                    let _ = write!(s, "HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\nconnection: close\r\n\r\n");
                    return;
                }
                let slow = asked.starts_with("GET /o/slow/");
                if slow { asked_tx.send(()).unwrap(); let _ = go_rx.lock().unwrap().recv(); }
                let body = if asked.starts_with("GET /o/pdf-skill/") { zip_at_top(0) } else if asked.starts_with("GET /o/many/") { zip_at_top(100_000) } else { zip_of(if slow { &[] } else { &[("repo-main/CLAUDE.md", "AGENTS.md"), ("repo-main/notes.md", "../../notes.md")] }) };
                let _ = write!(s, "HTTP/1.1 200 OK\r\ncontent-type: application/zip\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", body.len());
                let _ = s.write_all(&body);
            });
        });
        Server { asked: Mutex::new(asked), go: Mutex::new(go) }
    })
}

fn ctx() -> (tempfile::TempDir, Ctx) {
    let d = tempfile::tempdir().unwrap();
    let ctx = Ctx::open_at(&d.path().join("data"), &d.path().join("home")).unwrap();
    (d, ctx)
}

#[test]
fn a_change_to_the_list_during_a_skills_download_is_kept() {
    let srv = server();
    let (_d, ctx) = ctx();
    std::thread::scope(|s| {
        let install = s.spawn(|| service::skill_install(&ctx, "https://github.com/o/slow/tree/main/skills/pdf", None, &[]).map(|r| r.0));
        srv.asked.lock().unwrap().recv_timeout(Duration::from_secs(20)).expect("the download began");
        // another writer, while GitHub has not answered yet: it gets the lock at once and saves
        let (tx, rx) = mpsc::channel();
        let ctx = &ctx;
        s.spawn(move || {
            let lock = ctx.lock_registry();
            let mut reg = ctx.registry().unwrap();
            reg.projects.push(ProjectAlias { key: "k".into(), name: Some("added meanwhile".into()), merge_into: None, merged_at: 0 });
            let saved = ctx.save_registry(&reg).is_ok();
            tx.send(lock.held() && saved).unwrap();
        });
        let free = rx.recv_timeout(Duration::from_secs(8));
        srv.go.lock().unwrap().send(()).unwrap();
        assert_eq!(install.join().unwrap().unwrap().name, "pdf");
        assert_eq!(free, Ok(true), "the list's lock is free while a skill downloads");
    });
    let reg = ctx.registry().unwrap();
    assert_eq!((reg.projects.len(), reg.skills.len()), (1, 1), "the change made meanwhile and the skill are both there");
    assert!(!ctx.data.join("skill-staging").exists(), "the download is gone");
}

#[test]
fn a_repository_with_a_symbolic_link_installs() {
    server();
    let (_d, ctx) = ctx();
    service::skill_install(&ctx, "https://github.com/o/linked/tree/main/skills/pdf", None, &[]).unwrap().1.unwrap();
    assert!(hrm_core::items::skill_store(&ctx).join("pdf").join("SKILL.md").is_file());
}

/// A Discover repository added from a link into one of its folders, or to a branch with '/' in its name.
#[test]
fn a_repositorys_branch_is_the_longest_start_of_its_link_that_is_one() {
    server();
    let t = tempfile::tempdir().unwrap();
    let mut repos = hrm_core::items::Repos::new(t.path().join("discover"));
    for (given, branch) in [("main", "main"), ("main/skills/pdf", "main"), ("release/v2", "release/v2")] {
        let r = hrm_core::registry::SkillRepo { owner: "o".into(), name: "branches".into(), branch: given.into() };
        assert_eq!(hrm_core::items::repo_skills(&mut repos, &r).unwrap()[0]["url"], format!("https://github.com/o/branches/tree/{branch}/skills/pdf"), "{given}");
    }
    let r = hrm_core::registry::SkillRepo { owner: "o".into(), name: "branches".into(), branch: "gone".into() };
    assert!(hrm_core::items::repo_skills(&mut repos, &r).is_err());
}

#[test]
fn a_skill_at_the_top_of_a_repository_has_the_repositorys_name() {
    server();
    let (_d, ctx) = ctx();
    let s = service::skill_install(&ctx, "https://github.com/o/pdf-skill", None, &[]).unwrap().0;
    assert_eq!(s.name, "pdf-skill");
    let r = hrm_core::registry::SkillRepo { owner: "o".into(), name: "pdf-skill".into(), branch: "HEAD".into() };
    let mut repos = hrm_core::items::Repos::new(ctx.data.join("discover"));
    assert_eq!(hrm_core::items::repo_skills(&mut repos, &r).unwrap()[0]["folder"], "pdf-skill", "Discover offers it by that name too");
}

#[test]
fn two_downloads_at_once_leave_each_other_alone() {
    server();
    let (_d, ctx) = ctx();
    let new = || hrm_core::items::Repos::new(ctx.data.join("skill-check"));
    let mut a = new();
    let top = a.top("o", "pdf-skill", "HEAD").unwrap();
    let mut b = new();
    b.top("o", "pdf-skill", "HEAD").unwrap();
    drop(b);
    assert!(top.join("SKILL.md").exists());
    drop(a);
    assert!(!ctx.data.join("skill-check").exists(), "nothing is left");
}

#[test]
fn a_repository_that_unpacks_to_too_much_is_refused() {
    server();
    let (_d, ctx) = ctx();
    let e = service::skill_install(&ctx, "https://github.com/o/many", None, &[]).err().unwrap();
    assert!(format!("{e:#}").contains("too large"), "{e:#}");
}

/// A link that names a folder of this computer through its path (as a skill offered by another computer may) brings nothing.
#[test]
fn a_link_into_a_local_folder_is_refused() {
    server();
    let (d, ctx) = ctx();
    let own = d.path().join("own").join("private");
    std::fs::create_dir_all(&own).unwrap();
    std::fs::write(own.join("SKILL.md"), "---\nname: private\n---").unwrap();
    let path = own.display().to_string().replace('\\', "/");
    for url in [format!("https://github.com/o/repo/tree/main/{path}"), format!("https://github.com/o/repo/tree/main/skills/../../../{path}")] {
        let e = hrm_core::items::install_skill(&ctx, &mut ctx.registry().unwrap(), &url, Some("notes")).err().unwrap_or_else(|| panic!("{url} was installed"));
        assert!(format!("{e:#}").contains("not a GitHub repository URL"), "{e:#}");
    }
    assert!(!hrm_core::items::skill_store(&ctx).join("notes").exists());
}
