use anyhow::{Result, bail};

use crate::{
    config::Config,
    git, log,
    removal::{self, BranchFlags, Fate},
    repo::{Repo, Worktree},
};

/// A linked worktree whose branch is reachable from the default branch.
struct Merged<'a> {
    worktree: &'a Worktree,
    branch: &'a str,
    /// A branch never advanced past its starting commit is trivially reachable, so this is what
    /// separates merged work from an untouched workspace, which is kept.
    has_own_commits: bool,
    fate: Fate,
}

/// What git refused to do, which becomes prune's exit status so a caller chaining onto it stops.
#[derive(Default)]
struct Refused {
    worktrees: usize,
    branches: usize,
}

impl Refused {
    fn into_result(self) -> Result<()> {
        let mut refused = Vec::new();
        if self.worktrees > 0 {
            refused.push(format!(
                "{} worktree(s) could not be removed",
                self.worktrees
            ));
        }
        if self.branches > 0 {
            refused.push(format!("{} branch(es) could not be deleted", self.branches));
        }
        if !refused.is_empty() {
            bail!("{}", refused.join(", "));
        }
        Ok(())
    }
}

pub fn run(flags: &BranchFlags) -> Result<()> {
    let repo = Repo::discover()?;
    let config = Config::load()?;
    let default_branch = repo.require_default_branch()?;
    log::info(&format!("Using default branch: {default_branch}"));

    let mut merged = Vec::new();
    let read = read_merged(&repo, default_branch, flags.deletes(&config), &mut merged);
    let refused = remove(&repo, &config, &merged)?;
    read?;
    if !merged.iter().any(|m| m.has_own_commits) {
        log::info("No merged worktrees found");
    }
    refused.into_result()
}

/// Fills `merged` with all `remove` needs to know, before anything is removed. It stops at a branch
/// it can't read, and those found by then are still to be pruned before the error is reported.
fn read_merged<'a>(
    repo: &'a Repo,
    default_branch: &str,
    delete_branches: bool,
    merged: &mut Vec<Merged<'a>>,
) -> Result<()> {
    for worktree in repo.worktrees()?.iter().filter(|w| !w.is_main) {
        let Some(branch) = worktree.branch.as_deref() else {
            continue;
        };
        if branch != default_branch && repo.is_ancestor(branch, default_branch)? {
            merged.push(Merged {
                worktree,
                branch,
                has_own_commits: repo.branch_has_own_commits(branch)?,
                fate: removal::fate(repo, branch, delete_branches)?,
            });
        }
    }
    Ok(())
}

/// Removes the worktrees with commits of their own, and what their `fate` says of the branches.
fn remove(repo: &Repo, config: &Config, merged: &[Merged]) -> Result<Refused> {
    let main = repo.main_worktree()?;
    let mut refused = Refused::default();
    for m in merged {
        let (path, branch) = (m.worktree.path.display(), m.branch);
        if !m.has_own_commits {
            log::warn(&format!(
                "Keeping worktree with no commits of its own: {path} (branch: {branch})"
            ));
        } else if git::worktree_remove(main, &m.worktree.path, false).is_ok() {
            log::info(&format!(
                "Removed merged worktree: {path} (branch: {branch})"
            ));
            if let Err(e) = removal::finish(repo, config, &m.worktree.path, branch, m.fate) {
                log::error(&format!("{e:#}"));
                refused.branches += 1;
            }
        } else {
            log::error(&format!(
                "Could not remove worktree: {path} (branch: {branch})"
            ));
            refused.worktrees += 1;
        }
    }
    Ok(refused)
}
