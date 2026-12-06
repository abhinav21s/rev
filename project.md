# Rev — Lightweight Version Control System in Rust

## 1. Project description

Rev is a lightweight, performance-oriented, Git-inspired version control system built from scratch in Rust. It implements content-addressable storage, file versioning, staging, commits, branching, change detection and memory-efficient file processing.

The project focuses on systems programming, filesystem operations, storage architecture, data integrity and performance optimization.

## 2. Primary objective

You should build something technically impressive but small enough that you can understand the entire codebase and confidently explain your design decisions during a Bytebeam interview.

The objective is not to recreate every feature of Git. Instead, implement a reliable subset of Git's core functionality while demonstrating a strong understanding of Rust and systems engineering.

The project will be developed using AI assistance, but the developer must be able to understand, modify, debug and explain the entire implementation independently.

### Development principles

- Keep the implementation simple, readable and modular.
- Avoid unnecessary abstractions and design patterns.
- Avoid overengineering.
- Prefer understandable implementations over clever but complicated solutions.
- Use Rust's standard library wherever practical.
- Use external crates only when they provide meaningful functionality.
- Do not use existing Git implementation libraries such as `git2` or `gix` for core functionality.
- Avoid unsafe Rust unless absolutely necessary.
- Do not implement features outside the defined scope.
- Prioritize correctness before performance optimization.
- Do not fabricate benchmark results.
- Explain important architectural decisions and their trade-offs.

## 3. Technology stack

| Technology | Purpose |
|---|---|
| Rust | Core implementation |
| Cargo | Dependency and build management |
| Clap | Command-line argument parsing |
| SHA-1 | Content-addressable object identification |
| Flate2 | Zlib compression and decompression |
| Hex | Hexadecimal hash representation |
| Serde | Index and metadata serialization |
| Serde JSON | Simple, readable metadata storage |
| Walkdir | Recursive directory traversal |
| Rayon | Parallel file processing |
| Thiserror | Structured error handling |
| Criterion | Performance benchmarking |
| Tempfile | Temporary files and test repositories |

Use synchronous Rust for the core implementation. An asynchronous runtime such as Tokio is unnecessary for this local filesystem-oriented project.

## 4. Development environment

The project must support development and testing using:

- Windows 11
- WSL2
- Ubuntu Linux
- VS Code
- Rust stable toolchain
- Cargo
- Linux profiling and monitoring tools

Keep the repository inside the WSL Linux filesystem when performing filesystem benchmarks.

## 5. Repository structure

Use a simple repository structure:

```text
rev/
├── src/
│   ├── main.rs
│   ├── lib.rs
│   ├── cli.rs
│   ├── repository.rs
│   ├── objects.rs
│   ├── index.rs
│   ├── commit.rs
│   ├── refs.rs
│   ├── diff.rs
│   ├── error.rs
│   └── utils.rs
├── tests/
│   ├── repository_tests.rs
│   ├── object_tests.rs
│   └── integration_tests.rs
├── benches/
│   ├── hashing.rs
│   └── storage.rs
├── docs/
│   ├── architecture.md
│   └── benchmarks.md
├── Cargo.toml
├── .gitignore
└── README.md
```

Do not introduce additional modules unless they are genuinely required.

## 6. Core architecture

```text
CLI Commands
     |
Repository Manager
     |
     +---- Staging Index
     |
     +---- Object Store
     |         |
     |         +---- Blob Objects
     |         +---- Tree Objects
     |         +---- Commit Objects
     |
     +---- Reference Manager
     |
     +---- Diff Engine
     |
     +---- Filesystem Operations
```

Each module should have a clearly defined responsibility.

## 7. Repository initialization

Implement:

```bash
rev init
```

This command initializes a local Rev repository.

Create the following internal directory structure:

```text
.rev/
├── objects/
├── refs/
│   └── heads/
├── HEAD
└── index
```

Responsibilities:

- Create the repository metadata directory.
- Initialize object storage.
- Initialize branch references.
- Set the default branch to `main`.
- Initialize an empty staging index.
- Prevent accidental overwriting of an existing repository.
- Locate the repository root when commands are executed from subdirectories.

Concepts demonstrated:

- Filesystem operations
- Directory management
- Path handling
- Error handling
- File permissions

## 8. Content-addressable object storage

Implement an object storage engine inspired by Git.

Every object is identified by a hash of its content and object header.

Support three object types:

### Blob

Stores file contents.

### Tree

Stores directory entries, file names, object hashes and object types.

### Commit

Stores:

- Root tree hash
- Parent commit hash, if present
- Author
- Timestamp
- Commit message

Use SHA-1 for Git-inspired object identification.

Use an object format similar to:

```text
<object-type> <content-size>\0<content>
```

Hash the uncompressed object representation and compress it using Zlib before storing it.

Store objects using the first two hexadecimal hash characters as the directory name.

```text
.rev/objects/ab/cdef...
```

