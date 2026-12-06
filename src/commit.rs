use crate::{
    Result,
    index::{self, Entry, Index},
    objects::{self, Kind},
    refs,
    repository::Repository,
    utils::*,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{self, Write},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Serialize, Deserialize)]
pub struct Commit {
    pub tree: String,
    pub parent: Option<String>,
    pub author: String,
    pub timestamp: u64,
    pub message: String,
}
#[derive(Serialize, Deserialize)]
struct Child {
    kind: Kind,
    hash: String,
    size: u64,
}
type Tree = BTreeMap<String, Child>;
const LIMIT: usize = 16 * 1024 * 1024;
struct Limited(Vec<u8>);
impl Write for Limited {
    fn write(&mut self, input: &[u8]) -> io::Result<usize> {
        if input.len() > LIMIT - self.0.len() {
            return Err(io::Error::other("metadata exceeds 16 MiB"));
        }
        self.0.write(input)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn put(repo: &Repository, kind: Kind, value: &impl Serialize) -> Result<String> {
    let data = serde_json::to_vec(value)?;
    if data.len() > LIMIT {
        return Err(invalid("metadata exceeds 16 MiB"));
    }
    objects::store(Some(repo), kind, data.len() as u64, &data[..])
}
fn read_json<T: DeserializeOwned>(repo: &Repository, kind: Kind, id: &str) -> Result<T> {
    let mut buf = Limited(Vec::new());
    if objects::read(repo, id, &mut buf)?.0 != kind {
        return Err(invalid("unexpected object type"));
    }
    Ok(serde_json::from_slice(&buf.0)?)
}
pub fn get(repo: &Repository, id: &str) -> Result<Commit> {
    let commit: Commit = read_json(repo, Kind::Commit, id)?;
    if !objects::valid_id(&commit.tree)
        || commit
            .parent
            .as_ref()
            .is_some_and(|p| !objects::valid_id(p))
    {
        return Err(invalid("invalid commit links"));
    }
    Ok(commit)
}

fn tree(repo: &Repository, index: &Index) -> Result<String> {
    let mut dirs: BTreeMap<String, Tree> = BTreeMap::new();
    dirs.insert(String::new(), Tree::new());
    for (path, entry) in index {
        if objects::read(repo, &entry.hash, io::sink())? != (Kind::Blob, entry.size) {
            return Err(invalid("invalid staged blob"));
        }
        let mut parent = "";
        for (i, _) in path.match_indices('/') {
            parent = &path[..i];
            dirs.entry(parent.to_owned()).or_default();
        }
        let name = path.rsplit('/').next().unwrap_or(path);
        dirs.entry(parent.to_owned()).or_default().insert(
            name.to_owned(),
            Child {
                kind: Kind::Blob,
                hash: entry.hash.clone(),
                size: entry.size,
            },
        );
    }
    // Every parent is a strict prefix and sorts before its descendants.
    while let Some((path, children)) = dirs.pop_last() {
        let id = put(repo, Kind::Tree, &children)?;
        if path.is_empty() {
            return Ok(id);
        }
        let (parent, name) = path.rsplit_once('/').unwrap_or(("", &path));
        dirs.entry(parent.to_owned()).or_default().insert(
            name.to_owned(),
            Child {
                kind: Kind::Tree,
                hash: id,
                size: 0,
            },
        );
    }
    Err(invalid("missing root tree"))
}
pub fn snapshot(repo: &Repository, id: Option<&str>) -> Result<Index> {
    let mut index = Index::new();
    let Some(id) = id else { return Ok(index) };
    let mut todo = vec![(String::new(), get(repo, id)?.tree)];
    let mut visited = 0;
    while let Some((prefix, id)) = todo.pop() {
        let children: Tree = read_json(repo, Kind::Tree, &id)?;
        for (name, child) in children {
            component(&name)?;
            visited += 1;
            if visited > 1_000_000 || prefix.len() + name.len() > 4096 {
                return Err(invalid("snapshot exceeds path or entry limit"));
            }
            let key = format!("{prefix}{name}");
            match child.kind {
                Kind::Blob => {
                    index.insert(
                        key,
                        Entry {
                            hash: child.hash,
                            size: child.size,
                        },
                    );
                }
                Kind::Tree => todo.push((format!("{key}/"), child.hash)),
                Kind::Commit => return Err(invalid("commit inside tree")),
            }
        }
    }
    index::validate(&index)?;
    Ok(index)
}

pub fn create(repo: &Repository, message: String) -> Result<String> {
    if message.trim().is_empty() {
        return Err(invalid("empty commit message"));
    }
    let branch = refs::current(repo)?;
    let parent = refs::tip(repo, &branch)?;
    let index = index::load(repo)?;
    if index == snapshot(repo, parent.as_deref())? {
        return Err(invalid("nothing staged to commit"));
    }
    let commit = Commit {
        tree: tree(repo, &index)?,
        parent,
        message,
        author: ["REV_AUTHOR", "USER", "USERNAME"]
            .into_iter()
            .find_map(|k| std::env::var(k).ok().filter(|s| !s.trim().is_empty()))
            .unwrap_or_else(|| "unknown".into()),
        timestamp: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|e| invalid(e.to_string()))?
            .as_secs(),
    };
    let id = put(repo, Kind::Commit, &commit)?;
    refs::advance(repo, &branch, &id)?;
    Ok(id)
}
pub fn history(repo: &Repository, mut out: impl Write) -> Result<()> {
    let mut next = refs::tip(repo, &refs::current(repo)?)?;
    if next.is_none() {
        writeln!(out, "No commits yet")?;
    }
    let mut seen = BTreeSet::new();
    while let Some(id) = next {
        if !seen.insert(id.clone()) {
            return Err(invalid("cyclic history"));
        }
        let c = get(repo, &id)?;
        writeln!(
            out,
            "commit {id}\nAuthor: {}\nDate (Unix seconds): {}\n\n    {}\n",
            c.author, c.timestamp, c.message
        )?;
        next = c.parent;
    }
    Ok(())
}
