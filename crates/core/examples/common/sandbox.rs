//! The examples' one guard: they write the data they are given, so they run only on a sandbox or a copy.

use std::path::PathBuf;

/// Stops unless HRM_HOME, HRM_PROFILES_HOME and HRM_CRED_PREFIX are set, HRM_HOME is not the real data folder and
/// HRM_PROFILES_HOME not the real home folder (compared as canonical paths: a link or a `..` is the same folder).
pub fn only_a_sandbox() -> anyhow::Result<()> {
    for v in ["HRM_HOME", "HRM_PROFILES_HOME", "HRM_CRED_PREFIX"] {
        if std::env::var_os(v).is_none() { anyhow::bail!("{v} is not set: this example writes what it is given and runs only on a sandbox or a copy"); }
    }
    let canonical = |p: PathBuf| std::fs::canonicalize(&p).unwrap_or(p);
    let is = |v: &str, real: Option<PathBuf>| real.is_some_and(|r| std::env::var_os(v).is_some_and(|p| canonical(p.into()) == canonical(r)));
    if is("HRM_HOME", dirs::data_dir().map(|d| d.join("HarnessManager"))) { anyhow::bail!("HRM_HOME is the real data folder: point it at a copy"); }
    if is("HRM_PROFILES_HOME", dirs::home_dir()) { anyhow::bail!("HRM_PROFILES_HOME is the real home folder: point it at a copy"); }
    Ok(())
}

#[cfg(test)]
mod tests {
    /// The real folders are refused, also written another way; a sandbox is not. Nothing is read or written.
    #[test]
    fn only_a_sandbox_passes() {
        let sandbox = std::env::temp_dir();
        std::env::set_var("HRM_CRED_PREFIX", "hrm-test-guard");
        std::env::set_var("HRM_PROFILES_HOME", &sandbox);
        std::env::set_var("HRM_HOME", sandbox.join("data"));
        assert!(super::only_a_sandbox().is_ok());
        let home = dirs::home_dir().unwrap();
        std::env::set_var("HRM_PROFILES_HOME", home.join("."));
        assert!(super::only_a_sandbox().is_err(), "the real home folder");
        std::env::set_var("HRM_PROFILES_HOME", &sandbox);
        std::env::set_var("HRM_HOME", dirs::data_dir().unwrap().join("HarnessManager"));
        assert!(super::only_a_sandbox().is_err(), "the real data folder");
    }
}
