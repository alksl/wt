mod common;

use std::path::PathBuf;

use common::{TestRepo, assert_ok, assert_stderr_contains, stderr};

#[test]
fn removes_a_worktree_whose_commits_are_merged() {
    let repo = TestRepo::new();
    let feat = repo.add_worktree("feat");
    repo.commit(&feat, "work");
    repo.git(&repo.main, &["merge", "--quiet", "--ff-only", "feat"]);

    let out = repo.wt(&repo.main, &["prune"]);

    assert_ok(&out);
    assert!(!feat.exists());
    let expected = format!("Removed merged worktree: {} (branch: feat)", feat.display());
    assert_stderr_contains(&out, &expected);
}

#[test]
fn keeps_a_worktree_with_unmerged_commits() {
    let repo = TestRepo::new();
    let feat = repo.add_worktree("feat");
    repo.commit(&feat, "work");

    let out = repo.wt(&repo.main, &["prune"]);

    assert_ok(&out);
    assert!(feat.exists());
    assert_stderr_contains(&out, "No merged worktrees found");
}

#[test]
fn keeps_a_fresh_branch_that_is_trivially_an_ancestor() {
    let repo = TestRepo::new();
    let feat = repo.add_worktree("feat");

    let out = repo.wt(&repo.main, &["prune"]);

    assert_ok(&out);
    assert!(feat.exists());
    let expected = format!(
        "Keeping worktree with no commits of its own: {} (branch: feat)",
        feat.display()
    );
    assert_stderr_contains(&out, &expected);
    assert_stderr_contains(&out, "No merged worktrees found");
}

#[test]
fn keeps_a_merged_branch_whose_reflog_is_missing() {
    let repo = TestRepo::new();
    let feat = repo.add_worktree("feat");
    repo.commit(&feat, "work");
    repo.git(&repo.main, &["merge", "--quiet", "--ff-only", "feat"]);
    std::fs::remove_file(repo.main.join(".git/logs/refs/heads/feat")).unwrap();

    let out = repo.wt(&repo.main, &["prune"]);

    assert_ok(&out);
    assert!(feat.exists());
    assert_stderr_contains(&out, "Keeping worktree with no commits of its own");
}

