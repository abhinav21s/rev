use clap::{Parser, Subcommand};
use rev::objects;
use rev::{error::Error, repository::Repository};
use std::{
    io::{self, Seek},
    path::{Path, PathBuf},
};

#[derive(Parser)]
#[command(version, about)]
pub struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Initialize a repository in the current directory.
    Init,
    /// Restore a branch after checking for local changes and untracked collisions.
    Checkout { name: String },
    /// Compare the last commit, index and working directory.
    Status,
    /// Show changed lines. Use --staged to compare the index to HEAD.
    Diff {
        #[arg(long)]
        staged: bool,
    },
    /// Save the staged snapshot on the current branch.
    Commit {
        #[arg(short = 'm', long)]
        message: String,
    },
    /// Show commits from newest to oldest.
    Log,
    /// List branches or create one at the current commit.
    Branch { name: Option<String> },
    /// Stage a file, directory, or tracked deletion.
    Add { path: PathBuf },
    /// Hash a file as a blob. Use -w to store it.
    HashObject {
        #[arg(short = 'w')]
        write: bool,
        file: PathBuf,
    },
    /// Write a verified object's raw contents to stdout.
    CatFile { id: String },
}

impl Cli {
    pub fn run(self) -> Result<(), Error> {
        match self.command {
            Command::Checkout { name } => {
                rev::refs::checkout(&Repository::discover(Path::new("."))?, &name)?
            }
            Command::Status => {
                rev::diff::status(&Repository::discover(Path::new("."))?, io::stdout().lock())?
            }
            Command::Diff { staged } => rev::diff::show(
                &Repository::discover(Path::new("."))?,
                staged,
                io::stdout().lock(),
            )?,
            Command::Commit { message } => println!(
                "{}",
                rev::commit::create(&Repository::discover(Path::new("."))?, message)?
            ),
            Command::Log => {
                rev::commit::history(&Repository::discover(Path::new("."))?, io::stdout().lock())?
            }
            Command::Branch { name } => {
                let repo = Repository::discover(Path::new("."))?;
                if let Some(name) = name {
                    rev::refs::create(&repo, &name)?;
                } else {
                    let current = rev::refs::current(&repo)?;
                    for name in rev::refs::list(&repo)? {
                        println!("{} {name}", if name == current { "*" } else { " " });
                    }
                }
            }
            Command::Add { path } => {
                let cwd = Path::new(".");
                rev::index::add(&Repository::discover(cwd)?, cwd, &path)?;
            }
            Command::HashObject { write, file } => {
                let repo = write
                    .then(|| Repository::discover(Path::new(".")))
                    .transpose()?;
                println!("{}", objects::hash_file(repo.as_ref(), &file)?.0);
            }
            Command::CatFile { id } => {
                let repo = Repository::discover(Path::new("."))?;
                let mut temp = tempfile::tempfile()?;
                objects::read(&repo, &id, &mut temp)?;
                temp.rewind()?;
                io::copy(&mut temp, &mut io::stdout().lock())?;
            }
            Command::Init => {
                let repo = Repository::init(Path::new("."))?;
                println!("Initialized rev repository at {}", repo.root().display());
            }
        }
        Ok(())
    }
}
