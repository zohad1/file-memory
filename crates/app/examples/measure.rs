//! How long the first look at a folder takes, and how much room the copies need.
//!
//!     cargo run --release -p file-memory --example measure -- "C:\some\folder"

use file_memory::folder::Folder;
use file_memory::walk::{Choice, modified};
use memory::{Memory, Round};
use std::fs::File;
use std::path::PathBuf;
use std::time::Instant;

fn main() {
    let start = PathBuf::from(std::env::args().nth(1).expect("the name of a folder"));
    let place = std::env::temp_dir().join("file-memory-measure");
    let _ = std::fs::remove_dir_all(&place);
    let settings = file_memory::settings::Settings::default();
    let mut choice = Choice::of(&settings);
    choice.folders = vec![start.clone()];

    let clock = Instant::now();
    let (files, _) = choice.walk(&start);
    let bytes: u64 = files.iter().map(|(_, data)| data.len()).sum();
    let walked = clock.elapsed();
    println!(
        "{} files, {:.1} MB, found in {walked:.2?}",
        files.len(),
        bytes as f64 / 1e6
    );

    let mut memory = Memory::open(Folder::open(&place).unwrap()).unwrap();
    let clock = Instant::now();
    let mut round = Round::new(1);
    for (path, data) in &files {
        if let (Some(name), Ok(mut file)) = (path.to_str(), File::open(path)) {
            let _ = round.saved(&mut memory, name, modified(data), &mut file);
        }
    }
    round.finish(&mut memory).unwrap();
    let took = clock.elapsed();
    let speed = bytes as f64 / 1e6 / took.as_secs_f64();
    println!(
        "saved in {took:.2?} ({speed:.0} MB/s), {:.1} MB in the memory",
        memory.size() as f64 / 1e6
    );

    let clock = Instant::now();
    let changed = files.iter().filter(|(path, data)| {
        let known = path.to_str().and_then(|name| memory.known(name));
        known != Some((data.len(), modified(data)))
    });
    println!(
        "{} are different, compared in {:.2?}",
        changed.count(),
        clock.elapsed()
    );

    // One small change in the largest file.
    let (path, _) = files.iter().max_by_key(|(_, data)| data.len()).unwrap();
    let mut content = std::fs::read(path).unwrap();
    let middle = content.len() / 2;
    content.splice(middle..middle, *b"one more");
    let (before, clock) = (memory.size(), Instant::now());
    let mut round = Round::new(2);
    round
        .saved(
            &mut memory,
            path.to_str().unwrap(),
            2,
            &mut content.as_slice(),
        )
        .unwrap();
    round.finish(&mut memory).unwrap();
    println!(
        "8 bytes more in a file of {:.1} MB: {:.0} kB more in the memory, {:.2?}",
        content.len() as f64 / 1e6,
        (memory.size() - before) as f64 / 1e3,
        clock.elapsed(),
    );

    drop(memory);
    let clock = Instant::now();
    let memory = Memory::open(Folder::open(&place).unwrap()).unwrap();
    println!(
        "opened again in {:.2?}: {} files",
        clock.elapsed(),
        memory.count().1
    );
    std::fs::remove_dir_all(place).unwrap();
}
