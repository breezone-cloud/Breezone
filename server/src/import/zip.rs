//! A `.zip` read as it is sent, from its first file to its last: the list a zip ends with is not
//! waited for. The names inside are only compared, never used as paths.

use std::io::{self, BufRead, BufReader, Read};

use super::{broken, clean, ReadError};

const MAX_ENTRIES: usize = 1_000_000;
/// The size of a file is told after it.
const TOLD_AFTER: u16 = 1 << 3;
const ENCRYPTED: u16 = 1;
/// The real sizes are in the extra fields.
const LARGE: u32 = u32::MAX;

fn u16_at(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

fn bytes(input: &mut impl Read, len: usize) -> Result<Vec<u8>, ReadError> {
    let mut out = vec![0; len];
    input.read_exact(&mut out).map_err(broken)?;
    Ok(out)
}

/// The packed size of a large file, among the extra fields of its header.
fn large(extra: &[u8], plain_too: bool) -> Option<u64> {
    let mut rest = extra;
    while rest.len() >= 4 {
        let (id, len) = (u16_at(rest, 0), usize::from(u16_at(rest, 2)));
        let field = rest.get(4..4 + len)?;
        if id == 1 {
            let at = if plain_too { 8 } else { 0 };
            return field.get(at..at + 8).and_then(|b| b.try_into().ok()).map(u64::from_le_bytes);
        }
        rest = &rest[4 + len..];
    }
    None
}

/// Gives each file to `each`, which reads what it wants of it.
pub fn walk(input: impl Read, mut each: impl FnMut(&str, &mut dyn Read) -> Result<(), ReadError>) -> Result<(), ReadError> {
    let mut input = BufReader::with_capacity(64 * 1024, input);
    for n in 0.. {
        let mut signature = [0; 4];
        input.read_exact(&mut signature).map_err(|e| if n == 0 { ReadError::NotABackup } else { broken(e) })?;
        match &signature {
            b"PK\x03\x04" => {}
            // The list at the end.
            b"PK\x01\x02" | b"PK\x05\x06" | b"PK\x06\x06" | b"PK\x06\x08" if n > 0 => return Ok(()),
            _ if n == 0 => return Err(ReadError::NotABackup),
            _ => return Err(broken("not a zip entry")),
        }
        if n >= MAX_ENTRIES {
            return Err(broken("too many entries"));
        }
        let head = bytes(&mut input, 26)?;
        let (flags, method) = (u16_at(&head, 2), u16_at(&head, 4));
        let (packed, plain) = (u32_at(&head, 14), u32_at(&head, 18));
        let name = clean(&bytes(&mut input, usize::from(u16_at(&head, 22)))?);
        let extra = bytes(&mut input, usize::from(u16_at(&head, 24)))?;
        if flags & ENCRYPTED != 0 {
            return Err(broken("encrypted zip"));
        }
        if flags & TOLD_AFTER == 0 {
            let size = if packed == LARGE { large(&extra, plain == LARGE).ok_or_else(|| broken("no size"))? } else { packed.into() };
            let mut data = input.by_ref().take(size);
            match method {
                0 => each(&name, &mut data)?,
                8 => each(&name, &mut flate2::bufread::DeflateDecoder::new(&mut data))?,
                _ => return Err(broken("unknown compression")),
            }
            io::copy(&mut data, &mut io::sink()).map_err(broken)?;
            if data.limit() > 0 {
                return Err(broken("cut short"));
            }
            continue;
        }
        match method {
            8 => {
                let mut data = flate2::bufread::DeflateDecoder::new(&mut input);
                each(&name, &mut data)?;
                io::copy(&mut data, &mut io::sink()).map_err(broken)?;
            }
            // A folder has nothing in it.
            0 if name.ends_with('/') => {}
            _ => return Err(broken("no size")),
        }
        // Its sum and its sizes, of 4 bytes or of 8, their signature first or not at all.
        if input.fill_buf().map_err(broken)?.first() == Some(&b'P') {
            bytes(&mut input, 16)?;
            if !input.fill_buf().map_err(broken)?.starts_with(b"P") {
                bytes(&mut input, 8)?;
            }
        } else {
            bytes(&mut input, 12)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    /// `after`: the size told after the file.
    fn entry(name: &str, text: &[u8], packed: bool, after: bool) -> Vec<u8> {
        let data = if packed {
            let mut z = flate2::write::DeflateEncoder::new(vec![], flate2::Compression::fast());
            z.write_all(text).unwrap();
            z.finish().unwrap()
        } else {
            text.to_vec()
        };
        let sizes = [data.len() as u32, text.len() as u32].map(u32::to_le_bytes).concat();
        let mut out = b"PK\x03\x04\x14\0".to_vec();
        out.extend(if after { TOLD_AFTER } else { 0 }.to_le_bytes());
        out.extend(if packed { 8u16 } else { 0 }.to_le_bytes());
        out.extend([0; 8]);
        out.extend(if after { vec![0; 8] } else { sizes.clone() });
        out.extend((name.len() as u16).to_le_bytes());
        out.extend([0; 2]);
        out.extend(name.as_bytes());
        out.extend(data);
        if after {
            out.extend(b"PK\x07\x08\0\0\0\0");
            out.extend(sizes);
        }
        out
    }

    fn read(zip: &[u8], skip: bool) -> Result<Vec<(String, String)>, ReadError> {
        let mut all = vec![];
        walk(zip, |name, data| {
            let mut text = String::new();
            if !skip {
                data.read_to_string(&mut text).map_err(broken)?;
            }
            all.push((name.to_string(), text));
            Ok(())
        })?;
        Ok(all)
    }

    #[test]
    fn files_are_read_one_after_the_other() {
        let text = "PK".repeat(5000);
        let mut zip = entry("./a.txt", b"one", false, false);
        zip.extend(entry("dir/", b"", false, false));
        zip.extend(entry("dir/b.txt", text.as_bytes(), true, true));
        zip.extend(entry("c.txt", text.as_bytes(), true, false));
        let cut = zip[..zip.len() - 3].to_vec();
        zip.extend(b"PK\x01\x02 and the rest");
        let found = read(&zip, false).unwrap();
        assert_eq!(found.iter().map(|(n, t)| (n.as_str(), t.len())).collect::<Vec<_>>(), [("a.txt", 3), ("dir/", 0), ("dir/b.txt", 10_000), ("c.txt", 10_000)]);
        assert_eq!(read(&zip, true).unwrap().len(), 4, "what is not wanted goes by");
        assert!(matches!(read(&cut, false), Err(ReadError::Broken(_))));
        assert!(matches!(read(b"SQLite format 3\0", false), Err(ReadError::NotABackup)));
        assert!(matches!(read(b"", false), Err(ReadError::NotABackup)));
    }
}
