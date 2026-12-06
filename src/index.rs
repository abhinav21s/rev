use crate::{Result, objects, repository::Repository, utils::*};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Component, Path, PathBuf},
};
use walkdir::WalkDir;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub hash: String,
    pub size: u64,
}
pub type Index = BTreeMap<String, Entry>;

pub fn validate(index: &Index) -> Result<()> {
    let mut names = BTreeMap::new();
    for (key, entry) in index {
        validate_key(key)?;
        if key.len() > 4096 {
            return Err(invalid("snapshot path exceeds 4096 bytes"));
        }
        if !objects::valid_id(&entry.hash) {
            return Err(invalid("invalid index object ID"));
        }
        for (i, _) in key
            .match_indices('/')
            .chain(std::iter::once((key.len(), "")))
        {
            let prefix = &key[..i];
            let previous = names.insert(prefix.to_lowercase(), prefix);
            if names.len() > 1_000_000 {
                return Err(invalid("snapshot exceeds one million entries"));
            }
            if previous.is_some_and(|v| v != prefix)
                || (i < key.len() && index.contains_key(prefix))
            {
                return Err(invalid(format!("conflicting paths at {prefix}")));
            }
        }
    }
    Ok(())
}

pub fn load(repo: &Repository) -> Result<Index> {
    let index = serde_json::from_slice(&fs::read(repo.root().join(".rev/index"))?)?;
    validate(&index)?;
    Ok(index)
}
pub fn save(repo: &Repository, index: &Index) -> Result<()> {
    validate(index)?;
    atomic(
        &repo.root().join(".rev/index"),
        &serde_json::to_vec_pretty(index)?,
    )
}

pub fn key(root: &Path, path: &Path) -> Result<String> {
    let relative = path
        .strip_prefix(root)
        .map_err(|_| invalid("path outside repository"))?;
    let mut parts = Vec::new();
    for item in relative.components() {
        let Component::Normal(part) = item else {
            return Err(invalid("invalid path"));
        };
        let name = part
            .to_str()
            .ok_or_else(|| invalid("non-UTF-8 file name"))?;
        component(name)?;
        parts.push(name);
    }
    Ok(parts.join("/"))
}

pub fn scan(repo: &Repository, dir: &Path) -> Result<(Vec<PathBuf>, BTreeSet<String>)> {
    let mut files = Vec::new();
    let mut special = BTreeSet::new();
    let mut walk = WalkDir::new(dir)
        .follow_links(false)
        .follow_root_links(false)
        .into_iter();
    while let Some(item) = walk.next() {
        let item = item?;
        let name = item.file_name().to_string_lossy();
        if item.depth() > 0
            && (name.eq_ignore_ascii_case(".rev") || name.eq_ignore_ascii_case(".git"))
        {
            if item.file_type().is_dir() {
                walk.skip_current_dir();
            }
            continue;
        }
        let info = fs::symlink_metadata(item.path())?;
        if !plain(&info) {
            if item.file_type().is_dir() {
                walk.skip_current_dir();
            }
            special.insert(key(repo.root(), item.path())?);
        } else if info.is_file() {
            files.push(item.into_path());
        }
    }
    Ok((files, special))
}

pub fn add(repo: &Repository, cwd: &Path, arg: &Path) -> Result<()> {
    let cwd = cwd.canonicalize()?;
    let (mut path, relative) = if arg.is_absolute() {
        let prefix = arg
            .ancestors()
            .find(|p| p.canonicalize().is_ok_and(|abs| abs == repo.root()))
            .ok_or_else(|| invalid("path outside repository"))?;
        (
            repo.root().to_owned(),
            arg.strip_prefix(prefix)
                .map_err(|_| invalid("path outside repository"))?,
        )
    } else {
        key(repo.root(), &cwd)?;
        (cwd, arg)
    };
    for item in relative.components() {
        match item {
            Component::Normal(name) => {
                component(
                    name.to_str()
                        .ok_or_else(|| invalid("non-UTF-8 file name"))?,
                )?;
                path.push(name);
                if metadata(&path)?.is_some_and(|m| !plain(&m)) {
                    return Err(invalid("cannot stage a link or special file"));
                }
            }
            Component::ParentDir if path != repo.root() => {
                path.pop();
            }
            Component::CurDir => {}
            _ => return Err(invalid("path outside repository")),
        }
    }
    let scope = key(repo.root(), &path)?;
    let mut index = load(repo)?;
    let within = |key: &str| {
        scope.is_empty()
            || key == scope
            || key.strip_prefix(&scope).is_some_and(|s| s.starts_with('/'))
    };
    let files = match metadata(&path)? {
        Some(m) if m.is_dir() => scan(repo, &path)?.0,
        Some(_) => vec![path],
        None if index.keys().any(|k| within(k)) => Vec::new(),
        None => return Err(invalid("path does not exist and is not tracked")),
    };
    index.retain(|k, _| !within(k));
    let stage = |p: &PathBuf| -> Result<_> {
        let key = key(repo.root(), p)?;
        let (hash, size) = objects::hash_file(Some(repo), p)?;
        Ok((key, Entry { hash, size }))
    };
    let entries: Vec<_> = if files.len() < 256 {
        files.iter().map(stage).collect::<Result<_>>()?
    } else {
        let threads = std::thread::available_parallelism()
            .map_or(1, usize::from)
            .min(8);
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .map_err(|e| invalid(e.to_string()))?
            .install(|| files.par_iter().map(stage).collect::<Result<_>>())?
    };
    for (k, e) in entries {
        for (i, _) in k.match_indices('/') {
            index.remove(&k[..i]);
        }
        index.insert(k, e);
    }
    save(repo, &index)
}
