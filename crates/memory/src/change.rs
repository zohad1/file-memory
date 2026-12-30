use crate::office;
use serde::Serialize;
use similar::{ChangeTag, TextDiff};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// So long it looks for the shortest way from one text to the other. Then it takes what it has.
const LONGEST: Duration = Duration::from_millis(1500);
/// Bytes and lines. A larger text is only compared by its size.
const LARGEST: usize = 8 << 20;
/// Lines that did not change, around those that did.
const AROUND: usize = 2;
/// So many lines or cells are shown.
const MOST: usize = 400;
/// Bytes of a text that are shown.
const MOST_TEXT: usize = 200_000;

/// What is different between two versions of a file, in a form that people understand.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Change {
    Same,
    Text {
        /// "line", or "paragraph" in a document.
        unit: &'static str,
        changed: usize,
        added: usize,
        removed: usize,
        lines: Vec<Line>,
    },
    Cells {
        changed: usize,
        added: usize,
        removed: usize,
        cells: Vec<Cell>,
    },
    Picture,
    /// Nothing more is known than the sizes.
    Other,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Line {
    /// `same`, `old`, `new`, or `skip` where lines without a change are left out.
    pub is: &'static str,
    pub parts: Vec<Part>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Part {
    pub text: String,
    /// Are these the words that changed?
    pub hit: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Cell {
    pub sheet: String,
    pub at: String,
    pub old: Option<String>,
    pub new: Option<String>,
}

fn text_of(bytes: &[u8]) -> Option<String> {
    let wide = |order: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = (bytes[2..].as_chunks::<2>().0.iter())
            .map(|two| order(*two))
            .collect();
        String::from_utf16(&units).ok()
    };
    match bytes {
        [0xff, 0xfe, ..] => wide(u16::from_le_bytes),
        [0xfe, 0xff, ..] => wide(u16::from_be_bytes),
        _ if bytes.contains(&0) => None,
        [0xef, 0xbb, 0xbf, rest @ ..] => String::from_utf8(rest.to_vec()).ok(),
        _ => match std::str::from_utf8(bytes) {
            Ok(text) => Some(text.to_owned()),
            // An old text file of Windows. Each byte is a sign, and only a few of them are wrong.
            Err(_) => {
                let odd = bytes
                    .iter()
                    .filter(|b| **b < 9 || (14..32).contains(*b))
                    .count();
                (odd * 100 < bytes.len()).then(|| bytes.iter().map(|b| *b as char).collect())
            }
        },
    }
}

fn compare_text(old: &str, new: &str, unit: &'static str) -> Change {
    // How lines end is not a change that somebody made.
    let even = |text: &str| text.replace("\r\n", "\n").trim_end_matches('\n').to_owned() + "\n";
    let (old, new) = (even(old), even(new));
    let mut way = TextDiff::configure();
    // In a web page there is no clock, and only short texts.
    let until = cfg!(not(target_arch = "wasm32")).then(|| Instant::now() + LONGEST);
    if let Some(until) = until {
        way.deadline(until);
    }
    let diff = way.diff_lines(&old, &new);
    let (mut changed, mut added, mut removed) = (0, 0, 0);
    let mut lines: Vec<Line> = Vec::new();
    let skip = || Line {
        is: "skip",
        parts: Vec::new(),
    };
    for (i, group) in diff.grouped_ops(AROUND).iter().enumerate() {
        if i > 0 || group.first().is_some_and(|op| op.old_range().start > 0) {
            lines.push(skip());
        }
        for op in group {
            if !matches!(op.tag(), similar::DiffTag::Equal) {
                let (gone, came) = (op.old_range().len(), op.new_range().len());
                changed += gone.min(came);
                removed += gone.saturating_sub(came);
                added += came.saturating_sub(gone);
            }
            for change in diff.iter_inline_changes_deadline(op, until) {
                if lines.len() >= MOST {
                    break;
                }
                let is = match change.tag() {
                    ChangeTag::Equal => "same",
                    ChangeTag::Delete => "old",
                    ChangeTag::Insert => "new",
                };
                let parts = (change.iter_strings_lossy())
                    .map(|(hit, text)| Part {
                        text: text.trim_end_matches('\n').to_owned(),
                        hit,
                    })
                    .filter(|part| !part.text.is_empty())
                    .collect();
                lines.push(Line { is, parts });
            }
        }
    }
    Change::Text {
        unit,
        changed,
        added,
        removed,
        lines,
    }
}

type Cells = Vec<(String, String, String)>;

fn compare_cells(old: Cells, new: Cells) -> Change {
    let order: Vec<_> = (new.iter().chain(&old))
        .map(|(sheet, at, _)| (sheet.clone(), at.clone()))
        .collect();
    let map = |cells: Cells| -> BTreeMap<(String, String), String> {
        (cells.into_iter())
            .map(|(sheet, at, value)| ((sheet, at), value))
            .collect()
    };
    let (mut old, mut new) = (map(old), map(new));
    let (mut changed, mut added, mut removed) = (0, 0, 0);
    let mut cells = Vec::new();
    for key in order {
        let (before, after) = (old.remove(&key), new.remove(&key));
        match (&before, &after) {
            (a, b) if a == b => continue,
            (Some(_), Some(_)) => changed += 1,
            (None, _) => added += 1,
            (_, None) => removed += 1,
        }
        if cells.len() < MOST {
            cells.push(Cell {
                sheet: key.0,
                at: key.1,
                old: before,
                new: after,
            });
        }
    }
    Change::Cells {
        changed,
        added,
        removed,
        cells,
    }
}

/// The text of a file, for reading it. `None` if there is none.
pub fn text(name: &str, bytes: &[u8]) -> Option<String> {
    let end = name.rsplit('.').next().unwrap_or("").to_lowercase();
    let mut text = match end.as_str() {
        "docx" | "docm" | "dotx" => office::word(bytes)?,
        "pptx" | "pptm" | "ppsx" => office::slides(bytes)?,
        "xlsx" | "xlsm" => {
            let cells = office::cells(bytes)?.into_iter();
            cells
                .map(|(sheet, at, value)| format!("{sheet} {at}\t{value}\n"))
                .collect()
        }
        _ => text_of(bytes)?,
    };
    if text.len() > MOST_TEXT {
        text.truncate(text.floor_char_boundary(MOST_TEXT));
    }
    Some(text)
}

/// Says what is different. `name` is the name of the file, whose end says what it is.
pub fn compare(name: &str, old: &[u8], new: &[u8]) -> Change {
    if old == new {
        return Change::Same;
    }
    let end = name.rsplit('.').next().unwrap_or("").to_lowercase();
    let both = |read: fn(&[u8]) -> Option<String>| Some((read(old)?, read(new)?));
    let found = match end.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" | "ico" | "avif" => {
            return Change::Picture;
        }
        "docx" | "docm" | "dotx" => {
            both(office::word).map(|(old, new)| compare_text(&old, &new, "paragraph"))
        }
        "pptx" | "pptm" => both(office::slides).map(|(old, new)| compare_text(&old, &new, "line")),
        "xlsx" | "xlsm" => office::cells(old)
            .zip(office::cells(new))
            .map(|(old, new)| compare_cells(old, new)),
        _ if old.len().max(new.len()) > LARGEST => None,
        _ => both(text_of).map(|(old, new)| compare_text(&old, &new, "line")),
    };
    found.unwrap_or(Change::Other)
}
