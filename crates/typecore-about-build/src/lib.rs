//! Generates the about data of an app for its build script: the app's version, the commit it
//! was built from and the open-source list the about page shows ([`generate`]).
//!
//! The list is made from the app's own dependency tree for the target being built, read
//! through `cargo metadata --filter-platform` ([`metadata_for`]): every
//! package the app reaches through normal and build dependencies, except the workspace's own
//! crates, with its license expression, the crates that depend on it directly and the text of
//! its license file. The material that is not a crate (icons, fonts, the logo) is read from the
//! repository's `NOTICE` file ([`parse_notice`]). Nothing in the list is written by hand: a
//! change in `Cargo.lock` or `NOTICE` is a change in the list, and the build script runs again
//! when either changes.
//!
//! The result is the Rust file `about.rs` in the build's output folder, a constant `ABOUT` of
//! the `AboutInfo` type of the module the build script names (the app's look crate's `about`),
//! which the app includes and hands to its about page.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::{self, Display, Formatter, Write as _};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Deserialize;

/// The file beside the workspace's NOTICE that groups the open-source list ([`parse_groups`]).
pub const GROUPS_FILE: &str = "LICENSE-GROUPS";

/// How many crates a library's 「쓰는 곳」 names before it counts the rest.
pub const USED_BY_NAMED: usize = 3;

/// Why the about data could not be generated.
#[derive(Debug)]
pub enum AboutBuildError {
    /// A variable cargo gives a build script is missing.
    Environment(&'static str),
    /// `cargo metadata` did not run or refused.
    Metadata(String),
    /// What `cargo metadata` printed is not what it documents.
    Format(String),
    /// A file could not be read or written.
    Io(PathBuf, std::io::Error),
    /// A block of the NOTICE file is not in the form [`parse_notice`] reads.
    Notice(String),
    /// The groups file is not in the form [`parse_groups`] reads, or a group names what the app
    /// does not ship, or one entry falls in two groups.
    Groups(String),
}

impl Display for AboutBuildError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            AboutBuildError::Environment(name) => write!(f, "the variable {name} is not set"),
            AboutBuildError::Metadata(why) => write!(f, "cargo metadata: {why}"),
            AboutBuildError::Format(why) => write!(f, "cargo metadata printed: {why}"),
            AboutBuildError::Io(path, e) => write!(f, "{}: {e}", path.display()),
            AboutBuildError::Notice(why) => write!(f, "NOTICE: {why}"),
            AboutBuildError::Groups(why) => write!(f, "LICENSE-GROUPS: {why}"),
        }
    }
}

impl std::error::Error for AboutBuildError {}

/// What a piece of NOTICE material is used for: the names of the look's `Use`.
const USES: [(&str, &str); 4] = [
    ("icons", "Icons"),
    ("ui-font", "UiFont"),
    ("app-fonts", "AppFonts"),
    ("logo", "Logo"),
];

/// One block of the NOTICE file's third-party section.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoticeEntry {
    pub name: String,
    pub version: String,
    pub license: String,
    /// The look's `Use` variant, by name.
    pub used_for: &'static str,
    /// What the block says besides its fields: sources, copyright and the license text.
    pub text: String,
}

/// The entries of `notice`'s third-party section. A block starts with a line that is not
/// indented and holds the name; its indented lines follow, and those of the form `Version: …`,
/// `License: …` and `Used for: …` (icons, ui-font, app-fonts, logo) are its fields while the
/// rest, less two spaces of indent, is its text. The section starts after the line of dashes
/// that follows the heading 「Third-party material」.
///
/// # Errors
///
/// [`AboutBuildError::Notice`] when a block lacks its license or its use, or names a use no
/// variant has.
pub fn parse_notice(notice: &str) -> Result<Vec<NoticeEntry>, AboutBuildError> {
    let mut lines = notice
        .lines()
        .skip_while(|l| l.trim() != "Third-party material");
    // The heading and its line of dashes.
    lines.next();
    lines.next();
    let mut blocks: Vec<(String, Vec<String>)> = Vec::new();
    for line in lines {
        if line.trim().is_empty() {
            if let Some((_, body)) = blocks.last_mut() {
                body.push(String::new());
            }
        } else if line.starts_with(' ') {
            if let Some((_, body)) = blocks.last_mut() {
                body.push(line.to_owned());
            }
        } else {
            blocks.push((line.trim().to_owned(), Vec::new()));
        }
    }
    blocks
        .into_iter()
        .map(|(name, body)| entry(name, &body))
        .collect()
}

