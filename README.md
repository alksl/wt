# wt

`wt` keeps one git worktree per branch, each checked out beside your main checkout:

```
~/code/proj            main
~/code/proj-login      login
~/code/proj-fix-typo   fix-typo
```

Switching branches becomes changing directory, so a half-finished change, a running build or a
review never has to be stashed to make room for something else.

## Install

On x86_64 Linux, download the static binary from the latest GitHub release and put it on your
`PATH`. It needs `git` at runtime.

```sh
curl -fsSLO https://github.com/alksl/wt/releases/latest/download/wt-x86_64-unknown-linux-musl.tar.gz
tar xzf wt-x86_64-unknown-linux-musl.tar.gz
install -m755 wt-x86_64-unknown-linux-musl/wt ~/.local/bin/
```

The release notes show how to check it against `SHA256SUMS` and its signature. Elsewhere, build it
with Cargo:

```sh
cargo install --git https://github.com/alksl/wt
```

Then load the shell integration from your `~/.zshrc`:

```zsh
eval "$(wt init zsh)"
```

A program can't change its parent shell's directory, so `wt switch` prints the worktree's path and
the `wt` function this defines `cd`s into it. It also wires up fzf's `**<TAB>` completion for
`wt switch`, `wt new`, `wt exec` and `wt remove`, and, once `compinit` has run, plain `<TAB>`
completion for `wt switch`. Only zsh is supported.

## Usage

```sh
wt switch login         # cd into login's worktree (alias: wt sw)
wt switch -c spike      # a branch that doesn't exist yet: create it from HEAD, then cd
wt switch proj          # cd into another project
wt switch proj login    # login's worktree in the project proj
wt new login            # create the worktree without switching to it
wt exec login -- make   # run a command in login's worktree, staying where you are
wt list                 # the same output as git worktree list
wt remove login         # remove login's worktree (alias: wt rm); the branch stays
wt rm --force login     # the same, even if it is locked or has uncommitted changes
wt rm --branch login    # remove the worktree and the local branch
wt prune                # remove every worktree whose branch is merged; takes --branch too
```

`wt switch main`, or whatever your default branch is called, always takes you back to the main
checkout.

### Switching between projects

`wt switch` also takes a project, from anywhere. A project is a clone at any depth under `~/code`,
named by its path below it. The last part alone will do when only one project has it:

```sh
wt sw anton/loom        # cd into the main checkout of ~/code/anton/loom
wt sw loom              # the same
wt sw loom login        # cd into login's worktree there, creating it as wt sw login would
wt sw -c loom spike     # create spike there, then cd
```

Inside a repo a branch wins over a project of the same name. With two names the first is always the
project.

`wt sw **<TAB>` offers the projects, after the branches when you are in a repo, and then the picked
project's branches; Esc in that second list keeps the main checkout. After a folder, as in
`wt sw anton**<TAB>`, it offers only the projects in `~/code/anton`. A plain `wt sw <TAB>` completes
the same names without fzf.

### Configuration

`~/.wt.toml` is optional. These are its keys, with their defaults unless noted:

```toml
projects = ["~/code"]                    # the roots to search for projects
exclude = ["tutorials", "*/scratch"]     # globs to leave out of the search; default none
delete_branch = false                    # whether wt rm and wt prune delete the branch too

[hooks]                                  # shell commands, run in order; default none
post_create = ["direnv allow $WT_PATH"]
post_remove = ["echo removed $WT_BRANCH"]
```

When two roots hold the same name, the first one wins. An `exclude` glob must match the whole path
below the root. `*` stops at a `/` and `**` does not, so `**/scratch` matches at any depth.

The search stops at each clone and skips linked worktrees, bare repos and hidden directories. It
follows a symlink to a clone, but not one to a folder of clones.

### Hooks

`post_create` runs after `wt new` or `wt switch` creates a worktree, and `post_remove` after `wt rm`
or `wt prune` removes one, once per worktree and after any branch deletion. Each command runs with
`sh -c` from the main checkout, and `wt` waits for it. It gets:

- `WT_PATH`: the worktree's path, which no longer exists in `post_remove`
- `WT_BRANCH`: its branch
- `WT_MAIN`: the main checkout's path
- `WT_HOOK`: `post_create` or `post_remove`

A failing hook gives a warning; the rest still run and `wt`'s exit status doesn't change. Output
goes to stderr. Hooks are only read from `~/.wt.toml`, never from a repository, so a clone can't run
code on your machine.

### Reviewing someone else's branch

Fetch, then switch to the branch by name:

```sh
git fetch
wt sw fix-typo
```

If `fix-typo` has no worktree yet, `wt` creates one: from your local branch if you have it,
otherwise from a new local branch tracking `origin/fix-typo`. `wt sw **<TAB>` lists your worktrees
followed by the branches you could open one for, marked `local` or `origin`. `wt` never fetches on
its own, so completion stays instant and works offline.

### What prune removes

`prune` removes a linked worktree when its branch is merged into your local default branch and has
commits of its own. It never fetches, so update that branch first to have merges on GitHub count.
The default branch is `origin/HEAD`'s target, or whatever the main checkout has on it,
and its own worktree is never removed. A branch that was created and never committed to counts as
merged, so it is kept, with a warning. Removal goes through `git worktree remove` without `--force`:
a worktree with uncommitted or untracked changes is left alone, and `prune` exits non-zero.

Outside a repo, in `~/code` or a folder below it, `wt prune` does this in every project under the
current directory. Projects with nothing to prune are left out of the output. One that fails is
reported, the rest still run, and `prune` exits non-zero.

### Deleting branches

`wt rm` and `wt prune` keep the branch unless you pass `--branch` or set `delete_branch`;
`--keep-branch` overrides the setting. Only the local branch is deleted, never origin's, and never
the default branch. Without an `origin/HEAD` to say which that is, a branch called `main` or
`master` is always kept too.

`wt rm` removes nothing when the branch it would delete isn't merged into your local default
branch. A squash-merged branch counts as unmerged, and so does one merged on GitHub until you update
your local `main`.

With `--branch` or `delete_branch`, `wt rm --force` also deletes unmerged commits. To discard only
uncommitted files, use `wt rm --force --keep-branch`.

## Development

`cargo test` runs integration tests that drive the built binary against throwaway git
repositories, and `cargo clippy --all-targets` and `cargo fmt --check` must both be clean.
`CLAUDE.md` describes the design and the contracts the shell integration relies on. Releases are cut
with `make release`; [RELEASING.md](RELEASING.md) explains it.
