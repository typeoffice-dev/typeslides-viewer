//! The layout a presentation's build placed on a slide, as the canvas reads it
//! ([`PageLayout`]): the slide's laid-out tree from the build's layout report, each drawn
//! element matched to the layout node it was laid out as, the layouts a person can select, the
//! items of each list, and the elements whose text the build fits.

use std::collections::BTreeMap;

use typecore_doc::Built;
use typecore_draw::NodeKey;
use typecore_layout::{Laid, NodeKind};
use typecore_registry::Source;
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
    Some(
        PageLayout::new(slide, laid.clone(), plans, refits)
            .with_layouts(layouts)
            .with_lists(lists(built, index, plan)),
    )
}

/// The nodes of the slide's `plan` one JSX element makes several of in the same container (one
/// for each item a `map` runs over), by a number their list has of its own.
fn lists(built: &Built, index: usize, plan: &PartPlan) -> BTreeMap<PlanKey, usize> {
    let drawn: BTreeMap<&[usize], &Site> = built
        .sites
        .unit_run(index)
        .iter()
        .map(|s| (s.location.as_slice(), &s.site))
        .collect();
    let mut lists = BTreeMap::new();
    let mut count = 0;
    let mut stack = vec![&plan.root];
    while let Some(container) = stack.pop() {
        let mut made: BTreeMap<(&Source, &[Source]), Vec<&PlanKey>> = BTreeMap::new();
        for child in container.children() {
            stack.push(child);
            let site = plan
                .drawn_at(child)
                .and_then(|at| drawn.get(at).copied())
                .or_else(|| plan.boxes.get(&child.key));
            if let Some(site) = site
                && let Some(source) = &site.source
            {
                made.entry((source, &site.call_stack))
                    .or_default()
                    .push(&child.key);
            }
        }
        for items in made.into_values().filter(|items| items.len() > 1) {
            lists.extend(items.into_iter().map(|key| (key.clone(), count)));
            count += 1;
        }
    }
    lists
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