Identical object contents should produce identical hashes and should not be stored repeatedly.

SHA-1 is used for Git-inspired content identification, not as a modern cryptographic security guarantee.

Rev is not required to be binary-compatible with Git.

## 9. Object management commands

Implement:

```bash
rev hash-object example.txt
rev hash-object -w example.txt
rev cat-file <object-hash>
```

Responsibilities:

- Calculate object hashes.
- Optionally persist objects.
- Locate objects using their hashes.
- Decompress stored objects.
- Parse object headers.
- Display object contents.
- Handle missing or corrupted objects gracefully.

## 10. Staging index

Implement:

```bash
rev add example.txt
rev add .
```

The staging index should maintain a mapping between repository-relative file paths and their staged object hashes.

Example representation:

```json
{
  "src/main.rs": {
    "hash": "abc123...",
    "size": 2048
  }
}
```

Use a simple JSON-based index to keep the implementation understandable.

Responsibilities:

- Stage individual files.
- Stage directories recursively.
- Update existing staged entries.
- Handle tracked file deletions.
- Exclude `.rev` and `.git` metadata directories.
- Prevent staging files outside the repository.
- Persist index updates safely.

Use deterministic ordering when generating tree objects.

## 11. Commit management

Implement:

```bash
rev commit -m "Initial commit"
```

The commit operation should:

1. Read the staging index.
2. Generate tree objects representing the staged directory structure.
3. Store the tree objects.
4. Create a commit object.
5. Link the commit to its parent, if one exists.
6. Store the commit object.
7. Update the current branch reference.

The system must preserve previous commits and allow their contents to be retrieved.

Implement a simple commit history with one parent per commit. Merge commits are outside the initial scope.

## 12. Repository status

Implement:

```bash
rev status
```

Display:

- Current branch
- Staged files
- Modified but unstaged files
- Untracked files
- Deleted files

Compare three states:

```text
Last Commit
     |
Staging Index
     |
Working Directory
```

Use file content hashes to detect changes accurately.

Avoid relying entirely on timestamps for correctness.

## 13. Commit history

Implement:

```bash
rev log
```

Display:

- Commit hash
- Author
- Timestamp
- Commit message

Traverse the parent references until the initial commit is reached.

Handle empty repositories and invalid commit references gracefully.

## 14. File differences

Implement:

```bash
rev diff
rev diff --staged
```

Support line-based comparisons between:

- Working directory and staging index.
- Staging index and the latest commit.

Use a simple Longest Common Subsequence algorithm for text differences.

Display added and removed lines.

```diff
- Old content
+ New content
```

Explain the algorithm, time complexity and space complexity.

Because a basic LCS implementation can consume significant memory for large inputs, impose reasonable input limits. For large or binary files, report that the contents differ without attempting a full line-by-line comparison.

Do not implement advanced rename detection or complex diff algorithms initially.

## 15. Branch management

Implement:

```bash
rev branch
rev branch feature-a
rev checkout feature-a
```

A branch should be represented as a reference pointing to a commit hash.

The `HEAD` file should identify the currently active branch.

Responsibilities:

- List branches.
- Create branches.
- Switch between branches.
- Restore tracked files from the target commit.
- Update the staging index and HEAD.
- Prevent overwriting uncommitted changes.
- Preserve unrelated untracked files.
- Validate paths before restoring files.

Keep checkout behavior conservative and predictable. Reject operations that could cause accidental data loss.

## 16. Performance optimization

Implement a working baseline before adding optimizations.

Focus on three meaningful optimizations.

### Streaming file processing

Process large files using fixed-size buffers instead of loading entire files into memory.

Compare:

- Reading an entire file into a byte vector.
- Incrementally reading and hashing file chunks.

Measure peak memory usage and execution time.

### Buffered I/O

Use `BufReader` and `BufWriter` where appropriate.

Understand:

- User-space buffering
- Kernel-space operations
- System calls
- Buffer sizes
- Disk I/O overhead

Measure the effect on execution time and system call frequency.

### Parallel file hashing

Use Rayon to process independent files concurrently.

Compare:

- Sequential file hashing.
- Parallel file hashing.

Understand:

- Threads
- Data parallelism
- Ownership and borrowing
- Thread safety
- CPU utilization
- Synchronization overhead

Use bounded parallelism and avoid unnecessary shared mutable state.

Only retain optimizations that are useful or clearly document their trade-offs.

## 17. Data integrity and reliability

Implement:

- Structured error handling using `Result`.
- Safe repository-relative path handling.
- Object integrity verification.
- Atomic replacement of index and reference files where supported.
- Temporary files for incomplete writes.
- Graceful handling of corrupted objects.
- Protection against accidental file overwrites.
- Safe handling of missing files and directories.

Avoid unnecessary `unwrap()` and `expect()` calls in production code.

Document that atomic file replacement alone does not provide complete crash durability or multi-file transaction guarantees.

Concurrent repository writers are outside the initial scope.

