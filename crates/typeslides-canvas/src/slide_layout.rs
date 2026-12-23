//! The layout a presentation's build placed on a slide, as the canvas reads it
//! ([`PageLayout`]): the slide's laid-out tree from the build's layout report, each drawn
//! element matched to the layout node it was laid out as, the layouts a person can select, and
//! the elements whose text the build fits.

use std::collections::BTreeMap;

use typecore_doc::Built;
use typecore_draw::NodeKey;
use typecore_layout::{Laid, NodeKind};
use typecore_registry::box_edit::{BoxForm, drawn_key, node_key};
use typecore_registry::diagnostic::Site;
use typecore_registry::layout::{BOX, PartPlan, PlanKey, PlanNode};
use typeslides_doc::{autofit_placed, laid_slide};

use typecore_canvas::place::{KeyedLayout, PageLayout};

/// The layout of the slide at `index` of `built`; `None` when the build laid out no such
/// slide.
#[must_use]
pub fn slide_layout(built: &Built, index: usize) -> Option<PageLayout> {
    let (plan, laid) = laid_slide(built, index)?;
    let slide = built.parts.get(index)?.key.to_string();
    let outside = built
        .sites
        .units
        .get(index)
        .map_or(0, |s| s.call_stack.len());
    let mut plans = BTreeMap::new();
    let mut layouts = BTreeMap::new();
    let mut stack = vec![&plan.root];
    while let Some(node) = stack.pop() {
        stack.extend(node.children());
        let Ok(key) = NodeKey::new(node_key(&slide, plan, node).as_str()) else {
            continue;
        };
        let drawn = plan.drawn_at(node).is_some();
        if selectable(plan, laid, node, outside) {
            layouts.insert(
                key.clone(),
                KeyedLayout {
                    plan: node.key.clone(),
                    form: BoxForm::of(&node.style.style()),
                    group: drawn,
                },
            );
        }
        if drawn {
            plans.insert(key, node.key.clone());
        }
    }
    let refits = autofit_placed(built, index)
        .iter()
        .filter_map(|l| NodeKey::new(drawn_key(&slide, l).as_str()).ok())
        .collect();
    Some(PageLayout::new(slide, laid.clone(), plans, refits).with_layouts(layouts))
}

/// Whether a person can select the layout `node` of the slide's `plan`: a `Box` of the slide's
/// own, and the slide's own layout while it lays out items in its flow. `outside` is how many
/// calls the slide itself is written through.
fn selectable(plan: &PartPlan, laid: &Laid<PlanKey>, node: &PlanNode, outside: usize) -> bool {
    let NodeKind::Container(_) = node.kind else {
        return false;
    };
    if node.key == plan.root.key {
        return laid.nodes.get(&node.key).is_some_and(|root| {
            root.children
                .iter()
                .any(|c| laid.nodes.get(c).is_some_and(|n| n.in_flow))
        });
    }
    plan.boxes
        .get(&node.key)
        .is_some_and(|site| own(site, outside))
}

/// Whether the `Box` written at `site` is the slide's: it is not written in a function
/// component the slide calls, and it is no part of a component's expansion, whose elements
/// stand where the component is called.
fn own(site: &Site, outside: usize) -> bool {
    site.call_stack.len() <= outside
        && site
            .element
            .as_ref()
            .and_then(|e| e.path.0.last())
            .is_some_and(|step| step.component == BOX)
}
