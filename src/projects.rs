//! Projects: the original clones under the roots in `~/.wt.toml`, for `wt sw <project>`. Each is
//! named by its path below the root, like `anton/loom`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

use crate::{config::Config, log};

#[derive(Clone)]
pub struct Project {
    pub name: String,
    pub path: PathBuf,
}

/// Every project, sorted by name. A name in more than one root is the first root's.
pub fn list(config: &Config) -> Result<Vec<Project>> {
    let mut projects = HashMap::new();
    for root in &config.projects {
        for project in search(config, root)? {
            projects.entry(project.name).or_insert(project.path);
        }
    }
    let mut projects: Vec<_> = projects
        .into_iter()
        .map(|(name, path)| Project { name, path })
        .collect();
    projects.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(projects)
}

/// The project with the full name `name`, else the only one whose last part it is. A name several
/// projects end in, or a folder of projects, is an error that lists them.
pub fn find(config: &Config, name: &str) -> Result<Option<Project>> {
    let mut projects = list(config)?;
    if let Some(at) = projects.iter().position(|p| p.name == name) {
        return Ok(Some(projects.swap_remove(at)));
    }

    let matches: Vec<_> = projects
        .iter()
        .filter(|p| p.name.rsplit('/').next() == Some(name))
        .collect();
    if matches.len() > 1 {
        bail!("Several projects are called '{name}': {}", names(&matches));
    }
    if let Some(project) = matches.first() {
        return Ok(Some((*project).clone()));
    }

    let inside = in_folder(&projects, name);
    if !inside.is_empty() {
        bail!(
            "'{name}' is a folder, not a project. In it: {}",
            names(&inside)
        );
    }
    Ok(None)
}

/// Every project below the directory `dir`, sorted by name. `None` when `dir` is in no root.
pub fn below(config: &Config, dir: &Path) -> Result<Option<Vec<Project>>> {
    let dir = real_path(dir);
    let mut in_a_root = false;
    let mut projects = Vec::new();
    for root in &config.projects {
        let Ok(folder) = dir.strip_prefix(real_path(root)) else {
            continue;
        };
        in_a_root = true;
        let all = search(config, root)?;
        if folder.as_os_str().is_empty() {
            projects.extend(all);
        } else {
            let inside = in_folder(&all, &folder.to_string_lossy());
            projects.extend(inside.into_iter().cloned());
        }
    }
    projects.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(in_a_root.then_some(projects))
}

/// The projects below `folder`, which may end in a `/`.
pub fn in_folder<'a>(projects: &'a [Project], folder: &str) -> Vec<&'a Project> {
    let prefix = format!("{}/", folder.trim_end_matches('/'));
    projects
        .iter()
        .filter(|p| p.name.starts_with(&prefix))
        .collect()
}

/// `path` without symlinks, or as it is when it can't be resolved.
fn real_path(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

fn names(projects: &[&Project]) -> String {
    let names: Vec<_> = projects.iter().map(|p| p.name.as_str()).collect();
    names.join(", ")
}

/// The projects under one root. The root itself is not one, even when it is a clone.
fn search(config: &Config, root: &Path) -> Result<Vec<Project>> {
    let mut projects = Vec::new();
    if root.is_dir() {
        search_folder(config, root, "", &mut projects)
            .with_context(|| format!("Could not read {}", root.display()))?;
    }
    Ok(projects)
}

/// Adds the projects in `dir`, whose path below the root is `prefix`, empty or ending in a `/`.
fn search_folder(
    config: &Config,
    dir: &Path,
    prefix: &str,
    projects: &mut Vec<Project>,
) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let file_name = entry.file_name();
        let file_name = file_name.to_string_lossy();
        let name = format!("{prefix}{file_name}");
        if file_name.starts_with('.') || !path.is_dir() || config.excludes(&name) {
            continue;
        }
        if is_clone(&path) {
            projects.push(Project { name, path });
        } else if !path.is_symlink() && !is_linked_worktree(&path) && !is_bare(&path) {
            let below = format!("{name}/");
            if let Err(e) = search_folder(config, &path, &below, projects) {
                log::warn(&format!("Could not read {}: {e}", path.display()));
            }
        }
    }
    Ok(())
}

fn is_clone(path: &Path) -> bool {
    path.join(".git/HEAD").is_file()
}

fn is_linked_worktree(path: &Path) -> bool {
    path.join(".git").is_file()
}

fn is_bare(path: &Path) -> bool {
    path.join("HEAD").is_file() && path.join("objects").is_dir() && path.join("refs").is_dir()
}
