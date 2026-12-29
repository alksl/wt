mod common;

use common::{TestRepo, assert_ok, assert_stderr_contains, stdout};

#[test]
fn prints_only_the_worktree_path() {
    let repo = TestRepo::new();
    let feat = repo.add_worktree("feat");

    let out = repo.wt(&repo.main, &["sw", "feat"]);

    assert_ok(&out);
    assert_eq!(stdout(&out), format!("{}\n", feat.display()));
}

#[test]
fn main_branch_resolves_to_the_main_worktree() {
    let repo = TestRepo::new();
    let feat = repo.add_worktree("feat");

    let out = repo.wt(&feat, &["sw", "main"]);

    assert_ok(&out);
    assert_eq!(stdout(&out), format!("{}\n", repo.main.display()));
}

#[test]
fn create_keeps_stdout_to_the_path() {
    let repo = TestRepo::new();

    let out = repo.wt(&repo.main, &["sw", "-c", "feat"]);

    assert_ok(&out);
    assert_eq!(
        stdout(&out),
        format!("{}\n", repo.sibling("feat").display())
    );
}

#[test]
fn create_has_a_long_form() {
    let repo = TestRepo::new();

    let out = repo.wt(&repo.main, &["switch", "--create", "feat"]);

    assert_ok(&out);
    assert_eq!(
        stdout(&out),
        format!("{}\n", repo.sibling("feat").display())
    );
}

#[test]
fn fails_without_a_worktree() {
    let repo = TestRepo::new();

    let out = repo.wt(&repo.main, &["sw", "nope"]);

    assert!(!out.status.success());
    assert_eq!(stdout(&out), "");
    assert_stderr_contains(&out, "No worktree found for branch 'nope'");
}

#[test]
fn the_default_branch_resolves_to_the_main_worktree_whatever_its_name() {
    let repo = TestRepo::with_origin();
    repo.git(&repo.main, &["branch", "--quiet", "trunk"]);
    repo.git(&repo.main, &["push", "--quiet", "origin", "trunk"]);
    repo.git(&repo.main, &["remote", "set-head", "origin", "trunk"]);
    repo.git(&repo.main, &["checkout", "--quiet", "-b", "hotfix"]);

    let out = repo.wt(&repo.main, &["sw", "trunk"]);

    assert_ok(&out);
    assert_eq!(stdout(&out), format!("{}\n", repo.main.display()));
}

#[test]
fn master_is_not_special() {
    let repo = TestRepo::new();

    let out = repo.wt(&repo.main, &["sw", "master"]);

    assert!(!out.status.success());
    assert_stderr_contains(&out, "No worktree found for branch 'master'");
}

#[test]
fn creates_the_worktree_for_a_branch_only_origin_has() {
    let repo = TestRepo::toy();

    let out = repo.wt(&repo.main, &["sw", "remote-feature"]);

    assert_ok(&out);
    let path = repo.sibling("remote-feature");
    assert_eq!(stdout(&out), format!("{}\n", path.display()));
    assert_eq!(
        repo.git(&path, &["rev-parse", "--abbrev-ref", "@{upstream}"]),
        "origin/remote-feature"
    );
    assert_stderr_contains(&out, "tracking origin/remote-feature");
}

#[test]
fn creates_the_worktree_for_a_local_branch_without_one() {
    let repo = TestRepo::new();
    repo.git(&repo.main, &["branch", "feat"]);
    repo.commit(&repo.main, "after feat");
    let feat_tip = repo.git(&repo.main, &["rev-parse", "feat"]);

    let out = repo.wt(&repo.main, &["sw", "feat"]);

    assert_ok(&out);
    let path = repo.sibling("feat");
    assert_eq!(stdout(&out), format!("{}\n", path.display()));
    assert_eq!(repo.git(&path, &["rev-parse", "HEAD"]), feat_tip);
    assert_stderr_contains(&out, "Using existing branch 'feat'");
}

#[test]
fn outside_a_repo_a_project_alone_is_its_main_checkout() {
    let repo = TestRepo::new();
    repo.add_worktree("feat");
    repo.projects_here();

    let out = repo.wt(&repo.root, &["sw", "proj"]);

    assert_ok(&out);
    assert_eq!(stdout(&out), format!("{}\n", repo.main.display()));
}

#[test]
fn outside_a_repo_a_project_and_branch_is_that_worktree() {
    let repo = TestRepo::new();
    let feat = repo.add_worktree("feat");
    repo.projects_here();

    let out = repo.wt(&repo.root, &["sw", "proj", "feat"]);

    assert_ok(&out);
    assert_eq!(stdout(&out), format!("{}\n", feat.display()));
}

