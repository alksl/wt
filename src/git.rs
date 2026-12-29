//! Mutations go through the git binary so hooks, config and git's own safety checks apply.

use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail};

/// Variables a git alias or hook exports, which would point git away from the directory it runs in.
const REPO_ENV: [&str; 4] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_COMMON_DIR",
    "GIT_INDEX_FILE",
];

/// `program`, run in `dir` and on the repository there, whatever wt itself was started from.
pub fn command_in(program: &str, dir: &Path) -> Command {
    let mut cmd = Command::new(program);
    cmd.current_dir(dir);
    for var in REPO_ENV {
        cmd.env_remove(var);
    }
    cmd
}

fn git(dir: &Path) -> Command {
    command_in("git", dir)
}

/// Runs git with its stdout sent to our stderr: stdout belongs to `switch`'s path.
fn run(cmd: &mut Command) -> Result<()> {
    let status = cmd
        .stdout(std::io::stderr())
        .status()
        .context("Could not run git")?;
    if !status.success() {
        let args: Vec<_> = cmd.get_args().map(|a| a.to_string_lossy()).collect();
        bail!("git {} failed", args.join(" "));
    }
    Ok(())
}

/// From the HEAD of the worktree at `dir` without a start point. With a remote one, git's default
/// `branch.autoSetupMerge` sets it as upstream.
pub fn branch_create(dir: &Path, branch: &str, start_point: Option<&str>) -> Result<()> {
    run(git(dir).arg("branch").arg(branch).args(start_point))
}

/// Forced, because git's own check compares with the upstream or HEAD, not the default branch. git
/// still refuses a branch that is checked out.
pub fn branch_delete(main: &Path, branch: &str) -> Result<()> {
    run(git(main).args(["branch", "-D", "--", branch]))
}

pub fn worktree_add(dir: &Path, path: &Path, branch: &str) -> Result<()> {
    run(git(dir).args(["worktree", "add"]).arg(path).arg(branch))
}

/// Without `force`, git refuses to remove a dirty or locked worktree. `main` is the main checkout,
/// since wt may have been started in the worktree at `path`.
pub fn worktree_remove(main: &Path, path: &Path, force: bool) -> Result<()> {
    // git takes one `--force` for a dirty worktree and two for a locked one.
    let force: &[&str] = if force { &["--force", "--force"] } else { &[] };
    run(git(main).args(["worktree", "remove"]).args(force).arg(path))
}
