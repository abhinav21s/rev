# Benchmarks and Linux profiling

## Measured configuration

Ubuntu 24.04.3 LTS on WSL2, kernel 6.6.87.2-microsoft-standard-WSL2, x86-64, Intel Core i5-12450H, 12 logical CPUs visible to the guest. The Linux toolchain was rustc 1.89.0. Inputs and the Cargo release build were on the guest filesystem under `/tmp`. Criterion 0.8.2 used quick mode. The table gives the central estimates from one run. Other work on the host and the guest page cache affected timing, particularly for the 100 MiB workload. These are local measurements with short sampling windows.

| Workload | Baseline | Comparison |
|---|---:|---:|
| Hash 10 MiB | Whole file 26.42 ms (379 MiB/s) | Stream 12.61 ms (793 MiB/s) |
| Hash 100 MiB | Whole file 431.91 ms (232 MiB/s) | Stream 228.01 ms (439 MiB/s) |
| Hash 100 files | Serial 0.580 ms | Parallel 0.727 ms |
| Hash 1,000 files | Serial 14.22 ms | Parallel 1.872 ms |
| Hash 10,000 files | Serial 70.84 ms | Parallel 10.65 ms |
| Read 1 KiB in 16-byte requests | Direct 23.70 µs | Buffered 3.424 µs |
| Store a 10 MiB blob | First write 32.81 ms | Identical repeat 42.90 ms |

Large hashing inputs contain repeated `x` bytes. Both paths compute exactly the same typed SHA-1. The whole-file path first reads the file into a heap vector. The streaming path processes 32 KiB at a time. The small files each contain 1,024 copies of a byte derived from the file number. Both serial and parallel cases hash the same paths without compression. The benchmark reuses a pool capped at eight threads. Staging also compresses and persists data and constructs a pool per large add. Its 256-file threshold is a heuristic between the observed small-file workloads.

The compression fixture contains 10 MiB of repeated `A` bytes. A repeat verifies the existing object and still compresses a temporary copy. Both timed storage cases include cleanup of their temporary repositories. These results characterize compressible generated inputs. Source archives, photos and encrypted data can behave quite differently.

## Process and storage measurements

Separate process runs on a 100 MiB zero-filled file returned the same blob ID, `36406a1eee032e80a284d3ed9f5176bba67be064`.

| Hashing mode | Elapsed | Peak RSS | CPU reported by GNU time |
|---|---:|---:|---:|
| Whole file | 0.64 s | 104,320 KiB | 105% |
| Stream | 0.13 s | 2,176 KiB | 104% |

On a separate 1 MiB file, the direct 16-byte reader recorded 65,549 read-family calls in Linux `/proc/self/io` (`syscr`), versus 141 with an 8 KiB `BufReader`. The counters include process startup. The buffered experiment isolates small requests. The production file hasher already issues large reads directly.

Writing the 100 MiB zero blob twice left one object of 101,882 logical bytes and 200 allocated 512-byte blocks. Its compressed size was about 0.0972% of the 104,857,600-byte payload. Directory metadata and temporary writes are excluded.

## Reproduce

Run on a WSL Linux path such as `~/src/rev`. Use a fresh temporary directory for the datasets.

```sh
cargo test --locked
cargo build --release --locked --example profile --bin rev
cargo bench --locked --bench hashing -- --quick
cargo bench --locked --bench storage -- --quick
# For longer Criterion sampling, run cargo bench --locked.
bin="$PWD/target/release/rev"
probe="$PWD/target/release/examples/profile"
work=$(mktemp -d)
cd "$work"
dd if=/dev/zero of=large bs=1M count=100 status=none
head -c 1048576 large > small
/usr/bin/time -v "$probe" whole large
/usr/bin/time -v "$probe" stream large
"$probe" direct small
"$probe" buffered small
"$bin" init
"$bin" hash-object -w large
"$bin" hash-object -w large
find .rev/objects -type f -printf '%p %s bytes %b blocks\n'
```

## Interpreting Linux traces

When installed, `strace -c "$bin" add large` summarizes calls, and `strace -f -e trace=%file,read,write,close,mmap,fsync "$bin" add large` follows worker threads. The recorded counts above came from procfs. The following are operations to look for when tracing a particular build.

| System call or family | What to inspect |
|---|---|
| openat, close | Opening working files, metadata and temporary objects, then releasing descriptors. |
| stat, newfstatat, statx | Type and size checks during discovery, traversal and validation. |
| read, write | Transfers between userspace and kernel buffers. Buffering changes call sizes and frequency. |
| rename, renameat, link, unlink | Installing metadata, publishing objects without clobbering, removing temporary names, and moving checkout backups. The exact primitive depends on the library and filesystem. |
| mmap | Loader mappings and allocator activity can appear even though rev streams file contents through reads. |
| fsync | An explicit durability barrier for file data or directory entries. rev has no full crash-durability protocol. |

For longer workloads, `pidstat -rdu -p PID 1` reports process memory, CPU and I/O. `htop` gives a live view. `heaptrack "$bin" add .` can attribute heap allocations, and `perf stat "$bin" add .` can collect supported counters. WSL kernel configuration, profiler versions, permissions, and virtualized hardware affect counter availability. Host-mounted paths under `/mnt/c` have different filesystem overhead. Keep the dataset, cache conditions, build profile and filesystem consistent when comparing runs.