fn entry(name: String, body: &[String]) -> Result<NoticeEntry, AboutBuildError> {
    let (mut version, mut license, mut used_for) = (String::new(), None, None);
    let mut text = Vec::new();
    for line in body {
        let trimmed = line.trim();
        if let Some(v) = trimmed.strip_prefix("Version:") {
            version = v.trim().to_owned();
        } else if let Some(v) = trimmed.strip_prefix("License:") {
            license = Some(v.trim().to_owned());
        } else if let Some(v) = trimmed.strip_prefix("Used for:") {
            let word = v.trim();
            let found = USES.iter().find(|(key, _)| *key == word);
            used_for = Some(found.map(|(_, variant)| *variant).ok_or_else(|| {
                AboutBuildError::Notice(format!("{name}: \"Used for: {word}\" names no use"))
            })?);
        } else {
            text.push(
                line.strip_prefix("  ")
                    .unwrap_or(line)
                    .trim_end()
                    .to_owned(),
            );
        }
    }
    let license =
        license.ok_or_else(|| AboutBuildError::Notice(format!("{name}: no \"License:\" line")))?;
    let used_for = used_for
        .ok_or_else(|| AboutBuildError::Notice(format!("{name}: no \"Used for:\" line")))?;
    Ok(NoticeEntry {
        name,
        version,
        license,
        used_for,
        text: text.join("\n").trim().to_owned(),
    })
}

/// One row of the open-source list as the groups file writes it: its name, the names of what it
/// stands for (a name ending in `*` stands for every name it starts), and the ids of its uses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupSpec {
    pub name: String,
    pub members: Vec<String>,
    pub uses: Vec<String>,
}

impl GroupSpec {
    /// Whether the entry named `name` is a member of the group.
    #[must_use]
    pub fn holds(&self, name: &str) -> bool {
        self.members.iter().any(|m| match m.strip_suffix('*') {
            Some(prefix) => name.starts_with(prefix),
            None => m == name,
        })
    }
}

/// The groups of `groups`, a file of blocks: a line that is not indented holds a group's name,
/// and its indented lines `Members: a, b*, …` and `Uses: id, …` follow. The lines before the first
/// block whose next lines carry both fields are its preamble and are skipped.
///
/// # Errors
///
/// [`AboutBuildError::Groups`] when a block lacks its members or its uses.
pub fn parse_groups(groups: &str) -> Result<Vec<GroupSpec>, AboutBuildError> {
    let list = |v: &str| -> Vec<String> {
        v.split(',')
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .collect()
    };
    // A block's name, then its members and its uses once their lines are read.
    type Block = (String, Option<Vec<String>>, Option<Vec<String>>);
    let mut blocks: Vec<Block> = Vec::new();
    for line in groups.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if !line.starts_with(' ') {
            blocks.push((trimmed.to_owned(), None, None));
        } else if let Some((_, members, uses)) = blocks.last_mut() {
            if let Some(v) = trimmed.strip_prefix("Members:") {
                *members = Some(list(v));
            } else if let Some(v) = trimmed.strip_prefix("Uses:") {
                *uses = Some(list(v));
            }
        }
    }
    blocks
        .into_iter()
        // The preamble's lines are blocks with neither field.
        .filter(|(_, members, uses)| members.is_some() || uses.is_some())
        .map(|(name, members, uses)| match (members, uses) {
            (Some(members), Some(uses)) if !members.is_empty() && !uses.is_empty() => {
                Ok(GroupSpec {
                    name,
                    members,
                    uses,
                })
            }
            _ => Err(AboutBuildError::Groups(format!(
                "{name}: a group names its members and its uses"
            ))),
        })
        .collect()
}

#[derive(Deserialize)]
struct Metadata {
    packages: Vec<Package>,
    workspace_members: Vec<String>,
    workspace_root: PathBuf,
    resolve: Resolve,
}

#[derive(Deserialize)]
struct Package {
    id: String,
    name: String,
    version: String,
    license: Option<String>,
    source: Option<String>,
    manifest_path: PathBuf,
}

#[derive(Deserialize)]
struct Resolve {
    nodes: Vec<Node>,
}

#[derive(Deserialize)]
struct Node {
    id: String,
    deps: Vec<Dep>,
}

#[derive(Deserialize)]
struct Dep {
    pkg: String,
    dep_kinds: Vec<DepKind>,
}

#[derive(Deserialize)]
struct DepKind {
    kind: Option<String>,
}

