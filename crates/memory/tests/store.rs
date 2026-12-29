use memory::{Disk, Memory, PretendDisk, Round, Rule, mirror};

const DAY: i64 = 24 * 3_600_000;

fn save(memory: &mut Memory<PretendDisk>, now: i64, files: &[(&str, &[u8])], gone: &[&str]) {
    let mut round = Round::new(now);
    for path in gone {
        round.gone(memory, path);
    }
    for (path, bytes) in files {
        round.saved(memory, path, now, &mut &bytes[..]).unwrap();
    }
    round.finish(memory).unwrap();
}

fn new() -> Memory<PretendDisk> {
    Memory::open(PretendDisk::default()).unwrap()
}

/// Bytes that cannot be compressed.
fn noise(len: usize, mut state: u64) -> Vec<u8> {
    (0..len)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state as u8
        })
        .collect()
}

#[test]
fn keeps_every_version() {
    let mut memory = new();
    save(&mut memory, 1, &[("a", b"one")], &[]);
    save(&mut memory, 2, &[("a", b"two")], &[]);
    save(&mut memory, 3, &[("a", b"two")], &[]);
    let memory = Memory::open(memory.into_disk()).unwrap();
    let versions = memory.versions("a");
    assert_eq!(versions.len(), 2, "the same content is not a new version");
    assert_eq!(memory.bytes("a", versions[0].id).unwrap(), b"two");
    assert_eq!(memory.bytes("a", versions[1].id).unwrap(), b"one");
}

#[test]
fn an_empty_file_is_a_version_too() {
    let mut memory = new();
    save(&mut memory, 1, &[("a", b"text")], &[]);
    save(&mut memory, 2, &[("a", b"")], &[]);
    let versions = memory.versions("a");
    assert_eq!(versions[0].size, Some(0));
    assert_eq!(memory.bytes("a", versions[0].id).unwrap(), b"");
}

#[test]
fn a_small_change_in_a_large_file_needs_little_room() {
    let mut memory = new();
    let mut film = noise(8 << 20, 7);
    save(&mut memory, 1, &[("film", &film)], &[]);
    let before = memory.size();
    film.splice(1000..1000, *b"a few bytes at the beginning");
    save(&mut memory, 2, &[("film", &film)], &[]);
    let more = memory.size() - before;
    assert!(more < 700_000, "{more} bytes for a change of 28");
    let last = &memory.versions("film")[0];
    assert!(memory.bytes("film", last.id).unwrap() == film);
}

#[test]
fn a_file_larger_than_one_part_comes_back() {
    let mut memory = new();
    let film = noise(150 << 20, 9);
    save(&mut memory, 1, &[("film", &film)], &[]);
    let memory = Memory::open(memory.into_disk()).unwrap();
    let last = &memory.versions("film")[0];
    assert!(memory.bytes("film", last.id).unwrap() == film);
}

#[test]
fn follows_a_file_that_was_moved() {
    let mut memory = new();
    save(&mut memory, 1, &[("old", b"one")], &[]);
    save(&mut memory, 2, &[("old", b"two")], &[]);
    save(&mut memory, 3, &[("new", b"two")], &["old"]);
    save(
        &mut memory,
        4,
        &[("new", b"three"), ("old", b"another")],
        &[],
    );
    let seen: Vec<_> = (memory.versions("new").iter())
        .map(|one| memory.bytes(&one.path, one.id).unwrap())
        .collect();
    assert_eq!(seen, [&b"three"[..], b"two", b"two", b"one"]);
    let old = memory.versions("old");
    assert_eq!(old[1].to.as_deref(), Some("new"));
    // A move is one line in the list of changes, not two.
    let times: Vec<_> = memory
        .recent(u64::MAX, 9)
        .iter()
        .map(|one| one.time)
        .collect();
    assert_eq!(times, [4, 4, 3, 2, 1]);
}

