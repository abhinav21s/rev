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
