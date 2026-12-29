use crate::disk::{DRAFT, Disk, put};
use crate::event::{Event, What};
use crate::mirror::{Mirrored, mirror};
use crate::pack::{Draft, Listed, Place, Range, bad, read_list, read_piece};
use crate::pieces::{Hash, each_piece, hash_of, hex, unhex};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{self, Read, Write};

/// Bytes. A round with more than this is written in parts.
const PART: usize = 64 << 20;
/// Milliseconds. If in this time so many known files change or go, and they are such a share of
/// all, a program may be destroying them.
const ALARM_TIME: i64 = 10 * 60_000;
const ALARM_FILES: usize = 40;
const ALARM_SHARE: f64 = 0.25;
/// So many are always an alarm, however many files there are.
const ALARM_MANY: usize = 400;

pub(crate) struct Pack {
    pub range: Range,
    pub name: String,
    pub size: u64,
    pub pieces: Vec<(Hash, Place)>,
    /// Numbers of its events, with those that were forgotten later.
    pub events: Vec<u64>,
    /// It could not be read. It is never touched again.
    pub damaged: bool,
}

/// Is something wrong with the content, and not with reaching it?
pub(crate) fn is_damage(error: &io::Error) -> bool {
    use io::ErrorKind::{InvalidData, UnexpectedEof};
    matches!(error.kind(), InvalidData | UnexpectedEof)
}

/// One version of a file, for looking at it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Version {
    pub id: u64,
    pub time: i64,
    pub path: String,
    /// `None` if the file was deleted or moved away.
    pub size: Option<u64>,
    pub from: Option<String>,
    pub to: Option<String>,
}

impl Version {
    fn of(event: &Event) -> Option<Self> {
        let (size, from, to) = match &event.what {
            What::Saved { size, from, .. } => (Some(*size), from.clone(), None),
            What::Gone { to } => (None, None, to.clone()),
            _ => return None,
        };
        Some(Self {
            id: event.id,
            time: event.time,
            path: event.path.clone(),
            size,
            from,
            to,
        })
    }
}

/// All versions of all files.
pub struct Memory<D> {
    pub(crate) disk: D,
    pub(crate) packs: Vec<Pack>,
    /// Which pack has a piece, and where.
    pub(crate) places: HashMap<Hash, (usize, Place)>,
    /// Events of each path, the oldest first.
    pub(crate) files: BTreeMap<String, Vec<Event>>,
    /// Alarms, calms and forgetting.
    pub(crate) notes: BTreeMap<u64, Event>,
    pub(crate) forgotten: HashSet<u64>,
    pub(crate) next: u64,
    pub(crate) event: u64,
    /// Files of the store that are missing or cannot be read.
    pub(crate) damaged: Vec<String>,
    /// When known files changed or went lately, and how many.
    hurt: Vec<(i64, usize)>,
}

