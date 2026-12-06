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
