use anyhow::{Result, bail};

use crate::{config::Config, git, hooks, log, repo::Repo};

pub fn run(branch: &str) -> Result<()> {
    create(&Repo::discover()?, &Config::load()?, branch)
}

/// `run` against an already discovered repository, for `switch --create`.
pub fn create(repo: &Repo, config: &Config, branch: &str) -> Result<()> {
    if let Some(existing) = repo.worktree_for_branch(branch)? {
        bail!(
            "A worktree for branch '{branch}' already exists at: {}",
            existing.display()
        );
    }

    let path = repo.worktree_path_for(branch)?;
    if path.exists() {
        bail!("Target directory already exists: {}", path.display());
    }

    let here = repo.current_worktree()?;
    if repo.local_branch_exists(branch)? {
        log::info(&format!("Using existing branch '{branch}'"));
    } else if repo.remote_branch_exists("origin", branch)? {
        log::info(&format!(
            "Creating local branch '{branch}' tracking origin/{branch}"
        ));
        git::branch_create(&here, branch, Some(&format!("origin/{branch}")))?;
    } else {
        log::info(&format!("Creating branch '{branch}' from HEAD"));
        git::branch_create(&here, branch, None)?;
    }

    log::info(&format!("Creating worktree at {}", path.display()));
    git::worktree_add(&here, &path, branch)?;
    log::info(&format!("Done: {}", path.display()));
    hooks::post_create(config, repo, &path, branch)
}
