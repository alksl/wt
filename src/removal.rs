//! What `wt rm` and `wt prune` share: whether to delete a removed worktree's branch,
//! and what happens after the removal.

use std::path::Path;

use anyhow::{Context, Result};
use clap::Args;

use crate::{config::Config, git, hooks, log, repo::Repo};

#[derive(Args)]
pub struct BranchFlags {
    /// Also delete the local branch; `delete_branch` in ~/.wt.toml makes this the default
    #[arg(long = "branch", conflicts_with = "keep_branch")]
    delete_branch: bool,
    /// Keep the branch even when `delete_branch` is set
    #[arg(long)]
    keep_branch: bool,
}

impl BranchFlags {
    pub fn deletes(&self, config: &Config) -> bool {
        self.delete_branch || (config.delete_branch && !self.keep_branch)
    }
}

/// What happens to the branch of a removed worktree.
#[derive(Clone, Copy, PartialEq)]
pub enum Fate {
    Kept,
    /// Kept although deletion was asked for: it is, or may be, the default branch.
    Protected,
    Deleted,
}

/// Decided before anything is removed. `delete` is whether flags and config ask for deletion.
pub fn fate(repo: &Repo, branch: &str, delete: bool) -> Result<Fate> {
    Ok(match delete {
        false => Fate::Kept,
        true if repo.may_be_default(branch)? => Fate::Protected,
        true => Fate::Deleted,
    })
}

/// What follows once the worktree of `branch` at `path` is gone. The hooks run last, and also when
/// git refuses to delete the branch, which is the error returned.
pub fn finish(repo: &Repo, config: &Config, path: &Path, branch: &str, fate: Fate) -> Result<()> {
    let mut deleted = Ok(());
    match fate {
        Fate::Kept => {}
        Fate::Protected => log::warn(&format!(
            "Keeping branch '{branch}': it is, or may be, the default branch"
        )),
        Fate::Deleted => {
            deleted = git::branch_delete(repo.main_worktree()?, branch)
                .with_context(|| format!("Could not delete branch '{branch}'"));
        }
    }
    hooks::post_remove(config, repo, path, branch)?;
    deleted
}
