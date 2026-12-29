use crate::settings::Settings;
use std::fs::{self, Metadata};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// The end of files that this program writes next to others, for a moment.
pub const OURS: &str = ".memory-draft";

/// Milliseconds since 1970, when a file was written.
pub fn modified(data: &Metadata) -> i64 {
    let time = data.modified().ok();
    let since = time.and_then(|time| time.duration_since(UNIX_EPOCH).ok());
    since.map_or(0, |since| since.as_millis() as i64)
}

/// Is this file only in the cloud? Reading it would load it, and that may cost money.
#[cfg(windows)]
fn is_away(data: &Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const OFFLINE: u32 = 0x1000;
    const RECALL_ON_OPEN: u32 = 0x4_0000;
    const RECALL_ON_DATA_ACCESS: u32 = 0x40_0000;
    data.file_attributes() & (OFFLINE | RECALL_ON_OPEN | RECALL_ON_DATA_ACCESS) != 0
}
#[cfg(not(windows))]
fn is_away(_: &Metadata) -> bool {
    false
}

/// Files that programs write for themselves, while they work.
fn is_noise(name: &str) -> bool {
    let name = name.to_lowercase();
    let ends = [".tmp", ".crdownload", ".part", ".partial", ".lock", OURS];
    name.starts_with("~$")
        || ends.iter().any(|end| name.ends_with(end))
        || ["thumbs.db", "desktop.ini", "ntuser.dat"].contains(&name.as_str())
}

/// Which files are kept.
#[derive(Clone)]
pub struct Choice {
    pub folders: Vec<PathBuf>,
    pub skip: Vec<String>,
    /// Places of the memory. It must not keep itself.
    pub places: Vec<PathBuf>,
    pub largest: u64,
}

impl Choice {
    pub fn of(settings: &Settings) -> Self {
        let places = settings.place.iter().chain(&settings.second);
        Self {
            folders: settings.folders.iter().map(PathBuf::from).collect(),
            skip: settings.skip.iter().map(|one| one.to_lowercase()).collect(),
            places: places.map(PathBuf::from).collect(),
            largest: settings.largest,
        }
    }

    /// The chosen folder that this path is in.
    pub fn root(&self, path: &Path) -> Option<&Path> {
        let found = self.folders.iter().find(|one| path.starts_with(one));
        found.map(PathBuf::as_path)
    }

    /// Is this path wanted, as far as its name says it?
    pub fn wants(&self, path: &Path) -> bool {
        let Some(rest) = self
            .root(path)
            .and_then(|root| path.strip_prefix(root).ok())
        else {
            return false;
        };
        let skipped = rest.iter().any(|part| {
            let part = part.to_string_lossy().to_lowercase();
            self.skip.contains(&part)
        });
        let name = path.file_name().map(|name| name.to_string_lossy());
        let ours = self.places.iter().any(|place| path.starts_with(place));
        !skipped && !ours && !name.is_some_and(|name| is_noise(&name))
    }

    /// Is this file wanted, as far as its size and place say it?
    pub fn takes(&self, data: &Metadata) -> bool {
        data.is_file() && data.len() <= self.largest && !is_away(data)
    }

    /// All files in a folder that are wanted, and folders that could not be opened.
    pub fn walk(&self, start: &Path) -> (Vec<(PathBuf, Metadata)>, Vec<PathBuf>) {
        let (mut files, mut closed) = (Vec::new(), Vec::new());
        let mut open = vec![start.to_owned()];
        while let Some(folder) = open.pop() {
            let Ok(entries) = fs::read_dir(&folder) else {
                closed.push(folder);
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                // This is the entry itself and not what a link leads to, so there are no circles.
                let Ok(data) = entry.metadata() else { continue };
                if data.is_symlink() || !self.wants(&path) {
                    continue;
                }
                if data.is_dir() {
                    open.push(path);
                } else if self.takes(&data) {
                    files.push((path, data));
                }
            }
        }
        (files, closed)
    }
}
