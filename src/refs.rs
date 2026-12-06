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
