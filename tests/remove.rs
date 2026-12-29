mod common;

use common::{TestRepo, assert_ok, assert_stderr_contains};

#[test]
fn removes_the_worktree_for_a_branch() {
    let repo = TestRepo::new();
    let feat = repo.add_worktree("feat");

    let out = repo.wt(&repo.main, &["remove", "feat"]);

    assert_ok(&out);
    assert!(!feat.exists());
    assert_stderr_contains(&out, &format!("Removed worktree: {}", feat.display()));
}

#[test]
fn fails_without_a_worktree_for_the_branch() {
    let repo = TestRepo::new();

    let out = repo.wt(&repo.main, &["remove", "nope"]);

    assert!(!out.status.success());
    assert_stderr_contains(&out, "No worktree found for branch 'nope'");
}

#[test]
fn refuses_a_worktree_with_untracked_files() {
    let repo = TestRepo::new();
    let feat = repo.add_worktree("feat");
    std::fs::write(feat.join("scratch"), "").unwrap();

    let out = repo.wt(&repo.main, &["remove", "feat"]);

    assert!(!out.status.success());
    assert_stderr_contains(&out, "untracked files");
    assert!(feat.join("scratch").exists());
}

#[test]
fn rm_is_an_alias() {
    let repo = TestRepo::new();
    let feat = repo.add_worktree("feat");

    let out = repo.wt(&repo.main, &["rm", "feat"]);

    assert_ok(&out);
    assert!(!feat.exists());
}

#[test]
fn force_removes_a_dirty_or_locked_worktree_or_both() {
    let repo = TestRepo::new();

    for (branch, dirty, locked) in [
        ("dirty", true, false),
        ("locked", false, true),
        ("both", true, true),
    ] {
        let path = repo.add_worktree(branch);
        if dirty {
            std::fs::write(path.join("scratch"), "").unwrap();
        }
        if locked {
            repo.git(&repo.main, &["worktree", "lock", path.to_str().unwrap()]);
        }

        let out = repo.wt(&repo.main, &["rm", "--force", branch]);

        assert_ok(&out);
        assert!(!path.exists(), "{branch}");
    }
}

#[test]
fn refuses_a_locked_worktree() {
    let repo = TestRepo::new();
    let feat = repo.add_worktree("feat");
    repo.git(&repo.main, &["worktree", "lock", feat.to_str().unwrap()]);

    let out = repo.wt(&repo.main, &["rm", "feat"]);

    assert!(!out.status.success());
    assert!(feat.exists());
}

/// Whether `repo` still has the local branch `branch`.
fn has_branch(repo: &TestRepo, branch: &str) -> bool {
    !repo
        .git(&repo.main, &["branch", "--list", branch])
        .is_empty()
}

#[test]
fn keeps_the_branch_by_default() {
    let repo = TestRepo::new();
    repo.add_worktree("feat");

    let out = repo.wt(&repo.main, &["rm", "feat"]);

    assert_ok(&out);
    assert!(has_branch(&repo, "feat"));
}

#[test]
fn branch_deletes_a_merged_branch_but_not_origins() {
    let repo = TestRepo::with_origin();
    let feat = repo.add_worktree("feat");
    repo.commit(&feat, "work");
    repo.git(&feat, &["push", "--quiet", "-u", "origin", "feat"]);
    repo.git(&repo.main, &["merge", "--quiet", "--ff-only", "feat"]);

    let out = repo.wt(&repo.main, &["rm", "--branch", "feat"]);

    assert_ok(&out);
    assert!(!feat.exists());
    assert!(!has_branch(&repo, "feat"));
    let origin = repo.root.join("origin.git");
    assert_eq!(repo.git(&origin, &["branch", "--list", "feat"]), "feat");
}

#[test]
fn branch_works_from_inside_the_worktree_it_removes() {
    let repo = TestRepo::new();
    let feat = repo.add_worktree("feat");

    let out = repo.wt(&feat, &["rm", "--branch", "feat"]);

    assert_ok(&out);
    assert!(!feat.exists());
    assert!(!has_branch(&repo, "feat"));
}

