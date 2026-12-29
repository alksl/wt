use std::io::{self, Write};

use anyhow::{Result, bail};

use crate::{
    config::Config,
    log,
    projects::{self, Project},
    repo::Repo,
};

/// One candidate per line, read by the zsh completions. A branch with no worktree yet carries a tab
/// and where it was found, `local` or `origin`, and a project offered beside branches a tab and
/// `project`. The completions strip these before inserting.
///
/// `args` are the words already typed after `wt switch`; the output completes the next one, `word`
/// being what is typed of it.
pub fn run(subcommand: &str, args: &[String], word: Option<&str>) -> Result<()> {
    if matches!(subcommand, "switch" | "sw") {
        return print_lines(&switch(args, word)?);
    }
    let repo = Repo::discover()?;
    let lines = match subcommand {
        "new" => without_worktree(&repo)?,
        "exec" => checked_out(&repo, true)?,
        "remove" | "rm" => checked_out(&repo, false)?,
        other => bail!("no completions for '{other}'"),
    };
    print_lines(&lines)
}

fn switch(args: &[String], word: Option<&str>) -> Result<Vec<String>> {
    let here = Repo::try_discover()?;
    match (args, here) {
        ([], Some(repo)) => branches_and_projects(&repo, word.unwrap_or_default()),
        ([], None) => {
            let projects = projects::list(&Config::load()?)?;
            let mut offered = projects::in_folder(&projects, word.unwrap_or_default());
            if offered.is_empty() {
                offered = projects.iter().collect();
            }
            Ok(offered.iter().map(|p| p.name.clone()).collect())
        }
        // Without `word`, the picker asks what follows the line just picked, where a name that is
        // both was the branch. A typed first word of two is always a project.
        ([name], Some(repo)) if word.is_none() && repo.resolves(name)? => Ok(Vec::new()),
        ([name], _) => match projects::find(&Config::load()?, name)? {
            Some(project) => switch_lines(&Repo::open(&project.path)?),
            None => Ok(Vec::new()),
        },
        _ => Ok(Vec::new()),
    }
}

/// The branches of `repo`, then the projects no branch hides, or only a folder's projects when
/// `word` is that folder. A broken config costs only the projects.
fn branches_and_projects(repo: &Repo, word: &str) -> Result<Vec<String>> {
    let branches = switch_lines(repo)?;
    let is_branch = |name: &str| branches.iter().any(|line| branch_of(line) == name);

    let mut projects = Config::load()
        .and_then(|config| projects::list(&config))
        .unwrap_or_else(|e| {
            log::warn(&format!("{e:#}"));
            Vec::new()
        });
    projects.retain(|p| !is_branch(&p.name));

    let in_folder = projects::in_folder(&projects, word);
    if !in_folder.is_empty() && !is_branch(word) {
        return Ok(in_folder.into_iter().map(project_line).collect());
    }
    let projects = projects.iter().map(project_line);
    Ok(branches.iter().cloned().chain(projects).collect())
}

fn branch_of(line: &str) -> &str {
    line.split('\t').next().unwrap_or(line)
}

fn project_line(project: &Project) -> String {
    format!("{}\tproject", project.name)
}

/// The worktrees' branches, main first, then the branches without one.
fn switch_lines(repo: &Repo) -> Result<Vec<String>> {
    let mut lines = checked_out(repo, true)?;
    lines.extend(without_worktree(repo)?);
    Ok(lines)
}

fn checked_out(repo: &Repo, include_main: bool) -> Result<Vec<String>> {
    Ok(repo
        .worktrees()?
        .iter()
        .filter(|wt| include_main || !wt.is_main)
        .filter_map(|wt| wt.branch.clone())
        .collect())
}

/// Branches `wt new` and `wt sw -c` would give a worktree: local ones first, then those only origin
/// has.
fn without_worktree(repo: &Repo) -> Result<Vec<String>> {
    let local = repo.local_branches()?;
    let mut lines = Vec::new();
    for branch in local {
        if repo.worktree_for_branch(branch)?.is_none() {
            lines.push(format!("{branch}\tlocal"));
        }
    }
    for branch in repo.origin_branches()? {
        if !local.contains(branch) && repo.worktree_for_branch(branch)?.is_none() {
            lines.push(format!("{branch}\torigin"));
        }
    }
    Ok(lines)
}

/// fzf closes the pipe as soon as a candidate is picked, which is not an error.
fn print_lines(lines: &[String]) -> Result<()> {
    let mut out = io::stdout().lock();
    for line in lines {
        match writeln!(out, "{line}") {
            Err(e) if e.kind() == io::ErrorKind::BrokenPipe => return Ok(()),
            result => result?,
        }
    }
    Ok(())
}
