use crate::{
    Result, commit,
    index::{self, Entry, Index},
    objects::{self, Kind},
    refs,
    repository::Repository,
    utils::invalid,
};
use std::{
    collections::BTreeSet,
    fs::File,
    io::{self, Read, Write},
};

pub fn changes<'a>(before: &'a Index, after: &'a Index) -> Vec<(&'a str, &'static str)> {
    before
        .keys()
        .chain(after.keys())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .filter_map(|k| match (before.get(k), after.get(k)) {
            (None, Some(_)) => Some((k.as_str(), "added")),
            (Some(_), None) => Some((k.as_str(), "deleted")),
            (Some(a), Some(b)) if a != b => Some((k.as_str(), "modified")),
            _ => None,
        })
        .collect()
}

pub fn working(repo: &Repository, index: &Index) -> Result<(Index, BTreeSet<String>)> {
    let (files, mut untracked) = index::scan(repo, repo.root())?;
    let mut work = Index::new();
    for path in files {
        let key = index::key(repo.root(), &path)?;
        if index.contains_key(&key) {
            let (hash, size) = objects::hash_file(None, &path)?;
            work.insert(key, Entry { hash, size });
        } else {
            untracked.insert(key);
        }
    }
    Ok((work, untracked))
}

pub fn status(repo: &Repository, mut out: impl Write) -> Result<()> {
    let branch = refs::current(repo)?;
    let base = commit::snapshot(repo, refs::tip(repo, &branch)?.as_deref())?;
    let index = index::load(repo)?;
    let (work, untracked) = working(repo, &index)?;
    writeln!(out, "On branch {branch}")?;
    let staged = changes(&base, &index);
    let unstaged = changes(&index, &work);
    if staged.is_empty() && unstaged.is_empty() && untracked.is_empty() {
        writeln!(out, "Working tree clean")?;
    }
    for (label, group) in [("Staged", staged), ("Unstaged", unstaged)] {
        if !group.is_empty() {
            writeln!(out, "\n{label}:")?;
        }
        for (k, kind) in group {
            writeln!(out, "  {kind}  {k}")?;
        }
    }
    if !untracked.is_empty() {
        writeln!(out, "\nUntracked:")?;
    }
    for k in untracked {
        writeln!(out, "  {k}")?;
    }
    Ok(())
}

const BYTES: usize = 1024 * 1024;
const CELLS: usize = 1_000_000;
struct Sample(Vec<u8>);
impl Write for Sample {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if buf.len() > BYTES - self.0.len() {
            return Err(io::Error::other("blob exceeds diff limit"));
        }
        self.0.write(buf)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn blob(repo: &Repository, e: Option<&Entry>) -> Result<Vec<u8>> {
    let mut data = Sample(Vec::new());
    if let Some(e) = e
        && objects::read(repo, &e.hash, &mut data)? != (Kind::Blob, e.size)
    {
        return Err(invalid("invalid blob entry"));
    }
    Ok(data.0)
}

fn line(out: &mut impl Write, prefix: char, text: &str) -> io::Result<()> {
    write!(out, "{prefix} {text}")?;
    if !text.ends_with('\n') {
        writeln!(out, "\n\\ No newline at end of file")?;
    }
    Ok(())
}

fn lines(old: &[u8], new: &[u8], out: &mut impl Write) -> Result<()> {
    let text = |b: &[u8]| !b.contains(&0) && std::str::from_utf8(b).is_ok();
    if !text(old) || !text(new) {
        writeln!(out, "Binary contents differ")?;
        return Ok(());
    }
    let old = std::str::from_utf8(old).map_err(|e| invalid(e.to_string()))?;
    let new = std::str::from_utf8(new).map_err(|e| invalid(e.to_string()))?;
    let rows = old.split_inclusive('\n').count() + 1;
    let cols = new.split_inclusive('\n').count() + 1;
    if rows > CELLS / cols {
        writeln!(out, "Contents differ (line comparison limit)")?;
        return Ok(());
    }
    let a: Vec<_> = old.split_inclusive('\n').collect();
    let b: Vec<_> = new.split_inclusive('\n').collect();
    let mut table = vec![0u32; rows * cols];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            table[i * cols + j] = if a[i] == b[j] {
                1 + table[(i + 1) * cols + j + 1]
            } else {
                table[(i + 1) * cols + j].max(table[i * cols + j + 1])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    while i < a.len() || j < b.len() {
        if i < a.len() && j < b.len() && a[i] == b[j] {
            i += 1;
            j += 1;
        } else if i < a.len()
            && (j == b.len() || table[(i + 1) * cols + j] >= table[i * cols + j + 1])
        {
            line(out, '-', a[i])?;
            i += 1;
        } else {
            line(out, '+', b[j])?;
            j += 1;
        }
    }
    Ok(())
}

pub fn show(repo: &Repository, staged: bool, mut out: impl Write) -> Result<()> {
    let index = index::load(repo)?;
    let (before, after) = if staged {
        (
            commit::snapshot(repo, refs::tip(repo, &refs::current(repo)?)?.as_deref())?,
            index,
        )
    } else {
        let (work, _) = working(repo, &index)?;
        (index, work)
    };
    for (key, kind) in changes(&before, &after) {
        writeln!(out, "{kind} {key}")?;
        let a = before.get(key);
        let b = after.get(key);
        if [a, b].into_iter().flatten().any(|e| e.size > BYTES as u64) {
            writeln!(out, "Contents differ (size limit)")?;
            continue;
        }
        let old = blob(repo, a)?;
        let new = if !staged && b.is_some() {
            let mut data = Vec::new();
            File::open(repo.root().join(key))?
                .take(BYTES as u64 + 1)
                .read_to_end(&mut data)?;
            if data.len() > BYTES {
                writeln!(out, "Contents differ (size limit)")?;
                continue;
            }
            data
        } else {
            blob(repo, b)?
        };
        lines(&old, &new, &mut out)?;
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_diff_reports_binary_and_dense_inputs() {
        let mut out = Vec::new();
        lines(b"\0", b"abc", &mut out).unwrap();
        assert_eq!(out, b"Binary contents differ\n");
        out.clear();
        lines(&b"x\n".repeat(1100), &b"y\n".repeat(1100), &mut out).unwrap();
        assert_eq!(out, b"Contents differ (line comparison limit)\n");
    }
    #[test]
    fn final_newline_is_part_of_the_line() {
        let mut out = Vec::new();
        lines(b"x", b"x\n", &mut out).unwrap();
        assert_eq!(out, b"- x\n\\ No newline at end of file\n+ x\n");
    }
}
