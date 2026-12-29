mod common;

use std::path::Path;
use std::process::{Command, Output};

use common::{TestRepo, assert_ok, stderr, stdout};

/// Runs `script` in a zsh with no rc files, in `dir`, with the built `wt` first on PATH and git
/// isolated from the host's config the way the fixture isolates it.
fn zsh(repo: &TestRepo, dir: &Path, script: &str) -> Output {
    let bin = Path::new(env!("CARGO_BIN_EXE_wt")).parent().unwrap();
    let path = std::env::join_paths(
        std::iter::once(bin.to_path_buf())
            .chain(std::env::split_paths(&std::env::var_os("PATH").unwrap())),
    )
    .unwrap();
    Command::new("zsh")
        .args(["-f", "-c", script])
        .current_dir(dir)
        .env("PATH", path)
        .env_remove("CLICOLOR_FORCE")
        .env_remove("NO_COLOR")
        .env("HOME", &repo.root)
        .env("LC_ALL", "C")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_AUTHOR_NAME", "Test")
        .env("GIT_AUTHOR_EMAIL", "test@example.com")
        .env("GIT_COMMITTER_NAME", "Test")
        .env("GIT_COMMITTER_EMAIL", "test@example.com")
        .output()
        .unwrap()
}

#[test]
fn zsh_script_parses() {
    let repo = TestRepo::new();

    let out = repo.wt(&repo.main, &["init", "zsh"]);
    assert_ok(&out);

    let check = Command::new("zsh")
        .args(["-f", "-n", "-c", &stdout(&out)])
        .output()
        .unwrap();
    assert!(check.status.success(), "zsh -n failed:\n{}", stderr(&check));
}

#[test]
fn switch_cds_into_the_worktree() {
    let repo = TestRepo::new();
    let feat = repo.add_worktree("feat");

    let out = zsh(
        &repo,
        &repo.main,
        r#"eval "$(wt init zsh)"; wt sw feat; pwd"#,
    );

    assert_ok(&out);
    assert_eq!(stdout(&out), format!("{}\n", feat.display()));
}

#[test]
fn switch_create_cds_into_the_new_worktree() {
    let repo = TestRepo::new();

    let out = zsh(
        &repo,
        &repo.main,
        r#"eval "$(wt init zsh)"; wt sw -c fresh; pwd"#,
    );

    assert_ok(&out);
    assert_eq!(
        stdout(&out),
        format!("{}\n", repo.sibling("fresh").display())
    );
}

#[test]
fn failed_switch_stays_put_and_fails() {
    let repo = TestRepo::new();

    let out = zsh(
        &repo,
        &repo.main,
        r#"eval "$(wt init zsh)"; wt sw nope; rc=$?; pwd; exit $rc"#,
    );

    assert!(!out.status.success(), "wt sw nope succeeded");
    assert_eq!(stdout(&out), format!("{}\n", repo.main.display()));
}

#[test]
fn switch_from_outside_a_repo_cds_into_the_projects_worktree() {
    let repo = TestRepo::new();
    let feat = repo.add_worktree("feat");
    repo.projects_here();

    let out = zsh(
        &repo,
        &repo.root,
        r#"eval "$(wt init zsh)"; wt sw proj feat; pwd"#,
    );

    assert_ok(&out);
    assert_eq!(stdout(&out), format!("{}\n", feat.display()));
}

#[test]
fn failed_switch_from_outside_a_repo_stays_put() {
    let repo = TestRepo::new();
    repo.projects_here();

    let out = zsh(
        &repo,
        &repo.root,
        r#"eval "$(wt init zsh)"; wt sw nope feat; rc=$?; pwd; exit $rc"#,
    );

    assert!(!out.status.success(), "wt sw nope feat succeeded");
    assert_eq!(stdout(&out), format!("{}\n", repo.root.display()));
}

#[test]
fn other_commands_pass_through() {
    let repo = TestRepo::new();
    repo.add_worktree("feat");

    let out = zsh(
        &repo,
        &repo.main,
        r#"eval "$(wt init zsh)"; wt complete rm"#,
    );

    assert_ok(&out);
    assert_eq!(stdout(&out), "feat\n");
}

#[test]
fn defines_the_fzf_completion() {
    let repo = TestRepo::new();

    let out = zsh(
        &repo,
        &repo.main,
        r#"eval "$(wt init zsh)"; whence -w _fzf_complete_wt _fzf_complete_wt_post"#,
    );

    assert_ok(&out);
    assert_eq!(
        stdout(&out),
        "_fzf_complete_wt: function\n_fzf_complete_wt_post: function\n"
    );
}

