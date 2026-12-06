use clap::{Parser, Subcommand};
use rev::{error::Error, repository::Repository};
use std::path::Path;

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
}

impl Cli {
    pub fn run(self) -> Result<(), Error> {
        match self.command {
            Command::Init => {
                let repo = Repository::init(Path::new("."))?;
                println!("Initialized rev repository at {}", repo.root().display());
            }
        }
        Ok(())
    }
}