#[test]
fn branch_refuses_an_unmerged_branch_before_removing_anything() {
    let repo = TestRepo::new();
    let feat = repo.add_worktree("feat");
    repo.commit(&feat, "work");

    let out = repo.wt(&repo.main, &["rm", "--branch", "feat"]);

    assert!(!out.status.success());
    assert!(feat.exists());
    assert!(has_branch(&repo, "feat"));
    assert_stderr_contains(&out, "'feat' is not merged into 'main'");
    assert_stderr_contains(&out, "--keep-branch");
    assert_stderr_contains(&out, "--force");
}

#[test]
fn branch_judges_a_merge_by_the_local_default_branch() {
    let repo = TestRepo::with_origin();
    let feat = repo.add_worktree("feat");
    repo.commit(&feat, "work");
    repo.git(&feat, &["push", "--quiet", "origin", "feat:main"]);
    repo.git(&repo.main, &["tag", "main", "feat"]);

    let out = repo.wt(&repo.main, &["rm", "--branch", "feat"]);

    assert!(!out.status.success());
    assert!(feat.exists());
}

#[test]
fn deleting_a_branch_is_refused_when_the_default_branch_is_unknown() {
    let repo = TestRepo::new();
    let feat = repo.add_worktree("feat");
    repo.git(&repo.main, &["checkout", "--quiet", "--detach"]);

    for (config, args) in [
        ("", &["rm", "--branch", "feat"][..]),
        ("", &["rm", "--force", "--branch", "feat"]),
        ("delete_branch = true\n", &["rm", "--force", "feat"]),
    ] {
        repo.config(config);

        let out = repo.wt(&repo.main, args);

        assert!(!out.status.success(), "{args:?} succeeded");
        assert!(feat.exists(), "{args:?} removed the worktree");
        assert!(has_branch(&repo, "feat"), "{args:?} deleted the branch");
        assert_stderr_contains(&out, "Could not determine default branch");
        assert_stderr_contains(&out, "--keep-branch");
        assert!(!common::stderr(&out).contains("--force"), "{args:?}");
    }
}

#[test]
fn force_and_branch_delete_unmerged_and_uncommitted_work() {
    let repo = TestRepo::new();
    let feat = repo.add_worktree("feat");
    repo.commit(&feat, "work");
    std::fs::write(feat.join("scratch"), "").unwrap();

    let out = repo.wt(&repo.main, &["rm", "--force", "--branch", "feat"]);

    assert_ok(&out);
    assert!(!feat.exists());
    assert!(!has_branch(&repo, "feat"));
}

#[test]
fn a_refused_removal_keeps_the_branch() {
    let repo = TestRepo::new();
    let feat = repo.add_worktree("feat");
    std::fs::write(feat.join("scratch"), "").unwrap();

    let out = repo.wt(&repo.main, &["rm", "--branch", "feat"]);

    assert!(!out.status.success());
    assert!(feat.exists());
    assert!(has_branch(&repo, "feat"));
}

#[test]
fn delete_branch_in_the_config_decides_without_a_flag() {
    let repo = TestRepo::new();
    repo.config("delete_branch = true\n");
    for branch in ["one", "two"] {
        repo.add_worktree(branch);
    }

    let deleted = repo.wt(&repo.main, &["rm", "one"]);
    let kept = repo.wt(&repo.main, &["rm", "--keep-branch", "two"]);

    assert_ok(&deleted);
    assert!(!has_branch(&repo, "one"));
    assert_ok(&kept);
    assert!(has_branch(&repo, "two"));
}

