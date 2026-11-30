//! The writing of an exported file: a part file of its own beside the target, never through a
//! link, and gone whatever the write does.

use std::path::PathBuf;

use super::{ExportCause, create_new, create_part, write_whole};

fn scratch(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("slideglance-{name}-{}", std::process::id()));
    if root.exists() {
        std::fs::remove_dir_all(&root).unwrap();
    }
    std::fs::create_dir_all(&root).unwrap();
    root
}

#[cfg(unix)]
#[test]
fn a_part_file_is_never_written_through_a_symlink_or_over_a_file_that_is_there() {
    let root = scratch("part-symlink");
    let victim = root.join("victim.txt");
    std::fs::write(&victim, b"keep me").unwrap();
    let part = root.join(".deck.pdf.part");
    std::os::unix::fs::symlink(&victim, &part).unwrap();
    assert!(
        create_new(&part).is_err(),
        "a symlink at the part path is refused"
    );
    std::os::unix::fs::symlink(root.join("missing"), root.join(".dangling.part")).unwrap();
    assert!(
        create_new(&root.join(".dangling.part")).is_err(),
        "so is a dangling one"
    );
    assert!(!root.join("missing").exists());
    std::fs::write(root.join(".there.part"), b"mine").unwrap();
    assert!(
        create_new(&root.join(".there.part")).is_err(),
        "so is a file"
    );
    assert_eq!(std::fs::read(&victim).unwrap(), b"keep me");
    assert_eq!(std::fs::read(root.join(".there.part")).unwrap(), b"mine");
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_part_file_has_a_name_of_its_own_and_is_gone_whatever_the_write_does() {
    let root = scratch("part-names");
    let target = root.join("deck.pdf");
    let (_a, first) = create_part(&target).unwrap();
    let (_b, second) = create_part(&target).unwrap();
    assert_ne!(first, second, "two parts of one target do not meet");
    std::fs::remove_file(&first).unwrap();
    std::fs::remove_file(&second).unwrap();

    write_whole(&target, b"%PDF one", false).unwrap();
    assert_eq!(std::fs::read(&target).unwrap(), b"%PDF one");
    assert_eq!(
        write_whole(&target, b"%PDF two", false),
        Err(ExportCause::Appeared),
        "a file that is there is not replaced without the user's word"
    );
    assert_eq!(std::fs::read(&target).unwrap(), b"%PDF one");
    write_whole(&target, b"%PDF three", true).unwrap();
    assert_eq!(std::fs::read(&target).unwrap(), b"%PDF three");
    let left: Vec<String> = std::fs::read_dir(&root)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        left,
        ["deck.pdf"],
        "no part file is left after a success or a failure"
    );

    let missing = root.join("gone").join("deck.pdf");
    assert_eq!(
        write_whole(&missing, b"x", false),
        Err(ExportCause::FolderMissing)
    );
    std::fs::remove_dir_all(&root).unwrap();
}
