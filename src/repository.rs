use crate::error::Error;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Debug)]
pub struct Repository {
    root: PathBuf,
}

impl Repository {
    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn init(directory: &Path) -> Result<Self, Error> {
        let root = directory
            .canonicalize()
            .map_err(|e| Error::io(directory, e))?;
        let metadata = root.join(".rev");
        fs::create_dir(&metadata).map_err(|e| {
            if e.kind() == io::ErrorKind::AlreadyExists {
                Error::AlreadyExists(metadata.clone())
            } else {
                Error::io(&metadata, e)
            }
        })?;

        for name in ["objects", "refs", "refs/heads"] {
            let path = metadata.join(name);
            fs::create_dir(&path).map_err(|e| Error::io(&path, e))?;
        }
        for (name, contents) in [("index", "{}\n"), ("HEAD", "ref: refs/heads/main\n")] {
            let path = metadata.join(name);
            fs::write(&path, contents).map_err(|e| Error::io(&path, e))?;
        }
        Ok(Self { root })
    }

    /// Find the nearest repository, stopping at incomplete or linked metadata.
    pub fn discover(directory: &Path) -> Result<Self, Error> {
        let start = directory
            .canonicalize()
            .map_err(|e| Error::io(directory, e))?;
        for root in start.ancestors() {
            let metadata = root.join(".rev");
            match fs::symlink_metadata(&metadata) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                Err(e) => return Err(Error::io(&metadata, e)),
                Ok(info) if !info.is_dir() => return Err(Error::InvalidMetadata(metadata)),
                Ok(_) => {}
            }
            for (name, directory) in [
                ("objects", true),
                ("refs", true),
                ("refs/heads", true),
                ("index", false),
                ("HEAD", false),
            ] {
                let path = metadata.join(name);
                let info = fs::symlink_metadata(&path).map_err(|e| {
                    if e.kind() == io::ErrorKind::NotFound {
                        Error::InvalidMetadata(path.clone())
                    } else {
                        Error::io(&path, e)
                    }
                })?;
                if !(if directory {
                    info.is_dir()
                } else {
                    info.is_file()
                }) {
                    return Err(Error::InvalidMetadata(path));
                }
            }
            return Ok(Self {
                root: root.to_owned(),
            });
        }
        Err(Error::NotFound(start))
    }
}
