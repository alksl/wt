//! `wt prune` outside a repository: every project below the current directory.

mod common;

use std::path::{Path, PathBuf};

use common::{TestRepo, assert_ok, assert_stderr_contains, stderr};

/// Adds a worktree on `feat` to the clone at `main`, with a commit that `main` then gets.
fn add_merged(repo: &TestRepo, main: &Path) -> PathBuf {
    let path = PathBuf::from(format!("{}-feat", main.display()));
    repo.git(
        main,
        &[
            "worktree",
            "add",
            "--quiet",
            "-b",
            "feat",
            path.to_str().unwrap(),
        ],
    );
    repo.commit(&path, "work");
    repo.git(main, &["merge", "--quiet", "--ff-only", "feat"]);
    path
}

/// A clone at `<tmp>/<rel>` and its merged worktree.
fn clone_with_merged(repo: &TestRepo, rel: &str) -> (PathBuf, PathBuf) {
    let main = repo.clone_at(rel);
    let feat = add_merged(repo, &main);
    (main, feat)
}

#[test]
fn prunes_every_project_in_a_root_and_names_them() {
    let repo = TestRepo::new();
    let (_, loom) = clone_with_merged(&repo, "code/anton/loom");
    let (_, tetris) = clone_with_merged(&repo, "code/tetris");
    repo.clone_at("code/quiet");

    let out = repo.wt(&repo.root.join("code"), &["prune"]);

    assert_ok(&out);
    assert!(!loom.exists() && !tetris.exists());
    assert_stderr_contains(&out, "Pruning anton/loom (default branch: main)");
    assert_stderr_contains(&out, "Pruning tetris (default branch: main)");
    assert!(!stderr(&out).contains("quiet"), "{}", stderr(&out));
}

#[test]
fn prunes_only_the_projects_below_the_current_folder() {
    let repo = TestRepo::new();
    let (_, inside) = clone_with_merged(&repo, "code/anton/loom");
    let (_, beside) = clone_with_merged(&repo, "code/anton-other/x");
    let (_, above) = clone_with_merged(&repo, "code/tetris");

    let out = repo.wt(&repo.root.join("code/anton"), &["prune"]);

    assert_ok(&out);
    assert!(!inside.exists());
    assert!(beside.exists() && above.exists());
}

#[test]
fn inside_a_repo_prunes_only_that_one() {
    let repo = TestRepo::new();
    let (loom, pruned) = clone_with_merged(&repo, "code/loom");
    let (_, kept) = clone_with_merged(&repo, "code/tetris");

    let out = repo.wt(&loom, &["prune"]);

    assert_ok(&out);
    assert!(!pruned.exists());
    assert!(kept.exists());
}

#[test]
fn leaves_excluded_projects_alone() {
    let repo = TestRepo::new();
    let (_, kept) = clone_with_merged(&repo, "code/tutorials/rust");
    repo.config("exclude = ['tutorials']\n");

    for dir in ["code", "code/tutorials"] {
        let out = repo.wt(&repo.root.join(dir), &["prune"]);

        assert_ok(&out);
        assert!(kept.exists(), "pruned from {dir}");
    }
}

#[test]
fn one_line_says_when_no_project_has_anything() {
    let repo = TestRepo::new();
    let main = repo.clone_at("code/loom");
    let fresh = repo.root.join("code/loom-fresh");
    let fresh_arg = fresh.to_str().unwrap();
    repo.git(
        &main,
        &["worktree", "add", "--quiet", "-b", "fresh", fresh_arg],
    );
    repo.clone_at("code/tetris");

    let out = repo.wt(&repo.root.join("code"), &["prune"]);

    assert_ok(&out);
    assert!(fresh.exists());
    assert_eq!(stderr(&out).lines().count(), 1, "{}", stderr(&out));
    assert_stderr_contains(&out, "No merged worktrees found");
}

#[test]
fn a_project_that_fails_is_reported_and_the_rest_still_run() {
    let repo = TestRepo::new();
    let detached = repo.clone_at("code/a-detached");
    repo.git(&detached, &["checkout", "--quiet", "--detach"]);
    let (_, dirty) = clone_with_merged(&repo, "code/b-dirty");
    std::fs::write(dirty.join("scratch"), "").unwrap();
    let (_, clean) = clone_with_merged(&repo, "code/c-clean");

    let out = repo.wt(&repo.root.join("code"), &["prune"]);

    assert!(!out.status.success());
    assert!(dirty.exists());
    assert!(!clean.exists());
    assert_stderr_contains(&out, "a-detached: Could not determine default branch");
    assert_stderr_contains(&out, "b-dirty: 1 worktree(s) could not be removed");
    assert_stderr_contains(&out, "2 project(s) could not be pruned");
}

#[test]
fn branches_and_hooks_follow_the_rules_inside_each_repo() {
    let repo = TestRepo::new();
    let (loom, _) = clone_with_merged(&repo, "code/loom");
    let (tetris, _) = clone_with_merged(&repo, "code/tetris");
    repo.config("[hooks]\npost_remove = ['echo $WT_MAIN $(pwd) $WT_BRANCH >> ~/log']\n");

    let out = repo.wt(&repo.root.join("code"), &["prune", "--branch"]);

    assert_ok(&out);
    let expected = [&loom, &tetris].map(|main| {
        assert_eq!(repo.git(main, &["branch", "--list", "feat"]), "");
        format!("{0} {0} feat\n", main.display())
    });
    let log = std::fs::read_to_string(repo.root.join("log")).unwrap();
    assert_eq!(log, expected.concat());
}

#[test]
fn a_name_an_earlier_root_also_has_is_still_pruned() {
    let repo = TestRepo::new();
    let (_, first) = clone_with_merged(&repo, "one/loom");
    let (_, second) = clone_with_merged(&repo, "two/loom");
    repo.config("projects = ['~/one', '~/two']\n");

    let out = repo.wt(&repo.root.join("two"), &["prune"]);

    assert_ok(&out);
    assert!(first.exists());
    assert!(!second.exists());
}

#[test]
fn outside_every_root_fails_without_pruning() {
    let repo = TestRepo::new();
    let (_, kept) = clone_with_merged(&repo, "code/loom");

    let out = repo.wt(&repo.root, &["prune"]);

    assert!(!out.status.success());
    assert!(kept.exists());
    assert_stderr_contains(&out, "Not inside a git repository");
}