#[test]
fn a_refused_removal_fails_after_removing_the_rest() {
    let repo = TestRepo::new();
    let dirty = repo.add_worktree("dirty");
    repo.commit(&dirty, "dirty work");
    repo.git(&repo.main, &["merge", "--quiet", "--ff-only", "dirty"]);
    let clean = repo.add_worktree("zclean");
    repo.commit(&clean, "clean work");
    repo.git(&repo.main, &["merge", "--quiet", "--ff-only", "zclean"]);
    std::fs::write(dirty.join("scratch"), "").unwrap();

    let out = repo.wt(&repo.main, &["prune"]);

    assert!(!out.status.success());
    assert!(dirty.join("scratch").exists());
    assert!(!clean.exists());
    let expected = format!(
        "Could not remove worktree: {} (branch: dirty)",
        dirty.display()
    );
    assert_stderr_contains(&out, &expected);
    assert!(
        !stderr(&out).contains("No merged worktrees found"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn uses_origin_head_as_the_default_branch() {
    let repo = TestRepo::with_origin();
    repo.git(&repo.main, &["branch", "-m", "main", "trunk"]);
    repo.git(&repo.main, &["push", "--quiet", "origin", "trunk"]);
    repo.git(&repo.main, &["remote", "set-head", "origin", "trunk"]);
    let feat = repo.add_worktree("feat");
    repo.commit(&feat, "work");
    repo.git(&repo.main, &["merge", "--quiet", "--ff-only", "feat"]);

    let out = repo.wt(&repo.main, &["prune"]);

    assert_ok(&out);
    assert!(!feat.exists());
    assert_stderr_contains(&out, "Using default branch: trunk");
}

#[test]
fn falls_back_to_the_main_worktrees_branch_whatever_its_name() {
    let repo = TestRepo::new();
    repo.git(&repo.main, &["branch", "-m", "main", "trunk"]);
    let feat = repo.add_worktree("feat");
    repo.commit(&feat, "work");
    repo.git(&repo.main, &["merge", "--quiet", "--ff-only", "feat"]);

    let out = repo.wt(&repo.main, &["prune"]);

    assert_ok(&out);
    assert!(!feat.exists());
    assert_stderr_contains(&out, "Using default branch: trunk");
}

#[test]
fn fails_without_origin_head_and_with_a_detached_main_worktree() {
    let repo = TestRepo::new();
    repo.git(&repo.main, &["checkout", "--quiet", "--detach"]);

    let out = repo.wt(&repo.main, &["prune"]);

    assert!(!out.status.success());
    assert_stderr_contains(&out, "Could not determine default branch");
}

#[test]
fn never_removes_the_worktree_holding_the_default_branch() {
    let repo = TestRepo::with_origin();
    repo.git(&repo.main, &["checkout", "--quiet", "-b", "hotfix"]);
    let default = repo.sibling("main");
    repo.git(
        &repo.main,
        &[
            "worktree",
            "add",
            "--quiet",
            default.to_str().unwrap(),
            "main",
        ],
    );
    repo.commit(&default, "work on the default branch");

    let out = repo.wt(&repo.main, &["prune"]);

    assert_ok(&out);
    assert!(default.exists());
}

#[test]
fn has_no_force() {
    let repo = TestRepo::new();

    let out = repo.wt(&repo.main, &["prune", "--force"]);

    assert!(!out.status.success());
    assert_stderr_contains(&out, "unexpected argument '--force'");
}

#[test]
fn a_tag_named_like_the_default_branch_does_not_stand_in_for_it() {
    let repo = TestRepo::new();
    let feat = repo.add_worktree("feat");
    repo.commit(&feat, "work");
    repo.git(&repo.main, &["tag", "main", "feat"]);

    let out = repo.wt(&repo.main, &["prune"]);

    assert_ok(&out);
    assert!(feat.exists(), "unmerged work was removed");
}

/// Adds a worktree on `branch` with a commit that `main` then gets.
fn add_merged(repo: &TestRepo, branch: &str) -> PathBuf {
    let path = repo.add_worktree(branch);
    repo.commit(&path, branch);
    repo.git(&repo.main, &["merge", "--quiet", "--ff-only", branch]);
    path
}

fn branches(repo: &TestRepo) -> String {
    repo.git(
        &repo.main,
        &["for-each-ref", "--format=%(refname:short)", "refs/heads"],
    )
}

#[test]
fn keeps_branches_by_default() {
    let repo = TestRepo::new();
    add_merged(&repo, "feat");

    assert_ok(&repo.wt(&repo.main, &["prune"]));

    assert_eq!(branches(&repo), "feat\nmain");
}

#[test]
fn branch_deletes_only_the_branches_of_the_worktrees_it_removes() {
    let repo = TestRepo::new();
    add_merged(&repo, "merged");
    repo.add_worktree("fresh");
    let unmerged = repo.add_worktree("unmerged");
    repo.commit(&unmerged, "work");
    repo.git(&repo.main, &["branch", "no-worktree"]);
    let dirty = add_merged(&repo, "dirty");
    std::fs::write(dirty.join("scratch"), "").unwrap();

    let out = repo.wt(&repo.main, &["prune", "--branch"]);

    assert!(!out.status.success(), "dirty was removed");
    assert_eq!(branches(&repo), "dirty\nfresh\nmain\nno-worktree\nunmerged");
}

#[test]
fn branch_works_from_inside_a_worktree_it_removes() {
    let repo = TestRepo::new();
    let first = add_merged(&repo, "a");
    let second = add_merged(&repo, "b");

    let out = repo.wt(&first, &["prune", "--branch"]);

    assert_ok(&out);
    assert!(!first.exists() && !second.exists());
    assert_eq!(branches(&repo), "main");
}

#[test]
fn delete_branch_in_the_config_decides_without_a_flag() {
    let repo = TestRepo::new();
    repo.config("delete_branch = true\n");
    add_merged(&repo, "one");

    assert_ok(&repo.wt(&repo.main, &["prune", "--keep-branch"]));
    assert_eq!(branches(&repo), "main\none");

    add_merged(&repo, "two");
    assert_ok(&repo.wt(&repo.main, &["prune"]));
    assert_eq!(branches(&repo), "main\none");
}

#[test]
fn a_branch_git_will_not_delete_fails_after_the_rest() {
    let repo = TestRepo::new();
    let first = add_merged(&repo, "a");
    let second = add_merged(&repo, "b");
    // A lock left behind makes git fail to delete the branch.
    std::fs::write(repo.main.join(".git/refs/heads/a.lock"), "").unwrap();

    let out = repo.wt(&repo.main, &["prune", "--branch"]);

    assert!(!out.status.success());
    assert!(!first.exists() && !second.exists());
    assert_eq!(branches(&repo), "a\nmain");
    assert_stderr_contains(&out, "Could not delete branch 'a'");
    assert_stderr_contains(&out, "1 branch(es) could not be deleted");
}

#[test]
fn a_branch_without_commits_fails_after_the_worktrees_before_it() {
    let repo = TestRepo::new();
    let merged = add_merged(&repo, "a");
    let unborn = repo.sibling("z");
    let unborn_arg = unborn.to_str().unwrap();
    repo.git(
        &repo.main,
        &[
            "worktree", "add", "--quiet", "--orphan", "-b", "z", unborn_arg,
        ],
    );

    let out = repo.wt(&repo.main, &["prune"]);

    assert!(!out.status.success());
    assert!(!merged.exists());
    assert!(unborn.exists());
    assert_stderr_contains(&out, "Could not resolve branch 'z'");
}

#[test]
fn branch_keeps_main_and_master_without_an_origin_head() {
    let repo = TestRepo::new();
    repo.git(&repo.main, &["checkout", "--quiet", "-b", "feat"]);
    let master = add_merged(&repo, "master");
    let other = add_merged(&repo, "other");
    let main = repo.sibling("main");
    repo.git(
        &repo.main,
        &["worktree", "add", "--quiet", main.to_str().unwrap(), "main"],
    );
    repo.commit(&main, "work");
    repo.git(
        &repo.main,
        &["merge", "--quiet", "--no-ff", "-m", "merge", "main"],
    );

    let out = repo.wt(&repo.main, &["prune", "--branch"]);

    assert_ok(&out);
    assert!(!main.exists() && !master.exists() && !other.exists());
    assert_eq!(branches(&repo), "feat\nmain\nmaster");
    for branch in ["main", "master"] {
        assert_stderr_contains(
            &out,
            &format!("Keeping branch '{branch}': it is, or may be, the default branch"),
        );
    }
}
