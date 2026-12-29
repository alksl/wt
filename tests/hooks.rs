//! `[hooks]` in `~/.wt.toml`: when they run, with what, and that they can't get in the way.

mod common;

use std::path::Path;

use common::{TestRepo, assert_ok, assert_stderr_contains, stdout};

/// Configures one hook of each kind that appends its environment and directory to `~/log`.
fn log_hooks(repo: &TestRepo) {
    let hook = "echo $WT_HOOK $WT_BRANCH $WT_PATH $WT_MAIN $(pwd) >> ~/log";
    repo.config(&format!(
        "[hooks]\npost_create = ['{hook}']\npost_remove = ['{hook}']\n"
    ));
}

fn log(repo: &TestRepo) -> String {
    std::fs::read_to_string(repo.root.join("log")).unwrap_or_default()
}

/// The line `log_hooks` writes for `hook` on `branch`'s worktree.
fn entry(repo: &TestRepo, hook: &str, branch: &str) -> String {
    let main = repo.main.display();
    let path = repo.sibling(branch);
    format!("{hook} {branch} {} {main} {main}\n", path.display())
}

fn merge(repo: &TestRepo, branch: &str, path: &Path) {
    repo.commit(path, branch);
    repo.git(&repo.main, &["merge", "--quiet", "--ff-only", branch]);
}

#[test]
fn post_create_runs_from_the_main_checkout_for_every_way_to_create() {
    let repo = TestRepo::new();
    let start = repo.add_worktree("start");
    repo.git(&repo.main, &["branch", "existing"]);
    log_hooks(&repo);

    assert_ok(&repo.wt(&start, &["new", "one"]));
    assert_ok(&repo.wt(&start, &["sw", "-c", "two"]));
    assert_ok(&repo.wt(&start, &["sw", "existing"]));
    assert_ok(&repo.wt(&start, &["sw", "one"]));

    let expected = ["one", "two", "existing"].map(|b| entry(&repo, "post_create", b));
    assert_eq!(log(&repo), expected.concat());
}

#[test]
fn post_remove_runs_even_from_inside_the_removed_worktree() {
    let repo = TestRepo::new();
    let feat = repo.add_worktree("feat");
    log_hooks(&repo);

    let out = repo.wt(&feat, &["rm", "feat"]);

    assert_ok(&out);
    assert_eq!(log(&repo), entry(&repo, "post_remove", "feat"));
}

#[test]
fn post_remove_runs_once_per_worktree_prune_removes() {
    let repo = TestRepo::new();
    for branch in ["a", "b"] {
        let path = repo.add_worktree(branch);
        merge(&repo, branch, &path);
    }
    repo.add_worktree("fresh");
    log_hooks(&repo);

    let out = repo.wt(&repo.main, &["prune"]);

    assert_ok(&out);
    let expected = ["a", "b"].map(|b| entry(&repo, "post_remove", b));
    assert_eq!(log(&repo), expected.concat());
}

#[test]
fn post_remove_runs_after_the_branch_is_deleted() {
    let repo = TestRepo::new();
    let pruned = repo.add_worktree("pruned");
    merge(&repo, "pruned", &pruned);
    repo.add_worktree("removed");
    repo.config("[hooks]\npost_remove = ['git branch --list $WT_BRANCH; echo ran $WT_BRANCH']\n");

    let removed = repo.wt(&repo.main, &["rm", "--branch", "removed"]);
    let pruned = repo.wt(&repo.main, &["prune", "--branch"]);

    assert_stderr_contains(&removed, "\nran removed\n");
    assert_stderr_contains(&pruned, "\nran pruned\n");
    for out in [removed, pruned] {
        let stderr = common::stderr(&out);
        assert!(!stderr.contains("\n  "), "a branch was listed:\n{stderr}");
    }
}

#[test]
fn post_remove_runs_when_git_will_not_delete_the_branch() {
    let repo = TestRepo::new();
    let feat = repo.add_worktree("feat");
    std::fs::write(repo.main.join(".git/refs/heads/feat.lock"), "").unwrap();
    log_hooks(&repo);

    let out = repo.wt(&repo.main, &["rm", "--branch", "feat"]);

    assert!(!out.status.success());
    assert!(!feat.exists());
    assert_eq!(log(&repo), entry(&repo, "post_remove", "feat"));
}

#[test]
fn a_refused_removal_runs_no_hook() {
    let repo = TestRepo::new();
    let feat = repo.add_worktree("feat");
    std::fs::write(feat.join("scratch"), "").unwrap();
    log_hooks(&repo);

    let out = repo.wt(&repo.main, &["rm", "feat"]);

    assert!(!out.status.success());
    assert_eq!(log(&repo), "");
}

#[test]
fn switch_prints_only_the_path_while_a_hook_writes_to_stdout() {
    let repo = TestRepo::new();
    repo.config("[hooks]\npost_create = ['echo from the hook']\n");

    let out = repo.wt(&repo.main, &["sw", "-c", "feat"]);

    assert_ok(&out);
    assert_eq!(
        stdout(&out),
        format!("{}\n", repo.sibling("feat").display())
    );
    assert_stderr_contains(&out, "from the hook");
}

#[test]
fn a_failing_hook_warns_and_the_rest_run_in_order() {
    let repo = TestRepo::new();
    repo.config("[hooks]\npost_create = ['echo 1 >> ~/log', 'exit 3', 'echo 2 >> ~/log']\n");

    let out = repo.wt(&repo.main, &["new", "feat"]);

    assert_ok(&out);
    assert_eq!(log(&repo), "1\n2\n");
    assert_stderr_contains(&out, "post_create hook failed (exit status: 3): exit 3");
}

#[test]
fn hooks_in_a_repository_are_ignored() {
    let repo = TestRepo::new();
    repo.write(
        &repo.main,
        ".wt.toml",
        "[hooks]\npost_create = ['echo ran >> ~/log']\n",
    );

    assert_ok(&repo.wt(&repo.main, &["new", "feat"]));

    assert_eq!(log(&repo), "");
}

#[test]
fn a_hook_sees_the_main_checkout_when_git_dir_names_the_removed_worktree() {
    let repo = TestRepo::new();
    let feat = repo.add_worktree("feat");
    let git_dir = repo.git(&feat, &["rev-parse", "--absolute-git-dir"]);
    repo.config("[hooks]\npost_remove = ['git rev-parse --show-toplevel > ~/log']\n");

    let out = repo.wt_env(&feat, &["rm", "--branch", "feat"], &[("GIT_DIR", &git_dir)]);

    assert_ok(&out);
    assert_eq!(log(&repo), format!("{}\n", repo.main.display()));
}