#[test]
fn outside_a_repo_a_branch_only_origin_has_gets_a_worktree() {
    let repo = TestRepo::toy();
    repo.projects_here();

    let out = repo.wt(&repo.root, &["sw", "proj", "remote-feature"]);

    assert_ok(&out);
    let feature = repo.sibling("remote-feature");
    assert_eq!(stdout(&out), format!("{}\n", feature.display()));
    assert!(feature.join("src/feature.rs").is_file());
}

#[test]
fn outside_a_repo_create_makes_the_branch_in_the_project() {
    let repo = TestRepo::new();
    repo.projects_here();

    let out = repo.wt(&repo.root, &["sw", "-c", "proj", "fresh"]);

    assert_ok(&out);
    assert_eq!(
        stdout(&out),
        format!("{}\n", repo.sibling("fresh").display())
    );
    assert_eq!(
        repo.git(
            &repo.sibling("fresh"),
            &["rev-parse", "--abbrev-ref", "HEAD"]
        ),
        "fresh"
    );
}

#[test]
fn outside_a_repo_an_unknown_project_fails_naming_the_roots() {
    let repo = TestRepo::new();
    repo.projects_here();

    let out = repo.wt(&repo.root, &["sw", "nope"]);

    assert!(!out.status.success());
    assert_eq!(stdout(&out), "");
    assert_stderr_contains(&out, "No project 'nope'");
    assert_stderr_contains(&out, &repo.root.display().to_string());
}

#[test]
fn inside_a_repo_two_words_are_a_project_and_its_branch() {
    let repo = TestRepo::new();
    repo.add_worktree("other");
    let other = repo.clone_at("other");
    repo.git(&other, &["branch", "feat"]);
    repo.projects_here();

    let out = repo.wt(&repo.main, &["sw", "other", "feat"]);

    assert_ok(&out);
    assert_eq!(
        stdout(&out),
        format!("{}\n", repo.root.join("other-feat").display())
    );
}

#[test]
fn a_project_is_entered_even_when_git_dir_names_another_repository() {
    let repo = TestRepo::new();
    let other = repo.clone_at("other");
    repo.projects_here();
    let git_dir = repo.main.join(".git").display().to_string();

    let out = repo.wt_env(
        &repo.main,
        &["sw", "-c", "other", "fresh"],
        &[("GIT_DIR", &git_dir)],
    );

    assert_ok(&out);
    assert_eq!(
        stdout(&out),
        format!("{}\n", repo.root.join("other-fresh").display())
    );
    assert_eq!(repo.git(&other, &["branch", "--list", "fresh"]), "+ fresh");
    assert_eq!(repo.git(&repo.main, &["branch", "--list", "fresh"]), "");
}

#[test]
fn inside_a_repo_a_name_no_branch_has_is_a_project() {
    let repo = TestRepo::new();
    let loom = repo.clone_at("anton/loom");
    repo.projects_here();

    for name in ["anton/loom", "loom"] {
        let out = repo.wt(&repo.main, &["sw", name]);

        assert_ok(&out);
        assert_eq!(stdout(&out), format!("{}\n", loom.display()), "sw {name}");
    }
}

#[test]
fn inside_a_repo_branches_win_over_projects() {
    let repo = TestRepo::with_origin();
    let checked_out = repo.add_worktree("checked-out");
    repo.git(&repo.main, &["branch", "local"]);
    repo.git(&repo.main, &["push", "--quiet", "origin", "main:remote"]);
    for name in ["checked-out", "local", "remote", "main", "directory"] {
        repo.clone_at(&format!("code/{name}"));
    }
    std::fs::create_dir(repo.sibling("directory")).unwrap();

    for (name, path) in [
        ("checked-out", checked_out),
        ("local", repo.sibling("local")),
        ("remote", repo.sibling("remote")),
        ("main", repo.main.clone()),
        ("directory", repo.sibling("directory")),
    ] {
        let out = repo.wt(&repo.main, &["sw", name]);

        assert_ok(&out);
        assert_eq!(stdout(&out), format!("{}\n", path.display()), "sw {name}");
    }
}

#[test]
fn inside_a_repo_create_makes_a_branch_even_when_a_project_has_the_name() {
    let repo = TestRepo::new();
    repo.clone_at("code/loom");

    let out = repo.wt(&repo.main, &["sw", "-c", "loom"]);

    assert_ok(&out);
    assert_eq!(
        stdout(&out),
        format!("{}\n", repo.sibling("loom").display())
    );
}

#[test]
fn inside_a_repo_a_name_nothing_has_fails_naming_the_roots() {
    let repo = TestRepo::new();
    repo.projects_here();

    let out = repo.wt(&repo.main, &["sw", "nope"]);

    assert!(!out.status.success());
    assert_eq!(stdout(&out), "");
    assert_stderr_contains(&out, "No worktree found for branch 'nope'");
    assert_stderr_contains(
        &out,
        &format!("no project 'nope' in {}", repo.root.display()),
    );
}
