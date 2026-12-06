# Foundation

## From command to disk

1. In `main.rs`, Clap's `Parser::parse` reads the operating system's argument list. In `cli.rs`, the derived parser maps `init` to the `Command::Init` enum variant. A misspelled subcommand exits with code 2 before the repository code runs.
2. `Cli::run(self)` consumes the parsed command and dispatches it once with `match`. `Path::new(".")` borrows a path backed by a string literal. Neither the CLI nor the repository needs a UTF-8 conversion to access a path on disk.
3. In `repository.rs`, `Repository::init` canonicalizes the directory and owns the resulting absolute `PathBuf`. The struct holds the buffer's bookkeeping. The variable-length path data lives on the heap. Access through `root(&self) -> &Path` borrows that data for at most the lifetime of the repository. Returning a borrowed root avoids copying its bytes.
4. `fs::create_dir` asks the filesystem to create the final directory entry exclusively. An existing file, directory or link at that location produces an error. An existence check followed by a separate create would leave a window for the filesystem to change between calls.
5. Once the directory exists, initialization creates the following entries. `HEAD` is written last. The first commit will create the branch reference.

```text
.rev/
  objects/
  refs/heads/
  index           empty JSON object followed by a newline
  HEAD            ref: refs/heads/main followed by a newline
```

6. `Repository::discover` canonicalizes the starting directory, then borrows each ancestor in turn. A missing marker continues the search. The nearest marker must be a real directory containing the required files and directories. `symlink_metadata` inspects each entry itself, so a symbolic link cannot substitute for one of those entries. Discovery checks layout. Future readers of the index, objects and references must also validate their contents.
7. In `error.rs`, an enum preserves the difference between a missing repository, an occupied destination, incomplete metadata and an operating-system failure. `map_err` attaches the affected path, and `?` returns early on failure. `main` prints errors to standard error and returns a failure exit code. Successful output goes to standard output.

Initialization performs a fixed number of filesystem operations. Discovery performs O(d) metadata probes for d ancestor directories, with O(p) auxiliary space for paths of length p. Neither operation scans working files. A filesystem or permission error during initialization can leave partial metadata. A subsequent initialization refuses to overwrite it. Inspect the directory before moving it aside and retrying.

## Practice

| Module | Exercise | Interview question |
|---|---|---|
| main and cli | Run the binary with no command and with an unknown argument. Inspect stderr and the exit code. | Why keep argument parsing at the executable boundary? |
| repository | Write a test with two nested, valid repositories and discover from the innermost directory. | Why does a discovered repository own its root, while its accessor returns a borrow? |
| error | Add a test that initializes in a missing directory and inspects the returned error path. | What diagnostic information would be lost by converting every I/O error into a string? |