impl Dep {
    /// Whether the app ships what the edge leads to: a normal or a build dependency, not one
    /// that only tests and examples use.
    fn shipped(&self) -> bool {
        self.dep_kinds
            .iter()
            .any(|k| k.kind.as_deref() != Some("dev"))
    }
}

/// One library of the list, before it is written out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Library {
    pub name: String,
    pub version: String,
    pub license: String,
    /// The crates that depend on it directly, the workspace's own first, then by name.
    pub used_by: Vec<String>,
    /// The text of its license files, `None` when its package carries none.
    pub text: Option<String>,
}

/// The libraries the package named `root` ships, from `cargo metadata`'s output `metadata`.
///
/// # Errors
///
/// [`AboutBuildError::Format`] when the output does not parse or lacks `root`.
pub fn libraries(metadata: &str, root: &str) -> Result<Vec<Library>, AboutBuildError> {
    let metadata: Metadata =
        serde_json::from_str(metadata).map_err(|e| AboutBuildError::Format(e.to_string()))?;
    let packages: HashMap<&str, &Package> = metadata
        .packages
        .iter()
        .map(|p| (p.id.as_str(), p))
        .collect();
    let nodes: HashMap<&str, &Node> = metadata
        .resolve
        .nodes
        .iter()
        .map(|n| (n.id.as_str(), n))
        .collect();
    let root_id = metadata
        .packages
        .iter()
        .find(|p| p.name == root)
        .map(|p| p.id.as_str())
        .ok_or_else(|| AboutBuildError::Format(format!("no package named {root}")))?;
    let members: BTreeSet<&str> = metadata
        .workspace_members
        .iter()
        .map(String::as_str)
        .collect();
    let mut reached: BTreeSet<&str> = BTreeSet::new();
    let mut open = vec![root_id];
    let mut used_by: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    while let Some(id) = open.pop() {
        if !reached.insert(id) {
            continue;
        }
        let Some(node) = nodes.get(id) else {
            continue;
        };
        for dep in node.deps.iter().filter(|d| d.shipped()) {
            used_by.entry(dep.pkg.as_str()).or_default().insert(id);
            open.push(dep.pkg.as_str());
        }
    }
    let mut out = Vec::new();
    for id in &reached {
        if members.contains(id) {
            continue;
        }
        let Some(package) = packages.get(id) else {
            continue;
        };
        let mut users: Vec<&Package> = used_by
            .get(id)
            .into_iter()
            .flatten()
            .filter_map(|user| packages.get(user).copied())
            .collect();
        users.sort_by_key(|p| (!members.contains(p.id.as_str()), p.name.clone()));
        let mut names: Vec<String> = users.iter().map(|p| p.name.clone()).collect();
        names.dedup();
        out.push(Library {
            name: package.name.clone(),
            version: package.version.clone(),
            license: package.license.clone().unwrap_or_default(),
            used_by: names,
            text: license_text(package),
        });
    }
    out.sort_by(|a, b| {
        (a.name.to_lowercase(), &a.version).cmp(&(b.name.to_lowercase(), &b.version))
    });
    Ok(out)
}

/// The license files of `package`: those in its folder, and for a package that is a folder of
/// a checkout (a git dependency, whose license stands at the repository's root) those of the
/// nearest folder above it that has any.
fn license_text(package: &Package) -> Option<String> {
    let folder = package.manifest_path.parent()?;
    let from_registry = package
        .source
        .as_deref()
        .is_some_and(|s| s.starts_with("registry+"));
    let mut candidates = vec![folder];
    if !from_registry {
        candidates.extend(folder.ancestors().skip(1).take(3));
    }
    for candidate in candidates {
        let files = license_files(candidate);
        if files.is_empty() {
            continue;
        }
        let texts: Vec<String> = files
            .iter()
            .filter_map(|f| std::fs::read(f).ok())
            .map(|bytes| String::from_utf8_lossy(&bytes).trim().to_owned())
            .collect();
        return Some(texts.join("\n\n"));
    }
    None
}

/// The files of `folder` that carry a license: `LICENSE`, `LICENCE`, `COPYING` and
/// `UNLICENSE`, with any suffix, in name order.
fn license_files(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .map(|e| e.path())
        .filter(|path| {
            path.file_name().is_some_and(|n| {
                let lower = n.to_string_lossy().to_lowercase();
                ["license", "licence", "copying", "unlicense"]
                    .iter()
                    .any(|prefix| lower.starts_with(prefix))
            })
        })
        .collect();
    files.sort();
    files
}

