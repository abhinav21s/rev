use std::{error::Error, process::Command};
use tempfile::tempdir;

#[test]
fn init_reports_success_then_failure() -> Result<(), Box<dyn Error>> {
    let dir = tempdir()?;
    let mut init = Command::new(env!("CARGO_BIN_EXE_rev"));
    init.current_dir(dir.path()).arg("init");
    let first = init.output()?;
    assert!(first.status.success());
    assert!(String::from_utf8(first.stdout)?.contains("Initialized rev repository"));
    let second = init.output()?;
    assert!(!second.status.success());
    assert!(String::from_utf8(second.stderr)?.contains("already exists"));
    Ok(())
}

#[test]
fn invalid_command_leaves_directory_empty() -> Result<(), Box<dyn Error>> {
    let dir = tempdir()?;
    let output = Command::new(env!("CARGO_BIN_EXE_rev"))
        .arg("unknown-command")
        .current_dir(dir.path())
        .output()?;
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(dir.path().read_dir()?.count(), 0);
    Ok(())
}
use std::{fs, path::Path, process::Output};
fn rev(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rev"))
        .current_dir(dir)
        .env("REV_AUTHOR", "Ada")
        .args(args)
        .output()
        .unwrap()
}
fn ok(dir: &Path, args: &[&str]) -> String {
    let output = rev(dir, args);
    assert!(
        output.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}
#[test]
fn stage_history_and_diffs() {
    let temp = tempdir().unwrap();
    let dir = temp.path();
    ok(dir, &["init"]);
    assert!(ok(dir, &["log"]).contains("No commits"));
    fs::create_dir(dir.join("src")).unwrap();
    fs::create_dir(dir.join(".git")).unwrap();
    fs::write(dir.join(".git/config"), "private").unwrap();
    let sub = dir.join("src");
    let path = sub.join("a");
    fs::write(&path, "red\n").unwrap();
    ok(&sub, &["add", "."]);
    assert!(ok(dir, &["diff", "--staged"]).contains("+ red"));
    let first = ok(dir, &["commit", "-m", "first"]);
    fs::write(&path, "blue\n").unwrap();
    assert!(ok(dir, &["diff"]).contains("- red\n+ blue"));
    ok(dir, &["add", path.to_str().unwrap()]);
    fs::write(&path, "pink").unwrap();
    fs::write(dir.join("new"), "extra").unwrap();
    let status = ok(dir, &["status"]);
    for label in ["Staged:", "Unstaged:", "Untracked:", "src/a", "new"] {
        assert!(status.contains(label));
    }
    assert!(!status.contains(".git"));
    let second = ok(dir, &["commit", "-m", "second"]);
    let raw = ok(dir, &["cat-file", second.trim()]);
    let commit: serde_json::Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(commit["parent"], first.trim());
    assert_eq!(commit["author"], "Ada");
    let history = ok(dir, &["log"]);
    assert!(history.find("second").unwrap() < history.find("first").unwrap());
    fs::remove_file(path).unwrap();
    ok(&sub, &["add", "a"]);
    assert!(ok(dir, &["status"]).contains("deleted  src/a"));
    ok(dir, &["commit", "-m", "delete"]);
    assert!(!rev(dir, &["commit", "-m", "empty"]).status.success());
}
#[test]
fn checkout_preserves_changes_and_untracked_files() {
    let temp = tempdir().unwrap();
    let d = temp.path();
    ok(d, &["init"]);
    fs::write(d.join("a"), "one").unwrap();
    ok(d, &["add", "."]);
    ok(d, &["commit", "-m", "one"]);
    ok(d, &["branch", "feature"]);
    ok(d, &["checkout", "feature"]);
    fs::write(d.join("a"), "two").unwrap();
    fs::write(d.join("b"), "new").unwrap();
    ok(d, &["add", "."]);
    ok(d, &["commit", "-m", "two"]);
    fs::write(d.join("keep"), "untouched").unwrap();
    ok(d, &["checkout", "main"]);
    assert_eq!(fs::read(d.join("a")).unwrap(), b"one");
    assert!(!d.join("b").exists());
    fs::write(d.join("b"), "mine").unwrap();
    assert!(!rev(d, &["checkout", "feature"]).status.success());
    assert_eq!(fs::read(d.join("b")).unwrap(), b"mine");
    fs::remove_file(d.join("b")).unwrap();
    fs::write(d.join("a"), "dirty").unwrap();
    assert!(!rev(d, &["checkout", "feature"]).status.success());
    ok(d, &["add", "a"]);
    assert!(!rev(d, &["checkout", "feature"]).status.success());
    fs::write(d.join("a"), "one").unwrap();
    ok(d, &["add", "a"]);
    ok(d, &["checkout", "feature"]);
    assert_eq!(fs::read(d.join("keep")).unwrap(), b"untouched");
    assert_eq!(fs::read(d.join("a")).unwrap(), b"two");
    assert!(ok(d, &["branch"]).contains("* feature"));
}
#[test]
fn checkout_handles_file_directory_transitions() {
    let t = tempdir().unwrap();
    let d = t.path();
    ok(d, &["init"]);
    fs::write(d.join("x"), "old").unwrap();
    ok(d, &["add", "."]);
    ok(d, &["commit", "-m", "file"]);
    ok(d, &["branch", "old"]);
    fs::remove_file(d.join("x")).unwrap();
    fs::create_dir_all(d.join("x/y")).unwrap();
    fs::write(d.join("x/y/z"), "nested").unwrap();
    ok(d, &["add", "."]);
    ok(d, &["commit", "-m", "directory"]);
    fs::write(d.join("x/y/keep"), "mine").unwrap();
    assert!(!rev(d, &["checkout", "old"]).status.success());
    fs::remove_file(d.join("x/y/keep")).unwrap();
    ok(d, &["checkout", "old"]);
    assert_eq!(fs::read(d.join("x")).unwrap(), b"old");
    ok(d, &["checkout", "main"]);
    assert_eq!(fs::read(d.join("x/y/z")).unwrap(), b"nested");
}
#[test]
fn rejects_bad_paths_and_corrupt_checkout_without_writes() {
    let t = tempdir().unwrap();
    let d = t.path();
    ok(d, &["init"]);
    for path in ["../outside", ".rev/index", ".git/config"] {
        assert!(!rev(d, &["add", path]).status.success());
    }
    fs::write(d.join("a"), "zero").unwrap();
    ok(d, &["add", "."]);
    ok(d, &["commit", "-m", "base"]);
    ok(d, &["branch", "base"]);
    fs::write(d.join("a"), "changed").unwrap();
    fs::write(d.join("z"), "second").unwrap();
    ok(d, &["add", "."]);
    ok(d, &["commit", "-m", "target"]);
    let id = ok(d, &["hash-object", "z"]);
    let id = id.trim();
    ok(d, &["checkout", "base"]);
    fs::write(
        d.join(".rev/objects").join(&id[..2]).join(&id[2..]),
        "broken",
    )
    .unwrap();
    let cat = rev(d, &["cat-file", id]);
    assert!(!cat.status.success());
    assert!(cat.stdout.is_empty());
    assert!(!rev(d, &["checkout", "main"]).status.success());
    assert_eq!(fs::read(d.join("a")).unwrap(), b"zero");
    assert!(!d.join("z").exists());
    assert!(ok(d, &["status"]).contains("Working tree clean"));
}
#[cfg(unix)]
#[test]
fn checkout_rejects_symlinked_ancestor() {
    use std::os::unix::fs::symlink;
    let t = tempdir().unwrap();
    let d = t.path();
    let outside = tempdir().unwrap();
    ok(d, &["init"]);
    fs::write(d.join("a"), "seed").unwrap();
    ok(d, &["add", "."]);
    ok(d, &["commit", "-m", "seed"]);
    ok(d, &["branch", "empty"]);
    fs::create_dir(d.join("sub")).unwrap();
    fs::write(d.join("sub/b"), "tracked").unwrap();
    ok(d, &["add", "."]);
    ok(d, &["commit", "-m", "nested"]);
    ok(d, &["checkout", "empty"]);
    fs::remove_dir(d.join("sub")).unwrap();
    symlink(outside.path(), d.join("sub")).unwrap();
    assert!(!rev(d, &["checkout", "main"]).status.success());
    assert!(!outside.path().join("b").exists());
    assert!(!rev(d, &["add", "sub/b"]).status.success());
}
#[test]
fn hashes_outside_repo_and_stages_duplicate_files_in_parallel() {
    let t = tempdir().unwrap();
    let d = t.path();
    fs::write(d.join("sample"), [0, 1, 255]).unwrap();
    let id = ok(d, &["hash-object", "sample"]);
    assert!(!d.join(".rev").exists());
    ok(d, &["init"]);
    for i in 0..260 {
        fs::copy(d.join("sample"), d.join(format!("copy-{i}"))).unwrap();
    }
    ok(d, &["add", "."]);
    let index: serde_json::Value =
        serde_json::from_slice(&fs::read(d.join(".rev/index")).unwrap()).unwrap();
    assert_eq!(index.as_object().unwrap().len(), 261);
    assert!(
        index
            .as_object()
            .unwrap()
            .values()
            .all(|e| e["hash"] == id.trim())
    );
    let raw = rev(d, &["cat-file", id.trim()]);
    assert!(raw.status.success());
    assert_eq!(raw.stdout, [0, 1, 255]);
}
