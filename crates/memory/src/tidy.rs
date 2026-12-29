use crate::disk::{Disk, put};
use crate::event::{Event, What};
use crate::pack::{Draft, Range, read_list, read_piece};
use crate::pieces::{Hash, unhex};
use crate::rule::Rule;
use crate::store::{Memory, Pack, is_damage};
use serde::Serialize;
use std::collections::HashSet;
use std::io;

/// So many files next to each other become one.
const JOIN: usize = 16;
const LARGEST: u64 = 128 << 20;
/// A file is written again if less than this share of it is needed.
const NEEDED: f64 = 0.6;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Tidied {
    pub forgotten: usize,
    pub joined: usize,
}

/// How often the rounds in a file were joined already.
fn level(range: Range) -> u32 {
    (range.last - range.first + 1).ilog(JOIN as u64)
}

impl<D: Disk> Memory<D> {
    /// Forgets versions that the rule does not need, and joins small files of the store. It does
    /// only a part of the work at a time, and is called again until there is nothing to do.
    pub fn tidy(&mut self, now: i64, rule: &Rule) -> io::Result<Tidied> {
        let mut tidied = Tidied::default();
        let alarms: Vec<i64> = (self.open_alarms().iter())
            .map(|(_, since, _)| *since)
            .collect();
        let ids: Vec<u64> = (self.files.values())
            .flat_map(|all| rule.to_forget(all, now, &alarms))
            .collect();
        if !ids.is_empty() {
            tidied.forgotten = ids.len();
            let old: HashSet<u64> = ids.iter().copied().collect();
            // This has to be safe first. Only after it, pieces may go.
            self.note(now, What::Forget { ids })?;
            self.drop_events(&old);
        }
        let needed = self.needed();
        if let Some((from, count)) = self.to_join(&needed) {
            match self.join(from, count, &needed) {
                Ok(()) => tidied.joined = count,
                // The old files stay as they are. Perhaps a second place can heal them.
                Err(error) if is_damage(&error) => {
                    for i in from..from + count {
                        self.look_at(i);
                    }
                }
                Err(error) => return Err(error),
            }
        }
        Ok(tidied)
    }

    fn needed(&self) -> HashSet<Hash> {
        (self.files.values().flatten())
            .filter_map(|one| match &one.what {
                What::Saved { pieces, .. } => Some(pieces),
                _ => None,
            })
            .flatten()
            .filter_map(|text| unhex(text))
            .collect()
    }

    /// Files that should become one: the first of them, and how many.
    fn to_join(&self, needed: &HashSet<Hash>) -> Option<(usize, usize)> {
        let good = |i: usize| !self.packs[i].damaged;
        for from in 0..self.packs.len().saturating_sub(JOIN - 1) {
            let some = &self.packs[from..from + JOIN];
            let same = |one: &[Pack]| {
                let follow = one[0].range.last + 1 == one[1].range.first;
                follow && level(one[0].range) == level(one[1].range)
            };
            let small = some.iter().map(|one| one.size).sum::<u64>() < LARGEST;
            if small && some.windows(2).all(same) && (from..from + JOIN).all(good) {
                return Some((from, JOIN));
            }
        }
        (0..self.packs.len()).filter(|&i| good(i)).find_map(|i| {
            let pack = &self.packs[i];
            let used: u64 = (pack.pieces.iter())
                .filter(|(hash, _)| needed.contains(hash))
                .map(|(_, place)| u64::from(place.stored))
                .sum();
            let all: u64 = (pack.pieces.iter())
                .map(|(_, place)| u64::from(place.stored))
                .sum();
            ((used as f64) < all as f64 * NEEDED).then_some((i, 1))
        })
    }

    fn join(&mut self, from: usize, count: usize, needed: &HashSet<Hash>) -> io::Result<()> {
        let old = &self.packs[from..from + count];
        let inside: HashSet<u64> = old.iter().flat_map(|one| one.events.clone()).collect();
        let (mut draft, mut events, mut taken) = (Draft::default(), Vec::new(), HashSet::new());
        for pack in old {
            for (hash, place) in &pack.pieces {
                if needed.contains(hash) && taken.insert(*hash) {
                    let (stored, _) = read_piece(&self.disk, &pack.name, hash, *place)?;
                    draft.add_stored(*hash, &stored, place.raw);
                }
            }
            events.extend(read_list(&self.disk, &pack.name)?.events);
        }
        events.retain(|one| !self.forgotten.contains(&one.id));
        // "Forget 7" is needed as long as 7 is still written somewhere else.
        let elsewhere: HashSet<u64> = (self.packs.iter())
            .flat_map(|pack| &pack.events)
            .filter(|id| self.forgotten.contains(id) && !inside.contains(id))
            .copied()
            .collect();
        events.retain_mut(|one: &mut Event| match &mut one.what {
            What::Forget { ids } => {
                ids.retain(|id| elsewhere.contains(id));
                !ids.is_empty()
            }
            _ => true,
        });
        let one = count == 1;
        let range = Range {
            first: old[0].range.first,
            last: old[count - 1].range.last,
            turn: if one { old[0].range.turn + 1 } else { 0 },
        };
        let names: Vec<String> = old.iter().map(|one| one.name.clone()).collect();
        let pieces = draft.pieces.clone();
        let bytes = draft.finish(&events)?;
        put(&mut self.disk, &range.name(), &bytes)?;
        // From here on, the new file stands for the old ones, whether they are removed or not.
        for name in names {
            self.disk.remove(&name)?;
        }
        for one in &events {
            if self.notes.contains_key(&one.id) {
                self.notes.insert(one.id, one.clone());
            }
        }
        let rest = self.packs.split_off(from + count);
        self.packs.truncate(from);
        self.keep(
            range,
            range.name(),
            pieces,
            &events,
            bytes.len() as u64,
            false,
        );
        self.packs.extend(rest);
        self.places.clear();
        for (i, pack) in self.packs.iter().enumerate() {
            for (hash, place) in &pack.pieces {
                self.places.insert(*hash, (i, *place));
            }
        }
        Ok(())
    }

    /// Compares pieces with their fingerprints, beginning at a number, until so many bytes are
    /// read. Gives the number to go on with, or `None` at the end. [`Memory::damaged`] has the rest.
    pub fn check(&mut self, from: usize, bytes: u64) -> Option<usize> {
        let mut read = 0;
        for i in from..self.packs.len() {
            if read > bytes {
                return Some(i);
            }
            read += self.packs[i].size;
            self.look_at(i);
        }
        None
    }

    fn look_at(&mut self, i: usize) {
        let pack = &self.packs[i];
        if pack.damaged {
            return;
        }
        let bad: Vec<Hash> = (pack.pieces.iter())
            .filter(|(hash, place)| read_piece(&self.disk, &pack.name, hash, *place).is_err())
            .map(|(hash, _)| *hash)
            .collect();
        if bad.is_empty() && read_list(&self.disk, &pack.name).is_ok() {
            return;
        }
        // If a file with the same piece is saved again, the piece is written again.
        for hash in bad {
            self.places.remove(&hash);
        }
        let pack = &mut self.packs[i];
        pack.damaged = true;
        self.damaged.push(pack.name.clone());
    }
}
