use std::io::{self, Read};

/// Bytes. A file is cut where its content says so, not at fixed places. If something is put in at
/// the beginning, all later cuts move with it, and their pieces are known already.
const MIN: usize = 32 << 10;
const MAX: usize = 512 << 10;
/// About one of so many places is a cut.
const MASK: u64 = ((128 << 10) - 1) << 40;

const GEAR: [u64; 256] = {
    let mut gear = [0; 256];
    let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut i = 0;
    while i < 256 {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        gear[i] = state;
        i += 1;
    }
    gear
};

fn cut(bytes: &[u8]) -> usize {
    let end = bytes.len().min(MAX);
    let mut hash: u64 = 0;
    for (at, byte) in bytes[..end].iter().enumerate().skip(MIN) {
        hash = (hash << 1).wrapping_add(GEAR[*byte as usize]);
        if hash & MASK == 0 {
            return at + 1;
        }
    }
    end
}

/// Cuts a file into pieces. Only one piece at a time is in memory.
pub fn each_piece(
    mut source: &mut dyn Read,
    mut found: impl FnMut(&[u8]) -> io::Result<()>,
) -> io::Result<()> {
    let mut buffer = Vec::with_capacity(2 * MAX);
    loop {
        let missing = (MAX - buffer.len()) as u64;
        (&mut source).take(missing).read_to_end(&mut buffer)?;
        if buffer.is_empty() {
            return Ok(());
        }
        let end = cut(&buffer);
        found(&buffer[..end])?;
        buffer.drain(..end);
    }
}

pub type Hash = [u8; 32];

pub fn hash_of(bytes: &[u8]) -> Hash {
    *blake3::hash(bytes).as_bytes()
}

pub fn hex(hash: &Hash) -> String {
    blake3::Hash::from_bytes(*hash).to_hex().to_string()
}

pub fn unhex(text: &str) -> Option<Hash> {
    Some(*blake3::Hash::from_hex(text).ok()?.as_bytes())
}
