mod common;

use std::process::Command;

use common::{TestRepo, assert_ok, stdout};

#[test]
fn switch_offers_every_checked_out_branch() {
    let repo = TestRepo::new();
    repo.add_worktree("feat");

    let out = repo.wt(&repo.main, &["complete", "switch"]);

    assert_ok(&out);
    assert_eq!(stdout(&out), "main\nfeat\n");
}

/// `toy()` plus a worktree on `feat`, a local-only `local-only`, and `both`, which is local and on
/// origin, neither checked out.
fn review_repo() -> TestRepo {
    let repo = TestRepo::toy();
    repo.add_worktree("feat");
    repo.git(&repo.main, &["branch", "local-only"]);
    repo.git(&repo.main, &["branch", "both"]);
    repo.git(&repo.main, &["push", "--quiet", "origin", "both"]);
    repo
}

#[test]
fn switch_also_offers_branches_without_a_worktree_marked_by_where_they_are() {
    let repo = review_repo();

    for subcommand in ["switch", "sw"] {
        let out = repo.wt(&repo.main, &["complete", subcommand]);

        assert_ok(&out);
        assert_eq!(
            stdout(&out),
            "main\nfeat\nboth\tlocal\nlocal-only\tlocal\nremote-feature\torigin\n",
            "complete {subcommand}"
        );
    }
}

#[test]
fn new_offers_only_the_branches_without_a_worktree() {
    let repo = review_repo();

    let out = repo.wt(&repo.main, &["complete", "new"]);

    assert_ok(&out);
    assert_eq!(
        stdout(&out),
        "both\tlocal\nlocal-only\tlocal\nremote-feature\torigin\n"
    );
}

#[test]
fn exec_offers_only_the_branches_with_a_worktree() {
    let repo = review_repo();

    let out = repo.wt(&repo.main, &["complete", "exec"]);

    assert_ok(&out);
    assert_eq!(stdout(&out), "main\nfeat\n");
}

#[test]
fn remove_leaves_out_the_main_worktree() {
    let repo = TestRepo::new();
    repo.add_worktree("feat");

    for subcommand in ["remove", "rm"] {
        let out = repo.wt(&repo.main, &["complete", subcommand]);

        assert_ok(&out);
        assert_eq!(stdout(&out), "feat\n", "complete {subcommand}");
    }
}

/// `with_origin()` beside a worktree on `feat`, a plain `notes` directory and a local-only branch,
/// with the temp dir as the only project root.
fn projects() -> TestRepo {
    let repo = TestRepo::with_origin();
    repo.add_worktree("feat");
    repo.git(&repo.main, &["branch", "local-only"]);
    std::fs::create_dir(repo.root.join("notes")).unwrap();
    repo.projects_here();
    repo
}

#[test]
fn switch_outside_a_repo_offers_the_projects() {
    let repo = projects();

    let out = repo.wt(&repo.root, &["complete", "switch"]);

    assert_ok(&out);
    assert_eq!(stdout(&out), "proj\n");
}

#[test]
fn switch_after_a_project_offers_its_branches_main_first() {
    let repo = projects();
    repo.git(&repo.main, &["branch", "aaa"]);

    let out = repo.wt(&repo.root, &["complete", "switch", "proj"]);

    assert_ok(&out);
    assert_eq!(stdout(&out), "main\nfeat\naaa\tlocal\nlocal-only\tlocal\n");
}

#[test]
fn switch_offers_nothing_after_a_plain_directory_or_inside_a_repo_after_a_branch() {
    let repo = projects();

    for (dir, word) in [(&repo.root, "notes"), (&repo.main, "feat")] {
        let out = repo.wt(dir, &["complete", "switch", word]);

        assert_ok(&out);
        assert_eq!(stdout(&out), "", "complete switch {word}");
    }
}

/// `projects()` plus the clones `anton/loom`, `anton/wt` and `bob/anton-notes`.
fn projects_in_folders() -> TestRepo {
    let repo = projects();
    for rel in ["anton/loom", "anton/wt", "bob/anton-notes"] {
        repo.clone_at(rel);
    }
    repo
}

const BRANCHES: &str = "main\nfeat\nlocal-only\tlocal\n";

