use anyhow::{Result, bail};

use crate::{cmd, config::Config, projects, repo::Repo};

/// Prints the worktree path and nothing else on stdout: the shell function cds to it.
///
/// `target` alone is a branch of the repository wt runs in, if it has one of that name. Otherwise,
/// and always with a `branch`, it is a project.
pub fn run(target: &str, branch: Option<&str>, create: bool) -> Result<()> {
    let here = Repo::try_discover()?;
    if let (Some(repo), None) = (&here, branch)
        && (create || repo.resolves(target)?)
    {
        return switch(repo, target, create);
    }

    let config = Config::load()?;
    let Some(project) = projects::find(&config, target)? else {
        let roots = config.roots();
        match (here, branch) {
            (Some(repo), None) => bail!(
                "No worktree found for branch '{target}' at: {}, and no project '{target}' in \
                 {roots}",
                repo.worktree_path_for(target)?.display()
            ),
            _ => bail!("No project '{target}' in {roots}"),
        }
    };
    match branch {
        Some(branch) => switch(&Repo::open(&project.path)?, branch, create),
        None => {
            println!("{}", project.path.display());
            Ok(())
        }
    }
}

fn switch(repo: &Repo, branch: &str, create: bool) -> Result<()> {
    let resolves_to_main = repo.is_main(branch)?;

    // A branch that exists but isn't checked out anywhere, like a colleague's on origin, gets its
    // worktree on first switch; only a branch that exists nowhere needs `--create`.
    if create || (!resolves_to_main && needs_worktree(repo, branch)?) {
        cmd::new::create(repo, &Config::load()?, branch)?;
    }

    let path = if resolves_to_main {
        repo.main_worktree()?.to_path_buf()
    } else {
        repo.worktree_path_for(branch)?
    };

    if !path.is_dir() {
        bail!(
            "No worktree found for branch '{branch}' at: {}",
            path.display()
        );
    }

    println!("{}", path.display());
    Ok(())
}

fn needs_worktree(repo: &Repo, branch: &str) -> Result<bool> {
    Ok(repo.worktree_for_branch(branch)?.is_none()
        && (repo.local_branch_exists(branch)? || repo.remote_branch_exists("origin", branch)?))
}