## 18. Automated testing

Write unit and integration tests for:

- Repository initialization.
- Deterministic object hashing.
- Compression and decompression.
- Object deduplication.
- Object integrity verification.
- Staging files and deletions.
- Commit creation.
- Parent commit references.
- Commit history.
- Status detection.
- Text differences.
- Branch creation.
- Branch switching.
- Checkout safety.
- Invalid commands.
- Corrupted objects.
- Empty repositories.

Use temporary directories so tests do not modify the developer's actual repositories.

Run:

```bash
cargo test
cargo fmt --check
cargo clippy --all-targets -- -D warnings
```

## 19. Benchmarking

Use Criterion and release builds for performance measurements.

Test workloads such as:

| Workload | Purpose |
|---|---|
| 100 small files | Basic processing overhead |
| 1,000 small files | Directory traversal and hashing |
| 10,000 small files | Parallel processing performance |
| 10 MB file | Streaming and compression |
| 100 MB file | Memory efficiency |
| Repeated identical files | Object deduplication |

Measure:

- Execution time
- Hashing throughput
- Peak memory consumption
- CPU utilization
- Compression ratio
- Storage consumption
- System call frequency

Compare baseline and optimized implementations under equivalent conditions.

Record actual hardware, operating system, dataset characteristics and benchmark results.

## 20. Linux profiling

The project must be testable using:

```bash
cargo build --release
cargo bench
```

Use Linux tools such as:

- `htop` for CPU and memory monitoring.
- `pidstat` for process resource usage.
- `strace` for system call analysis.
- `/usr/bin/time -v` for execution time and peak memory.
- `heaptrack` for heap allocation analysis.
- `perf` for CPU profiling when supported by WSL.

Explain relevant system calls, including:

- `openat`
- `read`
- `write`
- `close`
- `stat`
- `rename`
- `mmap`
- `fsync`

Do not assume every operation maps directly to a particular system call. Verify behavior using profiling tools.

Document any WSL-specific profiling limitations.

## 21. Features outside the project scope

Do not implement the following initially:

- Remote repositories
- Push and pull
- Clone
- Merge and merge conflict resolution
- Rebase
- Cherry-pick
- Packfiles
- Delta compression
- Garbage collection
- Git hooks
- Submodules
- Git LFS
- SSH authentication
- Distributed synchronization
- Web interfaces
- Database integration

These features would increase complexity without providing enough additional value for the immediate learning and resume objectives.

## 22. Implementation phases

### Phase 1 — Foundation

- CLI setup
- Repository initialization
- Directory structure
- Error handling

### Phase 2 — Storage engine

- SHA-1 hashing
- Blob objects
- Zlib compression
- Object storage
- Object retrieval
- Deduplication

### Phase 3 — Version tracking

- Staging index
- Tree objects
- Commit objects
- Commit history

### Phase 4 — Change detection

- Repository status
- Modified and deleted files
- Untracked files
- Diff algorithm

### Phase 5 — Branching

- Branch references
- HEAD management
- Safe checkout

### Phase 6 — Testing and optimization

- Automated tests
- Baseline benchmarks
- Streaming I/O
- Buffered I/O
- Parallel hashing
- Linux profiling
- Performance comparison

### Phase 7 — Documentation

- README
- Architecture explanation
- Usage examples
- Benchmark results
- Design decisions
- Known limitations

## 23. AI implementation and learning instructions

Act as a senior Rust systems engineer and programming mentor.

Do not generate the entire project in a single response or implementation step.

Implement one phase at a time.

For every module:

1. Explain its purpose before writing the code.
2. Explain the proposed architecture.
3. Explain the Rust concepts involved.
4. Write simple and readable code.
5. Explain every important line, keyword and function.
6. Explain ownership, borrowing and lifetimes wherever relevant.
7. Explain stack and heap memory usage.
8. Explain the underlying filesystem and operating system behavior.
9. Explain time and space complexity.
10. Explain why particular data structures were selected.
11. Explain alternative approaches and their disadvantages.
12. Provide commands to build and test the implementation.
13. Explain expected outputs and possible errors.
14. Provide a small independent coding exercise.
15. Provide relevant interview questions.

Wait for confirmation before proceeding to the next major phase.

The developer should be able to explain why every major component exists, how it works and what limitations it has.

Avoid unnecessary code generation, complex generic abstractions, excessive traits, unnecessary macros and premature optimization.

## 24. Project completion criteria

The project is considered complete when:

- All ten core commands work correctly.
- Files can be staged, committed and retrieved.
- Previous versions are preserved.
- Identical objects are deduplicated.
- Branches can be created and switched safely.
- Modified, staged and untracked files are detected.
- Text differences can be displayed.
- Automated tests pass.
- Baseline and optimized performance have been measured.
- Architecture and design decisions are documented.
- The developer can independently explain and modify the codebase.

The final objective is a small, reliable, technically meaningful Rust systems project rather than a complete replacement for Git.
