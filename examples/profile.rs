use rev::objects::{self, Kind};
use std::{
    fs::{self, File},
    io::{BufReader, Read},
    path::Path,
};

// Run each mode in a fresh process so peak RSS belongs to one workload.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().collect();
    let [_, mode, file] = args.as_slice() else {
        return Err("usage: profile MODE FILE".into());
    };
    let path = Path::new(file);
    match mode.as_str() {
        "whole" => {
            let bytes = fs::read(path)?;
            println!(
                "{}",
                objects::store(None, Kind::Blob, bytes.len() as u64, &bytes[..])?
            );
        }
        "stream" => println!("{}", objects::hash_file(None, path)?.0),
        "direct" | "buffered" => {
            let file = File::open(path)?;
            let mut reader: Box<dyn Read> = if mode == "direct" {
                Box::new(file)
            } else {
                Box::new(BufReader::new(file))
            };
            let mut piece = [0; 16];
            let mut count = 0;
            loop {
                let n = reader.read(&mut piece)?;
                if n == 0 {
                    break;
                }
                count += n;
            }
            println!("{count} bytes");
            #[cfg(target_os = "linux")]
            for line in fs::read_to_string("/proc/self/io")?
                .lines()
                .filter(|s| s.starts_with("syscr:"))
            {
                println!("{line}");
            }
        }
        _ => return Err("expected whole, stream, direct, or buffered".into()),
    }
    Ok(())
}