#[test]
fn shows_a_folder_as_it_was() {
    let mut memory = new();
    save(
        &mut memory,
        10,
        &[(r"D:\a\1", b"1"), (r"D:\a\2", b"2"), (r"D:\ab", b"-")],
        &[],
    );
    save(&mut memory, 20, &[(r"D:\a\1", b"changed")], &[r"D:\a\2"]);
    let paths = |time| -> Vec<_> {
        let all = memory.at(r"D:\a\", time);
        all.into_iter().map(|one| one.path).collect()
    };
    assert_eq!(paths(5), [""; 0]);
    assert_eq!(paths(10), [r"D:\a\1", r"D:\a\2"]);
    assert_eq!(paths(30), [r"D:\a\1"]);
}

#[test]
fn old_versions_get_fewer_and_the_last_one_stays() {
    let mut memory = new();
    let quarter = DAY / 96;
    for i in 0..960 {
        save(
            &mut memory,
            i * quarter,
            &[("a", format!("{i}").as_bytes())],
            &[],
        );
    }
    let rule = Rule {
        all: 1,
        hourly: 5,
        gone: 365,
    };
    let now = 960 * quarter;
    while memory.tidy(now, &rule).unwrap() != memory::Tidied::default() {}
    // 95 of the last day, 24 for each of four days, and one for each of five days before.
    assert_eq!(memory.versions("a").len(), 95 + 4 * 24 + 5);
    let files = memory.disk().list().unwrap().len();
    assert!(files < 40, "{files} files for 960 rounds");
    let memory = Memory::open(memory.into_disk()).unwrap();
    assert_eq!(memory.versions("a").len(), 95 + 4 * 24 + 5);
    assert_eq!(
        memory.bytes("a", memory.versions("a")[0].id).unwrap(),
        b"959"
    );
    assert!(memory.damaged().is_empty());
}

#[test]
fn a_deleted_file_can_be_found_for_a_year() {
    let mut memory = new();
    let text = noise(5000, 3);
    save(&mut memory, 0, &[("a", &text), ("b", b"b")], &[]);
    save(&mut memory, DAY, &[], &["a"]);
    memory.tidy(300 * DAY, &Rule::default()).unwrap();
    assert_eq!(memory.versions("a").len(), 2);
    let before = memory.size();
    while memory.tidy(400 * DAY, &Rule::default()).unwrap() != memory::Tidied::default() {}
    assert!(memory.versions("a").is_empty());
    assert!(memory.size() < before - 4500, "its room is free again");
    assert_eq!(memory.versions("b").len(), 1);
}

#[test]
fn warns_when_a_program_destroys_everything_and_keeps_what_was_before() {
    let mut memory = new();
    let names: Vec<String> = (0..100).map(|i| format!("photo {i}")).collect();
    let all: Vec<(&str, &[u8])> = names
        .iter()
        .map(|one| (one.as_str(), one.as_bytes()))
        .collect();
    save(&mut memory, 0, &all, &[]);
    assert!(
        memory.open_alarms().is_empty(),
        "the first look is not an alarm"
    );
    let locked: Vec<(&str, &[u8])> = names.iter().map(|one| (one.as_str(), &b"??"[..])).collect();
    save(&mut memory, 1000, &locked, &[]);
    save(&mut memory, 2000, &[("photo 1", b"???")], &[]);
    let alarms = memory.open_alarms();
    assert_eq!((alarms.len(), alarms[0].2), (1, 100));
    let rule = Rule {
        all: 0,
        hourly: 0,
        gone: 0,
    };
    memory.tidy(400 * DAY, &rule).unwrap();
    let mut memory = Memory::open(memory.into_disk()).unwrap();
    assert_eq!(memory.at("", 999).len(), 100);
    memory.calm(400 * DAY, alarms[0].0).unwrap();
    memory.tidy(400 * DAY, &rule).unwrap();
    assert_eq!(memory.at("", 999).len(), 0);
    let memory = Memory::open(memory.into_disk()).unwrap();
    assert!(memory.open_alarms().is_empty());
}

#[test]
fn notices_a_program_that_destroys_slowly() {
    let mut memory = new();
    let names: Vec<String> = (0..3000).map(|i| format!("{i:04}")).collect();
    let all: Vec<(&str, &[u8])> = (names.iter())
        .map(|one| (one.as_str(), one.as_bytes()))
        .collect();
    save(&mut memory, 0, &all, &[]);
    for (i, some) in all.chunks(60).enumerate() {
        let locked: Vec<(&str, &[u8])> = some.iter().map(|one| (one.0, &b"??"[..])).collect();
        save(&mut memory, 5000 + i as i64 * 1000, &locked, &[]);
    }
    let alarms = memory.open_alarms();
    assert_eq!(alarms.len(), 1);
    assert_eq!(
        (alarms[0].1, alarms[0].2),
        (5000, 3000),
        "all files from the first second on"
    );
    assert_eq!(memory.at("", alarms[0].1 - 1).len(), 3000);
}

#[test]
fn moving_many_files_is_not_an_alarm() {
    let mut memory = new();
    let names: Vec<String> = (0..100).map(|i| format!("{i}")).collect();
    let moved: Vec<String> = (0..100).map(|i| format!("new {i}")).collect();
    let pair = |to: &[String]| -> Vec<(String, Vec<u8>)> {
        (to.iter().zip(&names))
            .map(|(to, one)| (to.clone(), one.clone().into_bytes()))
            .collect()
    };
    let (old, new) = (pair(&names), pair(&moved));
    let view = |all: &[(String, Vec<u8>)]| all.to_vec();
    for (now, files, gone) in [(1, view(&old), vec![]), (2, view(&new), names.clone())] {
        let files: Vec<(&str, &[u8])> = files.iter().map(|(a, b)| (a.as_str(), &b[..])).collect();
        let gone: Vec<&str> = gone.iter().map(String::as_str).collect();
        save(&mut memory, now, &files, &gone);
    }
    assert!(memory.open_alarms().is_empty());
}

#[test]
fn finds_a_damaged_disk_and_heals_it_from_the_second_place() {
    let mut memory = new();
    let (one, two) = (noise(3000, 5), noise(3000, 6));
    save(&mut memory, 1, &[("one", &one)], &[]);
    save(&mut memory, 2, &[("two", &two)], &[]);
    let mut first = memory.into_disk();
    let mut second = PretendDisk::default();
    assert_eq!(mirror(&mut first, &mut second, &[]).unwrap().copied, 2);
    let name = first.list().unwrap().remove(0);
    for at in [100, 3050] {
        let mut hurt = first.clone();
        assert!(hurt.damage(&name, at));
        let mut memory = Memory::open(hurt).unwrap();
        assert_eq!(memory.check(0, u64::MAX), None);
        assert_eq!(memory.damaged(), std::slice::from_ref(&name));
        let last = memory.versions("two")[0].id;
        assert_eq!(
            memory.bytes("two", last).unwrap(),
            two,
            "the others are fine"
        );
        let bad = memory.damaged().to_vec();
        let mut hurt = memory.into_disk();
        assert_eq!(mirror(&mut hurt, &mut second, &bad).unwrap().healed, 1);
        let memory = Memory::open(hurt).unwrap();
        let last = memory.versions("one")[0].id;
        assert_eq!(memory.bytes("one", last).unwrap(), one);
    }
}

#[test]
fn a_damaged_file_never_reaches_the_second_place() {
    let mut memory = new();
    save(&mut memory, 1, &[("one", &noise(3000, 5))], &[]);
    let mut first = memory.into_disk();
    let name = first.list().unwrap().remove(0);
    first.damage(&name, 100);
    let mut second = PretendDisk::default();
    mirror(&mut first, &mut second, &[]).unwrap();
    assert!(second.list().unwrap().is_empty());
}

#[test]
fn counts_on_while_it_copies_to_the_second_place() {
    let mut memory = new();
    let names: Vec<String> = (0..60).map(|i| format!("{i:02}")).collect();
    let all: Vec<(&str, &[u8])> = (names.iter())
        .map(|one| (one.as_str(), one.as_bytes()))
        .collect();
    save(&mut memory, 0, &all, &[]);
    let mut second = PretendDisk::default();
    for (i, some) in all.chunks(10).enumerate() {
        let locked: Vec<(&str, &[u8])> = some.iter().map(|one| (one.0, &b"??"[..])).collect();
        save(&mut memory, 5000 + i as i64 * 1000, &locked, &[]);
        let (same, done) = memory.copy_to(&mut second);
        done.unwrap();
        memory = same.unwrap();
    }
    assert_eq!(memory.open_alarms().len(), 1);
}

#[test]
fn never_mixes_two_memories() {
    let mut disks = [b"one", b"two"].map(|text| {
        let mut memory = new();
        save(&mut memory, 1, &[("a", text)], &[]);
        memory.into_disk()
    });
    let [first, second] = &mut disks;
    assert!(mirror(first, second, &[]).is_err());
}

#[test]
fn saves_a_damaged_piece_again() {
    let mut memory = new();
    let text = noise(3000, 5);
    save(&mut memory, 1, &[("one", &text)], &[]);
    let mut disk = memory.into_disk();
    let name = disk.list().unwrap().remove(0);
    disk.damage(&name, 100);
    let mut memory = Memory::open(disk).unwrap();
    memory.check(0, u64::MAX);
    save(&mut memory, 2, &[("copy", &text)], &[]);
    let last = memory.versions("copy")[0].id;
    assert_eq!(memory.bytes("copy", last).unwrap(), text);
}

#[test]
fn says_if_a_file_of_the_store_is_missing() {
    let mut memory = new();
    for now in 1..4 {
        save(&mut memory, now, &[("a", &[now as u8])], &[]);
    }
    let mut disk = memory.into_disk();
    let name = disk.list().unwrap().remove(1);
    disk.remove(&name).unwrap();
    let memory = Memory::open(disk).unwrap();
    assert_eq!(memory.damaged(), ["00000002-00000002 is missing"]);
    assert_eq!(memory.versions("a").len(), 2);
}
