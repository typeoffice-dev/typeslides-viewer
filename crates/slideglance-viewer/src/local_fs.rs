//! Whether a resolved path lies on a file system of this computer's own disks, asked of the
//! system once the person confirmed a linked file (`crate::link_target::confirmed`). Every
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

use std::io;
use std::path::Path;

/// Whether `path`, resolved, lies on a local file system.
///
/// # Errors
///
/// The error of the system call that failed: the path is then not opened.
#[cfg(target_vendor = "apple")]
pub(crate) fn is_local(path: &Path) -> io::Result<bool> {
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
pub(crate) const LOCAL_MAGIC: [i64; 15] = [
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
pub(crate) fn is_local(path: &Path) -> io::Result<bool> {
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
pub(crate) fn is_local(path: &Path) -> io::Result<bool> {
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
pub(crate) fn is_local(_path: &Path) -> io::Result<bool> {
    Ok(false)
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
}