#[test]
fn keep_branch_removes_the_worktree_of_an_unmerged_branch() {
    let repo = TestRepo::new();
    repo.config("delete_branch = true\n");
    let feat = repo.add_worktree("feat");
    repo.commit(&feat, "work");
    std::fs::write(feat.join("scratch"), "").unwrap();

    let out = repo.wt(&repo.main, &["rm", "--force", "--keep-branch", "feat"]);

    assert_ok(&out);
    assert!(!feat.exists());
    assert!(has_branch(&repo, "feat"));
}

#[test]
fn branch_and_keep_branch_together_fail() {
    let repo = TestRepo::new();
    let feat = repo.add_worktree("feat");

    let out = repo.wt(&repo.main, &["rm", "--branch", "--keep-branch", "feat"]);

    assert!(!out.status.success());
    assert!(feat.exists());
    assert_stderr_contains(&out, "cannot be used with");
}

#[test]
fn the_default_branch_is_kept_with_a_warning() {
    let repo = TestRepo::with_origin();
    repo.git(&repo.main, &["checkout", "--quiet", "-b", "hotfix"]);
    for flags in [&["--branch"][..], &["--force", "--branch"]] {
        let path = repo.sibling("main");
        let path_arg = path.to_str().unwrap();
        repo.git(
            &repo.main,
            &["worktree", "add", "--quiet", path_arg, "main"],
        );

        let out = repo.wt(&repo.main, &[&["rm"], flags, &["main"]].concat());

        assert_ok(&out);
        assert!(!path.exists());
        assert!(has_branch(&repo, "main"));
        assert_stderr_contains(
            &out,
            "Keeping branch 'main': it is, or may be, the default branch",
        );
    }
}

/// Removes `main` and `master` from linked worktrees, asking for the branch to go in every way, and
/// asserts that only the worktree does. The main checkout is on neither.
fn assert_main_and_master_are_kept(repo: &TestRepo) {
    for branch in ["main", "master"] {
        for (config, args) in [
            ("", &["rm", "--branch", branch][..]),
            ("", &["rm", "--force", "--branch", branch]),
            ("delete_branch = true\n", &["rm", branch]),
        ] {
            repo.config(config);
            let path = repo.sibling(branch);
            let path_arg = path.to_str().unwrap();
            repo.git(
                &repo.main,
                &["worktree", "add", "--quiet", path_arg, branch],
            );
            repo.commit(&path, "unmerged work");

            let out = repo.wt(&repo.main, args);

            assert_ok(&out);
            assert!(!path.exists(), "{args:?} kept the worktree");
            assert!(has_branch(repo, branch), "{args:?} deleted the branch");
            assert_stderr_contains(
                &out,
                &format!("Keeping branch '{branch}': it is, or may be, the default branch"),
            );
        }
    }
}

#[test]
fn main_and_master_are_kept_without_an_origin_head() {
    let repo = TestRepo::new();
    repo.git(&repo.main, &["checkout", "--quiet", "-b", "feat"]);
    repo.git(&repo.main, &["branch", "master"]);

    assert_main_and_master_are_kept(&repo);
}

#[test]
fn main_and_master_are_kept_when_the_main_checkout_is_detached() {
    let repo = TestRepo::new();
    repo.git(&repo.main, &["branch", "master"]);
    repo.git(&repo.main, &["checkout", "--quiet", "--detach"]);

    assert_main_and_master_are_kept(&repo);
}

#[test]
fn main_is_deleted_when_origin_head_names_another_branch() {
    let repo = TestRepo::with_origin();
    repo.git(&repo.main, &["checkout", "--quiet", "-b", "trunk"]);
    repo.git(&repo.main, &["push", "--quiet", "origin", "trunk"]);
    repo.git(&repo.main, &["remote", "set-head", "origin", "trunk"]);
    let path = repo.sibling("main");
    repo.git(
        &repo.main,
        &["worktree", "add", "--quiet", path.to_str().unwrap(), "main"],
    );

    let out = repo.wt(&repo.main, &["rm", "--branch", "main"]);

    assert_ok(&out);
    assert!(!path.exists());
    assert!(!has_branch(&repo, "main"));
}