impl<D: Disk> Memory<D> {
    /// Opens a store, or begins one in an empty place.
    pub fn open(mut disk: D) -> io::Result<Self> {
        let mut found: Vec<(Range, String, Option<Listed>)> = Vec::new();
        for name in disk.list()? {
            if name.ends_with(DRAFT) {
                // The power went off here. The round was never finished, so nobody relied on it.
                disk.remove(&name)?;
            } else if let Some(range) = Range::of(&name) {
                let list = match read_list(&disk, &name) {
                    Ok(list) => Some(list),
                    Err(error) if is_damage(&error) => None,
                    Err(error) => return Err(error),
                };
                found.push((range, name, list));
            }
        }
        let good: Vec<Range> = (found.iter())
            .filter(|(.., list)| list.is_some())
            .map(|(range, ..)| *range)
            .collect();
        // Files that were joined to a larger one, just before the power went off.
        let old: Vec<String> = (found.iter())
            .filter(|(range, ..)| good.iter().any(|one| one.stands_for(range)))
            .map(|(_, name, _)| name.clone())
            .collect();
        found.retain(|(_, name, _)| !old.contains(name));
        for name in old {
            disk.remove(&name)?;
        }
        found.sort_by_key(|(range, ..)| *range);

        let mut memory = Self {
            disk,
            packs: Vec::new(),
            places: HashMap::new(),
            files: BTreeMap::new(),
            notes: BTreeMap::new(),
            forgotten: HashSet::new(),
            next: 1,
            event: 1,
            damaged: Vec::new(),
            hurt: Vec::new(),
        };
        let mut events = Vec::new();
        for (range, name, list) in found {
            if range.first > memory.next {
                let last = range.first - 1;
                memory
                    .damaged
                    .push(format!("{:08}-{last:08} is missing", memory.next));
            }
            memory.next = memory.next.max(range.last + 1);
            if list.is_none() {
                memory.damaged.push(name.clone());
            }
            let list = list.map_or((Vec::new(), Vec::new(), 0, true), |list| {
                (list.pieces, list.events, list.size, false)
            });
            memory.keep(range, name, list.0, &list.1, list.2, list.3);
            events.extend(list.1);
        }
        for event in events {
            memory.learn(event);
        }
        let old = std::mem::take(&mut memory.forgotten);
        memory.drop_events(&old);
        memory.forgotten = old;
        Ok(memory)
    }

    /// Makes a second place equal to this one, and heals this one from it.
    /// The first result is the memory itself. The second one says how the copying went.
    pub fn copy_to(mut self, second: &mut impl Disk) -> (io::Result<Self>, io::Result<Mirrored>) {
        let done = mirror(&mut self.disk, second, &self.damaged);
        let healed = match &done {
            Ok(done) => done.healed > 0,
            Err(_) => !self.damaged.is_empty(),
        };
        if !healed {
            return (Ok(self), done);
        }
        // What was just healed has to be read again. The count for alarms goes on.
        let hurt = self.hurt;
        (Self::open(self.disk).map(|new| Self { hurt, ..new }), done)
    }

    pub(crate) fn keep(
        &mut self,
        range: Range,
        name: String,
        pieces: Vec<(Hash, Place)>,
        events: &[Event],
        size: u64,
        damaged: bool,
    ) {
        for (hash, place) in &pieces {
            self.places.insert(*hash, (self.packs.len(), *place));
        }
        self.packs.push(Pack {
            range,
            name,
            size,
            pieces,
            events: events.iter().map(|one| one.id).collect(),
            damaged,
        });
    }

    fn learn(&mut self, event: Event) {
        self.event = self.event.max(event.id + 1);
        match &event.what {
            What::Saved { .. } | What::Gone { .. } => {
                self.files
                    .entry(event.path.clone())
                    .or_default()
                    .push(event);
            }
            What::Forget { ids } => {
                self.forgotten.extend(ids);
                self.notes.insert(event.id, event);
            }
            What::Alarm { .. } | What::Calm { .. } => {
                self.notes.insert(event.id, event);
            }
        }
    }

    pub(crate) fn drop_events(&mut self, old: &HashSet<u64>) {
        self.files.retain(|_, events| {
            events.retain(|one| !old.contains(&one.id));
            !events.is_empty()
        });
    }

    /// Writes one file of the store. After this, what is in it is safe.
    fn write(&mut self, draft: Draft, events: Vec<Event>) -> io::Result<()> {
        let range = Range {
            first: self.next,
            last: self.next,
            turn: 0,
        };
        let pieces = draft.pieces.clone();
        let bytes = draft.finish(&events)?;
        let name = range.name();
        put(&mut self.disk, &name, &bytes)?;
        self.next += 1;
        self.keep(range, name, pieces, &events, bytes.len() as u64, false);
        for event in events {
            self.learn(event);
        }
        Ok(())
    }

