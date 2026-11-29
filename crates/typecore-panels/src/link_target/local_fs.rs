//! Whether a resolved path lies on a file system of this computer's own disks, asked of the
//! system once the person confirmed a linked file (`super::confirmed`). Every
//! platform's answer is here, one branch each.
//!
//! Every branch fails closed: a file system it does not know as local, and a `statfs` call that
//! fails, are not local.
//!
//! - macOS: `statfs` must report `MNT_LOCAL`, and the file system type must not be one of the
//!   network or automount types (`smbfs`, `nfs`, `afpfs`, `webdav`, `ftp`, `autofs`), which a
//!   mount can mark local.
//! - Linux: `statfs` must report one of the local disk and memory file systems in
//!   [`LOCAL_MAGIC`]; every other type is refused, FUSE (which carries `sshfs` and `ntfs-3g`) and
//!   every network file system included.
//! - Windows: the canonical path must start with a disk drive. `std::fs::canonicalize` asks the
//!   handle for its final path, which names a mapped network drive by its share
//!   (`\\?\UNC\server\share\...`), so a mapped drive is refused with every other UNC path.
//! - Any other system: nothing is local.
//!
//! Before the person is asked, nothing may be read where a link points: a path on a network share
//! or an automount point would reach the network unasked. [`proven_local`] proves a path local from
//! the system's table of mounts alone ([`mounts`], which lists the mounts without visiting them)
//! and resolves its symbolic links one component at a time, reading each component only once the
//! table has placed it on a local mount. A path it cannot prove local is asked about.
//!
//! - macOS: the table is what `/sbin/mount` prints, the mounts the kernel lists without waiting
//!   on any of them; a mount is local when its options name `local` and its type is not a network
//!   or automount one.
//! - Linux: `/proc/self/mountinfo`; a mount is local when its type is a local disk or memory file
//!   system.
//! - Any other system: no table is read, so nothing is proven local and every such link is asked
//!   about.

use std::ffi::OsString;
use std::io;
use std::path::{Component, Path, PathBuf};

/// Whether `path`, resolved, lies on a local file system.
///
/// # Errors
///
/// The error of the system call that failed: the path is then not opened.
#[cfg(target_vendor = "apple")]
pub fn is_local(path: &Path) -> io::Result<bool> {
    let stat = rustix::fs::statfs(path)?;
    let name: String = stat
        .f_fstypename
        .iter()
        .take_while(|c| **c != 0)
        .map(|c| char::from(*c as u8))
        .collect();
    Ok(is_local_mount(stat.f_flags, &name))
}

/// Whether a mount of `flags` and file system type `name` is local: `MNT_LOCAL` set and the
/// type not a network or automount one.
#[cfg(target_vendor = "apple")]
fn is_local_mount(flags: u32, name: &str) -> bool {
    const NETWORK: [&str; 6] = ["smbfs", "nfs", "afpfs", "webdav", "ftp", "autofs"];
    flags & (libc::MNT_LOCAL as u32) != 0 && !NETWORK.contains(&name)
}

/// The `statfs` magic numbers of the Linux file systems that live on this computer's own disks
/// or memory. Each is the kernel's `include/uapi/linux/magic.h` value unless its line says
/// otherwise.
#[cfg(any(target_os = "linux", target_os = "android"))]
pub const LOCAL_MAGIC: [i64; 15] = [
    0xEF53,      // EXT2_SUPER_MAGIC, EXT3_SUPER_MAGIC, EXT4_SUPER_MAGIC
    0x5846_5342, // XFS_SUPER_MAGIC
    0x9123_683E, // BTRFS_SUPER_MAGIC
    0xF2F5_2010, // F2FS_SUPER_MAGIC
    0x4D44,      // MSDOS_SUPER_MAGIC (vfat, msdos)
    0x2011_BAB0, // EXFAT_SUPER_MAGIC
    0x5346_544E, // NTFS_SB_MAGIC, the ntfs driver's (fs/ntfs/ntfs.h, Linux 6.8 and before)
    0x7366_746E, // ntfs3's s_magic (fs/ntfs3/super.c)
    0x0102_1994, // TMPFS_MAGIC
    0x9660,      // ISOFS_SUPER_MAGIC
    0x1501_3346, // UDF_SUPER_MAGIC
    0x2FC1_2FC1, // ZFS_SUPER_MAGIC (OpenZFS include/sys/fs/zfs.h)
    0x794C_7630, // OVERLAYFS_SUPER_MAGIC
    0x7371_7368, // SQUASHFS_MAGIC
    0xCA45_1A4E, // BCACHEFS_SUPER_MAGIC
];

