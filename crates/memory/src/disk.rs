use std::collections::BTreeMap;
use std::io::{self, ErrorKind};

/// The place where a store is. All names are plain file names in one folder.
///
/// Nothing is safe before [`Disk::flush`]. A power cut may lose, cut short or keep whatever came
/// after it, in any order.
pub trait Disk {
    fn list(&self) -> io::Result<Vec<String>>;
    fn size(&self, name: &str) -> io::Result<u64>;
    fn read(&self, name: &str, from: u64, len: usize) -> io::Result<Vec<u8>>;
    /// Writes a new file, or replaces one.
    fn write(&mut self, name: &str, bytes: &[u8]) -> io::Result<()>;
    /// After this, the content of the file and its name survive a power cut.
    fn flush(&mut self, name: &str) -> io::Result<()>;
    fn rename(&mut self, from: &str, to: &str) -> io::Result<()>;
    fn remove(&mut self, name: &str) -> io::Result<()>;
}

/// Writes a file so that it is there completely or not at all.
pub(crate) fn put(disk: &mut impl Disk, name: &str, bytes: &[u8]) -> io::Result<()> {
    let draft = format!("{name}{DRAFT}");
    disk.write(&draft, bytes)?;
    disk.flush(&draft)?;
    disk.rename(&draft, name)?;
    disk.flush(name)
}
pub(crate) const DRAFT: &str = ".draft";

#[derive(Clone, Debug)]
enum Pending {
    Write(String, Vec<u8>),
    Rename(String, String),
    Remove(String),
}

/// A disk in memory that can lose its power at any step.
#[derive(Clone, Debug, Default)]
pub struct PretendDisk {
    safe: BTreeMap<String, Vec<u8>>,
    pending: Vec<Pending>,
    /// How many more steps the power stays on. `None` is forever.
    pub steps_left: Option<u32>,
    pub steps: u32,
}

impl PretendDisk {
    fn step(&mut self) -> io::Result<()> {
        self.steps += 1;
        match &mut self.steps_left {
            Some(0) => Err(io::Error::other("The power is gone.")),
            Some(left) => {
                *left -= 1;
                Ok(())
            }
            None => Ok(()),
        }
    }

    fn apply(files: &mut BTreeMap<String, Vec<u8>>, step: &Pending) {
        match step {
            Pending::Write(name, bytes) => {
                files.insert(name.clone(), bytes.clone());
            }
            Pending::Rename(from, to) => {
                if let Some(bytes) = files.remove(from) {
                    files.insert(to.clone(), bytes);
                }
            }
            Pending::Remove(name) => {
                files.remove(name);
            }
        }
    }

    /// What a program sees while the power is on.
    fn view(&self) -> BTreeMap<String, Vec<u8>> {
        let mut files = self.safe.clone();
        for step in &self.pending {
            Self::apply(&mut files, step);
        }
        files
    }

    fn file(&self, name: &str) -> io::Result<&[u8]> {
        let mut name = name;
        for step in self.pending.iter().rev() {
            match step {
                Pending::Write(one, bytes) if one == name => return Ok(bytes),
                Pending::Rename(from, to) if to == name => name = from,
                Pending::Rename(one, _) | Pending::Remove(one) if one == name => {
                    return Err(ErrorKind::NotFound.into());
                }
                _ => {}
            }
        }
        let file = self.safe.get(name).ok_or(ErrorKind::NotFound)?;
        Ok(file)
    }

    /// The disk after a power cut. `dice` gives numbers from 0 to 1.
    pub fn after_power_cut(&self, dice: &mut impl FnMut() -> f64) -> Self {
        let mut safe = self.safe.clone();
        for step in &self.pending {
            match (dice(), step) {
                (0.0..0.45, _) => Self::apply(&mut safe, step),
                (0.45..0.65, Pending::Write(name, bytes)) => {
                    let len = (dice() * bytes.len() as f64) as usize;
                    safe.insert(name.clone(), bytes[..len].to_vec());
                }
                // The length is right, but a part was never written.
                (0.65..0.8, Pending::Write(name, bytes)) => {
                    let mut bytes = bytes.clone();
                    let from = (dice() * bytes.len() as f64) as usize;
                    bytes[from..].fill(0);
                    safe.insert(name.clone(), bytes);
                }
                _ => {}
            }
        }
        Self {
            safe,
            ..Self::default()
        }
    }

    /// Turns one bit around, as an old disk does. False if there is no such place.
    pub fn damage(&mut self, name: &str, at: usize) -> bool {
        let byte = self.safe.get_mut(name).and_then(|file| file.get_mut(at));
        byte.map(|byte| *byte ^= 1).is_some()
    }

    pub fn bytes(&self) -> usize {
        self.view().values().map(Vec::len).sum()
    }
}

impl Disk for PretendDisk {
    fn list(&self) -> io::Result<Vec<String>> {
        Ok(self.view().into_keys().collect())
    }

    fn size(&self, name: &str) -> io::Result<u64> {
        self.file(name).map(|file| file.len() as u64)
    }

    fn read(&self, name: &str, from: u64, len: usize) -> io::Result<Vec<u8>> {
        let file = self.file(name)?;
        let from = from as usize;
        let part = file.get(from..from.saturating_add(len));
        part.map(<[u8]>::to_vec)
            .ok_or_else(|| ErrorKind::UnexpectedEof.into())
    }

    fn write(&mut self, name: &str, bytes: &[u8]) -> io::Result<()> {
        self.step()?;
        self.pending
            .push(Pending::Write(name.into(), bytes.to_vec()));
        Ok(())
    }

    /// Makes only the steps with this name safe, because Windows does not promise more.
    fn flush(&mut self, name: &str) -> io::Result<()> {
        self.step()?;
        let mut names = vec![name.to_owned()];
        // A renamed file had another name when it was written.
        for step in self.pending.iter().rev() {
            if let Pending::Rename(from, to) = step
                && names.contains(to)
            {
                names.push(from.clone());
            }
        }
        for step in std::mem::take(&mut self.pending) {
            let ours = match &step {
                Pending::Write(one, _) | Pending::Remove(one) | Pending::Rename(_, one) => {
                    names.contains(one)
                }
            };
            if ours {
                Self::apply(&mut self.safe, &step);
            } else {
                self.pending.push(step);
            }
        }
        Ok(())
    }

    fn rename(&mut self, from: &str, to: &str) -> io::Result<()> {
        self.step()?;
        self.file(from)?;
        self.pending.push(Pending::Rename(from.into(), to.into()));
        Ok(())
    }

    fn remove(&mut self, name: &str) -> io::Result<()> {
        self.step()?;
        self.pending.push(Pending::Remove(name.into()));
        Ok(())
    }
}
