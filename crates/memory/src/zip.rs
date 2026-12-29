use miniz_oxide::inflate::decompress_to_vec_with_limit;

/// Bytes. A file in an archive that is larger than this is not looked at.
const LIMIT: usize = 64 << 20;

/// Files in a zip archive. Word, Excel and PowerPoint files are such archives.
pub struct Zip<'a> {
    bytes: &'a [u8],
    entries: Vec<(String, u16, usize, usize)>,
}

impl<'a> Zip<'a> {
    pub fn open(bytes: &'a [u8]) -> Option<Self> {
        let short = |at: usize| Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?));
        let long = |at: usize| {
            let four = bytes.get(at..at + 4)?.try_into().ok()?;
            Some(u32::from_le_bytes(four) as usize)
        };
        // The end mark, with a comment of up to 64 kB after it.
        let from = bytes.len().saturating_sub(22 + 65_535);
        let end = from
            + bytes[from..]
                .windows(4)
                .rposition(|four| four == b"PK\x05\x06")?;
        let (count, mut at) = (short(end + 10)?, long(end + 16)?);
        let mut entries = Vec::new();
        for _ in 0..count {
            if bytes.get(at..at + 4)? != b"PK\x01\x02" {
                return None;
            }
            let (name, extra, comment) = (short(at + 28)?, short(at + 30)?, short(at + 32)?);
            let text = bytes.get(at + 46..at + 46 + name as usize)?;
            let name_text = String::from_utf8_lossy(text).into_owned();
            entries.push((name_text, short(at + 10)?, long(at + 20)?, long(at + 42)?));
            at += 46 + name as usize + extra as usize + comment as usize;
        }
        Some(Self { bytes, entries })
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|(name, ..)| name.as_str())
    }

    pub fn text(&self, name: &str) -> Option<String> {
        let (_, method, size, at) = self.entries.iter().find(|(one, ..)| one == name)?;
        let head = self.bytes.get(*at..at.checked_add(30)?)?;
        let skip = |i: usize| u16::from_le_bytes([head[i], head[i + 1]]) as usize;
        let from = at + 30 + skip(26) + skip(28);
        let stored = self.bytes.get(from..from.checked_add(*size)?)?;
        let bytes = match method {
            0 => stored.to_vec(),
            8 => decompress_to_vec_with_limit(stored, LIMIT).ok()?,
            _ => return None,
        };
        String::from_utf8(bytes).ok()
    }
}