/// Whether `path`, resolved, lies on a local file system.
///
/// # Errors
///
/// The error of the system call that failed.
#[cfg(any(target_os = "linux", target_os = "android"))]
pub fn is_local(path: &Path) -> io::Result<bool> {
    let stat = rustix::fs::statfs(path)?;
    #[allow(
        clippy::unnecessary_cast,
        reason = "f_type is a signed or an unsigned word by target"
    )]
    let kind = stat.f_type as i64 & 0xFFFF_FFFF;
    Ok(is_local_magic(kind))
}

/// Whether a file system of `statfs` magic `kind` is local: one of [`LOCAL_MAGIC`].
#[cfg(any(target_os = "linux", target_os = "android"))]
fn is_local_magic(kind: i64) -> bool {
    LOCAL_MAGIC.contains(&kind)
}

/// Whether `path`, resolved, lies on a local file system.
///
/// # Errors
///
/// None: the answer is read from the path.
#[cfg(windows)]
pub fn is_local(path: &Path) -> io::Result<bool> {
    use std::path::{Component, Prefix};
    Ok(matches!(
        path.components().next(),
        Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::VerbatimDisk(_) | Prefix::Disk(_))
    ))
}

/// Whether `path`, resolved, lies on a local file system: no other system is known, so none.
///
/// # Errors
///
/// None.
#[cfg(not(any(
    target_vendor = "apple",
    target_os = "linux",
    target_os = "android",
    windows
)))]
pub fn is_local(_path: &Path) -> io::Result<bool> {
    Ok(false)
}

/// A mount of the system's table: where it stands and whether it lies on this computer's own
/// disks or memory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mount {
    pub on: PathBuf,
    pub local: bool,
}

/// Why a path is not proven to lie on this computer's own disks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotProven {
    /// A component stands on a mount that is not local, or on no mount the table lists.
    NotLocal(PathBuf),
    /// The path is relative, or names no component.
    NotAbsolute,
    /// Symbolic links go round, or a component could not be read.
    Unreadable(PathBuf),
}

/// How [`proven_local`] reads a component the table placed on a local mount.
pub trait PathProbe {
    /// The target of the symbolic link at `path`, `None` when it is no symbolic link (a missing
    /// component included).
    ///
    /// # Errors
    ///
    /// The error of the read that failed.
    fn link_target(&self, path: &Path) -> io::Result<Option<PathBuf>>;
}

/// The file system itself.
pub struct SystemProbe;

impl PathProbe for SystemProbe {
    fn link_target(&self, path: &Path) -> io::Result<Option<PathBuf>> {
        match std::fs::symlink_metadata(path) {
            Ok(meta) if meta.file_type().is_symlink() => std::fs::read_link(path).map(Some),
            Ok(_) => Ok(None),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }
}

/// The most symbolic links one path may pass through.
const MAX_LINKS: usize = 40;

/// The mount `path` stands on: the mount of the table whose place is the longest one `path`
/// starts with.
fn mount_of<'a>(mounts: &'a [Mount], path: &Path) -> Option<&'a Mount> {
    mounts
        .iter()
        .filter(|m| path.starts_with(&m.on))
        .max_by_key(|m| m.on.components().count())
}

