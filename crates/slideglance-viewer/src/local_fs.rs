//! Whether a resolved path lies on a file system of this computer's own disks, asked of the
//! system once the person confirmed a linked file (`crate::link_target::confirmed`). Every
//! platform's answer is here, one branch each.
//!
//! - macOS: `statfs` must report `MNT_LOCAL`, and the file system type must not be one of the
//!   network or automount types (`smbfs`, `nfs`, `afpfs`, `webdav`, `ftp`, `autofs`).
//! - Linux: `statfs` must not report a network or user-space file system type (NFS, SMB, CIFS,
//!   SMB2, FUSE, which carries `sshfs`, Coda, AFS, Ceph, 9P).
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
/// The error of the system call that failed.
#[cfg(target_vendor = "apple")]
pub(crate) fn is_local(path: &Path) -> io::Result<bool> {
    const NETWORK: [&str; 6] = ["smbfs", "nfs", "afpfs", "webdav", "ftp", "autofs"];
    let stat = rustix::fs::statfs(path)?;
    let local = stat.f_flags & (libc::MNT_LOCAL as u32) != 0;
    let name: String = stat
        .f_fstypename
        .iter()
        .take_while(|c| **c != 0)
        .map(|c| char::from(*c as u8))
        .collect();
    Ok(local && !NETWORK.contains(&name.as_str()))
}

/// Whether `path`, resolved, lies on a local file system.
///
/// # Errors
///
/// The error of the system call that failed.
#[cfg(any(target_os = "linux", target_os = "android"))]
pub(crate) fn is_local(path: &Path) -> io::Result<bool> {
    // statfs(2) magic numbers of the network and user-space file systems.
    const NETWORK: [i64; 10] = [
        0x6969,      // NFS
        0x517B,      // SMB
        0xFF53_4D42, // CIFS
        0xFE53_4D42, // SMB2
        0x6573_5546, // FUSE
        0x7375_7245, // Coda
        0x5346_414F, // AFS
        0x00C3_6400, // Ceph
        0x0102_1997, // 9P
        0x6B41_4653, // AFS (kAFS)
    ];
    let stat = rustix::fs::statfs(path)?;
    #[allow(
        clippy::unnecessary_cast,
        reason = "f_type is a signed or an unsigned word by target"
    )]
    let kind = stat.f_type as i64 & 0xFFFF_FFFF;
    Ok(!NETWORK.contains(&kind))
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

    #[test]
    fn a_folder_on_this_disk_is_local() {
        let dir = std::fs::canonicalize(std::env::temp_dir()).expect("resolved");
        assert_eq!(is_local(&dir).ok(), Some(true));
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
