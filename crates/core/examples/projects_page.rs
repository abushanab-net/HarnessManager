//! What the Projects page reads, timed one by one on this computer's real data:
//! `cargo run --release -p hrm-core --example projects_page [days]`. Read-only. The times go to stderr; stdout gets
//! only what was read (counts), so a tool that compares runs sees the same output.

use std::time::Instant;

fn main() -> anyhow::Result<()> {
    let days: Option<i64> = std::env::args().nth(1).and_then(|d| d.parse().ok());
    let ctx = hrm_core::Ctx::open()?;
    let reg = ctx.registry()?;
    for round in 1..=3 {
        let t = Instant::now();
        let p = hrm_core::service::projects(&ctx, days, None)?;
        let a = t.elapsed().as_millis();
        let t = Instant::now();
        let pins = hrm_core::service::pinned_recent(&ctx, 3)?;
        let b = t.elapsed().as_millis();
        let t = Instant::now();
        hrm_core::dash::forecasts(&ctx, hrm_core::util::now_ms())?;
        let c = t.elapsed().as_millis();
        let t = Instant::now();
        hrm_core::dash::caps(&ctx, &reg);
        let d = t.elapsed().as_millis();
        let t = Instant::now();
        hrm_core::journal::status(&ctx)?;
        let e = t.elapsed().as_millis();
        let t = Instant::now();
        hrm_core::service::list_views(&ctx)?;
        hrm_core::sync::accounts::summary(&ctx)?;
        let f = t.elapsed().as_millis();
        if round == 1 { println!("{} projects, {} pinned cards, {} sessions on them", p.len(), pins.len(), pins.values().map(Vec::len).sum::<usize>()); }
        eprintln!("round {round}: projects {a} ms ({} projects) · pinned_recent {b} ms · forecasts {c} ms · caps {d} ms · computers_status {e} ms · state {f} ms", p.len());
    }
    Ok(())
}
