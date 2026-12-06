use crate::{Result, error::Error, repository::Repository};
use flate2::{Compression, Decompress, FlushDecompress, Status, write::ZlibEncoder};
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};
use std::{
    fs::{self, File},
    io::{self, BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

#[derive(Debug, Copy, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Blob,
    Tree,
    Commit,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Self::Blob => "blob",
            Self::Tree => "tree",
            Self::Commit => "commit",
        }
    }
}

pub fn valid_id(id: &str) -> bool {
    id.len() == 40
        && id
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

fn invalid(message: &str) -> Error {
    Error::Invalid(message.to_owned())
}

fn parts(repo: &Repository, id: &str, create: bool) -> Result<(PathBuf, PathBuf)> {
    if !valid_id(id) {
        return Err(invalid("expected a lowercase 40-digit object ID"));
    }
    let dir = repo.root().join(".rev/objects").join(&id[..2]);
    if create {
        match fs::create_dir(&dir) {
            Err(e) if e.kind() != io::ErrorKind::AlreadyExists => return Err(Error::io(&dir, e)),
            _ => {}
        }
    }
    let meta = fs::symlink_metadata(&dir).map_err(|e| Error::io(&dir, e))?;
    if !meta.is_dir() || !crate::utils::plain(&meta) {
        return Err(Error::InvalidMetadata(dir));
    }
    let file = dir.join(&id[2..]);
    Ok((dir, file))
}

pub fn hash_file(repo: Option<&Repository>, path: &Path) -> Result<(String, u64)> {
    let file = File::open(path).map_err(|e| Error::io(path, e))?;
    let meta = file.metadata()?;
    if !meta.is_file() {
        return Err(Error::Invalid(format!(
            "expected a regular file: {}",
            path.display()
        )));
    }
    Ok((store(repo, Kind::Blob, meta.len(), file)?, meta.len()))
}

pub fn store(
    repo: Option<&Repository>,
    kind: Kind,
    size: u64,
    mut input: impl Read,
) -> Result<String> {
    let header = format!("{} {}\0", kind.name(), size);
    let mut hash = Sha1::new();
    hash.update(header.as_bytes());
    let mut temp = repo
        .map(|r| NamedTempFile::new_in(r.root().join(".rev/objects")))
        .transpose()?;
    {
        let mut encoder = temp
            .as_mut()
            .map(|f| ZlibEncoder::new(f, Compression::default()));
        if let Some(out) = &mut encoder {
            out.write_all(header.as_bytes())?;
        }
        let mut buffer = [0; 32768];
        let mut count = 0;
        loop {
            let n = input.read(&mut buffer)?;
            if n == 0 {
                break;
            }
            count += n as u64;
            if count > size {
                return Err(invalid("input grew while reading"));
            }
            hash.update(&buffer[..n]);
            if let Some(out) = &mut encoder {
                out.write_all(&buffer[..n])?;
            }
        }
        if count != size {
            return Err(invalid("input shrank while reading"));
        }
        if let Some(out) = encoder {
            out.finish()?;
        }
    }
    let id = hex::encode(hash.finalize());
    if let (Some(repo), Some(temp)) = (repo, temp) {
        let (_, path) = parts(repo, &id, true)?;
        match temp.persist_noclobber(&path) {
            Ok(_) => {}
            Err(e) if e.error.kind() == io::ErrorKind::AlreadyExists => {
                read(repo, &id, io::sink())?;
            }
            Err(e) => return Err(Error::io(&path, e.error)),
        }
    }
    Ok(id)
}

fn parse_header(header: &[u8]) -> Result<(Kind, u64)> {
    let (kind, size) = std::str::from_utf8(header)
        .ok()
        .and_then(|s| s.split_once(' '))
        .ok_or_else(|| invalid("invalid object header"))?;
    let kind = match kind {
        "blob" => Kind::Blob,
        "tree" => Kind::Tree,
        "commit" => Kind::Commit,
        _ => return Err(invalid("unknown object type")),
    };
    let n = size
        .parse::<u64>()
        .map_err(|_| invalid("invalid object size"))?;
    if n.to_string() != size {
        return Err(invalid("noncanonical object size"));
    }
    Ok((kind, n))
}

/// The destination is provisional until the complete stream passes verification.
pub fn read(repo: &Repository, id: &str, mut output: impl Write) -> Result<(Kind, u64)> {
    let (_, path) = parts(repo, id, false)?;
    let meta = fs::symlink_metadata(&path).map_err(|e| Error::io(&path, e))?;
    if !meta.is_file() || !crate::utils::plain(&meta) {
        return Err(Error::InvalidMetadata(path));
    }
    let mut input = BufReader::new(File::open(&path).map_err(|e| Error::io(&path, e))?);
    let mut decoder = Decompress::new(true);
    let mut hash = Sha1::new();
    let mut header = Vec::new();
    let mut parsed = None;
    let mut count = 0;
    let mut buffer = [0; 32768];
    loop {
        let before_in = decoder.total_in();
        let before_out = decoder.total_out();
        let status = decoder
            .decompress(input.fill_buf()?, &mut buffer, FlushDecompress::None)
            .map_err(|_| invalid("invalid zlib object"))?;
        let used = (decoder.total_in() - before_in) as usize;
        input.consume(used);
        let produced = (decoder.total_out() - before_out) as usize;
        let mut chunk = &buffer[..produced];
        hash.update(chunk);
        if parsed.is_none() {
            let end = chunk.iter().position(|&b| b == 0);
            let n = end.unwrap_or(chunk.len());
            if header.len() + n > 32 {
                return Err(invalid("oversized object header"));
            }
            header.extend_from_slice(&chunk[..n]);
            chunk = if end.is_some() {
                parsed = Some(parse_header(&header)?);
                &chunk[n + 1..]
            } else {
                &[]
            };
        }
        count += chunk.len() as u64;
        if parsed.is_some_and(|(_, size)| count > size) {
            return Err(invalid("object exceeds declared size"));
        }
        output.write_all(chunk)?;
        if status == Status::StreamEnd {
            break;
        }
        if used == 0 && produced == 0 {
            return Err(invalid("truncated object"));
        }
    }
    let (kind, size) = parsed.ok_or_else(|| invalid("missing object header"))?;
    if !input.fill_buf()?.is_empty() || count != size || hex::encode(hash.finalize()) != id {
        return Err(invalid("object failed integrity verification"));
    }
    Ok((kind, size))
}