/// The Rust source of `ABOUT`: the libraries and the NOTICE material in one list, each license
/// text once, and the rows of `groups` over that list, each naming its members by their place in
/// it. `about` is the path of the module that defines `AboutInfo` and its parts
/// (`typecore_look::about`).
///
/// # Errors
///
/// [`AboutBuildError::Groups`] when a group names nothing in the list or an entry falls in two
/// groups. A member that names nothing is allowed while another member of its group does: the
/// desktop and the web app read the same groups and ship different crates (`egui-winit` only on
/// the desktop).
pub fn render(
    about: &str,
    version: &str,
    commit: Option<&str>,
    libraries: &[Library],
    notice: &[NoticeEntry],
    groups: &[GroupSpec],
) -> Result<String, AboutBuildError> {
    let mut texts: Vec<String> = Vec::new();
    let mut index_of = |text: &str| -> usize {
        match texts.iter().position(|t| t == text) {
            Some(i) => i,
            None => {
                texts.push(text.to_owned());
                texts.len() - 1
            }
        }
    };
    // (sort key, name, license, source line)
    let mut rows: Vec<(String, String, String, String)> = Vec::new();
    for library in libraries {
        let text = library.text.as_deref().map(&mut index_of);
        let (shown, more) = library
            .used_by
            .split_at(library.used_by.len().min(USED_BY_NAMED));
        let names = shown
            .iter()
            .map(|n| format!("{n:?}"))
            .collect::<Vec<_>>()
            .join(", ");
        rows.push((
            library.name.to_lowercase(),
            library.name.clone(),
            library.license.clone(),
            format!(
                "    License {{ name: {:?}, version: {:?}, license: {:?}, used_by: UsedBy::Crates {{ names: &[{names}], more: {} }}, text: {} }},\n",
                library.name,
                library.version,
                library.license,
                more.len(),
                option(text),
            ),
        ));
    }
    for item in notice {
        let text = (!item.text.is_empty()).then(|| index_of(&item.text));
        rows.push((
            item.name.to_lowercase(),
            item.name.clone(),
            item.license.clone(),
            format!(
                "    License {{ name: {:?}, version: {:?}, license: {:?}, used_by: UsedBy::Purpose(Use::{}), text: {} }},\n",
                item.name,
                item.version,
                item.license,
                item.used_for,
                option(text),
            ),
        ));
    }
    rows.sort();
    let mut grouped: Vec<Option<&str>> = vec![None; rows.len()];
    let mut group_rows = String::new();
    for group in groups {
        if !rows.iter().any(|(_, name, _, _)| group.holds(name)) {
            return Err(AboutBuildError::Groups(format!(
                "{}: names nothing the app ships",
                group.name
            )));
        }
        let mut members = Vec::new();
        let mut licenses: Vec<&str> = Vec::new();
        for (index, (_, name, license, _)) in rows.iter().enumerate() {
            if !group.holds(name) {
                continue;
            }
            if let Some(other) = grouped[index] {
                return Err(AboutBuildError::Groups(format!(
                    "{name} is in both {other} and {}",
                    group.name
                )));
            }
            grouped[index] = Some(&group.name);
            members.push(index.to_string());
            if !licenses.contains(&license.as_str()) {
                licenses.push(license);
            }
        }
        let uses = group
            .uses
            .iter()
            .map(|id| format!("{:?}", format!("about-licenses-use-{id}")))
            .collect::<Vec<_>>()
            .join(", ");
        let _ = writeln!(
            group_rows,
            "    LicenseGroup {{ name: {:?}, license: {:?}, uses: &[{uses}], members: &[{}] }},",
            group.name,
            licenses.join(" · "),
            members.join(", "),
        );
    }
    let mut out = String::new();
    out.push_str("// Generated by typecore-about-build; do not edit.\n");
    let _ = write!(
        out,
        "use {about}::{{AboutInfo, License, LicenseGroup, Use, UsedBy}};\n\n"
    );
    out.push_str("const TEXTS: &[&str] = &[\n");
    for text in &texts {
        let _ = writeln!(out, "    {text:?},");
    }
    out.push_str("];\n\nconst LICENSES: &[License] = &[\n");
    for (_, _, _, row) in &rows {
        out.push_str(row);
    }
    out.push_str("];\n\nconst GROUPS: &[LicenseGroup] = &[\n");
    out.push_str(&group_rows);
    let _ = write!(
        out,
        "];\n\n/// The about data of this build.\npub const ABOUT: AboutInfo = AboutInfo {{\n    version: {version:?},\n    commit: {},\n    licenses: LICENSES,\n    groups: GROUPS,\n    texts: TEXTS,\n}};\n",
        match commit {
            Some(c) => format!("Some({c:?})"),
            None => "None".to_owned(),
        },
    );
    Ok(out)
}

