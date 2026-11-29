//! The form a window takes (viewer.md 「너비 등급과 터치 배치」): the input kind, the width
//! class, whether it is a phone, its orientation and the status bar height the settings chose,
//! read in one place from what the app knows of its window. A screen chooses its layout variant from it and every widget its sizes
//! ([`Metrics`]); no widget asks about touch itself.
//!
//! The app reads the form once a frame ([`Form::of`]) and hands it to its context
//! ([`Form::store`]); a widget reads it back from the context it draws in ([`Form::get`],
//! [`Metrics::of`]), so the same widget is drawn at the pointer or the touch sizes without a
//! branch of its own. A frame stores one small value and reads it; nothing is made.

use egui::{Context, Id, Ui, Vec2};

use crate::icons::IconSize;

use crate::tokens::{form, status, text, toolbar, touch};

/// What the window's main input is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum InputKind {
    /// A mouse or a trackpad: the pointer sizes ([`crate::tokens`]).
    #[default]
    Pointer,
    /// A finger: the touch sizes ([`crate::tokens::touch`]). On the web `pointer: coarse`; on
    /// the desktop a touch screen the system reports as the main input.
    Touch,
}

/// The width class of a window, by its width (on the web the visible viewport's).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum WidthClass {
    /// Narrower than [`form::REGULAR`] (600 pt).
    Narrow,
    /// From [`form::REGULAR`] to [`form::WIDE`] (1024 pt).
    Regular,
    /// [`form::WIDE`] or wider.
    #[default]
    Wide,
}

/// Whether the window stands taller than it is wide.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Orientation {
    #[default]
    Landscape,
    Portrait,
}

/// The status bar's height, a setting (viewer.md 「설정」 상태 표시줄 높이): the bar grows and
/// its segments keep their size on its centre line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum StatusBarSize {
    /// 「작게」: 23 points at the pointer sizes, the touch target's 44 at the touch sizes.
    Compact,
    /// 「보통」: 27 and 52.
    #[default]
    Standard,
    /// 「크게」: 31 and 60.
    Large,
}

impl StatusBarSize {
    /// The sizes in the order the setting lists them.
    pub const ALL: [StatusBarSize; 3] = [
        StatusBarSize::Compact,
        StatusBarSize::Standard,
        StatusBarSize::Large,
    ];

    /// The bar's height at the sizes of `input`.
    #[must_use]
    pub fn height(self, input: InputKind) -> f32 {
        let at = match self {
            StatusBarSize::Compact => 0,
            StatusBarSize::Standard => 1,
            StatusBarSize::Large => 2,
        };
        match input {
            InputKind::Pointer => status::STATUS_BAR_HEIGHTS[at],
            InputKind::Touch => touch::STATUS_HEIGHTS[at],
        }
    }
}

/// The form of a window: what its layout and its widgets' sizes are chosen by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Form {
    pub input: InputKind,
    pub width: WidthClass,
    /// The window's short side is under [`form::PHONE`] (500 pt): the phone class, which
    /// follows every narrow layout and adds its own, whatever the width.
    pub phone: bool,
    pub orientation: Orientation,
    /// The status bar's height the settings chose.
    pub status: StatusBarSize,
}

impl Form {
    /// The form of a window whose main input is `input`, `visible` wide (the width class's
    /// width: on the web the visible viewport, which the on-screen keyboard does not narrow)
    /// and `layout` in size (the orientation's and the phone class's size: on the web the
    /// layout viewport, which the on-screen keyboard does not shorten).
    #[must_use]
    pub fn of(input: InputKind, visible: f32, layout: Vec2) -> Form {
        let width = if visible >= form::WIDE {
            WidthClass::Wide
        } else if visible >= form::REGULAR {
            WidthClass::Regular
        } else {
            WidthClass::Narrow
        };
        Form {
            input,
            width,
            // The phone class and the touch layouts are taken with touch input; a pointer
            // window keeps the narrow window's steps (viewer.md 「좁은 창」).
            phone: input == InputKind::Touch && layout.x.min(layout.y) < form::PHONE,
            orientation: if layout.y > layout.x {
                Orientation::Portrait
            } else {
                Orientation::Landscape
            },
            status: StatusBarSize::default(),
        }
    }

    /// The form with the status bar `status` high.
    #[must_use]
    pub fn with_status(self, status: StatusBarSize) -> Form {
        Form { status, ..self }
    }

    /// Whether the main input is a finger.
    #[must_use]
    pub fn touch(self) -> bool {
        self.input == InputKind::Touch
    }

    /// Whether the narrow touch layout applies: touch input in the narrow class or the phone
    /// class.
    #[must_use]
    pub fn narrow(self) -> bool {
        self.touch() && (self.phone || self.width == WidthClass::Narrow)
    }

    /// Whether the window stands taller than it is wide.
    #[must_use]
    pub fn portrait(self) -> bool {
        self.orientation == Orientation::Portrait
    }

