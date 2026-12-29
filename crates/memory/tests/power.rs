//! Cuts the power at random moments, and looks at what is left.

use memory::{Memory, PretendDisk, Round, Rule, mirror};
use std::collections::BTreeMap;

/// Random numbers, and the contents that were made with them.
struct Dice(u64, Vec<Vec<u8>>);
impl Dice {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
    fn below(&mut self, end: usize) -> usize {
        (self.next() * end as f64) as usize
    }
    fn bytes(&mut self) -> Vec<u8> {
        // Sometimes an old content comes back. Then its piece is in another file than its event.
        if self.1.len() > 12 && self.next() < 0.4 {
            let at = self.1.len() - 1 - self.below(12);
            return self.1[at].clone();
        }
        let len = 20 + self.below(200);
        let fresh = (0..len).map(|_| self.below(256) as u8).collect();
        self.1.push(fresh);
        self.1.last().expect("one was added").clone()
    }
}

const HOUR: i64 = 3_600_000;
type Files = BTreeMap<String, Vec<u8>>;

/// Changes files, saves each round and tidies up until the power is gone. Gives all rounds that
/// were finished, and the one that was not.
fn live(
    disk: PretendDisk,
    dice: &mut Dice,
    now: &mut i64,
    files: &mut Files,
) -> (PretendDisk, Vec<(i64, Files)>, Files) {
    let mut done = Vec::new();
    let before = disk.clone();
    let Ok(mut memory) = Memory::open(disk) else {
        // The power went off again while it was still removing files of the last time.
        return (before, done, files.clone());
    };
    memory_is_whole(&memory);
    loop {
        *now += HOUR * (1 + dice.below(30) as i64);
        let mut round = Round::new(*now);
        let mut ok = true;
        for _ in 0..=dice.below(4) {
            let name = format!("C:\\{}", dice.below(8));
            if dice.next() < 0.2 && files.remove(&name).is_some() {
                round.gone(&memory, &name);
            } else {
                let bytes = dice.bytes();
                ok &= round
                    .saved(&mut memory, &name, *now, &mut &bytes[..])
                    .is_ok();
                files.insert(name, bytes);
            }
        }
        if !ok || round.finish(&mut memory).is_err() {
            break;
        }
        done.push((*now, files.clone()));
        if dice.next() < 0.5 && memory.tidy(*now, &RULE).is_err() {
            break;
        }
    }
    (memory.into_disk(), done, files.clone())
}

const RULE: Rule = Rule {
    all: 3,
    hourly: 5,
    gone: 20,
};

fn memory_is_whole(memory: &Memory<PretendDisk>) {
    assert!(memory.damaged().is_empty(), "{:?}", memory.damaged());
    for path in memory.paths() {
        for version in memory.versions(path) {
            if version.size.is_some() {
                memory
                    .bytes(&version.path, version.id)
                    .expect("each version in the list can be read");
            }
        }
    }
}

fn state(memory: &Memory<PretendDisk>, time: i64) -> Files {
    (memory.at("", time).iter())
        .map(|one| (one.path.clone(), memory.bytes(&one.path, one.id).unwrap()))
        .collect()
}

#[test]
fn a_power_cut_loses_no_finished_round() {
    let cuts = std::env::var("POWER_CUTS").map_or(1000, |text| text.parse().unwrap());
    let (mut rounds, mut joined) = (0, 0);
    for seed in 1..=cuts {
        let mut dice = Dice(seed * 0x9e37_79b9, Vec::new());
        let (mut disk, mut now, mut files) = (PretendDisk::default(), 0, Files::new());
        for _ in 0..3 {
            disk.steps_left = Some(1 + dice.below(400) as u32);
            let before = files.clone();
            let (after, done, unfinished) = live(disk, &mut dice, &mut now, &mut files);
            disk = after.after_power_cut(&mut || dice.next());
            let memory = Memory::open(disk.clone()).unwrap();
            memory_is_whole(&memory);
            rounds += done.len();
            joined += usize::from(memory.count().0 > 0 && disk.steps == 0);
            // What was there at the end, or what came with the round that was being written.
            let last = done.last().map_or(before, |(_, files)| files.clone());
            let found = state(&memory, i64::MAX);
            assert!(
                found == last || found == unfinished,
                "seed {seed}: the last finished round is not there"
            );
            // No version is old enough to be forgotten in the last three days.
            for (time, files) in &done {
                if *time > now - 3 * 24 * HOUR + 30 * HOUR {
                    assert!(&state(&memory, *time) == files, "seed {seed}, time {time}");
                }
            }
            files = found;
        }
    }
    assert!(joined > 0);
    println!(
        "{} power cuts, {rounds} finished rounds, none lost",
        cuts * 3
    );
}

#[test]
fn a_second_place_can_be_opened_after_a_power_cut() {
    for seed in 1..=500 {
        let mut dice = Dice(seed * 0x51_7cc1, Vec::new());
        let (mut now, mut files) = (0, Files::new());
        let (mut first, mut second) = (PretendDisk::default(), PretendDisk::default());
        for _ in 0..4 {
            first.steps_left = Some(20 + dice.below(300) as u32);
            let (after, ..) = live(first, &mut dice, &mut now, &mut files);
            first = after.after_power_cut(&mut || dice.next());
            files = state(&Memory::open(first.clone()).unwrap(), i64::MAX);
            second.steps_left = Some(dice.below(60) as u32);
            let _ = mirror(&mut first, &mut second, &[]);
            second = second.after_power_cut(&mut || dice.next());
            memory_is_whole(&Memory::open(second.clone()).unwrap());
        }
        second.steps_left = None;
        mirror(&mut first, &mut second, &[]).unwrap();
        let (one, two) = (Memory::open(first).unwrap(), Memory::open(second).unwrap());
        assert_eq!(state(&one, i64::MAX), state(&two, i64::MAX));
        assert_eq!(one.count(), two.count());
    }
}
