use criterion::{Criterion, Throughput, criterion_group, criterion_main};
use rayon::prelude::*;
use rev::objects::{self, Kind};
use std::{
    fs,
    hint::black_box,
    io::{BufReader, Read},
};
use tempfile::tempdir;

fn hashing(c: &mut Criterion) {
    let dir = tempdir().unwrap();
    let path = dir.path().join("payload");
    let mut group = c.benchmark_group("large blob");
    for mb in [10, 100] {
        let size = mb * 1024 * 1024;
        fs::write(&path, vec![b'x'; size]).unwrap();
        group.throughput(Throughput::Bytes(size as u64));
        group.bench_function(format!("whole-{mb}MiB"), |b| {
            b.iter(|| {
                let data = fs::read(&path).unwrap();
                black_box(objects::store(None, Kind::Blob, size as u64, &data[..]).unwrap())
            })
        });
        group.bench_function(format!("stream-{mb}MiB"), |b| {
            b.iter(|| black_box(objects::hash_file(None, &path).unwrap()))
        });
    }
    group.finish();
    let mut group = c.benchmark_group("small blobs");
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(std::thread::available_parallelism().unwrap().get().min(8))
        .build()
        .unwrap();
    let paths: Vec<_> = (0..10_000)
        .map(|i| {
            let path = dir.path().join(i.to_string());
            fs::write(&path, vec![i as u8; 1024]).unwrap();
            path
        })
        .collect();
    for count in [100, 1000, 10000] {
        group.throughput(Throughput::Elements(count as u64));
        let files = &paths[..count];
        group.bench_function(format!("serial-{count}"), |b| {
            b.iter(|| {
                files.iter().for_each(|p| {
                    black_box(objects::hash_file(None, p).unwrap());
                })
            })
        });
        group.bench_function(format!("parallel-{count}"), |b| {
            b.iter(|| {
                pool.install(|| {
                    files.par_iter().for_each(|p| {
                        black_box(objects::hash_file(None, p).unwrap());
                    })
                })
            })
        });
    }
    group.finish();
    let mut group = c.benchmark_group("buffering");
    let path = &paths[0];
    for buffered in [false, true] {
        group.bench_function(if buffered { "buffered" } else { "direct" }, |b| {
            b.iter(|| {
                let file = fs::File::open(path).unwrap();
                let mut reader: Box<dyn Read> = if buffered {
                    Box::new(BufReader::new(file))
                } else {
                    Box::new(file)
                };
                let mut piece = [0; 16];
                while reader.read(&mut piece).unwrap() != 0 {
                    black_box(piece);
                }
            })
        });
    }
}
criterion_group!(benches, hashing);
criterion_main!(benches);
