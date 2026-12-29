//! Which directories under the roots in `~/.wt.toml` are projects, and what they are called.

mod common;

use std::os::unix::fs::symlink;
use std::path::Path;

use common::{TestRepo, assert_ok, assert_stderr_contains, stderr, stdout};

/// The projects `wt` finds, one full name per line.
fn names(repo: &TestRepo) -> String {
    let out = repo.wt(&repo.root, &["complete", "switch"]);
    assert_ok(&out);
    stdout(&out)
}

#[track_caller]
fn assert_switches_to(repo: &TestRepo, name: &str, path: &Path) {
    let out = repo.wt(&repo.root, &["sw", name]);
    assert_ok(&out);
    assert_eq!(stdout(&out), format!("{}\n", path.display()));
}

#[test]
fn clones_are_found_at_any_depth() {
    let repo = TestRepo::new();
    repo.clone_at("code/tetris");
    repo.clone_at("code/anton/loom");
    repo.clone_at("code/a/b/c/deep");

    assert_eq!(names(&repo), "a/b/c/deep\nanton/loom\ntetris\n");
}

#[test]
fn the_search_stops_at_a_clone() {
    let repo = TestRepo::new();
    repo.clone_at("code/outer");
    repo.clone_at("code/outer/vendor/inner");

    assert_eq!(names(&repo), "outer\n");
}

#[test]
fn a_root_is_searched_but_never_a_project_itself() {
    let repo = TestRepo::new();
    repo.clone_at("code");
    repo.clone_at("code/x");

    assert_eq!(names(&repo), "x\n");
}

#[test]
fn linked_worktrees_bare_repos_and_hidden_directories_are_skipped() {
    let repo = TestRepo::new();
    let real = repo.clone_at("code/real");
    let linked = repo.root.join("code/linked");
    let linked = linked.to_str().unwrap();
    repo.git(&real, &["worktree", "add", "--quiet", "-b", "feat", linked]);
    repo.clone_at("code/linked/inside");
    for bare in ["code/bare.git", "code/bare"] {
        repo.git(&repo.root, &["init", "--quiet", "--bare", bare]);
    }
    repo.clone_at("code/bare/inside");
    repo.clone_at("code/.hidden/x");
    repo.clone_at("code/.dotfiles");

    assert_eq!(names(&repo), "real\n");
}

#[test]
fn a_symlink_to_a_clone_counts_but_one_to_a_folder_is_not_searched() {
    let repo = TestRepo::new();
    repo.clone_at("elsewhere/x");
    std::fs::create_dir(repo.root.join("code")).unwrap();
    symlink(repo.root.join("elsewhere/x"), repo.root.join("code/link")).unwrap();
    symlink(repo.root.join("elsewhere"), repo.root.join("code/folder")).unwrap();

    assert_eq!(names(&repo), "link\n");
}

#[test]
fn excluded_globs_match_the_whole_path_below_the_root() {
    let repo = TestRepo::new();
    for rel in [
        "tutorials/rust",
        "anton/tutorials",
        "anton/scratch",
        "anton/deep/scratch",
        "scratch",
    ] {
        repo.clone_at(&format!("code/{rel}"));
    }

    repo.config("exclude = [\"tutorials\", \"*/scratch\"]\n");
    let one_level = names(&repo);
    repo.config("exclude = [\"**/scratch\"]\n");
    let any_depth = names(&repo);

    assert_eq!(one_level, "anton/deep/scratch\nanton/tutorials\nscratch\n");
    assert_eq!(any_depth, "anton/tutorials\ntutorials/rust\n");
}

#[test]
fn the_last_part_alone_works_when_one_project_has_it() {
    let repo = TestRepo::new();
    let loom = repo.clone_at("code/anton/loom");

    assert_switches_to(&repo, "anton/loom", &loom);
    assert_switches_to(&repo, "loom", &loom);
}

#[test]
fn a_last_part_several_projects_have_fails_listing_them() {
    let repo = TestRepo::new();
    repo.clone_at("code/anton/loom");
    repo.clone_at("code/bob/loom");

    let out = repo.wt(&repo.root, &["sw", "loom"]);

    assert!(!out.status.success());
    assert_eq!(stdout(&out), "");
    assert_stderr_contains(&out, "anton/loom, bob/loom");
}

#[test]
fn a_full_name_wins_over_a_last_part() {
    let repo = TestRepo::new();
    let direct = repo.clone_at("code/loom");
    repo.clone_at("code/anton/loom");

    assert_switches_to(&repo, "loom", &direct);
}

#[test]
fn the_first_root_wins_a_shared_full_name() {
    let repo = TestRepo::new();
    let first = repo.clone_at("one/anton/loom");
    repo.clone_at("two/anton/loom");
    repo.config("projects = [\"~/one\", \"~/two\"]\n");

    assert_switches_to(&repo, "anton/loom", &first);
    assert_switches_to(&repo, "loom", &first);
    assert_eq!(names(&repo), "anton/loom\n");
}

#[test]
fn a_folder_fails_listing_the_projects_in_it() {
    let repo = TestRepo::new();
    repo.clone_at("code/anton/loom");
    repo.clone_at("code/anton/wt");
    repo.clone_at("code/bob/x");

    for name in ["anton", "anton/"] {
        let out = repo.wt(&repo.root, &["sw", name]);

        assert!(!out.status.success());
        assert_eq!(stdout(&out), "");
        assert_stderr_contains(&out, "anton/loom, anton/wt");
        assert!(!stderr(&out).contains("bob/x"), "{}", stderr(&out));
    }
}