    /// Writes something that is not about one file.
    pub(crate) fn note(&mut self, now: i64, what: What) -> io::Result<()> {
        let event = Event {
            id: self.event,
            time: now,
            path: String::new(),
            what,
        };
        self.write(Draft::default(), vec![event])
    }

    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.files.keys().map(String::as_str)
    }

    /// Size and time of a file as it was seen last, if it is still there.
    pub fn known(&self, path: &str) -> Option<(u64, i64)> {
        match self.files.get(path)?.last()?.what {
            What::Saved { size, modified, .. } => Some((size, modified)),
            _ => None,
        }
    }

    /// All versions of a file, the newest first, also those under the names that it had before.
    pub fn versions(&self, path: &str) -> Vec<Version> {
        let mut all: Vec<Version> = Vec::new();
        let (mut path, mut until) = (path, u64::MAX);
        loop {
            let events = self.files.get(path).map_or(&[][..], Vec::as_slice);
            let before = all.len();
            let followed = until < u64::MAX;
            all.extend(
                (events.iter().rev())
                    .filter(|one| one.id < until)
                    .filter(|one| !followed || !matches!(one.what, What::Gone { to: Some(_) }))
                    .filter_map(Version::of),
            );
            // Where it was moved to this name, the older ones belong to another file.
            let moved = all[before..].iter().position(|one| one.from.is_some());
            let Some(at) = moved else { return all };
            all.truncate(before + at + 1);
            until = all[before + at].id;
            let from =
                (events.iter())
                    .find(|one| one.id == until)
                    .and_then(|one| match &one.what {
                        What::Saved { from, .. } => from.as_deref(),
                        _ => None,
                    });
            let Some(from) = from.filter(|from| self.files.contains_key(*from)) else {
                return all;
            };
            path = from;
        }
    }

    /// The last changes before a number, the newest first.
    pub fn recent(&self, before: u64, most: usize) -> Vec<Version> {
        let mut all: Vec<&Event> = (self.files.values().flatten())
            .filter(|one| one.id < before && !matches!(one.what, What::Gone { to: Some(_) }))
            .collect();
        all.sort_unstable_by_key(|one| std::cmp::Reverse(one.id));
        all.truncate(most);
        all.into_iter().filter_map(Version::of).collect()
    }

    /// The files whose path begins like this, as they were at a time.
    pub fn at(&self, start: &str, time: i64) -> Vec<Version> {
        (self.files.range(start.to_owned()..))
            .take_while(|(path, _)| path.starts_with(start))
            .filter_map(|(_, events)| events.iter().rev().find(|one| one.time <= time))
            .filter_map(Version::of)
            .filter(|one| one.size.is_some())
            .collect()
    }

    pub(crate) fn alarms(&self) -> impl Iterator<Item = &Event> {
        let calm: HashSet<u64> = (self.notes.values())
            .filter_map(|one| match one.what {
                What::Calm { alarm } => Some(alarm),
                _ => None,
            })
            .collect();
        (self.notes.values())
            .filter(move |one| matches!(one.what, What::Alarm { .. }) && !calm.contains(&one.id))
    }

    /// Alarms that nobody has looked at: number, when it began, and how many files it was about.
    pub fn open_alarms(&self) -> Vec<(u64, i64, usize)> {
        let hurt = |since: i64| {
            let during = since..=since + ALARM_TIME;
            (self.files.values())
                .filter(|all| {
                    let before = all.partition_point(|one| one.time < since);
                    let was_there =
                        before > 0 && matches!(all[before - 1].what, What::Saved { .. });
                    was_there
                        && all
                            .get(before)
                            .is_some_and(|one| during.contains(&one.time))
                })
                .count()
        };
        (self.alarms())
            .filter_map(|one| match one.what {
                What::Alarm { since } => Some((one.id, since, hurt(since))),
                _ => None,
            })
            .collect()
    }

    /// Counts changed files. Gives the beginning of an alarm, if there is a new one.
    fn count_hurt(&mut self, now: i64, files: usize) -> Option<i64> {
        if files == 0 {
            return None;
        }
        self.hurt.retain(|(time, _)| now - time < ALARM_TIME);
        self.hurt.push((now, files));
        let sum: usize = self.hurt.iter().map(|(_, files)| files).sum();
        let share = (self.count().1 as f64 * ALARM_SHARE) as usize;
        let since = self.hurt[0].0;
        let known = self.alarms().any(|one| now - one.time < ALARM_TIME);
        (!known && sum >= share.clamp(ALARM_FILES, ALARM_MANY)).then_some(since)
    }

    pub fn calm(&mut self, now: i64, alarm: u64) -> io::Result<()> {
        self.note(now, What::Calm { alarm })
    }

    fn event(&self, path: &str, id: u64) -> Option<&Event> {
        self.files.get(path)?.iter().find(|one| one.id == id)
    }

    pub(crate) fn piece(&self, hash: &Hash) -> io::Result<(Vec<u8>, Option<Vec<u8>>, u32)> {
        let (pack, place) = self
            .places
            .get(hash)
            .ok_or_else(|| bad("a piece is missing"))?;
        let (stored, raw) = read_piece(&self.disk, &self.packs[*pack].name, hash, *place)?;
        Ok((stored, raw, place.raw))
    }

    /// Writes a version somewhere. Each piece is compared with its fingerprint before.
    pub fn read(&self, path: &str, id: u64, to: &mut dyn Write) -> io::Result<()> {
        let Some(What::Saved { pieces, .. }) = self.event(path, id).map(|one| &one.what) else {
            return Err(io::ErrorKind::NotFound.into());
        };
        for text in pieces {
            let hash = unhex(text).ok_or_else(|| bad("not a fingerprint"))?;
            let (stored, raw, _) = self.piece(&hash)?;
            to.write_all(raw.as_deref().unwrap_or(&stored))?;
        }
        Ok(())
    }

    pub fn bytes(&self, path: &str, id: u64) -> io::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        self.read(path, id, &mut bytes)?;
        Ok(bytes)
    }

    /// Bytes of the whole store.
    pub fn size(&self) -> u64 {
        self.packs.iter().map(|pack| pack.size).sum()
    }

    /// How many copies there are, and how many files that are not deleted.
    pub fn count(&self) -> (usize, usize) {
        let saved = |one: &&Event| matches!(one.what, What::Saved { .. });
        let versions = self.files.values().flatten().filter(saved).count();
        let files = (self.files.values())
            .filter(|all| matches!(all.last().map(|one| &one.what), Some(What::Saved { .. })))
            .count();
        (versions, files)
    }

    pub fn damaged(&self) -> &[String] {
        &self.damaged
    }

    pub fn disk(&self) -> &D {
        &self.disk
    }

    pub fn into_disk(self) -> D {
        self.disk
    }
}

