//! The commands under `[hooks]` in `~/.wt.toml`. They run after the fact, so none can stop wt or
//! change its exit status.

use std::path::Path;

use anyhow::Result;

use crate::{config::Config, git, log, repo::Repo};

pub fn post_create(config: &Config, repo: &Repo, path: &Path, branch: &str) -> Result<()> {
    run("post_create", &config.hooks.post_create, repo, path, branch)
}

pub fn post_remove(config: &Config, repo: &Repo, path: &Path, branch: &str) -> Result<()> {
    run("post_remove", &config.hooks.post_remove, repo, path, branch)
}

/// Runs `commands` one after the other from the main checkout, their stdout sent to our stderr.
fn run(hook: &str, commands: &[String], repo: &Repo, path: &Path, branch: &str) -> Result<()> {
    let main = repo.main_worktree()?;
    for command in commands {
        let status = git::command_in("sh", main)
            .args(["-c", command])
            .env("WT_HOOK", hook)
            .env("WT_PATH", path)
            .env("WT_BRANCH", branch)
            .env("WT_MAIN", main)
            .stdout(std::io::stderr())
            .status();
        let failure = match status {
            Ok(status) if status.success() => continue,
            Ok(status) => status.to_string(),
            Err(e) => e.to_string(),
        };
        log::warn(&format!("{hook} hook failed ({failure}): {command}"));
    }
    Ok(())
}
