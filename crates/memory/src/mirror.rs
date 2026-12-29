use crate::disk::{DRAFT, Disk, put};
use crate::pack::{Range, read_list, read_piece};
use serde::Serialize;
use std::io;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Mirrored {
    pub copied: usize,
    pub healed: usize,
}

fn is_good(disk: &impl Disk, name: &str) -> bool {
    read_list(disk, name).is_ok_and(|list| {
        (list.pieces.iter()).all(|(hash, place)| read_piece(disk, name, hash, *place).is_ok())
    })
}

/// Makes a second place equal to the first. Files that are damaged in the first one come back from
/// the second. `damaged` are their names. At any moment the second place is a store that can be
/// opened, only perhaps an older one.
pub fn mirror(
    first: &mut impl Disk,
    second: &mut impl Disk,
    damaged: &[String],
) -> io::Result<Mirrored> {
    let mut mirrored = Mirrored::default();
    let ranges = |names: &[String]| -> Vec<Range> {
        names.iter().filter_map(|name| Range::of(name)).collect()
    };
    let (ours, mut theirs) = (first.list()?, second.list()?);
    // Two different stores have files with the same names. Their ends are not the same.
    let same = |name: &&String| theirs.contains(name) && !damaged.contains(name);
    if let Some(name) = ours
        .iter()
        .filter(|name| Range::of(name).is_some())
        .find(same)
    {
        let end = |disk: &dyn Disk| {
            let size = disk.size(name)?;
            disk.read(name, size.saturating_sub(64), size.min(64) as usize)
        };
        if end(first)? != end(second)? && is_good(second, name) && is_good(first, name) {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "Another memory is in this place.",
            ));
        }
    }
    for name in damaged {
        if theirs.contains(name) && is_good(second, name) {
            let bytes = second.read(name, 0, second.size(name)? as usize)?;
            put(first, name, &bytes)?;
            mirrored.healed += 1;
        }
    }
    let mut here = ranges(&ours);
    here.sort();
    for range in &here {
        let name = range.name();
        if !theirs.contains(&name) && is_good(first, &name) {
            let bytes = first.read(&name, 0, first.size(&name)? as usize)?;
            put(second, &name, &bytes)?;
            theirs.push(name);
            mirrored.copied += 1;
        }
    }
    let there = ranges(&theirs);
    for name in theirs {
        let old = Range::of(&name).is_some_and(|one| there.iter().any(|by| by.stands_for(&one)));
        if old || name.ends_with(DRAFT) {
            second.remove(&name)?;
        }
    }
    Ok(mirrored)
}
