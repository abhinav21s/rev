# rev

rev is a local version control system built in Rust. It stores content-addressed snapshots, stages changes independently of the working directory, and switches between single-parent branch histories. Git hosts the source code for rev. Each rev repository keeps its own history in `.rev/`.

## Build and try it

Install with stable Rust from the project checkout. On Linux, use `~/.cargo/bin/rev` if your shell resolves `rev` to the system text-reversal utility. Windows installations normally use `%USERPROFILE%\.cargo\bin\rev.exe`.

```sh
cargo install --path . --locked
mkdir rev-demo
cd rev-demo
rev init
echo hello > note.txt
rev add note.txt
rev diff --staged
rev commit -m "First note"
rev branch edits
rev checkout edits
echo again >> note.txt
rev diff
rev add .
rev commit -m "Extend note"
rev checkout main
rev status
rev log
```

The final checkout restores the first version of the note. Status reports a clean working tree on `main`. The second commit remains reachable through `edits`. Set the `REV_AUTHOR` environment variable to choose the author recorded in new commits.

## Commands

| Command | Effect |
|---|---|
| `rev init` | Create a local repository with an unborn `main` branch. |
| `rev hash-object [-w] FILE` | Print the blob ID. With `-w`, also save the object. Hash-only mode works outside a repository. |
| `rev cat-file ID` | Write verified payload bytes to stdout. Tree and commit payloads contain JSON. |
| `rev add PATH` | Stage a file, tracked deletion, or directory subtree. `.` refers to the current directory. |
| `rev commit -m MESSAGE` | Record the staged snapshot and print its commit ID. |
| `rev status` | Show the branch, staged and unstaged changes, and untracked paths. |
| `rev log` | Walk the active branch from newest to oldest. Timestamps are Unix seconds. |
| `rev diff [--staged]` | Compare working files with the index, or the index with the last commit. |
| `rev branch [NAME]` | List branches with the active branch marked, or create a branch at the current commit. |
| `rev checkout NAME` | Switch branches after checking local changes and target paths. |

## Verification and design

```sh
cargo test --locked
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo build --release --locked
cargo bench --locked
```

rev tracks regular files with portable UTF-8 names. Symlinks, executable bits, empty directories, merges, and remotes are outside its snapshot model. Use one writer at a time. Individual metadata replacements are atomic where the filesystem supports them. A power failure can interrupt a multi-file checkout.

Read the [architecture walkthrough](docs/architecture.md) for the object format, recovery behavior, and exercises. The [benchmark report](docs/benchmarks.md) includes measured WSL results and reproduction commands. The original [project brief](project.md) describes the scope.