fn option(index: Option<usize>) -> String {
    match index {
        Some(i) => format!("Some({i})"),
        None => "None".to_owned(),
    }
}

/// The short id of the commit checked out in `folder`, `None` when `folder` is not in a git
/// checkout or git is not there.
#[must_use]
pub fn commit_of(folder: &Path) -> Option<String> {
    let out = Command::new("git")
        .args(["rev-parse", "--short=7", "HEAD"])
        .current_dir(folder)
        .output()
        .ok()?;
    let id = String::from_utf8(out.stdout).ok()?.trim().to_owned();
    (out.status.success() && !id.is_empty()).then_some(id)
}

/// The files whose change moves the commit: git's `HEAD` and the ref it names.
fn commit_inputs(folder: &Path) -> Vec<PathBuf> {
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .args(args)
            .current_dir(folder)
            .output()
            .ok()?;
        let text = String::from_utf8(out.stdout).ok()?.trim().to_owned();
        (out.status.success() && !text.is_empty()).then_some(text)
    };
    let Some(dir) = git(&["rev-parse", "--absolute-git-dir"]).map(PathBuf::from) else {
        return Vec::new();
    };
    let mut files = vec![dir.join("HEAD"), dir.join("packed-refs")];
    if let Some(reference) = git(&["symbolic-ref", "-q", "HEAD"]) {
        files.push(dir.join(reference));
    }
    files
}

fn var(name: &'static str) -> Result<String, AboutBuildError> {
    std::env::var(name).map_err(|_| AboutBuildError::Environment(name))
}

/// What `cargo metadata` prints for the package in `manifest_dir` built for `target`: the
/// dependency graph with only the dependencies that target builds, so a build lists what it
/// ships and not what another platform's build would (a macOS build names no Windows or
/// Wayland crate).
///
/// # Errors
///
/// [`AboutBuildError::Metadata`] when cargo does not run or refuses, and
/// [`AboutBuildError::Format`] when what it prints is not text.
pub fn metadata_for(manifest_dir: &Path, target: &str) -> Result<String, AboutBuildError> {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned());
    let output = Command::new(cargo)
        .args(["metadata", "--format-version", "1", "--locked", "--offline"])
        .args(["--filter-platform", target])
        .current_dir(manifest_dir)
        .output()
        .map_err(|e| AboutBuildError::Metadata(e.to_string()))?;
    if !output.status.success() {
        return Err(AboutBuildError::Metadata(
            String::from_utf8_lossy(&output.stderr).into_owned(),
        ));
    }
    String::from_utf8(output.stdout).map_err(|e| AboutBuildError::Format(e.to_string()))
}

