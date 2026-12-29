//! The Python script that needs nothing of this program.

use file_memory::folder::Folder;
use memory::{Memory, Round, Rule};
use std::fs;
use std::path::Path;
use std::process::Command;

fn python() -> Option<&'static str> {
    let works = |name: &&str| {
        let version = Command::new(name).arg("--version").output();
        version.is_ok_and(|done| done.status.success())
    };
    ["python3", "python"].into_iter().find(works)
}

#[test]
fn takes_everything_out_without_the_program() {
    let Some(python) = python() else {
        println!("There is no Python here, so this was not tested.");
        return;
    };
    let home = std::env::temp_dir().join(format!("file-memory-script-{}", std::process::id()));
    let _ = fs::remove_dir_all(&home);
    let store = home.join("memory");
    let mut memory = Memory::open(Folder::open(&store).unwrap()).unwrap();
    let day = 86_400_000;
    let large: Vec<u8> = (0..3_000_000_u32)
        .map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8)
        .collect();
    let mut save = |now: i64, files: &[(&str, &[u8])], gone: &[&str]| {
        let mut round = Round::new(now);
        for (path, bytes) in files {
            round.saved(&mut memory, path, now, &mut &**bytes).unwrap();
        }
        for path in gone {
            round.gone(&memory, path);
        }
        round.finish(&mut memory).unwrap();
    };
    save(
        day,
        &[
            ("C:\\a\\old.txt", b"one"),
            ("C:\\a\\خط.txt", "سلام".as_bytes()),
        ],
        &[],
    );
    save(
        3 * day,
        &[
            ("C:\\a\\old.txt", b"two"),
            ("C:\\large.bin", &large),
            ("C:\\empty", b""),
        ],
        &[],
    );
    for i in 0..40 {
        save(
            4 * day + i,
            &[("C:\\often.txt", format!("text {i}").as_bytes())],
            &[],
        );
    }
    save(5 * day, &[], &["C:\\a\\old.txt"]);
    // Joined files have to be readable, too.
    for _ in 0..20 {
        memory.tidy(6 * day, &Rule::default()).unwrap();
    }

    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/restore.py");
    let run = |target: &str, until: Option<&str>| {
        let mut command = Command::new(python);
        command
            .arg(&script)
            .arg(&store)
            .arg(home.join(target))
            .args(until);
        let done = command.output().unwrap();
        assert!(
            done.status.success(),
            "{}",
            String::from_utf8_lossy(&done.stderr)
        );
    };
    run("now", None);
    let now = home.join("now/C");
    assert_eq!(fs::read(now.join("large.bin")).unwrap(), large);
    assert_eq!(fs::read(now.join("a/خط.txt")).unwrap(), "سلام".as_bytes());
    assert_eq!(fs::read(now.join("often.txt")).unwrap(), b"text 39");
    assert_eq!(fs::read(now.join("empty")).unwrap(), b"");
    assert!(!now.join("a/old.txt").exists());
    run("then", Some("1970-01-02"));
    assert_eq!(fs::read(home.join("then/C/a/old.txt")).unwrap(), b"one");
    assert!(!home.join("then/C/large.bin").exists());
    fs::remove_dir_all(home).unwrap();
}
