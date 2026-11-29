//! The icon set checked and turned into code at build time.
//!
//! `icons/names.txt` lists, one per line, the Fluent UI System Icons names the apps use;
//! `icons/` holds each one's regular designs as `@fluentui/svg-icons` ships them
//! (`<name>_<design>_regular.svg`, a design being one of [`DESIGNS`]). Every listed name must
//! have its [`BASE`] design, every file must belong to a listed name, and a name must be
//! listed once: anything else is refused, so the build fails on a missing icon. The code
//! written is the `Icon` enum, one variant per listed name, each with its designs embedded.
//! This file is shared by the build script and the test that proves the refusals.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// The design sizes the set may hold, in px of the icon's grid.
pub const DESIGNS: [u8; 4] = [16, 20, 24, 28];

/// The design every listed icon has: the one size `@fluentui/svg-icons` draws for every icon
/// the apps use.
pub const BASE: u8 = 20;

/// Why the icon set cannot be built.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IconProblem {
    /// A file or the folder does not read.
    Unreadable { path: PathBuf, error: String },
    /// A listed name is not a lower-case Fluent name (`a-z`, `0-9`, `_`).
    BadName { line: usize, name: String },
    /// A name is listed twice.
    Duplicate { name: String },
    /// A listed name has no file of its base design.
    Missing { name: String },
    /// A file in the folder belongs to no listed name, or is no design the set holds.
    Unlisted { file: String },
}

impl fmt::Display for IconProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            IconProblem::Unreadable { path, error } => write!(f, "{}: {error}", path.display()),
            IconProblem::BadName { line, name } => {
                write!(f, "names.txt line {line}: {name:?} is not an icon name")
            }
            IconProblem::Duplicate { name } => write!(f, "names.txt lists {name} twice"),
            IconProblem::Missing { name } => {
                write!(f, "icon {name} has no {name}_{BASE}_regular.svg")
            }
            IconProblem::Unlisted { file } => write!(f, "{file} is not a listed icon design"),
        }
    }
}

/// One listed icon: its name and its designs, each with the file it is read from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IconSet {
    pub name: String,
    pub designs: Vec<(u8, PathBuf)>,
}

/// The icons of the folder `dir`, in the order `names.txt` lists them.
///
/// # Errors
///
/// Every [`IconProblem`] the folder has.
pub fn read(dir: &Path) -> Result<Vec<IconSet>, Vec<IconProblem>> {
    let unreadable = |path: &Path, e: io::Error| IconProblem::Unreadable {
        path: path.to_path_buf(),
        error: e.to_string(),
    };
    let list = dir.join("names.txt");
    let text = fs::read_to_string(&list).map_err(|e| vec![unreadable(&list, e)])?;
    let mut problems = Vec::new();
    let mut names: Vec<String> = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let name = line.trim();
        if name.is_empty() {
            continue;
        }
        let valid = name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
            && name.as_bytes()[0].is_ascii_lowercase();
        if !valid {
            problems.push(IconProblem::BadName {
                line: index + 1,
                name: name.to_string(),
            });
        } else if names.iter().any(|n| n == name) {
            problems.push(IconProblem::Duplicate {
                name: name.to_string(),
            });
        } else {
            names.push(name.to_string());
        }
    }
    let entries = fs::read_dir(dir).map_err(|e| vec![unreadable(dir, e)])?;
    let mut files: BTreeMap<(String, u8), PathBuf> = BTreeMap::new();
    let listed: BTreeSet<&str> = names.iter().map(String::as_str).collect();
    for entry in entries {
        let entry = entry.map_err(|e| vec![unreadable(dir, e)])?;
        let file = entry.file_name().to_string_lossy().into_owned();
        if file == "names.txt" {
            continue;
        }
        match design_of(&file) {
            Some((name, design)) if listed.contains(name) => {
                files.insert((name.to_string(), design), entry.path());
            }
            _ => problems.push(IconProblem::Unlisted { file }),
        }
    }
    let mut sets = Vec::new();
    for name in names {
        if !files.contains_key(&(name.clone(), BASE)) {
            problems.push(IconProblem::Missing { name });
            continue;
        }
        let designs = DESIGNS
            .iter()
            .filter_map(|d| files.get(&(name.clone(), *d)).map(|p| (*d, p.clone())))
            .collect();
        sets.push(IconSet { name, designs });
    }
    if problems.is_empty() {
        Ok(sets)
    } else {
        problems.sort_by_key(ToString::to_string);
        Err(problems)
    }
}