    /// The sizes the widgets take in this form: the input's, the status bar as high as the
    /// setting says with its segments centred in it.
    #[must_use]
    pub fn metrics(self) -> Metrics {
        let m = match self.input {
            InputKind::Pointer => Metrics::POINTER,
            InputKind::Touch => Metrics::TOUCH,
        };
        let status_height = self.status.height(self.input);
        let above = ((status_height - m.status_segment) / 2.0).max(0.0) as i8;
        Metrics {
            status_height,
            status_margin: egui::Margin {
                top: above,
                bottom: above,
                ..m.status_margin
            },
            ..m
        }
    }

    fn id() -> Id {
        Id::unique("slideglance-look form")
    }

    /// Hands the form to `ctx` for the frame's widgets to read.
    pub fn store(self, ctx: &Context) {
        ctx.data_mut(|d| d.insert_temp(Form::id(), self));
    }

    /// The form `ctx` was handed, or a pointer window's.
    #[must_use]
    pub fn get(ctx: &Context) -> Form {
        ctx.data(|d| d.get_temp(Form::id())).unwrap_or_default()
    }
}

/// The sizes a widget takes in a form: the pointer sizes of 「치수」 or the touch sizes of
/// 「터치 치수」 (viewer.md). A widget reads them from its context ([`Metrics::of`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    /// The toolbar's height and its buttons' height and least width.
    pub toolbar_height: f32,
    pub toolbar_button: f32,
    pub toolbar_button_min: f32,
    /// The space between toolbar buttons and at the toolbar's ends.
    pub toolbar_gap: f32,
    pub toolbar_margin: f32,
    /// Space left and right of a toolbar button's content, and its name's size.
    pub toolbar_padding: f32,
    pub toolbar_text: f32,
    /// The status bar's height, its segments' height and an icon segment's width.
    pub status_height: f32,
    pub status_segment: f32,
    pub status_icon: f32,
    pub status_gap: f32,
    /// The status bar's frame margin and the space left and right of every segment's content
    /// (none at the pointer sizes, where only a segment that is on has its own).
    pub status_margin: egui::Margin,
    pub status_padding: f32,
    /// The least width and height of anything pressed elsewhere (a menu row, a dropdown, a
    /// button, a text field, a list row, a close button): none at the pointer sizes, which
    /// draw each at its own size.
    pub min_target: f32,
    /// A message bar's least height.
    pub message_min: f32,
    /// Whether these are the touch sizes.
    pub touch: bool,
}

impl Metrics {
    /// The pointer sizes (viewer.md 「치수」).
    pub const POINTER: Metrics = Metrics {
        toolbar_height: toolbar::TOOLBAR_HEIGHT,
        toolbar_button: toolbar::BUTTON_HEIGHT,
        toolbar_button_min: toolbar::BUTTON_HEIGHT,
        toolbar_gap: toolbar::BUTTON_GAP,
        toolbar_margin: toolbar::MARGIN.left as f32,
        toolbar_padding: toolbar::PADDING,
        toolbar_text: text::BODY,
        status_height: status::STATUS_BAR_HEIGHT,
        status_segment: status::SEGMENT_HEIGHT,
        status_icon: status::ICON_BUTTON_WIDTH,
        status_gap: status::SEGMENT_GAP,
        status_margin: status::MARGIN,
        status_padding: 0.0,
        min_target: 0.0,
        message_min: 0.0,
        touch: false,
    };

    /// The touch sizes (viewer.md 「터치 치수」).
    pub const TOUCH: Metrics = Metrics {
        toolbar_height: touch::BAR,
        toolbar_button: touch::TARGET,
        toolbar_button_min: touch::TARGET,
        toolbar_gap: touch::GAP,
        toolbar_margin: touch::GAP,
        toolbar_padding: touch::BUTTON_PADDING,
        toolbar_text: touch::TEXT,
        status_height: touch::STATUS,
        status_segment: touch::TARGET,
        status_icon: touch::TARGET,
        status_gap: touch::GAP,
        status_margin: touch::STATUS_MARGIN,
        status_padding: touch::BUTTON_PADDING,
        min_target: touch::TARGET,
        message_min: touch::BAR,
        touch: true,
    };

    /// The sizes of the form `ui`'s context was handed.
    #[must_use]
    pub fn of(ui: &Ui) -> Metrics {
        Form::get(ui.ctx()).metrics()
    }

    /// The width of a toolbar button drawn as its 20 point icon alone.
    #[must_use]
    pub fn toolbar_icon_width(&self) -> f32 {
        (self.toolbar_padding * 2.0 + f32::from(IconSize::S20.points()))
            .max(self.toolbar_button_min)
    }

    /// The toolbar row's frame: the space at its ends, its buttons centred in its height.
    #[must_use]
    pub fn toolbar_margin(&self) -> egui::Margin {
        let v = ((self.toolbar_height - self.toolbar_button) / 2.0).max(0.0);
        egui::Margin::symmetric(self.toolbar_margin as i8, v as i8)
    }

