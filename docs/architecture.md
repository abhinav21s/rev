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
## Objects and integrity

`objects::store` feeds the ASCII type, one space, decimal byte count, a NUL, and the payload into SHA-1. The empty blob therefore has ID `e69de29bb2d1d6434b8b29ae775ad8c2e48c5391`. The first two digits select a fan-out directory. Hashing takes O(n) time and a fixed 32 KiB stack buffer. The optional zlib encoder maintains its own bounded state. A generic `impl Read` lets file handles and borrowed byte slices use the same framing code. SHA-1 supplies content identity and accidental-corruption detection. Applications requiring collision resistance need a stronger digest.

On a stored write, `NamedTempFile` owns the incomplete compressed file. Dropping it on an error cleans up the file. A successful no-clobber persist publishes it. When another identical object is present, rev verifies the existing bytes. Repeated content saves disk space but still costs hashing, compression and verification time.

`objects::read` buffers compressed input, checks for a complete zlib stream, parses a bounded header, counts decompressed bytes, and verifies the requested ID. Its output is provisional until it returns successfully. The CLI spools `cat-file` to temporary storage and rewinds it after verification, so corruption cannot print a valid-looking prefix. That guarantee costs temporary disk space proportional to the payload.

## Paths and staging

`utils::component` rejects traversal, metadata names, reserved Windows device names, backslashes, alternate streams, tildes, trailing spaces or dots, and other nonportable characters. The index uses forward-slash-separated UTF-8 keys. `index::validate` checks IDs, prefix conflicts and case collisions. A file and a directory cannot occupy the same snapshot path.

`index::add` walks only the requested subtree, prunes metadata directories, skips links, and hashes regular files. Staging replaces entries inside that scope. An absent tracked path stages a deletion. A new blob may already exist after a failed add, but the old index still describes the staged state. The final index is serialized to a sibling temporary file and then published by rename. JSON makes inspection easy at the cost of rewriting the full index on each add.

The owned `BTreeMap<String, Entry>` keeps paths sorted and usually costs O(log f) per lookup for f files. File hashing dominates at O(total bytes). Inputs with at least 256 files can use up to eight Rayon workers. Workers borrow independent paths and return owned entries. The calling thread collects successful results and updates the index. Concurrent publication of duplicate blobs uses no-clobber persistence. The cutoff is a heuristic.

## Trees, commits and refs

`commit::tree` groups staged blobs by parent directory. It processes directory paths in reverse sorted order, so each child ID is available before serialization of its parent. A sorted JSON tree maps each immediate name to a kind, hash and size. Directory entries use size zero. Identical subdirectories can share a tree across commits.

`commit::create` verifies staged blobs and stores the root tree and commit before moving the branch reference. It obtains the author from `REV_AUTHOR`, `USER`, or `USERNAME`, and the timestamp from the system clock. `snapshot` reconstructs file paths using an explicit heap-allocated work list. A metadata object may occupy at most 16 MiB. Expanded snapshots are limited to one million entries and paths of 4,096 bytes. `history` follows one parent per commit, retaining visited IDs to detect repetition. For h commits, the traversal visits h objects and retains O(h) IDs.

`refs::tip` reads one branch file. A new branch initially costs a single small file containing the current commit ID. The HEAD file holds the active branch name, so further commits advance that branch independently. Branch names are single portable components using ASCII letters, digits, hyphens, underscores and periods.

## Status and diff

Status reconstructs the base snapshot and compares it to the index. It then enumerates the working directory and hashes tracked files for the second comparison. Untracked content is listed by name. A file can be staged and modified again before a commit, so its path can appear in both change lists.

For text diff, table cell (i, j) in `diff::lines` stores the length of the longest common subsequence of the suffixes beginning at lines i and j. Matching lines add one to the diagonal cell. Otherwise the longer of the two remaining suffix comparisons determines the choice. Walking the table emits removals and additions and skips equal lines. Keeping line endings makes a missing final newline visible. For m and n lines, the table uses O(mn) time and space in line comparisons, with additional work proportional to compared line lengths. The implementation caps the table at one million 32-bit cells and each text input at 1 MiB. Invalid UTF-8 and NUL-containing payloads get a binary summary.

## Checkout and recovery

Checkout compares the current branch snapshot, index and tracked working files. A difference blocks the switch. It checks target path components, untracked collisions, and file/directory transitions before installing changes. A directory can be replaced by a file only when its contents belong to the departing snapshot. Unrelated untracked files survive the switch.

Verified target blobs are written to a temporary directory under `.rev`. For changed paths, checkout moves old files to backups, adjusts necessary directories, and installs prepared files. An undo list records inverse moves in memory. Index and HEAD are published last. A reported I/O failure triggers reverse-order rollback. If recovery itself fails, rev reports the retained backup directory. Two writers, external filesystem changes during an operation, a process kill, or a power loss can defeat these guarantees. The format has no journal or fsync protocol. Back up valuable work independently.

## Exercises and interview prompts

| Module | Small experiment | Question |
|---|---|---|
| objects | Change a blob header from `blob` to `tree` while keeping the same payload and compare IDs. | Why hash the uncompressed representation? |
| utils | Test a nested metadata component and a reserved Windows device name. | How do lexical checks and filesystem checks complement one another? |
| index | Stage a directory, delete one tracked file, and stage the directory again. | What survives if a worker fails before the index is published? |
| commit | Compare the root tree IDs of two commits that independently return to identical contents. | Which fields can change the commit ID without changing its tree? |
| refs | Place an untracked file in the path of a target branch and try checkout. | Which failures can a backup and undo list recover from? |
| diff | Change only the final newline and inspect both diff modes. | Why is limiting bytes alone insufficient to bound LCS memory? |