/// Changes that are written together.
///
/// Nothing of it is there before it is finished. In the meantime, the memory answers questions, but
/// it must not be tidied up, because the pieces of an open round look as if nobody needs them.
#[derive(Default)]
pub struct Round {
    now: i64,
    draft: Draft,
    fresh: HashSet<Hash>,
    /// The last thing that happened to each path.
    changes: BTreeMap<String, What>,
}

/// What a round has changed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Done {
    pub saved: usize,
    pub gone: usize,
    pub alarm: bool,
}

impl Round {
    /// `now` is in milliseconds since 1970.
    pub fn new(now: i64) -> Self {
        Self {
            now,
            ..Self::default()
        }
    }

    pub fn is_empty(&self) -> bool {
        self.changes.is_empty()
    }

    /// Is there a file in it that is gone?
    pub fn has_gone(&self) -> bool {
        let mut all = self.changes.values();
        all.any(|what| matches!(what, What::Gone { .. }))
    }

    /// Remembers a file. False if its content is the same as before.
    pub fn saved<D: Disk>(
        &mut self,
        memory: &mut Memory<D>,
        path: &str,
        modified: i64,
        file: &mut dyn Read,
    ) -> io::Result<bool> {
        let (mut size, mut pieces) = (0, Vec::new());
        each_piece(file, |piece| {
            let hash = hash_of(piece);
            size += piece.len() as u64;
            pieces.push(hex(&hash));
            if !memory.places.contains_key(&hash) && self.fresh.insert(hash) {
                self.draft.add(hash, piece);
                if self.draft.len() > PART {
                    // The pieces are safe from here on, but nothing refers to them yet.
                    let draft = std::mem::take(&mut self.draft);
                    memory.write(draft, Vec::new())?;
                    self.fresh.clear();
                }
            }
            Ok(())
        })?;
        let last = memory.files.get(path).and_then(|all| all.last());
        if let Some(What::Saved { pieces: old, .. }) = last.map(|one| &one.what)
            && *old == pieces
        {
            self.changes.remove(path);
            return Ok(false);
        }
        let what = What::Saved {
            size,
            modified,
            pieces,
            from: None,
        };
        self.changes.insert(path.to_owned(), what);
        Ok(true)
    }