/// Generates `about.rs` into `OUT_DIR` for the package being built, its `ABOUT` of the
/// `AboutInfo` that the module at path `about` defines, and tells cargo which files make the
/// build script run again. Called from a build script.
///
/// # Errors
///
/// [`AboutBuildError`] when the dependency tree or the NOTICE file cannot be read.
pub fn generate(about: &str) -> Result<(), AboutBuildError> {
    let manifest_dir = PathBuf::from(var("CARGO_MANIFEST_DIR")?);
    let out_dir = PathBuf::from(var("OUT_DIR")?);
    let package = var("CARGO_PKG_NAME")?;
    let version = var("CARGO_PKG_VERSION")?;
    let metadata = metadata_for(&manifest_dir, &var("TARGET")?)?;
    let root: Metadata =
        serde_json::from_str(&metadata).map_err(|e| AboutBuildError::Format(e.to_string()))?;
    let notice_path = root.workspace_root.join("NOTICE");
    let notice = std::fs::read_to_string(&notice_path)
        .map_err(|e| AboutBuildError::Io(notice_path.clone(), e))?;
    let libraries = libraries(&metadata, &package)?;
    // The groups are optional: without the file every entry is one of the other libraries.
    let groups_path = root.workspace_root.join(GROUPS_FILE);
    let groups = match std::fs::read_to_string(&groups_path) {
        Ok(text) => parse_groups(&text)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(AboutBuildError::Io(groups_path, e)),
    };
    let source = render(
        about,
        &version,
        commit_of(&manifest_dir).as_deref(),
        &libraries,
        &parse_notice(&notice)?,
        &groups,
    )?;
    let target = out_dir.join("about.rs");
    std::fs::write(&target, source).map_err(|e| AboutBuildError::Io(target, e))?;
    println!("cargo:rerun-if-changed={}", notice_path.display());
    println!("cargo:rerun-if-changed={}", groups_path.display());
    println!(
        "cargo:rerun-if-changed={}",
        root.workspace_root.join("Cargo.lock").display()
    );
    for input in commit_inputs(&manifest_dir) {
        println!("cargo:rerun-if-changed={}", input.display());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    /// The module the apps' about data is generated against.
    const LOOK: &str = "typecore_look::about";

    const NOTICE: &str = "App\nCopyright\n\nThird-party material\n--------------------\n\n  A note before any block.\n\nIcons Pack\n  Version: 1.2\n  License: MIT\n  Used for: icons\n  Source: somewhere\n\n  MIT License\n\n  Permission is hereby granted.\n\nA Font\n  License: OFL-1.1\n  Used for: ui-font\n\n  The font license.\n";

    #[test]
    fn a_notice_block_gives_its_fields_and_its_text() {
        let entries = parse_notice(NOTICE).unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].name, "Icons Pack");
        assert_eq!(entries[0].version, "1.2");
        assert_eq!(entries[0].license, "MIT");
        assert_eq!(entries[0].used_for, "Icons");
        assert_eq!(
            entries[0].text,
            "Source: somewhere\n\nMIT License\n\nPermission is hereby granted."
        );
        assert_eq!(entries[1].name, "A Font");
        assert_eq!(entries[1].version, "");
        assert_eq!(entries[1].used_for, "UiFont");
    }

    #[test]
    fn a_notice_block_without_a_license_or_with_an_unknown_use_is_refused() {
        let no_license = "Third-party material\n---\n\nX\n  Used for: logo\n";
        assert!(matches!(
            parse_notice(no_license),
            Err(AboutBuildError::Notice(_))
        ));
        let no_use = "Third-party material\n---\n\nX\n  License: MIT\n";
        assert!(matches!(
            parse_notice(no_use),
            Err(AboutBuildError::Notice(_))
        ));
        let unknown = "Third-party material\n---\n\nX\n  License: MIT\n  Used for: sounds\n";
        assert!(matches!(
            parse_notice(unknown),
            Err(AboutBuildError::Notice(_))
        ));
    }

    #[test]
    fn the_repository_notice_parses_and_every_block_carries_a_text() {
        let notice = include_str!("../../../NOTICE");
        let entries = parse_notice(notice).unwrap();
        assert!(entries.len() >= 10, "{}", entries.len());
        for entry in &entries {
            assert!(!entry.text.is_empty(), "{} has no text", entry.name);
        }
        assert!(entries.iter().any(|e| e.name == "SlideGlance logo"));
    }

    /// The logo is the original repository's `icon.svg` copied into the viewer's assets, and the
    /// icons are the Fluent designs: each is named in the NOTICE with its source, where it was
    /// copied to, and its license text.
    #[test]
    fn the_logo_and_the_icons_are_named_in_the_notice_with_their_source_and_license_text() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let entries = parse_notice(include_str!("../../../NOTICE")).unwrap();
        let named = |name: &str| {
            entries
                .iter()
                .find(|e| e.name == name)
                .unwrap_or_else(|| panic!("the NOTICE has no block for {name}"))
        };
        let logo = named("SlideGlance logo");
        assert_eq!(logo.used_for, "Logo");
        assert!(logo.text.contains("apps/landing/icon.svg"), "{}", logo.text);
        let copied = logo
            .text
            .split("copied unchanged to")
            .nth(1)
            .and_then(|rest| rest.split_whitespace().next())
            .map(|path| path.trim_end_matches('.'))
            .expect("the block says where the logo was copied to");
        assert!(root.join(copied).is_file(), "{copied} is not a file");
        assert!(logo.text.contains("Permission is hereby granted"));

        let icons = named("Fluent UI System Icons");
        assert_eq!(icons.used_for, "Icons");
        assert_eq!(icons.license, "MIT");
        assert!(icons.text.contains("fluentui-system-icons"));
        assert!(icons.text.contains("Permission is hereby granted"));
        assert!(
            icons
                .text
                .contains("Copyright (c) 2020 Microsoft Corporation")
        );
        let folder = icons
            .text
            .split("copied unchanged to")
            .nth(1)
            .and_then(|rest| rest.split_whitespace().next())
            .map(|path| path.trim_end_matches('.').trim_end_matches("*.svg"))
            .expect("the block says where the icons were copied to");
        assert!(root.join(folder).is_dir(), "{folder} is not a folder");
    }

    /// A tree: `app` (workspace) -> `lib` (registry) -> `leaf`; `lib` also dev-depends on
    /// `tester`, which only tests use.
    fn metadata(dir: &Path) -> String {
        let manifest = |name: &str| dir.join(name).join("Cargo.toml").display().to_string();
        let package = |name: &str, license: &str, source: &str| {
            format!(
                r#"{{"id":"{name} 1.0.0","name":"{name}","version":"1.0.0","license":{license},"source":{source},"manifest_path":{:?}}}"#,
                manifest(name)
            )
        };
        let registry = r#""registry+https://github.com/rust-lang/crates.io-index""#;
        format!(
            r#"{{"packages":[{},{},{},{}],"workspace_members":["app 1.0.0"],"workspace_root":{:?},
            "resolve":{{"nodes":[
              {{"id":"app 1.0.0","deps":[{{"pkg":"lib 1.0.0","dep_kinds":[{{"kind":null}}]}}]}},
              {{"id":"lib 1.0.0","deps":[{{"pkg":"leaf 1.0.0","dep_kinds":[{{"kind":null}}]}},{{"pkg":"tester 1.0.0","dep_kinds":[{{"kind":"dev"}}]}}]}},
              {{"id":"leaf 1.0.0","deps":[]}},
              {{"id":"tester 1.0.0","deps":[]}}
            ]}}}}"#,
            package("app", "\"MIT\"", "null"),
            package("lib", "\"MIT OR Apache-2.0\"", registry),
            package("leaf", "null", registry),
            package("tester", "\"MIT\"", registry),
            dir.display().to_string(),
        )
    }

    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("slideglance-about-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_libraries_are_what_the_app_ships_with_who_uses_them_and_their_texts() {
        let dir = scratch("libraries");
        for name in ["lib", "leaf", "tester"] {
            std::fs::create_dir_all(dir.join(name)).unwrap();
        }
        std::fs::write(dir.join("lib/LICENSE-MIT"), "MIT text\n").unwrap();
        std::fs::write(dir.join("lib/LICENSE-APACHE"), "Apache text\n").unwrap();
        std::fs::write(dir.join("lib/README.md"), "not a license").unwrap();
        let found = libraries(&metadata(&dir), "app").unwrap();
        let names: Vec<&str> = found.iter().map(|l| l.name.as_str()).collect();
        // The app itself is a workspace member and the tester is a dev dependency.
        assert_eq!(names, ["leaf", "lib"]);
        let lib = &found[1];
        assert_eq!(lib.license, "MIT OR Apache-2.0");
        assert_eq!(lib.used_by, ["app"]);
        assert_eq!(lib.text.as_deref(), Some("Apache text\n\nMIT text"));
        let leaf = &found[0];
        assert_eq!(leaf.used_by, ["lib"]);
        assert_eq!(leaf.license, "");
        // A registry package's license is its own folder's: none above it is looked at.
        assert_eq!(leaf.text, None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The desktop app's list for each target holds the crates that target builds and none
    /// another platform's build would: the macOS list has the macOS accessibility adapter and
    /// no Windows, Linux or Wayland crate, and the Windows list the other way round.
    #[test]
    fn each_target_lists_only_the_crates_it_builds() {
        let desktop = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/desktop");
        let names = |target: &str| -> BTreeSet<String> {
            let metadata = metadata_for(&desktop, target).unwrap();
            libraries(&metadata, "slideglance-viewer-desktop")
                .unwrap()
                .into_iter()
                .map(|l| l.name)
                .collect()
        };
        let elsewhere = [
            "accesskit_windows",
            "accesskit_unix",
            "atspi",
            "sctk-adwaita",
        ];
        let mac = names("x86_64-apple-darwin");
        assert!(mac.contains("accesskit_macos"));
        for name in elsewhere {
            assert!(!mac.contains(name), "{name} in the macOS list");
        }
        let windows = names("x86_64-pc-windows-msvc");
        assert!(windows.contains("accesskit_windows"));
        assert!(!windows.contains("accesskit_macos"));
        assert!(!windows.contains("sctk-adwaita"));
    }

    #[test]
    fn a_text_shared_by_two_entries_is_written_once_and_the_rest_name_and_count_the_users() {
        let library = |name: &str, used_by: &[&str]| Library {
            name: name.to_owned(),
            version: "1.0.0".to_owned(),
            license: "MIT".to_owned(),
            used_by: used_by.iter().map(|s| (*s).to_owned()).collect(),
            text: Some("MIT text".to_owned()),
        };
        let source = render(
            LOOK,
            "1.2.3",
            Some("abc1234"),
            &[
                library("a", &["x", "y", "z", "w", "v"]),
                library("b", &["x"]),
            ],
            &[],
            &[],
        )
        .unwrap();
        assert_eq!(source.matches("\"MIT text\"").count(), 1);
        assert!(source.contains("names: &[\"x\", \"y\", \"z\"], more: 2"));
        assert!(source.contains("version: \"1.2.3\""));
        assert!(source.contains("commit: Some(\"abc1234\")"));
        let without = render(LOOK, "1.2.3", None, &[], &[], &[]).unwrap();
        assert!(without.contains("commit: None"));
    }

    const GROUPS: &str = "A preamble line.\n\nOne\n  Members: a, b*\n  Uses: screen, copy\n\nTwo\n  Members: Icons Pack\n  Uses: icons\n";

    #[test]
    fn a_group_block_gives_its_members_and_its_uses_after_the_preamble() {
        let groups = parse_groups(GROUPS).unwrap();
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].members, ["a", "b*"]);
        assert_eq!(groups[0].uses, ["screen", "copy"]);
        assert!(groups[0].holds("bee") && !groups[0].holds("abe"));
        assert!(parse_groups("Three\n  Members: a\n").is_err());
    }

    fn library(name: &str) -> Library {
        Library {
            name: name.to_owned(),
            version: "1.0.0".to_owned(),
            license: "MIT".to_owned(),
            used_by: vec!["x".to_owned()],
            text: Some(format!("{name} text")),
        }
    }

    /// A group names its members by their place in the sorted list, the crates and the NOTICE
    /// material alike; a member another app ships is passed over, while a group that names
    /// nothing the app ships, or an entry in two groups, is refused.
    #[test]
    fn the_groups_name_their_members_by_place_and_refuse_what_is_not_shipped() {
        let notice = parse_notice(NOTICE).unwrap();
        let groups = parse_groups(GROUPS).unwrap();
        let source = render(
            LOOK,
            "1.0.0",
            None,
            &[library("a"), library("bee"), library("c")],
            &notice,
            &groups,
        )
        .unwrap();
        // Sorted: a, A Font, bee, c, Icons Pack.
        assert!(source.contains("LicenseGroup { name: \"One\", license: \"MIT\", uses: &[\"about-licenses-use-screen\", \"about-licenses-use-copy\"], members: &[0, 2] }"), "{source}");
        assert!(source.contains("LicenseGroup { name: \"Two\", license: \"MIT\", uses: &[\"about-licenses-use-icons\"], members: &[4] }"), "{source}");
        let elsewhere = parse_groups("One\n  Members: a, gone\n  Uses: screen\n").unwrap();
        assert!(render(LOOK, "1.0.0", None, &[library("a")], &[], &elsewhere).is_ok());
        let stale = parse_groups("One\n  Members: gone\n  Uses: screen\n").unwrap();
        assert!(render(LOOK, "1.0.0", None, &[library("a")], &[], &stale).is_err());
        let twice =
            parse_groups("One\n  Members: a\n  Uses: screen\nTwo\n  Members: a*\n  Uses: copy\n")
                .unwrap();
        assert!(render(LOOK, "1.0.0", None, &[library("a")], &[], &twice).is_err());
    }

    /// Every use the repository's groups name has its name in each language the apps ship.
    #[test]
    fn every_use_of_the_repositorys_groups_has_its_name_in_both_languages() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let groups = parse_groups(&fs::read_to_string(root.join(GROUPS_FILE)).unwrap()).unwrap();
        for lang in ["ko", "en"] {
            // The names stand in the look's strings or in a product's, each crate's about.ftl.
            let strings: String = fs::read_dir(root.join("crates"))
                .unwrap()
                .filter_map(Result::ok)
                .filter_map(|entry| {
                    fs::read_to_string(entry.path().join(format!("strings/{lang}/about.ftl"))).ok()
                })
                .collect();
            for group in &groups {
                for id in &group.uses {
                    assert!(
                        strings
                            .lines()
                            .any(|l| l.starts_with(&format!("about-licenses-use-{id} ="))),
                        "{lang}: no name for the use {id} of {}",
                        group.name
                    );
                }
            }
        }
    }
}
