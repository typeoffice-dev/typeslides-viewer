//! A session that views a PPTX holds none of its pictures and media beyond the asset budget:
//! each is inflated from the package when it is first loaded and again after a release.

use crate::common;

use common::deck_files;
use typecore_package::ReadLimits;
use typecore_package::deferred::PackageOrigin;
use typecore_session::Session;
use typeslides_doc::ENTRY;
use typeslides_session::SlidesSession;

#[test]
fn a_viewed_pptx_inflates_its_picture_from_the_package_and_releases_it_past_the_budget() {
    let pptx = typeslides_doc::export_pptx(&deck_files(), ENTRY, None).unwrap();
    let origin = PackageOrigin::Memory(pptx.into());
    let mut s = Session::view_pptx(origin, &ReadLimits::default(), None).unwrap();
    assert!(s.is_viewing());
    assert!(s.built().is_some(), "{:?}", s.problem());
    let files = s.files().files().clone();
    let picture = files
        .paths()
        .find(|p| p.ends_with(".png"))
        .unwrap()
        .to_owned();
    let reads = files.source_reads(&picture).unwrap();
    assert!(reads <= 1, "inflated at most once to build");
    s.set_asset_budget(0);
    assert!(files.get(&picture).is_none(), "released past the budget");
    assert!(s.files().read(&picture).is_ok());
    assert_eq!(
        files.source_reads(&picture),
        Some(reads + 1),
        "inflated from the package"
    );
}

/// A viewed PPTX file reads its pictures' linked files from beside it, each when first asked
/// for; a package held in memory reaches none.
#[test]
fn a_viewed_pptx_file_reads_its_linked_files_from_beside_it() {
    let dir =
        std::env::temp_dir().join(format!("typeslides-session-linked-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let pptx = typeslides_doc::export_pptx(&deck_files(), ENTRY, None).unwrap();
    std::fs::write(dir.join("deck.pptx"), &pptx).unwrap();
    std::fs::write(dir.join("linked.png"), b"linked bytes").unwrap();
    let origin = PackageOrigin::File(dir.join("deck.pptx"));
    let s = Session::view_pptx(origin, &ReadLimits::default(), None).unwrap();
    let linked = s.linked().expect("a source for a file");
    assert_eq!(
        linked.get("linked.png").as_deref(),
        Some(&b"linked bytes"[..])
    );
    assert_eq!(linked.get("//server/share/linked.png"), None);
    let memory = Session::view_pptx(
        PackageOrigin::Memory(pptx.into()),
        &ReadLimits::default(),
        None,
    )
    .unwrap();
    assert!(memory.linked().is_none());
    std::fs::remove_dir_all(&dir).unwrap();
}