    /// Takes a file out of the round again.
    pub fn leave(&mut self, path: &str) {
        self.changes.remove(path);
    }

    /// Remembers that a file is no longer there.
    pub fn gone<D: Disk>(&mut self, memory: &Memory<D>, path: &str) {
        self.changes.remove(path);
        if memory.known(path).is_some() {
            self.changes
                .insert(path.to_owned(), What::Gone { to: None });
        }
    }

    /// A file that is gone and one that is new with the same content are one file that was moved.
    fn find_moves<D: Disk>(&mut self, memory: &Memory<D>) {
        let mut gone: HashMap<&[String], Vec<&String>> = HashMap::new();
        for (path, what) in &self.changes {
            if let What::Gone { .. } = what
                && let Some(last) = memory.files.get(path).and_then(|all| all.last())
                && let What::Saved { pieces, .. } = &last.what
                && !pieces.is_empty()
            {
                gone.entry(pieces).or_default().push(path);
            }
        }
        let mut moves = Vec::new();
        for (path, what) in &self.changes {
            if let What::Saved { pieces, .. } = what
                && memory.known(path).is_none()
                && let Some(old) = gone.get_mut(pieces.as_slice()).and_then(Vec::pop)
            {
                moves.push((old.clone(), path.clone()));
            }
        }
        for (old, new) in moves {
            if let Some(What::Saved { from, .. }) = self.changes.get_mut(&new) {
                *from = Some(old.clone());
            }
            self.changes.insert(old, What::Gone { to: Some(new) });
        }
    }

    /// Writes the round. If this returns, all of it survives a power cut.
    pub fn finish<D: Disk>(mut self, memory: &mut Memory<D>) -> io::Result<Done> {
        self.find_moves(memory);
        let mut done = Done::default();
        let mut hurt = 0;
        for (path, what) in &self.changes {
            match what {
                What::Saved { from, .. } => {
                    done.saved += 1;
                    hurt += usize::from(from.is_none() && memory.known(path).is_some());
                }
                What::Gone { to } => {
                    done.gone += 1;
                    hurt += usize::from(to.is_none());
                }
                _ => {}
            }
        }
        if self.changes.is_empty() && self.draft.pieces.is_empty() {
            return Ok(done);
        }
        let alarm = memory.count_hurt(self.now, hurt);
        done.alarm = alarm.is_some();
        let mut changes: Vec<_> = self.changes.into_iter().collect();
        if let Some(since) = alarm {
            changes.push((String::new(), What::Alarm { since }));
        }
        let events = (memory.event..)
            .zip(changes)
            .map(|(id, (path, what))| Event {
                id,
                time: self.now,
                path,
                what,
            })
            .collect();
        memory.write(self.draft, events)?;
        Ok(done)
    }
}
