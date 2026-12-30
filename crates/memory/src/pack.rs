use crate::disk::Disk;
use crate::event::Event;
use crate::pieces::{Hash, hash_of, hex, unhex};
use miniz_oxide::deflate::compress_to_vec;
use miniz_oxide::inflate::decompress_to_vec_with_limit;
use serde::{Deserialize, Serialize};
use std::io::{self, ErrorKind};

/// A file of the store:
///
/// | Bytes | What |
/// | --- | --- |
/// | 8 | `FILEMEM1` |
/// | any | pieces, each of them as it is, or compressed with deflate if that is shorter |
/// | any | the list as JSON, compressed |
/// | 8 | where the list begins |
/// | 8 | its length |
/// | 32 | BLAKE3 of the list as it is here |
/// | 8 | `FILEMEM1` |
const MARK: &[u8; 8] = b"FILEMEM1";
const END: usize = 56;
const LIST_LIMIT: usize = 1 << 30;

pub fn bad(why: &str) -> io::Error {
    io::Error::new(ErrorKind::InvalidData, why)
}

/// Where a piece is in its file.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub from: u64,
    pub stored: u32,
    pub raw: u32,
}

/// Which rounds are in a file. It is also its name. Files are joined later, and then the wide one
/// stands for all that are inside of its range.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Range {
    pub first: u64,
    pub last: u64,
    /// How often this range was written.
    pub turn: u32,
}

impl Range {
    pub fn name(&self) -> String {
        let Self { first, last, turn } = self;
        format!("{first:08}-{last:08}.{turn}.fmem")
    }

    pub fn of(name: &str) -> Option<Self> {
        let mut parts = name.strip_suffix(".fmem")?.split(['-', '.']);
        let range = Self {
            first: parts.next()?.parse().ok()?,
            last: parts.next()?.parse().ok()?,
            turn: parts.next()?.parse().ok()?,
        };
        (range.first <= range.last && range.name() == name).then_some(range)
    }

    pub fn stands_for(&self, other: &Self) -> bool {
        let inside = self.first <= other.first && other.last <= self.last;
        inside && (self.last - self.first, self.turn) > (other.last - other.first, other.turn)
    }
}

#[derive(Serialize, Deserialize)]
struct List {
    /// Fingerprint, where it begins, its length here, and its real length.
    pieces: Vec<(String, u64, u32, u32)>,
    events: Vec<Event>,
}

/// A file that is not finished.
pub struct Draft {
    bytes: Vec<u8>,
    pub pieces: Vec<(Hash, Place)>,
}

impl Default for Draft {
    fn default() -> Self {
        Self {
            bytes: MARK.to_vec(),
            pieces: Vec::new(),
        }
    }
}

impl Draft {
    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    pub fn add(&mut self, hash: Hash, raw: &[u8]) {
        // Photos and films are compressed already. A look at the beginning saves the work. Level 4
        // needs twice as long for 6% less, see docs/adr/0002.
        let sample = &raw[..raw.len().min(4096)];
        let small = (compress_to_vec(sample, 1).len() * 20 < sample.len() * 19)
            .then(|| compress_to_vec(raw, 1))
            .filter(|small| small.len() < raw.len());
        self.add_stored(hash, small.as_deref().unwrap_or(raw), raw.len() as u32);
    }

    /// A piece in the form that it has in another file.
    pub fn add_stored(&mut self, hash: Hash, stored: &[u8], raw: u32) {
        let place = Place {
            from: self.bytes.len() as u64,
            stored: stored.len() as u32,
            raw,
        };
        self.pieces.push((hash, place));
        self.bytes.extend_from_slice(stored);
    }

    pub fn finish(mut self, events: &[Event]) -> io::Result<Vec<u8>> {
        let list = List {
            pieces: (self.pieces.iter())
                .map(|(hash, place)| (hex(hash), place.from, place.stored, place.raw))
                .collect(),
            events: events.to_vec(),
        };
        let list = compress_to_vec(&serde_json::to_vec(&list)?, 6);
        let from = self.bytes.len() as u64;
        self.bytes.extend_from_slice(&list);
        self.bytes.extend_from_slice(&from.to_le_bytes());
        self.bytes
            .extend_from_slice(&(list.len() as u64).to_le_bytes());
        self.bytes.extend_from_slice(&hash_of(&list));
        self.bytes.extend_from_slice(MARK);
        Ok(self.bytes)
    }
}

pub struct Listed {
    pub pieces: Vec<(Hash, Place)>,
    pub events: Vec<Event>,
    pub size: u64,
}

/// Reads the list at the end of a file. The pieces are not looked at.
pub fn read_list(disk: &impl Disk, name: &str) -> io::Result<Listed> {
    let size = disk.size(name)?;
    let start = size
        .checked_sub(END as u64)
        .ok_or_else(|| bad("too short"))?;
    let end = disk.read(name, start, END)?;
    let number = |at: usize| u64::from_le_bytes(end[at..at + 8].try_into().expect("8 bytes"));
    let (from, len) = (number(0), number(8));
    if &end[48..] != MARK || from.checked_add(len) != Some(start) {
        return Err(bad("no end mark"));
    }
    let list = disk.read(name, from, len as usize)?;
    if hash_of(&list) != end[16..48] {
        return Err(bad("the list is damaged"));
    }
    let list = decompress_to_vec_with_limit(&list, LIST_LIMIT).map_err(|_| bad("not a list"))?;
    let list: List = serde_json::from_slice(&list)?;
    let pieces = (list.pieces.into_iter())
        .map(|(hash, from, stored, raw)| {
            let hash = unhex(&hash).ok_or_else(|| bad("not a fingerprint"))?;
            Ok((hash, Place { from, stored, raw }))
        })
        .collect::<io::Result<_>>()?;
    Ok(Listed {
        pieces,
        events: list.events,
        size,
    })
}

/// Reads a piece and compares it with its fingerprint. Gives it as it is stored, and as it was.
pub fn read_piece(
    disk: &impl Disk,
    name: &str,
    hash: &Hash,
    place: Place,
) -> io::Result<(Vec<u8>, Option<Vec<u8>>)> {
    let stored = disk.read(name, place.from, place.stored as usize)?;
    let raw = if place.stored == place.raw {
        None
    } else {
        let raw = decompress_to_vec_with_limit(&stored, place.raw as usize);
        Some(raw.map_err(|_| bad("a piece is damaged"))?)
    };
    if hash_of(raw.as_deref().unwrap_or(&stored)) != *hash {
        return Err(bad("a piece is damaged"));
    }
    Ok((stored, raw))
}
