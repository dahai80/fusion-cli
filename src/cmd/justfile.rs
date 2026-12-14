use anyhow::Result;
use clap::Args;
use colored::*;

// #51 deliverable 5: the workspace root is not a git repo, so the workspace
// justfile ships inside fusion-cli and is synced out by this command.
// Edit fusion-cli/justfile, then run `fusion justfile-sync`.

#[derive(Debug, Args)]
pub struct JustfileSyncArgs {
    /// Verify the workspace copy matches without writing; exit 1 on drift
    #[arg(long, default_value_t = false)]
    pub check: bool,
}

pub const JUSTFILE: &str = include_str!("../../justfile");

fn target_path() -> std::path::PathBuf {
    crate::cmd::doctor::workspace_root(&None).join("justfile")
}

pub fn run(args: JustfileSyncArgs) -> Result<()> {
    let path = target_path();
    let existing = std::fs::read_to_string(&path).ok();
    if existing.as_deref() == Some(JUSTFILE) {
        println!(
            "  {} justfile already up to date: {}",
            "✅".green(),
            path.display()
        );
        return Ok(());
    }
    if args.check {
        if existing.is_some() {
            anyhow::bail!(
                "justfile drift: {} differs from fusion-cli/justfile — run `fusion justfile-sync`",
                path.display()
            );
        }
        anyhow::bail!(
            "justfile missing at {} — run `fusion justfile-sync`",
            path.display()
        );
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&path, JUSTFILE)?;
    tracing::info!(path = %path.display(), "workspace justfile synced");
    println!(
        "  {} synced workspace justfile: {}",
        "✅".green(),
        path.display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn justfile_embeds_core_recipes() {
        for recipe in [
            "build",
            "test",
            "lint",
            "check",
            "up",
            "down",
            "doctor",
            "bench-load",
        ] {
            assert!(
                JUSTFILE.lines().any(|l| l.starts_with(recipe)),
                "missing recipe {}",
                recipe
            );
        }
        // Gate semantics: `check` chains lint so one recipe runs the full gate.
        assert!(JUSTFILE.contains("check: lint"));
    }
}
