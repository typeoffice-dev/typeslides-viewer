//! The look the viewer and the editor share (viewer.md 「모양」): the colour tokens and the
//! content widths of an information page ([`tokens`]), the egui `Style` and `Visuals` made
//! from them ([`style`]), the UI fonts from the app font set ([`fonts`]), the Fluent icons
//! ([`icons`]) and the widgets every viewer screen draws ([`widgets`]): toolbar button,
//! separator, status segment and indicator, message bar, dialog frame, popover and menu,
//! primary and secondary button, text field, checkbox, settings row, and the start page with
//! the recent list the editor's 「파일」 tab shows alike.
//!
//! **Screen text only.** A widget takes the text it shows as a
//! [`ScreenText`](slideglance_l10n::ScreenText), which only a localizer makes, never a `&str`.
//! What the look shows of its own (the start page, the recent list's headings, a message
//! bar's close button) is a key of its `strings/<language>/look.ftl` ([`RESOURCES`]), which an
//! app adds to its localizer. Names a user wrote (a presentation's name, its folder) are shown
//! as written.
//!
//! **Themes.** The look has a light and a dark theme ([`palette`]). A widget draws in the
//! palette of the theme its context draws in, so switching the theme repaints the next frame in
//! the other palette and makes nothing; the slides, which the canvas draws, are drawn as
//! authored in both.
//!
//! **Made once.** A [`Look`] makes the style of each theme once, when it is made, and an app
//! applies them to its context once ([`Look::apply`]); a frame draws widgets that read them
//! and makes nothing.
//! The UI fonts are made when the app gives the look its font set and again only when the UI
//! language changes ([`Look::set_fonts`]). An icon is drawn into a texture the first time a
//! size of it is shown on a screen of one scale and kept ([`Look::icon`]). A writer's edit of
//! the deck reaches none of this: the look reads no deck, so an edit redraws through the
//! canvas alone.
//!
//! **Memory.** The style and the font definitions are held once; the font bytes are the app
//! font set's, shared. The icon textures are bounded by every icon at every size and scale,
//! `Icon::ALL.len()` x [`IconSize::ALL`] x [`Scale::ALL`] textures of at most 96 x 96 pixels
//! (the largest size at 2x), and held until the look is dropped.

pub mod about;
#[cfg(all(feature = "fit", not(target_arch = "wasm32")))]
pub mod fit;
pub mod fonts;
pub mod form;
pub mod gesture;
pub mod icons;
pub mod pace;
pub mod palette;
pub mod style;
pub mod tokens;
pub mod wheel;
pub mod widgets;

mod l10n {
    include!(concat!(env!("OUT_DIR"), "/l10n.rs"));
}

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Debug, Formatter};
use std::sync::{Arc, Mutex, PoisonError};

use egui::emath::GuiRounding;
use egui::{
    Color32, ColorImage, Context, Pos2, Rect, Style, TextureHandle, TextureId, TextureOptions,
    Theme, Ui, pos2, vec2,
};
use slideglance_font::AppFonts;
use slideglance_l10n::Language;

pub use fonts::{UiFonts, ui_fonts};
pub use icons::{Icon, IconError, IconMask, IconSize, Scale, rasterize};
pub use l10n::{RESOURCES, keys};

use crate::tokens::DISABLED_OPACITY;

/// What a look has made since it was made: how often, so a test can count it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Made {
    /// Styles made: one for each theme.
    pub styles: u32,
    /// Times the styles were handed to a context.
    pub applied: u32,
    /// Font definitions made: one for each font set or UI language given.
    pub fonts: u32,
    /// Icons drawn into a texture.
    pub icons: u32,
}

#[derive(Default)]
struct IconCache {
    textures: BTreeMap<(Icon, IconSize, Scale), TextureHandle>,
    failed: BTreeSet<(Icon, IconSize, Scale)>,
}

/// The look: the style of each theme, the UI fonts last made, and the icon textures drawn so far. A look
/// serves the one context it is applied to, whose textures it holds.
pub struct Look {
    light: Arc<Style>,
    dark: Arc<Style>,
    fonts: Option<(Language, UiFonts)>,
    icons: Mutex<IconCache>,
    made: Mutex<Made>,
}

impl Default for Look {
    fn default() -> Self {
        Look::new()
    }
}

impl Debug for Look {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("Look")
            .field("made", &self.made())
            .finish_non_exhaustive()
    }
}

impl Look {
    /// A look with the style of each theme made.
    #[must_use]
    pub fn new() -> Self {
        Look {
            light: Arc::new(style::style(Theme::Light)),
            dark: Arc::new(style::style(Theme::Dark)),
            fonts: None,
            icons: Mutex::new(IconCache::default()),
            made: Mutex::new(Made {
                styles: 2,
                ..Made::default()
            }),
        }
    }

    /// The style of `theme`.
    #[must_use]
    pub fn style(&self, theme: Theme) -> &Arc<Style> {
        match theme {
            Theme::Light => &self.light,
            Theme::Dark => &self.dark,
        }
    }

