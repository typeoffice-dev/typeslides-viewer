//! Where a file link of a document points (viewer.md 「하이퍼링크와 동작」), checked before and
//! after the person confirms it. A document is untrusted input, so the target passes these steps in order, and any failing step refuses
//! it.
//!
//! Before the confirmation, nothing asks the file system ([`lexical`]):
//!
//! 1. The text, `%XX` escapes decoded, is read as a local path: a `file:` URL with no host or
//!    `localhost`, a disk drive path, an absolute or a relative path. A network or device path
//!    (`\\server`, `//server`, `\\?\UNC\`, `\\.\pipe`, `\??\`, a `file:` URL naming another
//!    host), any prefix other than a disk drive (`std::path::Prefix::Disk` on Windows) and any
//!    other scheme are refused ([`Refusal::Remote`], [`Refusal::Kind`]). So is a component holding
//!    `?`, `*`, `"`, `<`, `>` or `|`.
//! 2. The path is normalized as Windows reads it: every component loses its trailing dots and
//!    spaces (`tool.exe.` and `tool.exe ` name `tool.exe`), and a `:` after the drive prefix (an
//!    alternate data stream, `notes.txt:run.exe`) is refused.
//! 3. The extension of the path must be in [`OPENED`].
//!
//! A product may skip the confirmation for some kinds when the path is proven to lie on this
//! computer's own disks without reading it ([`proven_local`]): the press on the link is the
//! confirmation, and the checks below run at once.
//!
//! After the confirmation ([`confirmed`]), the path is resolved by the file system, symbolic
//! links followed. The final target must be on a local file system (`local_fs`), be a file
//! that is not marked executable and have its extension in [`OPENED`]; a missing target is
//! refused ([`Refusal::Missing`]). A path that resolves elsewhere than the one confirmed is asked
//! about again with its resolved path.
//!
//! The list of kinds opened is an allowlist of documents without macros, pictures, sound and
//! video. Everything else is refused, macro-enabled Office formats (`docm`, `xlsm`, `pptm`) and
//! the legacy binary Office formats, which can hold macros, included, and so are `htm` and
//! `html`, which run scripts in the browser that opens them. A link may point anywhere on the
//! computer's own disks; the confirmation shows the whole path.

//!
//! In a browser a page holds only the files it was given: [`in_folder`] reads a link as a path
//! inside the document's folder, and the checks that ask the file system are not built.
//!
//! Bound: nothing is kept; each call reads the link, and the file system or the system's mount
//! table once.

#[cfg(not(target_arch = "wasm32"))]
mod local_fs;

#[cfg(not(target_arch = "wasm32"))]
use std::fs::Metadata;
#[cfg(not(target_arch = "wasm32"))]
use std::path::{Component, Path, PathBuf};

#[cfg(not(target_arch = "wasm32"))]
pub use local_fs::{Mount, NotProven, PathProbe, SystemProbe, mounts, proven_local};

/// The name a dialog shows for the file `file` names: its last path segment, decoded.
pub fn file_name(file: &str) -> String {
    let decoded = percent_decoded(file.strip_prefix("file://").unwrap_or(file));
    decoded
        .rsplit(['/', '\\'])
        .find(|s| !s.is_empty())
        .unwrap_or(&decoded)
        .to_owned()
}

