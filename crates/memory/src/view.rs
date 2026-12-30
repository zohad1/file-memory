use crate::change::{self, Change, compare};
use crate::disk::Disk;
use crate::store::{Memory, Version};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io;

/// Bytes. Larger files are only compared by their size.
const LARGEST: u64 = 48 << 20;
const FOUND: usize = 60;

/// Something in a folder, as it was at a time.
#[derive(Serialize)]
struct Entry {
    name: String,
    /// Files in it, if it is a folder.
    files: usize,
    bytes: u64,
    /// The version, if it is a file.
    version: Option<Version>,
}

fn text<'a>(ask: &'a Value, name: &str) -> &'a str {
    ask[name].as_str().unwrap_or_default()
}

impl<D: Disk> Memory<D> {
    /// Answers a question of the pages. They are the same for the program and the website.
    /// `None` if the question is about something else.
    pub fn answer(&self, name: &str, ask: &Value) -> Option<io::Result<Value>> {
        Some(match name {
            "recent" => {
                let before = ask["before"].as_u64().unwrap_or(u64::MAX);
                Ok(json!(self.recent(before, 60)))
            }
            "find" => Ok(json!(self.find(text(ask, "text")))),
            "file" => Ok(json!(self.versions(text(ask, "path")))),
            "text" => self.text(ask),
            "change" => self.change(ask).map(|change| json!(change)),
            "folder" => {
                let time = ask["time"].as_i64().unwrap_or(i64::MAX);
                Ok(json!(self.folder(text(ask, "start"), time)))
            }
            _ => return None,
        })
    }

    /// Files with these letters in their name, those that changed last first.
    fn find(&self, text: &str) -> Vec<Version> {
        let words: Vec<String> = text.split_whitespace().map(str::to_lowercase).collect();
        if words.is_empty() {
            return Vec::new();
        }
        let mut found: Vec<Version> = (self.paths())
            .filter(|path| {
                let path = path.to_lowercase();
                words.iter().all(|word| path.contains(word.as_str()))
            })
            .filter_map(|path| self.versions(path).into_iter().next())
            .filter(|one| one.to.is_none())
            .collect();
        found.sort_by_key(|one| std::cmp::Reverse(one.id));
        found.truncate(FOUND);
        found
    }

    fn text(&self, ask: &Value) -> io::Result<Value> {
        let (path, id) = (text(ask, "path"), ask["id"].as_u64().unwrap_or(0));
        let versions = self.versions(path);
        let one = versions.iter().find(|one| one.id == id);
        let size = one
            .and_then(|one| one.size)
            .ok_or(io::ErrorKind::NotFound)?;
        if size > LARGEST {
            return Ok(Value::Null);
        }
        Ok(json!(change::text(path, &self.bytes(path, id)?)))
    }

    /// Compares a version with the one before it, or with another one of the same file.
    fn change(&self, ask: &Value) -> io::Result<Value> {
        let versions = self.versions(text(ask, "path"));
        let at = |id: u64| versions.iter().position(|one| one.id == id);
        let new = (ask["id"].as_u64().and_then(at)).ok_or(io::ErrorKind::NotFound)?;
        let old = match ask["with"].as_u64().and_then(at) {
            Some(with) => Some(with),
            None => (new + 1..versions.len()).find(|&i| versions[i].size.is_some()),
        };
        let new = &versions[new];
        let old = old.map(|i| &versions[i]);
        let change = match (old, old.and_then(|one| one.size), new.size) {
            (Some(old), Some(a), Some(b)) if a.max(b) <= LARGEST => {
                let (a, b) = (
                    self.bytes(&old.path, old.id)?,
                    self.bytes(&new.path, new.id)?,
                );
                Some(compare(&new.path, &a, &b))
            }
            (Some(_), Some(_), Some(_)) => Some(Change::Other),
            _ => None,
        };
        let mut change = json!({ "old": old, "new": new, "change": change });
        if ask["short"].as_bool() == Some(true)
            && let Some(all) = change["change"].as_object_mut()
        {
            all.remove("lines");
            all.remove("cells");
        }
        Ok(change)
    }

    fn folder(&self, start: &str, time: i64) -> Vec<Entry> {
        let mut folders: BTreeMap<String, (usize, u64)> = BTreeMap::new();
        let mut files = Vec::new();
        for version in self.at(start, time) {
            let bytes = version.size.unwrap_or(0);
            let rest = &version.path[start.len()..];
            if let Some(end) = rest.find(['\\', '/']) {
                let sum = folders.entry(rest[..end].to_owned()).or_default();
                sum.0 += 1;
                sum.1 += bytes;
            } else {
                files.push(Entry {
                    name: rest.to_owned(),
                    files: 0,
                    bytes,
                    version: Some(version),
                });
            }
        }
        let folders = folders.into_iter().map(|(name, (files, bytes))| Entry {
            name,
            files,
            bytes,
            version: None,
        });
        folders.chain(files).collect()
    }
}