    /// Makes `ctx` draw in the look: each theme with the look's style of it, the light theme
    /// when the system tells no theme, and the UI fonts when they are made, else the base fonts
    /// every family has a face in ([`fonts::base_fonts`]). Which theme the context draws in is
    /// the app's choice ([`Context::set_theme`]), which the look leaves as it is. Called once
    /// when the app starts; the styles are shared, not copied.
    pub fn apply(&self, ctx: &Context) {
        ctx.options_mut(|o| o.fallback_theme = Theme::Light);
        ctx.set_style_of(Theme::Light, Arc::clone(&self.light));
        ctx.set_style_of(Theme::Dark, Arc::clone(&self.dark));
        match &self.fonts {
            Some((_, fonts)) => ctx.set_fonts(fonts.definitions.clone()),
            None => ctx.set_fonts(fonts::base_fonts()),
        }
        self.count(|m| m.applied += 1);
    }

    /// Applies the look to `ctx` ([`Look::apply`]) unless it was applied already: what a view
    /// that may be the first to draw calls at the start of its frame.
    pub fn apply_once(&self, ctx: &Context) {
        if self.made().applied == 0 {
            self.apply(ctx);
        }
    }

    /// Makes the UI fonts for `language` from `app` and gives them to `ctx`, unless they were
    /// made for that language already from faces all read ([`UiFonts::complete`]). Called when
    /// the app font set is given, when the UI language changes and, in the browser, when faces
    /// the set was fetching arrive; a frame never calls it.
    pub fn set_fonts(&mut self, ctx: &Context, app: &AppFonts, language: Language) -> &UiFonts {
        let current = match self.fonts.take() {
            Some((made_for, fonts)) if made_for == language && fonts.complete() => {
                (made_for, fonts)
            }
            _ => {
                let fonts = ui_fonts(app, language);
                ctx.set_fonts(fonts.definitions.clone());
                self.count(|m| m.fonts += 1);
                (language, fonts)
            }
        };
        &self.fonts.insert(current).1
    }

    /// The UI fonts last made, and the UI language they were made for.
    #[must_use]
    pub fn fonts(&self) -> Option<(Language, &UiFonts)> {
        self.fonts.as_ref().map(|(l, f)| (*l, f))
    }

    /// What the look has made.
    #[must_use]
    pub fn made(&self) -> Made {
        *self.made.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// How many icon textures the look holds.
    #[must_use]
    pub fn textures(&self) -> usize {
        self.icons
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .textures
            .len()
    }

    /// Whether `id` is one of the icon textures the look holds, as a test that counts the
    /// slide pictures a frame uploads tells them apart.
    #[must_use]
    pub fn holds_texture(&self, id: TextureId) -> bool {
        self.icons
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .textures
            .values()
            .any(|t| t.id() == id)
    }

    /// The icons that could not be drawn, with their size and scale.
    #[must_use]
    pub fn icon_failures(&self) -> Vec<(Icon, IconSize, Scale)> {
        self.icons
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .failed
            .iter()
            .copied()
            .collect()
    }

    fn count(&self, f: impl FnOnce(&mut Made)) {
        f(&mut self.made.lock().unwrap_or_else(PoisonError::into_inner));
    }

    /// The texture of `icon` at `size` for the scale of `ctx`'s screen, drawn the first time
    /// it is asked for; `None` when it cannot be drawn ([`Look::icon_failures`]).
    #[must_use]
    pub fn icon(&self, ctx: &Context, icon: Icon, size: IconSize) -> Option<TextureHandle> {
        let scale = Scale::for_pixels_per_point(ctx.pixels_per_point());
        let key = (icon, size, scale);
        let mut cache = self.icons.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(texture) = cache.textures.get(&key) {
            return Some(texture.clone());
        }
        if cache.failed.contains(&key) {
            return None;
        }
        match rasterize(icon, size, scale) {
            Ok(mask) => {
                let side = usize::from(mask.side);
                let pixels = mask
                    .coverage
                    .iter()
                    .map(|a| Color32::from_rgba_premultiplied(*a, *a, *a, *a))
                    .collect();
                let image = ColorImage::new([side, side], pixels);
                let name = format!("icon {} {}@{}x", icon.name(), size.points(), scale.factor());
                let texture = ctx.load_texture(name, image, TextureOptions::LINEAR);
                cache.textures.insert(key, texture.clone());
                drop(cache);
                self.count(|m| m.icons += 1);
                Some(texture)
            }
            Err(_) => {
                cache.failed.insert(key);
                None
            }
        }
    }

    /// Paints `icon` at `size` with its top left corner at `at`, in `color`; a disabled icon
    /// is the same path at 35 % opacity.
    pub fn paint_icon(
        &self,
        ui: &Ui,
        icon: Icon,
        size: IconSize,
        at: Pos2,
        color: Color32,
        enabled: bool,
    ) {
        let Some(texture) = self.icon(ui.ctx(), icon, size) else {
            return;
        };
        let side = f32::from(size.points());
        let at = at.round_to_pixels(ui.ctx().pixels_per_point());
        let rect = Rect::from_min_size(at, vec2(side, side));
        let tint = if enabled {
            color
        } else {
            color.gamma_multiply(DISABLED_OPACITY)
        };
        ui.painter().image(
            texture.id(),
            rect,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            tint,
        );
    }
}
