use anyhow::{Context, Result, bail};

use crate::{
    config::Config,
    git, log,
    removal::{self, BranchFlags, Fate},
    repo::Repo,
};

pub fn run(branch: &str, force: bool, flags: &BranchFlags) -> Result<()> {
    let repo = Repo::discover()?;
    let config = Config::load()?;
    let path = repo
        .worktree_for_branch(branch)?
        .with_context(|| format!("No worktree found for branch '{branch}'"))?;
    let fate = removal::fate(&repo, branch, flags.deletes(&config))?;
    if fate == Fate::Deleted {
        check_deletable(&repo, branch, force)?;
    }

    git::worktree_remove(repo.main_worktree()?, path, force)?;
    log::info(&format!("Removed worktree: {}", path.display()));
    removal::finish(&repo, &config, path, branch, fate)
}

/// Fails for a branch that isn't merged into the default branch unless `force`, and for any branch
/// when the default one is unknown, since it could be that.
fn check_deletable(repo: &Repo, branch: &str, force: bool) -> Result<()> {
    let default_branch = repo
        .require_default_branch()
        .context("Not deleting a branch that may be the default one: use --keep-branch")?;
    if force {
        return Ok(());
    }
    check_merged(repo, branch, default_branch)
}

/// Fails unless `branch` is merged into `default_branch`, so deleting it loses nothing.
fn check_merged(repo: &Repo, branch: &str, default_branch: &str) -> Result<()> {
    const WAYS_OUT: &str = "--keep-branch keeps the branch, --force deletes it anyway";
    let merged = repo.is_ancestor(branch, default_branch).context(WAYS_OUT)?;
    if !merged {
        bail!("Branch '{branch}' is not merged into '{default_branch}': {WAYS_OUT}");
    }
    Ok(())
}
