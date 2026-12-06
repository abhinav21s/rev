use crate::{Result, objects, repository::Repository, utils::*};
use std::{fs, path::PathBuf};

fn branch_path(repo: &Repository, name: &str) -> Result<PathBuf> {
    component(name)?;
    if !name
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        || name.starts_with('.')
        || name.starts_with('-')
    {
        return Err(invalid("invalid branch name"));
    }
    Ok(repo.root().join(".rev/refs/heads").join(name))
}

pub fn current(repo: &Repository) -> Result<String> {
    let head = fs::read_to_string(repo.root().join(".rev/HEAD"))?;
    let name = head
        .trim_end_matches('\n')
        .strip_prefix("ref: refs/heads/")
        .ok_or_else(|| invalid("invalid HEAD"))?;
    branch_path(repo, name)?;
    Ok(name.to_owned())
}

pub fn tip(repo: &Repository, name: &str) -> Result<Option<String>> {
    let path = branch_path(repo, name)?;
    match metadata(&path)? {
        None => Ok(None),
        Some(m) if m.is_file() && plain(&m) => {
            let id = fs::read_to_string(path)?;
            let id = id.trim_end_matches('\n');
            if !objects::valid_id(id) {
                return Err(invalid("invalid branch reference"));
            }
            Ok(Some(id.to_owned()))
        }
        _ => Err(invalid("invalid branch reference file")),
    }
}

pub fn advance(repo: &Repository, name: &str, id: &str) -> Result<()> {
    if !objects::valid_id(id) {
        return Err(invalid("invalid commit ID"));
    }
    atomic(&branch_path(repo, name)?, format!("{id}\n").as_bytes())
}
pub fn switch(repo: &Repository, name: &str) -> Result<()> {
    branch_path(repo, name)?;
    atomic(
        &repo.root().join(".rev/HEAD"),
        format!("ref: refs/heads/{name}\n").as_bytes(),
    )
}
pub fn list(repo: &Repository) -> Result<Vec<String>> {
    let mut names = vec![current(repo)?];
    for entry in fs::read_dir(repo.root().join(".rev/refs/heads"))? {
        let name = entry?
            .file_name()
            .into_string()
            .map_err(|_| invalid("invalid branch name"))?;
        tip(repo, &name)?;
        names.push(name);
    }
    names.sort();
    names.dedup();
    Ok(names)
}
pub fn create(repo: &Repository, name: &str) -> Result<()> {
    branch_path(repo, name)?;
    if list(repo)?.iter().any(|n| n.eq_ignore_ascii_case(name)) {
        return Err(invalid("branch already exists"));
    }
    let id =
        tip(repo, &current(repo)?)?.ok_or_else(|| invalid("create a commit before branching"))?;
    crate::commit::get(repo, &id)?;
    advance(repo, name, &id)
}
pub fn checkout(repo: &Repository, name: &str) -> Result<()> {
    use crate::{
        commit, diff, index,
        objects::{self, Kind},
    };
    use std::collections::BTreeSet;
    let branch = current(repo)?;
    if name == branch {
        return Ok(());
    }
    if !list(repo)?.iter().any(|n| n == name) {
        return Err(invalid("unknown branch"));
    }
    let target = commit::snapshot(repo, tip(repo, name)?.as_deref())?;
    let base = commit::snapshot(repo, tip(repo, &branch)?.as_deref())?;
    let staged = index::load(repo)?;
    if staged != base || diff::working(repo, &staged)?.0 != staged {
        return Err(invalid("checkout requires a clean index and working tree"));
    }
    let scratch = tempfile::Builder::new()
        .prefix("checkout-")
        .tempdir_in(repo.root().join(".rev"))?;
    let mut backups = Vec::new();
    let mut installs = Vec::new();
    let mut remove_dirs = BTreeSet::new();
    for (key, kind) in diff::changes(&base, &target) {
        let path = repo.root().join(key);
        if kind != "added" {
            backups.push((
                path.clone(),
                scratch.path().join(format!("old-{}", backups.len())),
            ));
        }
        let Some(entry) = target.get(key) else {
            continue;
        };
        // Check every existing component before reading or replacing a destination.

        let mut blocked_by_tracked = false;
        for (i, _) in key.match_indices('/') {
            let prefix = &key[..i];
            let parent = repo.root().join(prefix);
            if let Some(m) = metadata(&parent)? {
                if base.contains_key(prefix) && !target.contains_key(prefix) {
                    blocked_by_tracked = true;
                    break;
                }
                if !plain(&m) || !m.is_dir() {
                    return Err(invalid(format!("checkout blocked at {prefix}")));
                }
            } else {
                break;
            }
        }
        if !blocked_by_tracked
            && let Some(m) = metadata(&path)?
            && !base.contains_key(key)
        {
            if !plain(&m) || !m.is_dir() {
                return Err(invalid(format!("untracked path blocks checkout: {key}")));
            }
            // Only remove directories belonging to tracked descendants.
            for child in walkdir::WalkDir::new(&path).follow_links(false) {
                let child = child?;
                let rel = index::key(repo.root(), child.path())?;
                if child.file_type().is_dir()
                    && base
                        .range(format!("{rel}/")..)
                        .next()
                        .is_some_and(|(p, _)| p.starts_with(&format!("{rel}/")))
                {
                    remove_dirs.insert(child.into_path());
                } else if !base.contains_key(&rel) {
                    return Err(invalid(format!("untracked path blocks checkout: {rel}")));
                }
            }
        }
        let ready = scratch.path().join(format!("new-{}", installs.len()));
        let mut file = fs::File::create(&ready)?;
        if objects::read(repo, &entry.hash, &mut file)? != (Kind::Blob, entry.size) {
            return Err(invalid("invalid checkout blob"));
        }
        installs.push((ready, path));
    }

    enum Undo {
        Move(PathBuf, PathBuf),
        Create(PathBuf),
        Remove(PathBuf),
    }
    let mut undo = Vec::new();
    let mut index_changed = false;
    let apply = (|| -> Result<()> {
        for (path, backup) in backups {
            fs::rename(&path, &backup)?;
            undo.push(Undo::Move(backup, path));
        }
        for dir in remove_dirs.into_iter().rev() {
            fs::remove_dir(&dir)?;
            undo.push(Undo::Create(dir));
        }
        for (ready, path) in installs {
            let mut missing = Vec::new();
            for p in path.ancestors().skip(1) {
                if metadata(p)?.is_some() {
                    break;
                }
                missing.push(p.to_owned());
            }
            for p in missing.into_iter().rev() {
                fs::create_dir(&p)?;
                undo.push(Undo::Remove(p));
            }
            // Recheck after all planned moves, including case aliases on Windows.
            if metadata(&path)?.is_some() {
                return Err(invalid("checkout destination already exists"));
            }
            fs::rename(&ready, &path)?;
            undo.push(Undo::Move(path, ready));
        }
        index::save(repo, &target)?;
        index_changed = true;
        switch(repo, name)
    })();
    if let Err(cause) = apply {
        let mut failed = index_changed && index::save(repo, &staged).is_err();
        for action in undo.into_iter().rev() {
            let result = match action {
                Undo::Move(a, b) => fs::rename(a, b),
                Undo::Create(p) => fs::create_dir(p),
                Undo::Remove(p) => fs::remove_dir(p),
            };
            failed |= result.is_err();
        }
        if failed {
            return Err(invalid(format!(
                "{cause}; incomplete rollback; saved files at {}",
                scratch.keep().display()
            )));
        }
        return Err(cause);
    }
    Ok(())
}