    /// Whether these are the touch sizes.
    #[must_use]
    pub fn touch(&self) -> bool {
        self.touch
    }
}

#[cfg(test)]
mod tests {
    use egui::vec2;

    use super::*;

    #[test]
    fn the_classes_follow_viewer_md() {
        let f = |w: f32, h: f32| Form::of(InputKind::Touch, w, vec2(w, h));
        // iPad landscape, iPad Pro 11 portrait, the split half, the split third.
        assert_eq!(f(1024.0, 768.0).width, WidthClass::Wide);
        assert_eq!(f(834.0, 1194.0).width, WidthClass::Regular);
        assert!(f(834.0, 1194.0).portrait());
        assert_eq!(f(590.0, 834.0).width, WidthClass::Narrow);
        assert!(f(320.0, 834.0).phone, "Slide Over is the phone class");
        // iPhone 15 both ways and a 360 x 800 Android phone: the phone class, whatever the width.
        for (w, h) in [(393.0, 852.0), (852.0, 393.0), (360.0, 800.0)] {
            assert!(f(w, h).phone && f(w, h).narrow(), "{w} x {h}");
        }
        assert_eq!(f(852.0, 393.0).width, WidthClass::Regular);
        assert!(!f(852.0, 393.0).portrait());
        // A pointer window keeps the narrow window's steps: never the phone or the touch layouts.
        assert!(!Form::of(InputKind::Pointer, 800.0, vec2(800.0, 600.0)).narrow());
        let pointer = Form::of(InputKind::Pointer, 400.0, vec2(400.0, 800.0));
        assert!(!pointer.phone && !pointer.narrow());
    }

    /// The width classes break at 600 pt and 1024 pt, a boundary belonging to the wider class,
    /// and the phone class at a short side under 500 pt (viewer.md 「너비 등급과 터치 배치」).
    #[test]
    fn the_class_boundaries_belong_to_the_wider_class() {
        let width = |w: f32| Form::of(InputKind::Pointer, w, vec2(w, 900.0)).width;
        assert_eq!(width(1024.0), WidthClass::Wide);
        assert_eq!(width(1023.99), WidthClass::Regular);
        assert_eq!(width(600.0), WidthClass::Regular);
        assert_eq!(width(599.99), WidthClass::Narrow);
        let phone = |side: f32| Form::of(InputKind::Touch, 1000.0, vec2(1000.0, side)).phone;
        assert!(!phone(500.0));
        assert!(phone(499.99));
    }

    /// The smallest desktop window is 800 wide (viewer.md 「너비 등급과 터치 배치」), so a desktop
    /// window is wide or regular, whatever its input, and never the narrow or the phone class.
    #[test]
    fn the_smallest_desktop_window_is_wide_or_regular() {
        let [width, height] = crate::tokens::window::MIN_WINDOW;
        assert!(width >= 800.0, "{width}");
        for input in [InputKind::Pointer, InputKind::Touch] {
            let form = Form::of(input, width, vec2(width, height));
            assert_ne!(form.width, WidthClass::Narrow, "{input:?}");
            assert!(!form.phone && !form.narrow(), "{input:?}");
        }
    }

    #[test]
    fn the_keyboard_changes_no_class() {
        // The keyboard shortens the visible viewport, not the layout viewport.
        let open = Form::of(InputKind::Touch, 834.0, vec2(834.0, 1194.0));
        assert!(open.portrait() && !open.phone);
    }

    #[test]
    fn a_context_gives_back_the_form_it_was_handed() {
        let ctx = Context::default();
        assert_eq!(Form::get(&ctx), Form::default());
        let phone = Form::of(InputKind::Touch, 393.0, vec2(393.0, 852.0));
        phone.store(&ctx);
        assert_eq!(Form::get(&ctx), phone);
        assert_eq!(Form::get(&ctx).metrics(), Metrics::TOUCH);
    }

    #[test]
    fn the_status_bar_grows_by_the_setting_and_keeps_its_segments() {
        let touch = Form::of(InputKind::Touch, 1024.0, vec2(1024.0, 768.0));
        let pointer = Form::of(InputKind::Pointer, 1600.0, vec2(1600.0, 1000.0));
        let heights = |form: Form| {
            StatusBarSize::ALL.map(|size| form.with_status(size).metrics().status_height)
        };
        assert_eq!(heights(touch), [44.0, 52.0, 60.0]);
        assert_eq!(heights(pointer), [23.0, 27.0, 31.0]);
        for form in [touch, pointer] {
            for size in StatusBarSize::ALL {
                let m = form.with_status(size).metrics();
                assert_eq!(m.status_segment, form.metrics().status_segment);
                assert!(m.touch() == form.touch());
                // The segments stand in the middle of the bar.
                let inside =
                    m.status_height - f32::from(m.status_margin.top + m.status_margin.bottom);
                assert!(inside >= m.status_segment - 1.0, "{size:?} {inside}");
                assert_eq!(m.status_margin.top, m.status_margin.bottom);
            }
        }
    }
}