/// The name and design of `<name>_<design>_regular.svg`, when `design` is one of [`DESIGNS`].
fn design_of(file: &str) -> Option<(&str, u8)> {
    let stem = file.strip_suffix("_regular.svg")?;
    let (name, design) = stem.rsplit_once('_')?;
    let design: u8 = design.parse().ok()?;
    DESIGNS.contains(&design).then_some((name, design))
}

/// The variant a name turns into: `folder_open` → `FolderOpen`.
pub fn variant(name: &str) -> String {
    name.split('_')
        .map(|part| {
            let mut chars = part.chars();
            chars.next().map_or_else(String::new, |first| {
                first.to_ascii_uppercase().to_string() + chars.as_str()
            })
        })
        .collect()
}

/// The code for the folder `dir`: the `Icon` enum, its names and its embedded designs.
///
/// # Errors
///
/// What [`read`] refuses, or a file that cannot be made absolute.
pub fn generate_code(dir: &Path) -> Result<String, Vec<IconProblem>> {
    let sets = read(dir)?;
    let mut out = String::new();
    out.push_str("// Generated by build/icons.rs from the crate's icons folder.\n\n");
    out.push_str(
        "/// An icon the apps draw: one of the Fluent UI System Icons `icons/names.txt` lists.\n",
    );
    out.push_str(
        "#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]\npub enum Icon {\n",
    );
    for set in &sets {
        out.push_str(&format!(
            "    /// `{}`.\n    {},\n",
            set.name,
            variant(&set.name)
        ));
    }
    out.push_str("}\n\nimpl Icon {\n");
    out.push_str("    /// Every icon, in the order `icons/names.txt` lists them.\n");
    out.push_str(&format!("    pub const ALL: [Icon; {}] = [\n", sets.len()));
    for set in &sets {
        out.push_str(&format!("        Icon::{},\n", variant(&set.name)));
    }
    out.push_str("    ];\n\n");
    let mut by_name: Vec<&str> = sets.iter().map(|set| set.name.as_str()).collect();
    by_name.sort_unstable();
    out.push_str("    /// Every icon by its Fluent name, in name order.\n");
    out.push_str(&format!(
        "    const BY_NAME: [(&'static str, Icon); {}] = [\n",
        by_name.len()
    ));
    for name in &by_name {
        out.push_str(&format!("        ({name:?}, Icon::{}),\n", variant(name)));
    }
    out.push_str("    ];\n\n");
    out.push_str("    /// The icon named `name`, `None` when the set has none of that name.\n    #[must_use]\n    pub fn named(name: &str) -> Option<Icon> {\n        Icon::BY_NAME\n            .binary_search_by(|(n, _)| (*n).cmp(name))\n            .ok()\n            .map(|i| Icon::BY_NAME[i].1)\n    }\n\n");
    out.push_str("    /// Its Fluent name.\n    #[must_use]\n    pub const fn name(self) -> &'static str {\n        match self {\n");
    for set in &sets {
        out.push_str(&format!(
            "            Icon::{} => {:?},\n",
            variant(&set.name),
            set.name
        ));
    }
    out.push_str("        }\n    }\n\n");
    out.push_str("    /// Its designs, smallest first: the grid size and the SVG.\n    #[must_use]\n    pub fn designs(self) -> &'static [(u8, &'static str)] {\n        match self {\n");
    for set in &sets {
        let mut designs = Vec::new();
        for (design, path) in &set.designs {
            let path = path.canonicalize().map_err(|e| {
                vec![IconProblem::Unreadable {
                    path: path.clone(),
                    error: e.to_string(),
                }]
            })?;
            designs.push(format!("({design}, include_str!({path:?}))"));
        }
        out.push_str(&format!(
            "            Icon::{} => &[{}],\n",
            variant(&set.name),
            designs.join(", ")
        ));
    }
    out.push_str("        }\n    }\n}\n");
    Ok(out)
}
