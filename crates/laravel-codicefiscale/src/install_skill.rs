//! The `codice-fiscale:install-skill` command and the bundled skill.

use std::io::{self, ErrorKind};
use std::path::PathBuf;

use laravel::console::{Console, clap};

/// The usage skill for AI agents, written by `codice-fiscale:install-skill`.
/// It describes the Rust API of both crates and nothing else.
pub const SKILL: &str = include_str!("../skills/using-laravel-codicefiscale/SKILL.md");

/// The skill's folder name, which is also its `name`.
const SKILL_NAME: &str = "using-laravel-codicefiscale";

/// The folder agents read skills from when `--path` is not given, relative to
/// the application's base path. Laravel for Rust has no convention of its own
/// for agent skills.
const DEFAULT_SKILLS_PATH: &str = ".claude/skills";

/// Writes the bundled usage skill into the application's agent skills folder:
/// `<base>/.claude/skills/using-laravel-codicefiscale/SKILL.md`.
///
/// It is opt-in: nothing runs it for you. It refuses to overwrite an existing
/// file, so the application keeps its own edits, unless `--force` is given.
/// `--path` names another skills folder, relative to the application's base
/// path or absolute (for example `.agents/skills`).
#[derive(clap::Parser)]
#[command(name = "codice-fiscale:install-skill")]
pub struct InstallSkill {
    /// The skills folder to write into, instead of `.claude/skills`.
    #[arg(long, value_name = "DIR")]
    path: Option<PathBuf>,
    /// Overwrite the skill if it is already installed.
    #[arg(long)]
    force: bool,
}

#[laravel::console::command]
impl InstallSkill {
    async fn handle(self, console: &mut Console) -> laravel::Result<()> {
        let base = &laravel::config().app.base_path;
        let skills = self
            .path
            .unwrap_or_else(|| PathBuf::from(DEFAULT_SKILLS_PATH));
        // `join` keeps an absolute `--path` as it is.
        let target = base.join(skills).join(SKILL_NAME).join("SKILL.md");

        if target.exists() && !self.force {
            return Err(laravel::Error::from(io::Error::new(
                ErrorKind::AlreadyExists,
                format!(
                    "{} already exists; pass --force to overwrite it",
                    target.display()
                ),
            )));
        }
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&target, SKILL)?;
        console.line(format!("Installed the skill at {}.", target.display()));
        Ok(())
    }
}
