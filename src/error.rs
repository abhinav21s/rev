use std::{io, path::PathBuf};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error("repository metadata already exists at {}", .0.display())]
    AlreadyExists(PathBuf),
    #[error("no rev repository found from {}", .0.display())]
    NotFound(PathBuf),
    #[error("invalid repository metadata at {}", .0.display())]
    InvalidMetadata(PathBuf),
    #[error("{}: {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}

impl Error {
    pub(crate) fn io(path: &std::path::Path, source: io::Error) -> Self {
        Self::Io {
            path: path.to_owned(),
            source,
        }
    }
}
