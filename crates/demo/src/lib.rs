//! The memory of files in a web page, on a disk that is only pretended. The page and this crate
//! give each other bytes: a question as JSON, and an answer that begins with its length and kind.

use memory::{Memory, PretendDisk, Round};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::io::{self, ErrorKind};

const JSON: u8 = 0;
const ERROR: u8 = 1;
const BYTES: u8 = 2;

pub struct Demo {
    memory: Option<Memory<PretendDisk>>,
    /// Goes on with each power cut, so that no two of them are the same.
    dice: u64,
}

impl Default for Demo {
    fn default() -> Self {
        Self {
            memory: Memory::open(PretendDisk::default()).ok(),
            dice: 0x9e37_79b9,
        }
    }
}

/// Puts the files of the page into a round.
fn fill(memory: &mut Memory<PretendDisk>, ask: &Value, now: i64) -> io::Result<Round> {
    let mut round = Round::new(now);
    for file in ask["files"].as_array().into_iter().flatten() {
        let path = file["path"].as_str().ok_or(ErrorKind::InvalidInput)?;
        let text = file["text"].as_str().ok_or(ErrorKind::InvalidInput)?;
        round.saved(memory, path, now, &mut text.as_bytes())?;
    }
    for path in ask["gone"].as_array().into_iter().flatten() {
        round.gone(memory, path.as_str().ok_or(ErrorKind::InvalidInput)?);
    }
    Ok(round)
}

impl Demo {
    fn next(&mut self) -> f64 {
        self.dice ^= self.dice << 13;
        self.dice ^= self.dice >> 7;
        self.dice ^= self.dice << 17;
        (self.dice >> 11) as f64 / (1_u64 << 53) as f64
    }

    fn memory(&mut self) -> io::Result<&mut Memory<PretendDisk>> {
        let memory = self.memory.as_mut();
        memory.ok_or(io::Error::other("The memory is not open."))
    }

    fn state(&mut self) -> io::Result<Value> {
        let memory = self.memory()?;
        let (versions, files) = memory.count();
        let alarms: Vec<Value> = (memory.open_alarms().into_iter())
            .map(|(id, since, files)| json!({ "id": id, "since": since, "files": files }))
            .collect();
        Ok(json!({
            "files": files,
            "versions": versions,
            "bytes": memory.size(),
            "damaged": memory.damaged(),
            "alarms": alarms,
        }))
    }

    /// Saves, and the power goes off in the middle of it.
    fn cut(&mut self, ask: &Value, now: i64) -> io::Result<Value> {
        let mut memory = self.memory.take().ok_or(ErrorKind::NotFound)?;
        let before = memory.count().0;
        // Such a small round is four steps: write, flush, rename, flush.
        let step = (self.next() * 4.0) as u32;
        let mut disk = memory.into_disk();
        disk.steps_left = Some(step);
        memory = Memory::open(disk)?;
        let finished = fill(&mut memory, ask, now)
            .and_then(|round| round.finish(&mut memory))
            .is_ok();
        let disk = memory.into_disk().after_power_cut(&mut || self.next());
        let memory = self.memory.insert(Memory::open(disk)?);
        // Reading everything again shows that nothing is lost.
        let mut read = 0;
        for path in memory.paths().map(str::to_owned).collect::<Vec<_>>() {
            for version in memory.versions(&path) {
                if version.size.is_some() {
                    memory.bytes(&path, version.id)?;
                    read += 1;
                }
            }
        }
        let after = memory.count().0;
        Ok(json!({
            "step": step,
            "finished": finished,
            "before": before,
            "after": after,
            "read": read,
        }))
    }

    pub fn answer(&mut self, name: &str, ask: &Value) -> io::Result<(u8, Vec<u8>)> {
        let now = ask["now"].as_i64().unwrap_or(0);
        let value = match name {
            "begin" => {
                *self = Self::default();
                Value::Null
            }
            "state" => self.state()?,
            "save" => {
                let memory = self.memory()?;
                let done = fill(memory, ask, now)?.finish(memory)?;
                json!({ "alarm": done.alarm })
            }
            "cut" => self.cut(ask, now)?,
            "calm" => {
                let alarm = ask["alarm"].as_u64().unwrap_or(0);
                self.memory()?.calm(now, alarm)?;
                Value::Null
            }
            "copy" => {
                let (path, id) = (ask["path"].as_str(), ask["id"].as_u64());
                let (path, id) = path.zip(id).ok_or(ErrorKind::NotFound)?;
                return Ok((BYTES, self.memory()?.bytes(path, id)?));
            }
            _ => {
                let answer = self.memory()?.answer(name, ask);
                answer.ok_or(io::Error::other("There is no such question."))??
            }
        };
        Ok((JSON, value.to_string().into_bytes()))
    }
}

thread_local! {
    static DEMO: RefCell<Demo> = RefCell::default();
}

fn give(kind: u8, bytes: &[u8]) -> *mut u8 {
    let mut all = Vec::with_capacity(bytes.len() + 5);
    all.extend((bytes.len() as u32).to_le_bytes());
    all.push(kind);
    all.extend(bytes);
    Box::into_raw(all.into_boxed_slice()).cast()
}

/// Room for a question of the page.
#[unsafe(no_mangle)]
pub extern "C" fn room(len: usize) -> *mut u8 {
    Box::into_raw(vec![0_u8; len].into_boxed_slice()).cast()
}

/// Gives room back.
///
/// # Safety
/// `at` and `len` have to be from [`room`] or from an answer, and may be given back only once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn give_back(at: *mut u8, len: usize) {
    // SAFETY: the page gives back what it got, as said above.
    drop(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(at, len)) });
}

/// Answers a question that lies in a room, and gives the room back.
///
/// # Safety
/// `at` and `len` have to be from [`room`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn answer(at: *mut u8, len: usize) -> *mut u8 {
    // SAFETY: as said above.
    let ask = unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(at, len)) };
    let ask: Value = serde_json::from_slice(&ask).unwrap_or_default();
    let name = ask["name"].as_str().unwrap_or_default();
    match DEMO.with_borrow_mut(|demo| demo.answer(name, &ask["ask"])) {
        Ok((kind, bytes)) => give(kind, &bytes),
        Err(error) => give(ERROR, error.to_string().as_bytes()),
    }
}
