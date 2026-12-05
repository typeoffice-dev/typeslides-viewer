//! The table of the answers each screen reads (viewer.md 「세션과 빌더에서 읽는 값」, its column
//! 「지금 있는 답」) against the code: every item the column names by a path (`Session::view`,
//! `typeslides_doc::import_pptx`) or by its own name (`SlideCache`, `render_notes_pane`) is
//! defined in the viewer's workspace or in the builder it builds against.
#![cfg(not(target_arch = "wasm32"))]

#[path = "support/viewer_md.rs"]
mod viewer_md;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

/// The `.rs` files below `dir`.
fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries {
        let path = entry.unwrap().path();
        if path.is_dir() {
            if path
                .file_name()
                .is_some_and(|n| n == "target" || n == "tests")
            {
                continue;
            }
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// The checkout this workspace builds `package` from: the builder's for `typeslides-model`,
/// TypeCORE's for `typecore-model`.
fn checkout_of(package: &str) -> PathBuf {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| env!("CARGO").to_string());
    let out = Command::new(cargo)
        .args(["metadata", "--format-version", "1", "--offline"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("cargo metadata runs");
    let metadata: Value = serde_json::from_slice(&out.stdout).expect("JSON");
    let manifest = metadata["packages"]
        .as_array()
        .and_then(|p| p.iter().find(|p| p["name"] == package))
        .and_then(|p| p["manifest_path"].as_str())
        .unwrap_or_else(|| panic!("the workspace depends on {package}"));
    PathBuf::from(manifest)
        .ancestors()
        .nth(3)
        .unwrap()
        .to_path_buf()
}

/// Whether `text` defines `name`: as an item, a field, or a variant on a line of its own.
fn defines(text: &str, name: &str) -> bool {
    const ITEMS: [&str; 8] = [
        "fn", "struct", "enum", "trait", "type", "const", "static", "mod",
    ];
    text.lines().any(|line| {
        let line = line.trim_start();
        let line = line
            .strip_prefix("pub(crate) ")
            .or_else(|| line.strip_prefix("pub "))
            .unwrap_or(line);
        let words: Vec<&str> = line
            .split(|c: char| !(c.is_alphanumeric() || c == '_'))
            .filter(|w| !w.is_empty())
            .collect();
        let item = words
            .windows(2)
            .any(|w| ITEMS.contains(&w[0]) && w[1] == name);
        let first = words.first() == Some(&name)
            && line[name.len()..]
                .trim_start()
                .starts_with([',', '(', '{', ':', '=']);
        item || first
    })
}

/// The names the cells of column 「지금 있는 답」 give: the last segment of each path in
/// backticks and each backticked word that is a whole name.
fn named(cell: &str) -> Vec<String> {
    let mut names = Vec::new();
    for (i, span) in cell.split('`').enumerate() {
        if i % 2 == 0 || span.is_empty() {
            continue;
        }
        let ident = |s: &str| {
            !s.is_empty()
                && s.chars().all(|c| c.is_alphanumeric() || c == '_')
                && s.chars()
                    .next()
                    .is_some_and(|c| c.is_alphabetic() || c == '_')
        };
        if span.contains('(') || span.contains('.') && !span.contains("::") {
            // A call with arguments or a file name: the paths in it.
            for part in span.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == ':')) {
                if part.contains("::") {
                    names.extend(
                        part.rsplit("::")
                            .next()
                            .map(str::to_owned)
                            .filter(|n| ident(n)),
                    );
                }
            }
        } else if span.contains("::") {
            names.extend(
                span.rsplit("::")
                    .next()
                    .map(str::to_owned)
                    .filter(|n| ident(n)),
            );
        } else if ident(span) {
            names.push(span.to_owned());
        }
    }
    names
}

#[test]
fn every_answer_the_table_says_exists_is_defined() {
    let doc = viewer_md::viewer_md();
    let rows: Vec<Vec<String>> = doc
        .lines()
        .skip_while(|l| !l.starts_with("| 화면 | 지금 있는 답 | 만들 답 |"))
        .skip(2)
        .take_while(|l| l.starts_with('|'))
        .map(|l| {
            l.trim_matches('|')
                .split(" | ")
                .map(|c| c.trim().to_owned())
                .collect()
        })
        .collect();
    assert!(rows.len() >= 10, "the table's rows: {}", rows.len());

    let mut files = Vec::new();
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    sources(&crates, &mut files);
    sources(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps"),
        &mut files,
    );
    // The answers the viewer reads from its siblings: the builder's and TypeCORE's crates.
    sources(&checkout_of("typeslides-model").join("crates"), &mut files);
    sources(&checkout_of("typecore-model").join("crates"), &mut files);
    let text: String = files
        .iter()
        .map(|f| std::fs::read_to_string(f).unwrap_or_default())
        .collect::<Vec<_>>()
        .join("\n");

    let mut missing = BTreeSet::new();
    let mut checked = 0;
    for row in &rows {
        for name in named(&row[1]) {
            checked += 1;
            if !defines(&text, &name) {
                missing.insert(format!("{}: {name}", row[0]));
            }
        }
    }
    assert!(checked >= 40, "the names checked: {checked}");
    assert!(missing.is_empty(), "defined nowhere: {missing:#?}");
}