#[test]
fn switch_offers_projects_after_the_branches_inside_a_repo() {
    let repo = projects_in_folders();

    let out = repo.wt(&repo.main, &["complete", "switch"]);

    assert_ok(&out);
    let projects = "anton/loom\tproject\nanton/wt\tproject\nbob/anton-notes\tproject\n\
                    proj\tproject\n";
    assert_eq!(stdout(&out), format!("{BRANCHES}{projects}"));
}

#[test]
fn switch_leaves_out_a_project_a_branch_hides() {
    let repo = projects();
    repo.clone_at("feat");

    let out = repo.wt(&repo.main, &["complete", "switch"]);

    assert_ok(&out);
    assert_eq!(stdout(&out), format!("{BRANCHES}proj\tproject\n"));
}

#[test]
fn switch_offers_only_a_typed_folders_projects() {
    let repo = projects_in_folders();

    for word in ["--word=anton", "--word=anton/"] {
        let outside = repo.wt(&repo.root, &["complete", "switch", word]);
        let inside = repo.wt(&repo.main, &["complete", "switch", word]);

        assert_ok(&outside);
        assert_eq!(stdout(&outside), "anton/loom\nanton/wt\n", "{word}");
        assert_ok(&inside);
        assert_eq!(
            stdout(&inside),
            "anton/loom\tproject\nanton/wt\tproject\n",
            "{word}"
        );
    }
}

#[test]
fn switch_offers_everything_for_a_word_that_is_no_folder_of_projects() {
    let repo = projects_in_folders();

    for word in [
        "--word=",
        "--word=notes",
        "--word=notes/",
        "--word=anton/lo",
        "--word=proj",
    ] {
        for dir in [&repo.root, &repo.main] {
            let out = repo.wt(dir, &["complete", "switch", word]);

            assert_ok(&out);
            assert_eq!(
                stdout(&out),
                stdout(&repo.wt(dir, &["complete", "switch"])),
                "{word}"
            );
        }
    }
}

#[test]
fn switch_offers_everything_for_a_folder_that_is_also_a_branch() {
    let repo = projects_in_folders();
    repo.git(&repo.main, &["branch", "anton"]);

    let out = repo.wt(&repo.main, &["complete", "switch", "--word=anton"]);

    assert_ok(&out);
    assert_eq!(
        stdout(&out),
        stdout(&repo.wt(&repo.main, &["complete", "switch"]))
    );
}

#[test]
fn switch_after_a_project_offers_its_branches_inside_a_repo_too() {
    let repo = projects_in_folders();
    repo.git(&repo.root.join("anton/loom"), &["branch", "weave"]);

    for args in [
        &["complete", "switch", "anton/loom"][..],
        &["complete", "switch", "--word=we", "loom"],
    ] {
        let out = repo.wt(&repo.main, args);

        assert_ok(&out);
        assert_eq!(stdout(&out), "main\nweave\tlocal\n", "{args:?}");
    }
}

#[test]
fn a_word_naming_a_branch_and_a_project_is_the_branch_when_picked_and_the_project_when_typed() {
    let repo = projects();
    repo.clone_at("feat");

    let picked = repo.wt(&repo.main, &["complete", "switch", "feat"]);
    let typed = repo.wt(&repo.main, &["complete", "switch", "--word=", "feat"]);

    assert_ok(&picked);
    assert_eq!(stdout(&picked), "");
    assert_ok(&typed);
    assert_eq!(stdout(&typed), "main\n");
}

#[test]
fn other_subcommands_still_need_a_repo() {
    let repo = projects();

    for subcommand in ["new", "exec", "remove"] {
        let out = repo.wt(&repo.root, &["complete", subcommand]);

        assert!(!out.status.success(), "complete {subcommand} succeeded");
        assert_eq!(stdout(&out), "", "complete {subcommand}");
    }
}

#[test]
fn a_reader_that_goes_away_is_a_clean_exit() {
    let repo = TestRepo::new();
    let (reader, writer) = std::io::pipe().unwrap();
    // fzf closing its end early, made deterministic by closing it before wt writes anything.
    drop(reader);

    let out = Command::new(env!("CARGO_BIN_EXE_wt"))
        .current_dir(&repo.main)
        .args(["complete", "switch"])
        .stdout(writer)
        .output()
        .unwrap();

    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(0), "stderr:\n{stderr}");
    assert!(!stderr.contains("panicked"), "stderr:\n{stderr}");
}
