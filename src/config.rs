//! `~/.wt.toml`. Loaded only by what needs it, so that a broken file can't stop switching to an
//! existing worktree.

use std::io;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use glob::{MatchOptions, Pattern};
use serde::Deserialize;

pub struct Config {
    /// The roots projects are searched for under, in order.
    pub projects: Vec<PathBuf>,
    exclude: Vec<Pattern>,
    /// Whether removing a worktree deletes its branch when no flag says.
    pub delete_branch: bool,
    pub hooks: Hooks,
}

/// Shell commands, in the order they run.
#[derive(Default, Deserialize)]
pub struct Hooks {
    #[serde(default)]
    pub post_create: Vec<String>,
    #[serde(default)]
    pub post_remove: Vec<String>,
}

#[derive(Default, Deserialize)]
struct File {
    projects: Option<Vec<String>>,
    #[serde(default)]
    exclude: Vec<String>,
    #[serde(default)]
    delete_branch: bool,
    #[serde(default)]
    hooks: Hooks,
}

impl Config {
    pub fn load() -> Result<Self> {
        let home = std::env::home_dir().context("Could not find the home directory")?;
        let path = home.join(".wt.toml");
        let file = match std::fs::read_to_string(&path) {
            Ok(text) => toml::from_str::<File>(&text)
                .with_context(|| format!("Could not read {}", path.display()))?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => File::default(),
            Err(e) => return Err(e).with_context(|| format!("Could not read {}", path.display())),
        };

        let roots = file.projects.unwrap_or_else(|| vec!["~/code".to_owned()]);
        let exclude = file
            .exclude
            .iter()
            .map(|glob| {
                Pattern::new(glob)
                    .with_context(|| format!("Invalid exclude '{glob}' in {}", path.display()))
            })
            .collect::<Result<_>>()?;
        Ok(Self {
            projects: roots.iter().map(|root| expand(&home, root)).collect(),
            exclude,
            delete_branch: file.delete_branch,
            hooks: file.hooks,
        })
    }

    /// Whether `exclude` matches `name`, a whole path below a root. Only `**` matches a `/`.
    pub fn excludes(&self, name: &str) -> bool {
        let options = MatchOptions {
            require_literal_separator: true,
            ..MatchOptions::new()
        };
        self.exclude
            .iter()
            .any(|glob| glob.matches_with(name, options))
    }

    /// The roots as text, for an error about a name none of them has.
    pub fn roots(&self) -> String {
        let roots: Vec<_> = self
            .projects
            .iter()
            .map(|root| root.display().to_string())
            .collect();
        roots.join(", ")
    }
}

fn expand(home: &Path, root: &str) -> PathBuf {
    match root.strip_prefix("~/") {
        Some(rest) => home.join(rest),
        None => PathBuf::from(root),
    }
}
