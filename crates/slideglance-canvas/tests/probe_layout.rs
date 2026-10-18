use std::path::Path;
mod common;
#[test]
fn probe() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/layout");
    let files = slideglance_doc::read_folder(&root).unwrap();
    let s = slideglance_session::Session::view_files(files, slideglance_doc::ENTRY, Some(common::app_fonts()));
    assert!(s.problem().is_none(), "{:?}", s.problem());
    let b = s.built().unwrap();
    for p in &b.layout.parts { println!("PART {:?} root {:?}", p.part, p.laid.root); for (k,n) in &p.laid.nodes { println!("  {:?}/{:?} {:?} parent={:?} arr={:?} flow={} frame={:?}", k.key, k.path, k.source.as_ref().map(|s| (s.line, s.column)), n.parent.as_ref().map(|p| p.path.clone()), n.arrangement, n.in_flow, p.laid.frames.get(k)); } println!("  grids {:?}", p.grids.keys().map(|k| &k.key).collect::<Vec<_>>()); }
    println!("{:#?}", b.plan.parts.iter().map(|p| (p.part, p.groups.clone())).collect::<Vec<_>>());
    println!("{:#?}", b.sites.shapes.iter().map(|s| (s.part, s.location.clone(), s.component.clone(), s.site.line)).collect::<Vec<_>>());
    println!("{:?}", b.deck.slides.iter().map(|s| s.key.clone()).collect::<Vec<_>>());
}
