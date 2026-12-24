//! What a Bluetooth device broadcasts: a list of `length, type, data` structures.

/// The address of a device, as it is written (`A4:C1:38:…`, first byte first).
pub type Address = [u8; 6];

/// `A4:C1:38:01:02:03`, `a4c138010203`, `A4-C1-…`.
pub fn address_of(text: &str) -> Option<Address> {
    let hex: String = text.chars().filter(|c| !matches!(c, ':' | '-' | ' ')).collect();
    bytes_of(&hex)
}

/// `N` bytes in hexadecimal.
pub fn bytes_of<const N: usize>(hex: &str) -> Option<[u8; N]> {
    if hex.len() != 2 * N || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut out = [0; N];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(out)
}

pub fn written(address: &Address) -> String {
    address.iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(":")
}

/// Each structure of an advertisement: its type and its data. One cut short ends the list.
fn structures(mut data: &[u8]) -> impl Iterator<Item = (u8, &[u8])> {
    std::iter::from_fn(move || loop {
        let (&length, rest) = data.split_first()?;
        // Padding between the advertisement and the answer to the scan.
        if length == 0 {
            data = rest;
            continue;
        }
        let one = rest.get(..usize::from(length))?;
        data = &rest[usize::from(length)..];
        return Some((one[0], &one[1..]));
    })
}

/// The data of a service (16-bit identifier) in an advertisement.
pub fn service(data: &[u8], uuid: u16) -> Option<&[u8]> {
    structures(data).find_map(|(kind, d)| (kind == 0x16).then(|| d.strip_prefix(&uuid.to_le_bytes()[..])).flatten())
}

/// The name a device gives itself: the complete one first, else the shortened one.
pub fn name(data: &[u8]) -> Option<String> {
    let of = |wanted: u8| structures(data).find(|(kind, _)| *kind == wanted).map(|(_, d)| String::from_utf8_lossy(d).trim_matches(['\0', ' ']).to_string());
    of(0x09).or_else(|| of(0x08)).filter(|n| !n.is_empty())
}

/// The data of each manufacturer, its identifier (two bytes) included.
pub fn makers(data: &[u8]) -> impl Iterator<Item = &[u8]> {
    structures(data).filter_map(|(kind, d)| (kind == 0xff && d.len() > 2).then_some(d))
}

/// Whether a device says it has a service (16-bit identifier).
pub fn has_service(data: &[u8], uuid: u16) -> bool {
    structures(data).any(|(kind, d)| matches!(kind, 0x02 | 0x03) && d.as_chunks::<2>().0.contains(&uuid.to_le_bytes()))
}
