//! The real program, killed while it works, again and again.
#![cfg(windows)]

use file_memory::folder::Folder;
use file_memory::settings::Settings;
use memory::{Disk, Memory, PretendDisk};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::thread::sleep;
use std::time::{Duration, Instant};

#[test]
fn a_kill_at_any_moment_loses_no_copy() {
    let kills: u64 = std::env::var("KILLS").map_or(12, |text| text.parse().unwrap());
    let home = std::env::temp_dir().join(format!("file-memory-kill-{}", std::process::id()));
    let _ = fs::remove_dir_all(&home);
    let mine = home.join("mine");
    fs::create_dir_all(&mine).unwrap();
    let settings = Settings {
        folders: vec![mine.display().to_string()],
        place: Some(home.join("memory").display().to_string()),
        ..Settings::default()
    };
    settings.write(&home).unwrap();

    let start = || {
        let mut command = Command::new(env!("CARGO_BIN_EXE_file-memory"));
        command.arg("--hidden").arg("--home").arg(&home);
        command.spawn().unwrap()
    };
    // Every version that was in the memory at one time has to be there at all later times.
    let mut before: BTreeMap<u64, Vec<u8>> = BTreeMap::new();
    let mut inside = 0;
    for turn in 0..kills {
        let mut program = start();
        for i in 0..30 {
            let text = format!("file {i}, turn {turn} ").repeat(2000 + i * 300);
            fs::write(mine.join(format!("{i}.txt")), text).unwrap();
        }
        let store = home.join("memory");
        if turn % 2 == 0 {
            // The first look comes at once, and later changes after a short time of quiet.
            sleep(Duration::from_millis(60 + turn * 397 % 2300));
        } else {
            // In the middle of writing a file of the store.
            let clock = Instant::now();
            while drafts(&store) == 0 && clock.elapsed().as_secs() < 3 {}
        }
        program.kill().unwrap();
        program.wait().unwrap();

        inside += usize::from(drafts(&store) > 0);
        let memory = Memory::open(Folder::open(&store).unwrap()).unwrap();
        assert!(memory.damaged().is_empty(), "{:?}", memory.damaged());
        let mut now = BTreeMap::new();
        for path in memory.paths() {
            for version in memory.versions(path) {
                now.insert(version.id, memory.bytes(path, version.id).unwrap());
            }
        }
        for (id, bytes) in &before {
            assert!(now.get(id) == Some(bytes), "turn {turn}: copy {id} is lost");
        }
        before = now;
    }
    // In the end, it catches up.
    let mut program = start();
    let clock = Instant::now();
    loop {
        sleep(Duration::from_millis(500));
        let memory = Memory::open(copy(&home));
        let good = memory.is_ok_and(|memory| {
            (0..30).all(|i| {
                let path = mine.join(format!("{i}.txt"));
                let name = path.display().to_string();
                let last = memory.versions(&name).into_iter().next();
                last.is_some_and(|one| memory.bytes(&name, one.id).ok() == fs::read(&path).ok())
            })
        });
        if good {
            break;
        }
        assert!(clock.elapsed().as_secs() < 60, "it does not catch up");
    }
    program.kill().unwrap();
    program.wait().unwrap();
    println!(
        "{kills} kills, {inside} in the middle of a file, {} copies, none lost",
        before.len()
    );
    fs::remove_dir_all(home).unwrap();
}

/// Files of the store that are not finished.
fn drafts(store: &Path) -> usize {
    let is_draft = |one: &fs::DirEntry| one.path().extension().is_none_or(|end| end != "fmem");
    fs::read_dir(store).map_or(0, |all| all.flatten().filter(is_draft).count())
}

/// Opening a store removes drafts, so a store in use is copied before.
fn copy(home: &Path) -> PretendDisk {
    let mut disk = PretendDisk::default();
    for file in fs::read_dir(home.join("memory")).unwrap().flatten() {
        let name = file.file_name().into_string().unwrap();
        if name.ends_with(".fmem")
            && let Ok(bytes) = fs::read(file.path())
        {
            disk.write(&name, &bytes).unwrap();
            disk.flush(&name).unwrap();
        }
    }
    disk
}
