# rev

rev is a local version control system written in Rust. The first milestone implements repository initialization and discovery.

## Try it

With stable Rust installed, run the following from this checkout. The example creates the repository inside a new demo directory.

```sh
cargo build
cargo install --path . --locked
mkdir rev-demo
cd rev-demo
rev init
```

Expect `Initialized rev repository at <directory>`. On Linux, a utility also named `rev` may already be on PATH. Use `~/.cargo/bin/rev init` to select this executable. On Windows, the default installation location is `%USERPROFILE%\.cargo\bin\rev.exe`.

`rev --help` lists available commands. Running `rev init` again reports the existing metadata and leaves it intact.

## Verify the build

```sh
cargo test --locked
cargo fmt --check
cargo clippy --all-targets -- -D warnings
```

The tests create temporary directories. See the [architecture walkthrough](docs/architecture.md) for the on-disk layout and the [project brief](project.md) for the remaining milestones.
