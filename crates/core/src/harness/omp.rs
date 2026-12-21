//! Oh My Pi (`omp`, npm `@oh-my-pi/pi-coding-agent`): Pi's fork, the same session format with a title slot
//! and `model_usage` entries, read by `pi.rs`. Its logins are in `agent.db`; its providers in
//! `models.yml`, read as YAML, so API-key and routed accounts write their provider there as JSON
//! (`PiLike::write_provider`), and a file the user wrote in YAML proper is left alone.
//! shortcut: sessions are read from `<home>/sessions`; Oh My Pi's XDG mode moves them to `$XDG_DATA_HOME/omp/sessions`, add that root if someone uses it.

use super::pi::PiLike;
use crate::model::Caps;

pub static OMP: PiLike = PiLike {
    id: "omp",
    label: "Oh My Pi",
    binary: "omp",
    home_dir: ".omp/agent",
    resume_flag: "--resume",
    caps: Caps { parallel_accounts: true, api_key: true, quota: false, usage: true, sessions: true, mcp: true, skills: true, prompts: true, routable: true },
};
