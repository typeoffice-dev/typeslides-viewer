//! Faces a test installs: a fixture face under the name a frame gives.
#![allow(dead_code)]

/// `face`, a TrueType file, calling itself `family` in every record of its `name` table that spells
/// its family, alone or before a style: a fixture standing for the family a frame names. `family`
/// is no longer than the name it takes the place of.
pub fn renamed(mut face: Vec<u8>, family: &str) -> Vec<u8> {
    const FAMILY: u16 = 1;
    let u16_at = |b: &[u8], at: usize| u16::from_be_bytes([b[at], b[at + 1]]);
    let tables = usize::from(u16_at(&face, 4));
    let record = (0..tables)
        .map(|i| 12 + 16 * i)
        .find(|at| &face[*at..*at + 4] == b"name")
        .expect("the face has a name table");
    let offset = face[record + 8..record + 12].try_into().unwrap();
    let table = u32::from_be_bytes(offset) as usize;
    let count = usize::from(u16_at(&face, table + 2));
    let strings = table + usize::from(u16_at(&face, table + 4));
    // Records may share one string: each is read from the bytes as they were.
    let was = face.clone();
    let spelled = |at: usize| {
        let start = strings + usize::from(u16_at(&was, at + 10));
        let raw = &was[start..start + usize::from(u16_at(&was, at + 8))];
        match u16_at(&was, at) {
            // The Macintosh platform writes a byte a character, the others two.
            1 => (start, 1, String::from_utf8_lossy(raw).into_owned()),
            _ => {
                let (pairs, _) = raw.as_chunks::<2>();
                let units: Vec<u16> = pairs.iter().map(|c| u16::from_be_bytes(*c)).collect();
                (start, 2, String::from_utf16_lossy(&units))
            }
        }
    };
    let records: Vec<usize> = (0..count).map(|i| table + 6 + 12 * i).collect();
    let own = records
        .iter()
        .find(|at| u16_at(&was, **at + 6) == FAMILY)
        .map(|at| spelled(*at).2)
        .expect("the face names its family");
    for at in records {
        let (start, width, text) = spelled(at);
        let Some(style) = text.strip_prefix(&own) else {
            continue;
        };
        let new = format!("{family}{style}");
        let bytes: Vec<u8> = match width {
            1 => new.into_bytes(),
            _ => new.encode_utf16().flat_map(u16::to_be_bytes).collect(),
        };
        face[start..start + bytes.len()].copy_from_slice(&bytes);
        let length = u16::try_from(bytes.len()).expect("a short name");
        face[at + 8..at + 10].copy_from_slice(&length.to_be_bytes());
    }
    face
}
