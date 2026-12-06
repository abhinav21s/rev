use rev::{
    objects::{self, Kind},
    repository::Repository,
};
use std::{fs, io::Write};
use tempfile::tempdir;
type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn empty_blob_has_known_id() -> TestResult {
    assert_eq!(
        objects::store(None, Kind::Blob, 0, &[][..])?,
        "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391"
    );
    Ok(())
}

#[test]
fn binary_roundtrip_and_deduplication() -> TestResult {
    let dir = tempdir()?;
    let repo = Repository::init(dir.path())?;
    let data: Vec<u8> = (0..=255).cycle().take(100_000).collect();
    for kind in [Kind::Blob, Kind::Tree, Kind::Commit] {
        let write = || objects::store(Some(&repo), kind, data.len() as u64, &data[..]);
        let id = write()?;
        assert_eq!(id, write()?);
        let mut output = Vec::new();
        assert_eq!(
            objects::read(&repo, &id, &mut output)?,
            (kind, data.len() as u64)
        );
        assert_eq!(output, data);
    }
    assert_eq!(
        walkdir::WalkDir::new(dir.path().join(".rev/objects"))
            .into_iter()
            .collect::<Result<Vec<_>, _>>()?
            .iter()
            .filter(|e| e.file_type().is_file())
            .count(),
        3
    );
    Ok(())
}

#[test]
fn rejects_damaged_and_misnamed_objects() -> TestResult {
    let dir = tempdir()?;
    let repo = Repository::init(dir.path())?;
    let id = objects::store(Some(&repo), Kind::Blob, 3, &b"abc"[..])?;
    let path = dir
        .path()
        .join(".rev/objects")
        .join(&id[..2])
        .join(&id[2..]);
    let good = fs::read(&path)?;
    let mut trailing = good.clone();
    trailing.push(1);
    for bytes in [trailing, good[..good.len() - 1].to_vec(), vec![0; 8]] {
        fs::write(&path, bytes)?;
        assert!(objects::read(&repo, &id, std::io::sink()).is_err());
    }
    for raw in [&b"blob 3\0xyz"[..], b"blob 9\0abc", b"bad 3\0abc"] {
        let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), Default::default());
        encoder.write_all(raw)?;
        fs::write(&path, encoder.finish()?)?;
        assert!(objects::read(&repo, &id, std::io::sink()).is_err());
    }
    assert!(objects::read(&repo, "../HEAD", std::io::sink()).is_err());
    Ok(())
}