#[test]
fn switch_help_is_printed_not_cd_into() {
    let repo = TestRepo::new();

    for flag in ["-h", "--help"] {
        let out = zsh(
            &repo,
            &repo.main,
            &format!(r#"eval "$(wt init zsh)"; wt sw {flag} && pwd"#),
        );

        assert_ok(&out);
        let stdout = stdout(&out);
        assert!(stdout.starts_with("Print the worktree path"), "{stdout}");
        assert!(
            stdout.ends_with(&format!("\n{}\n", repo.main.display())),
            "{stdout}"
        );
    }
}

#[test]
fn completion_inserts_only_the_branch_name() {
    let repo = TestRepo::new();

    let out = zsh(
        &repo,
        &repo.main,
        r#"eval "$(wt init zsh)"; printf 'feat\nfix-typo\torigin\nlocal-only\tlocal\n' | _fzf_complete_wt_post"#,
    );

    assert_ok(&out);
    assert_eq!(stdout(&out), "feat\nfix-typo\nlocal-only\n");
}

#[test]
fn creating_triggers_complete_from_the_branches_without_a_worktree() {
    let repo = TestRepo::new();
    repo.add_worktree("feat");
    repo.git(&repo.main, &["branch", "local-only"]);
    // Stands in for fzf's helper, which reads the candidates on stdin.
    let complete = |lbuf: &str| {
        let out = zsh(
            &repo,
            &repo.main,
            &format!(
                r#"eval "$(wt init zsh)"; _fzf_complete() {{ cat }}; _fzf_complete_wt "{lbuf}""#
            ),
        );
        assert_ok(&out);
        stdout(&out)
    };

    for lbuf in ["wt new ", "wt sw -c ", "wt switch --create "] {
        assert_eq!(complete(lbuf), "local-only\tlocal\n", "{lbuf:?}");
    }
    assert_eq!(complete("wt sw "), "main\nfeat\nlocal-only\tlocal\n");
}

#[test]
fn exec_completes_branches_before_the_separator_and_defers_after_it() {
    let repo = TestRepo::new();
    repo.add_worktree("feat");
    repo.git(&repo.main, &["branch", "local-only"]);
    // Stand in for fzf's helper, which reads the candidates on stdin, and for zle's fallback.
    let complete = |lbuf: &str| {
        let out = zsh(
            &repo,
            &repo.main,
            &format!(
                r#"eval "$(wt init zsh)"; _fzf_complete() {{ cat }}; zle() {{ echo "zle $*" }}; _fzf_complete_wt "{lbuf}""#
            ),
        );
        assert_ok(&out);
        stdout(&out)
    };

    assert_eq!(complete("wt exec "), "main\nfeat\n");
    assert_eq!(
        complete("wt exec feat -- ./scr"),
        "zle expand-or-complete\n"
    );
}

/// Runs `_fzf_complete_wt` on `lbuf` from `dir`, typed with `prefix` before the trigger, with fzf
/// stood in for by a function that prints its query and candidates, then picks the first one.
fn complete_picking_first(repo: &TestRepo, dir: &Path, prefix: &str, lbuf: &str) -> String {
    let out = zsh(
        repo,
        dir,
        &format!(
            r#"eval "$(wt init zsh)"
            _fzf_complete() {{
                local c; c=$(cat)
                print -r -- "query=$prefix"; print -r -- "$c"
                [[ -n $c ]] && LBUFFER="$2${{${{c%%$'\n'*}}%%$'\t'*}} "
            }}
            LBUFFER="{lbuf}"; prefix={prefix} _fzf_complete_wt "{lbuf}"; print -r -- "lbuf=$LBUFFER""#
        ),
    );
    assert_ok(&out);
    stdout(&out)
}

#[test]
fn switch_outside_a_repo_chains_a_branch_picker_after_the_project() {
    let repo = TestRepo::new();
    repo.add_worktree("feat");
    repo.projects_here();

    assert_eq!(
        complete_picking_first(&repo, &repo.root, "pr", "wt sw "),
        "query=pr\nproj\nquery=\nmain\nfeat\nlbuf=wt sw proj main \n"
    );
}

#[test]
fn switch_outside_a_repo_after_a_typed_project_offers_only_its_branches() {
    let repo = TestRepo::new();
    repo.add_worktree("feat");
    repo.projects_here();

    assert_eq!(
        complete_picking_first(&repo, &repo.root, "", "wt sw proj "),
        "query=\nmain\nfeat\nlbuf=wt sw proj main \n"
    );
}

#[test]
fn registers_a_plain_tab_completion_when_compinit_has_run() {
    let repo = TestRepo::new();

    let out = zsh(
        &repo,
        &repo.main,
        r#"autoload -Uz compinit && compinit -D -u; eval "$(wt init zsh)"; print -r -- $_comps[wt]"#,
    );

    assert_ok(&out);
    assert_eq!(stdout(&out), "_wt\n");
}

/// Runs the plain-TAB completion `_wt` on `words`, the cursor on the last, with zsh's `_describe`
/// stood in for by a function that prints the candidates it was given.
fn tab_complete(repo: &TestRepo, dir: &Path, words: &str) -> String {
    let out = zsh(
        repo,
        dir,
        &format!(
            r#"eval "$(wt init zsh)"
            _describe() {{ print -rl -- "${{(@P)${{@[-1]}}}}" }}
            words=({words}); CURRENT=${{#words}}; _wt"#
        ),
    );
    assert_ok(&out);
    stdout(&out)
}

#[test]
fn tab_completes_projects_then_their_branches_outside_a_repo() {
    let repo = TestRepo::new();
    repo.add_worktree("feat");
    repo.git(&repo.main, &["branch", "local-only"]);
    repo.projects_here();

    assert_eq!(tab_complete(&repo, &repo.root, "wt sw ''"), "proj\n");
    assert_eq!(
        tab_complete(&repo, &repo.root, "wt switch proj ''"),
        "main\nfeat\nlocal-only:local\n"
    );
    assert_eq!(
        tab_complete(&repo, &repo.root, "wt sw -c proj ''"),
        tab_complete(&repo, &repo.root, "wt sw proj ''")
    );
}

#[test]
fn tab_completes_branches_inside_a_repo() {
    let repo = TestRepo::new();
    repo.add_worktree("feat");

    assert_eq!(tab_complete(&repo, &repo.main, "wt sw ''"), "main\nfeat\n");
}

/// `TestRepo::new()` with the branches `main` and `feat`, and beside it the clones `anton/loom`,
/// `anton/wt` and `bob/anton-notes`.
fn folders() -> TestRepo {
    let repo = TestRepo::new();
    repo.add_worktree("feat");
    for rel in ["anton/loom", "anton/wt", "bob/anton-notes"] {
        repo.clone_at(rel);
    }
    repo.projects_here();
    repo
}

const OUTSIDE: &str = "anton/loom\nanton/wt\nbob/anton-notes\nproj\n";

/// What is offered inside `proj`, each project's mark set off by `sep`.
fn inside(sep: char) -> String {
    let projects = OUTSIDE.replace('\n', &format!("{sep}project\n"));
    format!("main\nfeat\n{projects}")
}

#[test]
fn fzf_offers_only_a_typed_folders_projects_then_the_picked_ones_branches() {
    let repo = folders();

    for prefix in ["anton", "anton/"] {
        assert_eq!(
            complete_picking_first(&repo, &repo.root, prefix, "wt sw "),
            format!(
                "query={prefix}\nanton/loom\nanton/wt\n\
                 query=\nmain\nlbuf=wt sw anton/loom main \n"
            )
        );
        assert_eq!(
            complete_picking_first(&repo, &repo.main, prefix, "wt sw "),
            format!(
                "query={prefix}\nanton/loom\tproject\nanton/wt\tproject\n\
                 query=\nmain\nlbuf=wt sw anton/loom main \n"
            )
        );
    }
}

#[test]
fn fzf_offers_everything_for_part_of_a_projects_name() {
    let repo = folders();

    assert_eq!(
        complete_picking_first(&repo, &repo.root, "anton/lo", "wt sw "),
        format!("query=anton/lo\n{OUTSIDE}query=\nmain\nlbuf=wt sw anton/loom main \n")
    );
    assert_eq!(
        complete_picking_first(&repo, &repo.main, "anton/lo", "wt sw "),
        format!("query=anton/lo\n{}lbuf=wt sw main \n", inside('\t'))
    );
}

#[test]
fn fzf_does_not_chain_after_a_branch_that_shares_a_projects_name() {
    let repo = folders();
    repo.clone_at("main");

    assert_eq!(
        complete_picking_first(&repo, &repo.main, "", "wt sw "),
        format!("query=\n{}lbuf=wt sw main \n", inside('\t'))
    );
}

#[test]
fn fzf_offers_a_typed_projects_branches_inside_a_repo() {
    let repo = folders();
    repo.git(&repo.root.join("anton/loom"), &["branch", "weave"]);

    assert_eq!(
        complete_picking_first(&repo, &repo.main, "we", "wt sw anton/loom "),
        "query=we\nmain\nweave\tlocal\nlbuf=wt sw anton/loom main \n"
    );
}

#[test]
fn tab_completes_folders_and_partial_project_names() {
    let repo = folders();

    for word in ["anton", "anton/"] {
        let words = format!("wt sw {word}");
        assert_eq!(
            tab_complete(&repo, &repo.root, &words),
            "anton/loom\nanton/wt\n"
        );
        assert_eq!(
            tab_complete(&repo, &repo.main, &words),
            "anton/loom:project\nanton/wt:project\n"
        );
    }
    assert_eq!(tab_complete(&repo, &repo.root, "wt sw anton/lo"), OUTSIDE);
    assert_eq!(
        tab_complete(&repo, &repo.main, "wt sw anton/lo"),
        inside(':')
    );
}
