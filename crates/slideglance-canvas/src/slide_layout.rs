//! The layout a presentation's build placed on a slide, as the canvas reads it
//! ([`SlideLayout`]): the slide's laid-out tree from the build's layout report, each drawn
//! element matched to the layout node it was laid out as, and the elements whose text the build
//! fits.

use std::collections::BTreeMap;

use slideglance_doc::{DeckModel, autofit_placed};
use slideglance_draw::NodeKey;
use slideglance_layout::NodeKind;
use slideglance_registry::kinds::SLIDE;
use slideglance_registry::layout::PartRef;
use typecore_doc::Built;
use typecore_registry::layout::Element;

use typecore_canvas::place::SlideLayout;

/// The layout of the slide at `index` of `built`; `None` when the build laid out no such
/// slide.
#[must_use]
pub fn slide_layout(built: &Built, index: usize) -> Option<SlideLayout> {
    let part = PartRef::Slide(index);
    let deck_model = DeckModel::of(built);
    let slide = deck_model.deck.slides.get(index)?.key.clone();
    let info = deck_model.layout.parts.iter().find(|p| p.part == part)?;
    let plan = built.plan.part(built.parts.order(), SLIDE, &slide)?;
    let key_at = |location: &[usize]| {
        let place: Vec<String> = location.iter().map(usize::to_string).collect();
        NodeKey::new(format!("{slide}/{}", place.join(".")).as_str()).ok()
    };
    let mut plans = BTreeMap::new();
    let mut stack = vec![&plan.root];
    while let Some(node) = stack.pop() {
        let location = match &node.kind {
            NodeKind::Leaf(Element { location, .. }) => Some(location),
            NodeKind::Container(children) => {
                stack.extend(children);
                plan.groups.get(&node.key)
            }
        };
        if let Some(key) = location.and_then(|l| key_at(l)) {
            plans.insert(key, node.key.clone());
        }
    }
    let refits = autofit_placed(built, index)
        .iter()
        .filter_map(|l| key_at(l))
        .collect();
    Some(SlideLayout::new(slide, info.laid.clone(), plans, refits))
}
