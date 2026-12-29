mod cmd;
mod config;
mod git;
mod hooks;
mod log;
mod projects;
mod removal;
mod repo;

use std::ffi::OsString;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use removal::BranchFlags;

#[derive(Parser)]
#[command(version, about = "Manage sibling git worktrees named <repo>-<branch>")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Create a worktree for a branch, creating the branch if needed
    New { branch: String },
    /// Print the worktree path for a branch; the shell function cds to it
    ///
    /// A local or origin branch without a worktree gets one first.
    ///
    /// A name that is no branch here is a project: a clone under one of the `projects` roots in
    /// ~/.wt.toml (default ~/code), named by its path below the root or by the last part alone.
    /// It prints the project's main checkout. With two arguments the first is always a project
    /// and the second a branch to switch to inside it.
    #[command(visible_alias = "sw")]
    Switch {
        /// Also create a branch that exists nowhere yet, from HEAD
        #[arg(short, long)]
        create: bool,
        /// A branch, or a project
        #[arg(value_name = "BRANCH|PROJECT")]
        target: String,
        /// The branch to switch to in the project
        branch: Option<String>,
    },
    /// Remove the worktree checked out on a branch
    #[command(visible_alias = "rm")]
    Remove {
        /// Remove it even with uncommitted changes or locked
        #[arg(long)]
        force: bool,
        #[command(flatten)]
        flags: BranchFlags,
        branch: String,
    },
    /// Execute a command at a worktree's root without leaving the current directory
    ///
    /// Without a branch, runs at the root of the worktree you are in. Exits with the command's
    /// status.
    Exec {
        /// A branch with a worktree; the default branch runs in the main checkout
        branch: Option<String>,
        /// The command and its arguments, after `--`
        #[arg(last = true, required = true, value_name = "COMMAND")]
        command: Vec<OsString>,
    },
    /// List worktrees
    List,
    /// Remove worktrees whose branch is merged into the default branch
    ///
    /// Outside any repository, in a `projects` root from ~/.wt.toml or a folder below one, prunes
    /// every project below the current directory.
    Prune {
        #[command(flatten)]
        flags: BranchFlags,
    },
    /// Print shell integration to eval from your rc file: eval "$(wt init zsh)"
    Init { shell: cmd::init::Shell },
    /// Print candidates for shell completion
    #[command(hide = true)]
    Complete {
        subcommand: String,
        /// What is typed so far of the word to complete
        #[arg(long, allow_hyphen_values = true)]
        word: Option<String>,
        /// The words already typed after the subcommand
        args: Vec<String>,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = match cli.command {
        Command::New { branch } => cmd::new::run(&branch),
        Command::Switch {
            create,
            target,
            branch,
        } => cmd::switch::run(&target, branch.as_deref(), create),
        Command::Remove {
            force,
            flags,
            branch,
        } => cmd::remove::run(&branch, force, &flags),
        Command::Exec { branch, command } => cmd::exec::run(branch.as_deref(), &command),
        Command::List => cmd::list::run(),
        Command::Prune { flags } => cmd::prune::run(&flags),
        Command::Init { shell } => cmd::init::run(shell),
        Command::Complete {
            subcommand,
            word,
            args,
        } => cmd::complete::run(&subcommand, &args, word.as_deref()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            log::error(&format!("{e:#}"));
            ExitCode::FAILURE
        }
    }
}
