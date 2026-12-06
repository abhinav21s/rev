use rev::{error::Error, repository::Repository};
use std::{error::Error as StdError, fs};
use tempfile::tempdir;

type TestResult = Result<(), Box<dyn StdError>>;

#[test]
fn creates_empty_repository_on_main() -> TestResult {
    let dir = tempdir()?;
    let repo = Repository::init(dir.path())?;
    let metadata = repo.root().join(".rev");
    assert_eq!(fs::read_to_string(metadata.join("index"))?, "{}\n");
    assert_eq!(
        fs::read_to_string(metadata.join("HEAD"))?,
        "ref: refs/heads/main\n"
    );
    for name in ["objects", "refs/heads"] {
        assert_eq!(fs::read_dir(metadata.join(name))?.count(), 0);
    }
    Ok(())
}

#[test]
fn duplicate_init_preserves_index() -> TestResult {
    let dir = tempdir()?;
    Repository::init(dir.path())?;
    let index = dir.path().join(".rev/index");
    fs::write(&index, "keep me")?;
    assert!(matches!(
        Repository::init(dir.path()),
        Err(Error::AlreadyExists(_))
    ));
    assert_eq!(fs::read_to_string(index)?, "keep me");
    Ok(())
}

#[test]
fn finds_root_from_nested_directory() -> TestResult {
    let dir = tempdir()?;
    let repo = Repository::init(dir.path())?;
    let nested = dir.path().join("src/bin");
    fs::create_dir_all(&nested)?;
    assert_eq!(Repository::discover(&nested)?.root(), repo.root());
    Ok(())
}

#[test]
fn rejects_incomplete_nearer_repository() -> TestResult {
    let dir = tempdir()?;
    Repository::init(dir.path())?;
    let nested = dir.path().join("work");
    fs::create_dir_all(nested.join(".rev"))?;
    assert!(matches!(
        Repository::discover(&nested),
        Err(Error::InvalidMetadata(_))
    ));
    Ok(())
}

#[test]
fn preserves_existing_metadata_file() -> TestResult {
    let dir = tempdir()?;
    let path = dir.path().join(".rev");
    fs::write(&path, "existing file")?;
    assert!(Repository::init(dir.path()).is_err());
    assert_eq!(fs::read_to_string(path)?, "existing file");
    Ok(())
}
