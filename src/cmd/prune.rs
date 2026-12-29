use anyhow::{Context, Result, bail};

use crate::{
    git, log,
    repo::{Repo, Worktree},
};

/// A linked worktree whose branch is reachable from the default branch.
struct Merged<'a> {
    worktree: &'a Worktree,
    branch: &'a str,
    /// A branch never advanced past its starting commit is trivially reachable, so this is what
    /// separates merged work from an untouched workspace, which is kept.
    has_own_commits: bool,
}

pub fn run() -> Result<()> {
    let repo = Repo::discover()?;
    let default_branch = default_branch(&repo)?;
    log::info(&format!("Using default branch: {default_branch}"));

    let mut merged = Vec::new();
    let read = read_merged(&repo, default_branch, &mut merged);
    let failed = remove(&repo, &merged)?;
    read?;
    if !merged.iter().any(|m| m.has_own_commits) {
        log::info("No merged worktrees found");
    }
    // A refused removal is prune's exit status, so a caller chaining onto it stops here.
    if failed > 0 {
        bail!("{failed} worktree(s) could not be removed");
    }
    Ok(())
}

fn default_branch(repo: &Repo) -> Result<&str> {
    repo.default_branch()?
        .context("Could not determine default branch")
}

/// Fills `merged` with all `remove` needs to know, before anything is removed. It stops at a branch
/// it can't read, and those found by then are still to be pruned before the error is reported.
fn read_merged<'a>(
    repo: &'a Repo,
    default_branch: &str,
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
            });
        }
    }
    Ok(())
}

/// Removes the worktrees with commits of their own and returns how many git refused to.
fn remove(repo: &Repo, merged: &[Merged]) -> Result<usize> {
    let main = repo.main_worktree()?;
    let mut failed = 0;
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
        } else {
            log::error(&format!(
                "Could not remove worktree: {path} (branch: {branch})"
            ));
            failed += 1;
        }
    }
    Ok(failed)
}
