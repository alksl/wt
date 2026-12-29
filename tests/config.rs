//! `~/.wt.toml`: how it is read, and which commands a broken one stops.

mod common;

use common::{TestRepo, assert_ok, assert_stderr_contains, stdout};

#[test]
fn without_a_file_projects_live_in_code() {
    let repo = TestRepo::new();
    let project = repo.clone_at("code/x");

    let out = repo.wt(&repo.root, &["sw", "x"]);

    assert_ok(&out);
    assert_eq!(stdout(&out), format!("{}\n", project.display()));
}

#[test]
fn a_leading_tilde_is_home() {
    let repo = TestRepo::new();
    let project = repo.clone_at("work/y");
    repo.config("projects = [\"~/work\"]\n");

    let out = repo.wt(&repo.root, &["sw", "y"]);

    assert_ok(&out);
    assert_eq!(stdout(&out), format!("{}\n", project.display()));
}

#[test]
fn a_root_that_does_not_exist_is_skipped() {
    let repo = TestRepo::new();
    let project = repo.clone_at("work/y");
    repo.config("projects = [\"~/missing\", \"~/work\"]\n");

    let out = repo.wt(&repo.root, &["sw", "y"]);

    assert_ok(&out);
    assert_eq!(stdout(&out), format!("{}\n", project.display()));
}

#[test]
fn a_malformed_file_fails_naming_it() {
    let repo = TestRepo::new();
    repo.config("projects = [\n");

    let out = repo.wt(&repo.root, &["sw", "proj"]);

    assert!(!out.status.success(), "a malformed config was accepted");
    assert_eq!(stdout(&out), "");
    assert_stderr_contains(&out, &repo.root.join(".wt.toml").display().to_string());
}

#[test]
fn an_invalid_exclude_glob_fails_naming_it() {
    let repo = TestRepo::new();
    repo.config("exclude = [\"a[\"]\n");

    let out = repo.wt(&repo.root, &["sw", "proj"]);

    assert!(!out.status.success(), "an invalid glob was accepted");
    assert_stderr_contains(&out, ".wt.toml");
    assert_stderr_contains(&out, "a[");
}

#[test]
fn a_broken_file_does_not_stop_switching_to_or_completing_a_branch() {
    let repo = TestRepo::new();
    let feat = repo.add_worktree("feat");
    repo.config("projects = [\n");

    let switched = repo.wt(&repo.main, &["sw", "feat"]);
    let completed = repo.wt(&repo.main, &["complete", "switch", "--word="]);

    assert_ok(&switched);
    assert_eq!(stdout(&switched), format!("{}\n", feat.display()));
    assert_ok(&completed);
    assert_eq!(stdout(&completed), "main\nfeat\n");
}

#[test]
fn a_broken_file_stops_a_project_lookup_inside_a_repo() {
    let repo = TestRepo::new();
    repo.config("projects = [\n");

    let out = repo.wt(&repo.main, &["sw", "nope"]);

    assert!(!out.status.success());
    assert_eq!(stdout(&out), "");
    assert_stderr_contains(&out, ".wt.toml");
}

#[test]
fn a_broken_file_stops_a_removal_and_a_prune_before_anything_changes() {
    let repo = TestRepo::new();
    let feat = repo.add_worktree("feat");
    repo.commit(&feat, "work");
    repo.git(&repo.main, &["merge", "--quiet", "--ff-only", "feat"]);
    repo.config("delete_branch = \"maybe\"\n");

    for args in [&["rm", "feat"][..], &["prune"]] {
        let out = repo.wt(&repo.main, args);

        assert!(!out.status.success(), "{args:?} succeeded");
        assert_stderr_contains(&out, ".wt.toml");
        assert!(feat.exists(), "{args:?} removed the worktree");
    }
}

#[test]
fn a_broken_file_stops_whatever_would_create_a_worktree() {
    let repo = TestRepo::new();
    repo.git(&repo.main, &["branch", "existing"]);
    repo.config("[hooks]\npost_create = 'not a list'\n");

    for args in [
        &["new", "fresh"][..],
        &["sw", "-c", "fresh"],
        &["sw", "existing"],
    ] {
        let out = repo.wt(&repo.main, args);

        assert!(!out.status.success(), "{args:?} succeeded");
        assert_eq!(stdout(&out), "");
        assert_stderr_contains(&out, ".wt.toml");
    }
    assert!(!repo.sibling("existing").exists());
    assert_eq!(repo.git(&repo.main, &["branch", "--list", "fresh"]), "");
}