/// `text` with its `%XX` escapes decoded as UTF-8; an escape that is not one is kept as it is.
pub fn percent_decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = |b: u8| (b as char).to_digit(16);
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(h), Some(l)) = (hex(bytes[i + 1]), hex(bytes[i + 2]))
        {
            out.push((h * 16 + l) as u8);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The path below the document's folder a link names, as the folder's files are keyed: `%XX`
/// escapes decoded, `.` dropped and `..` taken back. `None` for a link that names no file of the
/// folder: a scheme, an absolute or a drive path, a network path, or a path that climbs out of
/// the folder. A browser holds only the files of the folder the person picked, so a link reaches
/// no other.
pub fn in_folder(link: &str) -> Option<String> {
    let decoded = percent_decoded(link.trim());
    if decoded.starts_with(['/', '\\']) || decoded.contains(':') || decoded.contains('\0') {
        return None;
    }
    let mut parts: Vec<&str> = Vec::new();
    for part in decoded.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            name => parts.push(name),
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

/// The file kinds a link opens, by lowercase extension: documents without macros, pictures,
/// sound and video.
#[cfg(not(target_arch = "wasm32"))]
pub const OPENED: [&str; 34] = [
    // Documents.
    "pdf", "txt", "rtf", "csv", "md", "docx", "dotx", "xlsx", "xltx", "pptx", "ppsx", "potx", "odt",
    "ods", "odp", // Pictures.
    "png", "jpg", "jpeg", "gif", "bmp", "tif", "tiff", "heic", "webp", // Sound and video.
    "mp3", "m4a", "wav", "aac", "aiff", "mp4", "m4v", "mov", "avi", "wmv",
];

/// The system's table of mounts as one sitting with a document read it: read at the first link
/// press that needs it and kept until the sitting ends, so it asks the system once. `None` inside
/// when it could not be read: nothing is proven local then.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
pub struct MountTable(Option<Option<Vec<Mount>>>);

#[cfg(not(target_arch = "wasm32"))]
impl MountTable {
    /// Whether `path` is proven to lie on this computer's own disks without reading anything of
    /// it on another mount ([`proven_local`]).
    pub fn proves_local(&mut self, path: &Path) -> bool {
        let table = self.0.get_or_insert_with(|| mounts().ok());
        table
            .as_deref()
            .is_some_and(|table| proven_local(path, table, &SystemProbe).is_ok())
    }

    /// Lets the table go: the sitting ended.
    pub fn forget(&mut self) {
        self.0 = None;
    }

    /// Whether the table was read during this sitting.
    pub fn read(&self) -> bool {
        self.0.is_some()
    }
}

/// Why a file link is not opened.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg(not(target_arch = "wasm32"))]
pub enum Refusal {
    /// A file on another computer, a network share or a device.
    Remote,
    /// A kind of file links do not open, a path that names a stream or another scheme: `name`
    /// is what the dialog calls it.
    Kind { name: String },
    /// Nothing at `looked`, where the path resolves before symbolic links are followed.
    Missing { looked: PathBuf },
}

/// The path `link` names, a relative one read in the folder `base` (the linking document's),
/// checked without asking the file system; or why it is not opened.
#[cfg(not(target_arch = "wasm32"))]
pub fn lexical(link: &str, base: Option<&Path>) -> Result<PathBuf, Refusal> {
    lexical_of(link, base, &OPENED)
}

/// [`lexical`] for a link whose file is one of `kinds` (lowercase extensions) rather than one of
/// [`OPENED`]: a caption track a media player reads, which no link opens.
#[cfg(not(target_arch = "wasm32"))]
pub fn lexical_of(link: &str, base: Option<&Path>, kinds: &[&str]) -> Result<PathBuf, Refusal> {
    let local = local_path(link)?;
    let path = normalized(&local)?;
    let path = if path.is_absolute() || has_drive(&local) {
        path
    } else {
        match base {
            Some(base) => base.join(path),
            None => return Err(Refusal::Missing { looked: path }),
        }
    };
    if !allowed(&path, kinds) {
        return Err(Refusal::Kind {
            name: name_of(&path),
        });
    }
    Ok(path)
}

/// The file the confirmed `path` resolves to, symbolic links followed, checked on the file
/// system; or why it is not opened.
#[cfg(not(target_arch = "wasm32"))]
pub fn confirmed(path: &Path) -> Result<PathBuf, Refusal> {
    confirmed_of(path, &OPENED)
}

/// [`confirmed`] for a file whose kind is one of `kinds` (lowercase extensions): the file it
/// resolves to must be one of them too.
#[cfg(not(target_arch = "wasm32"))]
pub fn confirmed_of(path: &Path, kinds: &[&str]) -> Result<PathBuf, Refusal> {
    let missing = || Refusal::Missing {
        looked: path.to_path_buf(),
    };
    let target = std::fs::canonicalize(path).map_err(|_| missing())?;
    if !local_fs::is_local(&target).map_err(|_| missing())? {
        return Err(Refusal::Remote);
    }
    let meta = std::fs::metadata(&target).map_err(|_| missing())?;
    if !meta.is_file() || executable(&meta) || !allowed(&target, kinds) {
        return Err(Refusal::Kind {
            name: name_of(&target),
        });
    }
    Ok(target)
}

/// The file `link` points to read in `base`: [`lexical`], then [`confirmed`].
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
fn checked(link: &str, base: Option<&Path>) -> Result<PathBuf, Refusal> {
    confirmed(&lexical(link, base)?)
}

/// Whether `path`'s lowercase extension is one of `kinds`.
#[cfg(not(target_arch = "wasm32"))]
pub fn allowed(path: &Path, kinds: &[&str]) -> bool {
    path.extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .is_some_and(|e| kinds.contains(&e.as_str()))
}

/// The name a refusal shows for `path`: its last component.
#[cfg(not(target_arch = "wasm32"))]
fn name_of(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// The local path `link` names, `%XX` escapes decoded, or why it names none: a `file:` URL with
/// another host, a network or device path and any other scheme are refused.
#[cfg(not(target_arch = "wasm32"))]
fn local_path(link: &str) -> Result<String, Refusal> {
    let text = link.trim();
    let lower = text.to_ascii_lowercase();
    let path = if lower.starts_with("file:") {
        let rest = &text["file:".len()..];
        if let Some(after) = rest.strip_prefix("///") {
            format!("/{after}")
        } else if rest.to_ascii_lowercase().starts_with("//localhost/") {
            rest["//localhost".len()..].to_owned()
        } else if rest.starts_with("//") || rest.starts_with("\\\\") {
            return Err(Refusal::Remote);
        } else {
            rest.to_owned()
        }
    } else {
        text.to_owned()
    };
    let mut path = percent_decoded(&path);
    // `file:///C:/docs/a.pdf` names the drive path `C:/docs/a.pdf`.
    if path.starts_with('/') && has_drive(&path[1..]) {
        path.remove(0);
    }
    if path.starts_with("//")
        || path.starts_with("\\\\")
        || path.starts_with("/\\")
        || path.starts_with("\\/")
    {
        return Err(Refusal::Remote);
    }
    if path.contains('\0') {
        return Err(Refusal::Kind {
            name: name_in(&path),
        });
    }
    let after = if has_drive(&path) {
        &path[2..]
    } else {
        &path[..]
    };
    // `\??\C:\x` and `\.\x` name the device namespace from the root.
    if after.starts_with(['/', '\\']) {
        let first = after.split(['/', '\\']).find(|p| !p.is_empty());
        if matches!(first, Some("." | "??")) {
            return Err(Refusal::Remote);
        }
    }
    if path.contains(['?', '*', '"', '<', '>', '|']) {
        return Err(Refusal::Kind {
            name: name_in(&path),
        });
    }
    // Windows reads prefixes the checks above do not spell out: only a disk drive is local.
    #[cfg(windows)]
    if Path::new(&path).components().any(
        |c| matches!(c, Component::Prefix(p) if !matches!(p.kind(), std::path::Prefix::Disk(_))),
    ) {
        return Err(Refusal::Remote);
    }
    // A `:` is a drive's only when it is the second character after a letter; any other is a
    // scheme (`smb:`, `afp:`) or an alternate data stream (`notes.txt:run.exe`).
    let after_drive = if has_drive(&path) {
        &path[2..]
    } else {
        &path[..]
    };
    if after_drive.contains(':') {
        return Err(if scheme_like(&path) {
            Refusal::Remote
        } else {
            Refusal::Kind {
                name: name_in(&path),
            }
        });
    }
    Ok(path)
}

/// Whether `path` starts with a scheme (`smb://`, `afp:`): letters before the first `:`, with no
/// separator before it, and more than one of them.
#[cfg(not(target_arch = "wasm32"))]
fn scheme_like(path: &str) -> bool {
    path.split_once(':').is_some_and(|(head, _)| {
        head.len() > 1
            && head
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "+-".contains(c))
    })
}

/// Whether `path` starts with a drive (`C:`).
#[cfg(not(target_arch = "wasm32"))]
fn has_drive(path: &str) -> bool {
    let b = path.as_bytes();
    b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':'
}

/// The last component of the text `path`, as a refusal names it.
#[cfg(not(target_arch = "wasm32"))]
fn name_in(path: &str) -> String {
    path.rsplit(['/', '\\'])
        .find(|s| !s.is_empty())
        .unwrap_or(path)
        .to_owned()
}

/// `path` with each component's trailing dots and spaces dropped, as Windows reads a name; a
/// component of dots and spaces only (other than `.` and `..`) is refused.
#[cfg(not(target_arch = "wasm32"))]
fn normalized(path: &str) -> Result<PathBuf, Refusal> {
    let (drive, rest) = if has_drive(path) {
        (&path[..2], &path[2..])
    } else {
        ("", path)
    };
    let mut out = PathBuf::from(drive);
    if rest.starts_with(['/', '\\']) {
        out.push(Component::RootDir.as_os_str());
    }
    for part in rest.split(['/', '\\']).filter(|p| !p.is_empty()) {
        if part == "." || part == ".." {
            out.push(part);
            continue;
        }
        let trimmed = part.trim_end_matches(['.', ' ']);
        if trimmed.is_empty() {
            return Err(Refusal::Kind {
                name: part.to_owned(),
            });
        }
        out.push(trimmed);
    }
    Ok(out)
}

#[cfg(unix)]
#[cfg(not(target_arch = "wasm32"))]
fn executable(meta: &Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode() & 0o111 != 0
}

#[cfg(not(unix))]
#[cfg(not(target_arch = "wasm32"))]
fn executable(_: &Metadata) -> bool {
    false
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use std::fs;

    use super::*;

    /// A fresh folder of the test's own, removed when the test ends.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("sg-link-target-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).expect("a folder");
            Folder(fs::canonicalize(&dir).expect("resolved"))
        }

        fn file(&self, name: &str) -> PathBuf {
            let path = self.0.join(name);
            fs::write(&path, "x").expect("written");
            path
        }

        fn opened(&self) -> Option<&Path> {
            Some(self.0.as_path())
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn refused_kind(r: Result<PathBuf, Refusal>) -> bool {
        matches!(r, Err(Refusal::Kind { .. }))
    }

    #[test]
    fn a_document_opens_at_its_resolved_path() {
        let f = Folder::new("doc");
        let notes = f.file("notes.txt");
        assert_eq!(checked("notes.txt", f.opened()), Ok(notes.clone()));
        let url = format!("file://{}", notes.display());
        assert_eq!(checked(&url, None), Ok(notes.clone()));
        let local = format!("file://localhost{}", notes.display());
        assert_eq!(checked(&local, None), Ok(notes));
    }

    /// A link may point anywhere on the computer's own disks (viewer.md 「링크」): a file in
    /// another folder, by its whole path or by a path that climbs out of the document's
    /// folder, opens as one beside the document does.
    #[test]
    fn a_link_may_point_outside_the_documents_folder() {
        let home = Folder::new("outside-home");
        let other = Folder::new("outside-other");
        let target = other.file("report.pdf");
        assert_eq!(
            checked(&target.display().to_string(), home.opened()),
            Ok(target.clone())
        );
        let climbing = format!(
            "../{}/report.pdf",
            other.0.file_name().expect("a name").to_string_lossy()
        );
        assert_eq!(checked(&climbing, home.opened()), Ok(target));
    }

    #[test]
    fn a_trailing_dot_or_space_names_the_file_without_it() {
        let f = Folder::new("trailing");
        f.file("tool.exe");
        assert!(refused_kind(checked("tool.exe.", f.opened())));
        assert!(refused_kind(checked("tool.exe ", f.opened())));
        assert!(refused_kind(checked("tool.exe. . ", f.opened())));
        let notes = f.file("notes.txt");
        assert_eq!(checked("notes.txt.", f.opened()), Ok(notes));
        assert!(refused_kind(checked("...", f.opened())));
    }

    #[test]
    fn an_alternate_data_stream_is_refused_before_the_file_system() {
        let f = Folder::new("ads");
        f.file("notes.txt");
        assert!(refused_kind(checked("notes.txt:run.exe", f.opened())));
        assert!(refused_kind(checked("C:\\docs\\notes.txt:run.exe", None)));
        assert!(refused_kind(checked("notes.txt::$DATA", f.opened())));
    }

    #[test]
    fn a_network_or_device_path_is_refused() {
        for link in [
            "\\\\server\\share\\report.pdf",
            "//server/share/report.pdf",
            "\\\\?\\C:\\report.pdf",
            "\\\\.\\PhysicalDrive0",
            "file://server/share/report.pdf",
            "file:\\\\server\\share\\report.pdf",
            "%5C%5Cserver%5Cshare%5Creport.pdf",
            "smb://server/report.pdf",
            "\\\\?\\UNC\\host\\share\\report.pdf",
            "\\\\.\\pipe\\name",
            "\\??\\C:\\report.pdf",
            "/./report.pdf",
            "%5C%5C%3F%5CUNC%5Chost%5Cshare%5Creport.pdf",
        ] {
            assert_eq!(checked(link, None), Err(Refusal::Remote), "{link}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_link_to_an_executable_is_refused_where_it_ends() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let f = Folder::new("symlink");
        let tool = f.file("tool.sh");
        fs::set_permissions(&tool, fs::Permissions::from_mode(0o755)).expect("marked");
        symlink(&tool, f.0.join("report.pdf")).expect("linked");
        assert!(refused_kind(checked("report.pdf", f.opened())));
        // An allowed extension marked executable is refused too.
        let run = f.file("run.pdf");
        fs::set_permissions(&run, fs::Permissions::from_mode(0o755)).expect("marked");
        assert!(refused_kind(checked("run.pdf", f.opened())));
        // A folder (an application bundle opens as the application).
        fs::create_dir_all(f.0.join("Tool.app")).expect("a bundle");
        assert!(refused_kind(checked("Tool.app", f.opened())));
    }

    #[test]
    fn a_macro_enabled_or_legacy_office_file_is_refused() {
        let f = Folder::new("macro");
        for name in [
            "plan.docm",
            "plan.xlsm",
            "plan.pptm",
            "plan.doc",
            "plan.ppsm",
            "page.html",
        ] {
            f.file(name);
            assert!(refused_kind(checked(name, f.opened())), "{name}");
        }
    }

    #[test]
    fn a_wildcard_or_quote_in_a_component_is_refused() {
        for link in [
            "re*port.pdf",
            "re\"port.pdf",
            "a|b.pdf",
            "a<b>.pdf",
            "what?.pdf",
        ] {
            assert!(refused_kind(lexical(link, None)), "{link}");
        }
    }

    #[test]
    fn nothing_asks_the_file_system_before_the_confirmation() {
        // A path under an automounted network folder is a path like any other until confirmed:
        // the check reads only its text, so no mount is triggered.
        let base = Path::new("/Users/someone/docs");
        assert_eq!(
            lexical("/net/host/share/report.pdf", Some(base)),
            Ok(PathBuf::from("/net/host/share/report.pdf"))
        );
        assert!(refused_kind(lexical("/net/host/share/tool.exe", None)));
    }

    #[test]
    fn a_missing_target_is_refused() {
        let f = Folder::new("missing");
        assert_eq!(
            checked("gone.pdf", f.opened()),
            Err(Refusal::Missing {
                looked: f.0.join("gone.pdf")
            })
        );
    }
}

#[cfg(test)]
mod shared_tests {
    use super::*;

    /// A link names a file of the picked folder only by a path inside it.
    #[test]
    fn a_link_names_a_file_of_the_folder_only_inside_it() {
        assert_eq!(in_folder("other.pptx").as_deref(), Some("other.pptx"));
        assert_eq!(
            in_folder("./docs/../talks/My%20Report.pptx").as_deref(),
            Some("talks/My Report.pptx")
        );
        assert_eq!(
            in_folder("sub\\other.pptx").as_deref(),
            Some("sub/other.pptx")
        );
        for link in [
            "../other.pptx",
            "/Users/a/other.pptx",
            "C:\\docs\\other.pptx",
            "file:///a/other.pptx",
            "https://a.com/other.pptx",
            "//server/other.pptx",
            "",
            ".",
        ] {
            assert_eq!(in_folder(link), None, "{link}");
        }
    }

    #[test]
    fn a_file_is_named_by_its_last_segment_decoded() {
        assert_eq!(
            file_name("file:///Users/a/My%20Report.xlsx"),
            "My Report.xlsx"
        );
        assert_eq!(file_name("..\\data\\q3.xlsx"), "q3.xlsx");
        assert_eq!(file_name("plain.txt"), "plain.txt");
        assert_eq!(percent_decoded("100%"), "100%");
        assert_eq!(percent_decoded("%E2%80%9C"), "\u{201c}");
    }
}
