//! Reading viewer.md's tables for the token tests: a section's tables and text, a row by its
//! first cells, and the values as viewer.md writes them.
#![allow(dead_code)]
#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "a table's colour is read to compare it with the look's"
)]

use egui::Color32;

/// The tables of the section titled `heading` (`### 색`), each a list of rows of cells, the
/// header and the separator rows left out.
pub fn tables(doc: &str, heading: &str) -> Vec<Vec<Vec<String>>> {
    let start = doc
        .lines()
        .position(|l| l.trim() == heading)
        .unwrap_or_else(|| panic!("viewer.md has no section {heading}"));
    let mut tables = Vec::new();
    let mut current: Vec<Vec<String>> = Vec::new();
    for line in doc.lines().skip(start + 1) {
        if line.starts_with('#') {
            break;
        }
        if let Some(row) = line.trim().strip_prefix('|') {
            let cells: Vec<String> = row
                .trim_end_matches('|')
                .split('|')
                .map(|c| c.trim().to_string())
                .collect();
            current.push(cells);
        } else if !current.is_empty() {
            tables.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        tables.push(current);
    }
    // The header row and the `| --- |` row.
    tables
        .into_iter()
        .map(|t| t.into_iter().skip(2).collect())
        .collect()
}

/// The text of the section titled `heading`, up to the next heading.
pub fn section(doc: &str, heading: &str) -> String {
    let mut lines = doc.lines().skip_while(|l| l.trim() != heading);
    lines
        .next()
        .unwrap_or_else(|| panic!("viewer.md has no section {heading}"));
    lines
        .take_while(|l| !l.starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The colours a cell writes, in order (`#E5E5E5`).
pub fn colors(cell: &str) -> Vec<Color32> {
    let mut out = Vec::new();
    let bytes = cell.as_bytes();
    for (i, _) in cell.match_indices('#') {
        let hex = cell.get(i + 1..i + 7).unwrap_or_default();
        let after = bytes.get(i + 7).copied().unwrap_or(b' ');
        if hex.len() == 6
            && hex.bytes().all(|b| b.is_ascii_hexdigit())
            && !after.is_ascii_hexdigit()
        {
            let v = u32::from_str_radix(hex, 16).unwrap_or_default();
            let [_, r, g, b] = v.to_be_bytes();
            out.push(Color32::from_rgb(r, g, b));
        }
    }
    out
}

pub fn hex(c: Color32) -> String {
    format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b())
}

/// A place `[left, top, width, height]` as viewer.md writes it: `왼쪽 24, 위 112, 1513 × 851`.
pub fn place([left, top, width, height]: [f32; 4]) -> String {
    format!(
        "왼쪽 {}, 위 {}, {} × {}",
        number(left),
        number(top),
        number(width),
        number(height)
    )
}

/// `c` as viewer.md names white (「흰」), or what it is when it is not white.
pub fn white(c: Color32) -> String {
    if c == Color32::WHITE {
        "흰".into()
    } else {
        format!("`{}`", hex(c))
    }
}

/// `v` as viewer.md writes a number: `28`, `12.5`.
pub fn number(v: f32) -> String {
    if v.fract() == 0.0 {
        format!("{v:.0}")
    } else {
        format!("{v}")
    }
}

/// `v` as viewer.md writes a share: `35%`.
pub fn percent(v: f32) -> String {
    format!("{:.0}%", v * 100.0)
}

/// Whether `text` holds `value` as a whole number or colour: not inside a longer one. A full
/// stop after it ends a sentence unless a digit follows.
pub fn holds(text: &str, value: &str) -> bool {
    let bytes = text.as_bytes();
    text.match_indices(value).any(|(i, _)| {
        let end = i + value.len();
        let before = i.checked_sub(1).map(|j| bytes[j]);
        let longer_before = before.is_some_and(|b| b.is_ascii_alphanumeric() || b == b'.');
        let longer_after = match bytes.get(end) {
            Some(b'.') => bytes.get(end + 1).is_some_and(u8::is_ascii_digit),
            Some(b) => b.is_ascii_alphanumeric(),
            None => false,
        };
        !longer_before && !longer_after
    })
}

/// The row of `table` whose first cells are `keys`, all its cells joined.
pub fn row(table: &[Vec<String>], keys: &[&str]) -> String {
    table
        .iter()
        .find(|r| {
            keys.iter()
                .enumerate()
                .all(|(i, k)| r.get(i).is_some_and(|c| c == k))
        })
        .unwrap_or_else(|| panic!("viewer.md has no row {keys:?}"))
        .join(" | ")
}

pub fn expect(failures: &mut Vec<String>, place: &str, text: &str, values: &[String]) {
    for v in values {
        if !holds(text, v) {
            failures.push(format!("{place}: viewer.md does not say {v}: {text}"));
        }
    }
}

/// The colours `c` as viewer.md writes them.
pub fn names(c: &[Color32]) -> Vec<String> {
    c.iter().map(|c| hex(*c)).collect()
}