/// `path` (absolute, `.` and `..` read as written) resolved through its symbolic links, each
/// component read only once `mounts` placed it on a local mount; or why it is not proven local.
/// Nothing of a component on another mount is read, so a network share or an automount point is
/// never reached.
///
/// # Errors
///
/// [`NotProven`] when a component stands on a mount that is not local, or cannot be read.
pub fn proven_local(
    path: &Path,
    mounts: &[Mount],
    probe: &dyn PathProbe,
) -> Result<PathBuf, NotProven> {
    if !path.is_absolute() {
        return Err(NotProven::NotAbsolute);
    }
    // The components still to walk, the first last.
    let mut rest: Vec<OsString> = Vec::new();
    push_components(&mut rest, path);
    let mut at = PathBuf::new();
    let mut links = 0;
    while let Some(part) = rest.pop() {
        if part == "/" {
            at = PathBuf::from(&part);
            continue;
        }
        if part == ".." {
            at.pop();
            continue;
        }
        if part == "." {
            continue;
        }
        let next = at.join(&part);
        match mount_of(mounts, &next) {
            Some(mount) if mount.local => {}
            _ => return Err(NotProven::NotLocal(next)),
        }
        match probe.link_target(&next) {
            Ok(None) => at = next,
            Ok(Some(target)) => {
                links += 1;
                if links > MAX_LINKS {
                    return Err(NotProven::Unreadable(next));
                }
                if target.is_absolute() {
                    at = PathBuf::new();
                }
                push_components(&mut rest, &target);
            }
            Err(_) => return Err(NotProven::Unreadable(next)),
        }
    }
    if at.as_os_str().is_empty() {
        return Err(NotProven::NotAbsolute);
    }
    Ok(at)
}

/// Pushes the components of `path` onto `rest` so that its first is popped first.
fn push_components(rest: &mut Vec<OsString>, path: &Path) {
    let parts: Vec<OsString> = path
        .components()
        .map(|c| match c {
            Component::Prefix(p) => p.as_os_str().to_owned(),
            Component::RootDir => OsString::from("/"),
            Component::CurDir => OsString::from("."),
            Component::ParentDir => OsString::from(".."),
            Component::Normal(n) => n.to_owned(),
        })
        .collect();
    rest.extend(parts.into_iter().rev());
}

/// The system's table of mounts, read without visiting any of them.
///
/// # Errors
///
/// The error of the read that failed; on a system with no table known, an error too.
#[cfg(target_vendor = "apple")]
pub fn mounts() -> io::Result<Vec<Mount>> {
    let out = std::process::Command::new("/sbin/mount").output()?;
    if !out.status.success() {
        return Err(io::Error::other("the mount table could not be read"));
    }
    Ok(parse_mount_output(&String::from_utf8_lossy(&out.stdout)))
}

/// The mounts `/sbin/mount` prints, a line each: `<what> on <where> (<type>, <option>, ...)`.
#[cfg(any(target_vendor = "apple", test))]
fn parse_mount_output(text: &str) -> Vec<Mount> {
    const NETWORK: [&str; 6] = ["smbfs", "nfs", "afpfs", "webdav", "ftp", "autofs"];
    text.lines()
        .filter_map(|line| {
            let (_, rest) = line.split_once(" on ")?;
            let (on, options) = rest.rsplit_once(" (")?;
            let options: Vec<&str> = options.trim_end_matches(')').split(", ").collect();
            let kind = options.first().copied().unwrap_or("");
            Some(Mount {
                on: PathBuf::from(on),
                local: options.contains(&"local") && !NETWORK.contains(&kind),
            })
        })
        .collect()
}

/// The system's table of mounts, read without visiting any of them.
///
/// # Errors
///
/// The error of the read that failed.
#[cfg(any(target_os = "linux", target_os = "android"))]
pub fn mounts() -> io::Result<Vec<Mount>> {
    let text = std::fs::read_to_string("/proc/self/mountinfo")?;
    Ok(parse_mountinfo(&text))
}

