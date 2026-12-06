use criterion::{BatchSize, Criterion, Throughput, criterion_group, criterion_main};
use rev::{
    objects::{self, Kind},
    repository::Repository,
};
use tempfile::tempdir;
fn storage(c: &mut Criterion) {
    let data = vec![b'A'; 10 * 1024 * 1024];
    let mut g = c.benchmark_group("object storage");
    g.throughput(Throughput::Bytes(data.len() as u64));
    for repeated in [false, true] {
        g.bench_function(if repeated { "duplicate" } else { "first write" }, |b| {
            b.iter_batched(
                || {
                    let dir = tempdir().unwrap();
                    let repo = Repository::init(dir.path()).unwrap();
                    if repeated {
                        objects::store(Some(&repo), Kind::Blob, data.len() as u64, &data[..])
                            .unwrap();
                    }
                    (dir, repo)
                },
                |(_dir, repo)| {
                    objects::store(Some(&repo), Kind::Blob, data.len() as u64, &data[..]).unwrap()
                },
                BatchSize::PerIteration,
            )
        });
    }
}
criterion_group!(benches, storage);
criterion_main!(benches);
