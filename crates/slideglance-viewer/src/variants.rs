//! Document variants (viewer.md 「문서 변형」, D8): the variant bar under the toolbar, one
//! dropdown per axis, shown only for a presentation that has variants. Picking an option has
//! the session build the whole presentation once in the combination picked; this window shows
//! it, and its show and PDF export use it, since both read the build shown. The presentation's
//! files do not change.
//!
//! Live editing: the pick is one full build (`Session::set_variant`), after which every edit is
//! built through the fast path in the variant viewed and only the slides it changed are drawn
//! again; the bar itself reads the snapshot's settings and selection, a few options per axis.

use egui::Context;
use typecore_l10n::{Args, Key, Localizer, ScreenText};
use typecore_look::widgets::{VariantAxis, VariantBar, WindowLayout};
use typecore_registry::variants::VariantChoices;
use typecore_registry::variants::{Axis, VariantSelection};

use crate::App;
use crate::Viewer;
use crate::keys::{
    VIEWER_VARIANTS_AXIS_AUDIENCE, VIEWER_VARIANTS_AXIS_LABEL, VIEWER_VARIANTS_AXIS_LANGUAGE,
    VIEWER_VARIANTS_AXIS_SIZE, VIEWER_VARIANTS_DEFAULT, VIEWER_VARIANTS_NAME, VIEWER_VARIANTS_NOTE,
    VIEWER_VARIANTS_OPTION,
};

/// The name of `axis`.
fn axis_name(axis: Axis) -> Key {
    match axis {
        Axis::Size => VIEWER_VARIANTS_AXIS_SIZE,
        Axis::Language => VIEWER_VARIANTS_AXIS_LANGUAGE,
        Axis::Audience => VIEWER_VARIANTS_AXIS_AUDIENCE,
    }
}

/// The name of the option `id` of `axis`: its label as the presentation writes it, or 「기본」.
fn option_name(
    l10n: &Localizer,
    settings: &VariantChoices,
    axis: Axis,
    id: Option<&str>,
) -> ScreenText {
    let label = id.and_then(|id| {
        settings
            .options(axis)
            .into_iter()
            .find(|(i, _)| *i == id)
            .map(|(_, label)| label.to_string())
    });
    match label {
        Some(label) => l10n.text_with(VIEWER_VARIANTS_OPTION, &Args::new().text("value", label)),
        None => l10n.text(VIEWER_VARIANTS_DEFAULT),
    }
}

/// The axes the bar shows: those with options, in the settings' order.
fn axes(settings: &VariantChoices) -> Vec<Axis> {
    Axis::ALL
        .into_iter()
        .filter(|&axis| !settings.options(axis).is_empty())
        .collect()
}

/// The combination viewed named by its options that are not the default, joined as the
/// mockup joins them (「A4 유인물 · English」); `None` while every axis is its default. The export
/// dialog and the web's download dialog name it.
pub(crate) fn combination_name(
    l10n: &Localizer,
    settings: &VariantChoices,
    selection: &VariantSelection,
) -> Option<String> {
    let names: Vec<String> = Axis::ALL
        .into_iter()
        .filter_map(|axis| {
            selection
                .get(axis)
                .map(|id| option_name(l10n, settings, axis, Some(id)).to_string())
        })
        .collect();
    (!names.is_empty()).then(|| names.join(" · "))
}

impl Viewer {
    /// The variant bar, under the toolbar, for a presentation with variants; a pick builds the
    /// presentation in the combination picked.
    pub(crate) fn variant_bar(&mut self, ctx: &Context, layout: &mut WindowLayout<'_>) {
        let Some(shown) = &self.app.shown else {
            return;
        };
        let (settings, selection) = (shown.variants(), shown.variant());
        let shown_axes = axes(settings);
        if shown_axes.is_empty() {
            return;
        }
        let l10n = &self.app.l10n;
        let bar_axes = shown_axes
            .iter()
            .map(|&axis| {
                let name = l10n.text(axis_name(axis));
                let chosen = selection.get(axis);
                let value = option_name(l10n, settings, axis, chosen);
                let shown = l10n.text_with(
                    VIEWER_VARIANTS_AXIS_LABEL,
                    &Args::new()
                        .text("axis", name.as_str())
                        .text("value", value.as_str()),
                );
                let mut options = vec![(None, l10n.text(VIEWER_VARIANTS_DEFAULT))];
                options.extend(settings.options(axis).into_iter().map(|(id, _)| {
                    (
                        Some(id.to_string()),
                        option_name(l10n, settings, axis, Some(id)),
                    )
                }));
                let chosen = options
                    .iter()
                    .position(|(id, _)| id.as_deref() == chosen)
                    .unwrap_or(0);
                VariantAxis {
                    name,
                    shown,
                    options,
                    chosen,
                }
            })
            .collect();
        let bar = VariantBar::new(
            &self.app.look,
            l10n.text(VIEWER_VARIANTS_NAME),
            bar_axes,
            l10n.text(VIEWER_VARIANTS_NOTE),
        );
        let Some((index, id)) = layout.variant_bar(bar) else {
            return;
        };
        let mut picked = selection.clone();
        picked.set(shown_axes[index], id);
        self.set_variant(picked);
        ctx.request_repaint();
    }

    /// Builds the presentation in `selection`: the session on its thread answers with the
    /// build's snapshot later; the viewer's own session builds now.
    pub fn set_variant(&mut self, selection: VariantSelection) {
        if self
            .app
            .shown
            .as_ref()
            .is_some_and(|s| *s.variant() == selection)
        {
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(thread) = &self.app.thread {
            thread.set_variant(selection);
            return;
        }
        let Some(session) = &mut self.app.session else {
            return;
        };
        session.set_variant(selection);
        crate::take_shown(
            &mut self.app.shown,
            session,
            self.app.l10n.language(),
            self.app.new_shown,
        );
        self.rebuilt(true);
    }
}

impl App {
    /// The document variant the presentation shown was built in.
    #[must_use]
    pub fn variant(&self) -> Option<&VariantSelection> {
        self.shown.as_ref().map(|s| s.variant())
    }
}