/// The mounts of `/proc/self/mountinfo`: the fifth field is where a mount stands (octal escapes
/// for white space), the first field after `-` its type.
#[cfg(any(target_os = "linux", target_os = "android", test))]
fn parse_mountinfo(text: &str) -> Vec<Mount> {
    const LOCAL: [&str; 17] = [
        "ext2", "ext3", "ext4", "xfs", "btrfs", "f2fs", "vfat", "msdos", "exfat", "ntfs", "ntfs3",
        "tmpfs", "iso9660", "udf", "zfs", "overlay", "squashfs",
    ];
    text.lines()
        .filter_map(|line| {
            let fields: Vec<&str> = line.split(' ').collect();
            let on = fields.get(4)?;
            let dash = fields.iter().position(|f| *f == "-")?;
            let kind = fields.get(dash + 1)?;
            Some(Mount {
                on: PathBuf::from(unescape_octal(on)),
                local: LOCAL.contains(kind) || *kind == "bcachefs",
            })
        })
        .collect()
}

/// `text` with its `\ooo` octal escapes written out.
#[cfg(any(target_os = "linux", target_os = "android", test))]
fn unescape_octal(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\'
            && i + 3 < bytes.len()
            && bytes[i + 1..i + 4]
                .iter()
                .all(|b| (b'0'..=b'7').contains(b))
        {
            out.push(
                (bytes[i + 1] - b'0') * 64 + (bytes[i + 2] - b'0') * 8 + (bytes[i + 3] - b'0'),
            );
            i += 4;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// No table of mounts is known on this system: nothing is proven local.
///
/// # Errors
///
/// Always.
#[cfg(not(any(target_vendor = "apple", target_os = "linux", target_os = "android")))]
pub fn mounts() -> io::Result<Vec<Mount>> {
    Err(io::Error::other("no mount table is read on this system"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(any(target_os = "linux", target_os = "android"))]
    #[test]
    fn an_unknown_or_network_file_system_is_not_local() {
        for magic in [
            0x6969,      // NFS
            0xFF53_4D42, // CIFS
            0x6573_5546, // FUSE
            0x0102_1997, // 9P
            0x00C3_6400, // Ceph
            0x0123_4567, // none known
        ] {
            assert!(!is_local_magic(magic), "{magic:#x}");
        }
        assert!(is_local_magic(0xEF53));
    }

    #[test]
    fn a_folder_on_this_disk_is_local() {
        let dir = std::fs::canonicalize(std::env::temp_dir()).expect("resolved");
        assert_eq!(is_local(&dir).ok(), Some(true));
    }

    #[cfg(target_vendor = "apple")]
    #[test]
    fn a_mount_not_marked_local_is_not_local() {
        let local = libc::MNT_LOCAL as u32;
        assert!(is_local_mount(local, "apfs"));
        assert!(!is_local_mount(0, "apfs"));
        assert!(!is_local_mount(0, "unknownfs"));
        assert!(!is_local_mount(local, "smbfs"));
        assert!(!is_local_mount(local, "autofs"));
    }

    #[cfg(target_vendor = "apple")]
    #[test]
    fn an_automount_point_is_not_local() {
        // macOS mounts `auto_home` with autofs; the mount point itself answers without mounting.
        let home = Path::new("/System/Volumes/Data/home");
        if home.exists() {
            assert_eq!(is_local(home).ok(), Some(false));
        }
    }

    #[cfg(windows)]
    #[test]
    fn a_share_is_not_local() {
        assert_eq!(
            is_local(Path::new(r"\\?\UNC\host\share\a.pdf")).ok(),
            Some(false)
        );
        assert_eq!(is_local(Path::new(r"\\?\C:\a.pdf")).ok(), Some(true));
    }

    use std::cell::RefCell;

    /// A file system of symbolic links alone, which notes every path it is asked to read.
    struct Fake {
        links: Vec<(&'static str, &'static str)>,
        read: RefCell<Vec<PathBuf>>,
    }

    impl PathProbe for Fake {
        fn link_target(&self, path: &Path) -> io::Result<Option<PathBuf>> {
            self.read.borrow_mut().push(path.to_path_buf());
            Ok(self
                .links
                .iter()
                .find(|(from, _)| Path::new(from) == path)
                .map(|(_, to)| PathBuf::from(to)))
        }
    }

    fn table() -> Vec<Mount> {
        parse_mount_output(
            "/dev/disk1s6s1 on / (apfs, sealed, local, read-only, journaled)\n\
             /dev/disk1s1 on /System/Volumes/Data (apfs, local, journaled, nobrowse)\n\
             map -hosts on /net (autofs, nosuid, automounted, nobrowse)\n\
             //kim@server/share on /Volumes/share (smbfs, nodev, nosuid, mounted by kim)\n\
             /dev/disk4s1 on /Volumes/USB Stick (exfat, local, nodev, nosuid, noowners)\n",
        )
    }

    /// The table names a mount local only when its options say so and its type is no network or
    /// automount one.
    #[test]
    fn the_mount_table_names_the_local_mounts() {
        let local: Vec<(String, bool)> = table()
            .into_iter()
            .map(|m| (m.on.display().to_string(), m.local))
            .collect();
        assert_eq!(
            local,
            vec![
                ("/".to_owned(), true),
                ("/System/Volumes/Data".to_owned(), true),
                ("/net".to_owned(), false),
                ("/Volumes/share".to_owned(), false),
                ("/Volumes/USB Stick".to_owned(), true),
            ]
        );
        let linux = parse_mountinfo(
            "22 1 8:1 / / rw,relatime shared:1 - ext4 /dev/sda1 rw\n\
             40 22 0:35 / /mnt/my\\040share rw - cifs //server/share rw\n\
             41 22 0:36 / /run rw - tmpfs tmpfs rw\n",
        );
        assert_eq!(
            linux,
            vec![
                Mount {
                    on: PathBuf::from("/"),
                    local: true
                },
                Mount {
                    on: PathBuf::from("/mnt/my share"),
                    local: false
                },
                Mount {
                    on: PathBuf::from("/run"),
                    local: true
                },
            ]
        );
    }

    /// A path on a local mount is proven local, its symbolic links followed.
    #[test]
    fn a_path_on_a_local_disk_is_proven_local() {
        let fake = Fake {
            links: vec![("/Users/kim/decks", "/Volumes/USB Stick/decks")],
            read: RefCell::new(Vec::new()),
        };
        assert_eq!(
            proven_local(Path::new("/Users/kim/decks/other.pptx"), &table(), &fake),
            Ok(PathBuf::from("/Volumes/USB Stick/decks/other.pptx"))
        );
        assert_eq!(
            proven_local(Path::new("/Users/kim/../kim/./a.pptx"), &table(), &fake),
            Ok(PathBuf::from("/Users/kim/a.pptx"))
        );
    }

    /// Nothing on a network share or an automount point is read before the person is asked: the
    /// walk stops at the first component the table places on a mount that is not local, whether
    /// the path names it or a symbolic link leads there.
    #[test]
    fn no_component_on_a_network_mount_is_read_unasked() {
        let fake = Fake {
            links: vec![("/Users/kim/share", "/Volumes/share/decks")],
            read: RefCell::new(Vec::new()),
        };
        for (path, stop) in [
            ("/net/server/decks/other.pptx", "/net"),
            ("/Volumes/share/other.pptx", "/Volumes/share"),
            ("/Users/kim/share/other.pptx", "/Volumes/share"),
        ] {
            fake.read.borrow_mut().clear();
            assert_eq!(
                proven_local(Path::new(path), &table(), &fake),
                Err(NotProven::NotLocal(PathBuf::from(stop))),
                "{path}"
            );
            let read = fake.read.borrow();
            assert!(
                read.iter()
                    .all(|p| !p.starts_with("/net") && !p.starts_with("/Volumes/share")),
                "{path}: read {read:?}"
            );
        }
        assert_eq!(
            proven_local(Path::new("other.pptx"), &table(), &fake),
            Err(NotProven::NotAbsolute)
        );
    }

    /// Links that go round end the walk.
    #[test]
    fn links_that_go_round_are_not_followed_for_ever() {
        let fake = Fake {
            links: vec![("/a", "/b"), ("/b", "/a")],
            read: RefCell::new(Vec::new()),
        };
        assert!(matches!(
            proven_local(Path::new("/a/x.pptx"), &table(), &fake),
            Err(NotProven::Unreadable(_))
        ));
    }
}
