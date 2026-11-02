//! The page's calls for the layout of a canvas: one slide fitted, or the deck's slides as a grid
//! of previews.

use std::cell::RefCell;
use std::rc::Rc;

use eframe::egui::Color32;
use js_sys::{Array, Object, Reflect};
use slideglance_canvas::{GridSize, GridStyle};
use wasm_bindgen::JsCast as _;
use wasm_bindgen::prelude::{Closure, JsValue, wasm_bindgen};
use web_sys::{HtmlCanvasElement, KeyboardEvent};

use super::convert::colour;
use super::{Attached, EmbedView};
use crate::Layout;

#[wasm_bindgen]
impl EmbedView {
    /// Shows `"slide"` (one slide fitted to the canvas, what input does there is the mode's) or
    /// `"grid"` (every slide as a preview in a scrolled grid, opened at the slide shown). The
    /// mode and the highlights stay as they were. Tells a `layout` event when it changes; a
    /// show ends when the grid opens.
    ///
    /// # Errors
    ///
    /// Another name.
    #[wasm_bindgen(js_name = setLayout)]
    pub fn set_layout(&self, layout: &str) -> Result<(), JsValue> {
        let layout = Layout::parse(layout).map_err(|e| JsValue::from_str(&e))?;
        self.change(|v, _| v.set_layout(layout));
        Ok(())
    }

    /// `"slide"` or `"grid"`.
    #[wasm_bindgen(js_name = getLayout)]
    pub fn get_layout(&self) -> String {
        self.attached.borrow().view.layout().name().to_owned()
    }

    /// How wide the grid's previews are: `"small"` (120), `"medium"` (200) or `"large"` (320),
    /// or a width in CSS px between 64 and 1024.
    ///
    /// # Errors
    ///
    /// Another name, or something that is neither a name nor a number.
    #[wasm_bindgen(js_name = setGridSize)]
    pub fn set_grid_size(&self, size: JsValue) -> Result<(), JsValue> {
        let size = grid_size(&size)?;
        self.change(|v, _| v.grid.set_size(size));
        Ok(())
    }

    /// Changes the grid's settings named in `options`, the others staying: `pickReturnsToSlide`
    /// (true: picking a slide shows it in the slide layout; false: the grid stays), `numbers`
    /// (a number under each preview), `theme` (`"light"` or `"dark"`, which sets every colour
    /// below to the theme's before the ones named apply), and the colours `background`,
    /// `border`, `accent`, `hover`, `pending` and `numberColor`, each `[r, g, b, a]` in 0 to 255.
    ///
    /// # Errors
    ///
    /// A setting of the wrong kind or an unknown theme.
    #[wasm_bindgen(js_name = setGridOptions)]
    pub fn set_grid_options(&self, options: JsValue) -> Result<(), JsValue> {
        let (settings, style) = {
            let attached = self.attached.borrow();
            (attached.view.grid.options(), attached.view.grid.style())
        };
        let (settings, style) = grid_options(&options, settings, style)?;
        self.change(|v, _| {
            v.grid.set_options(settings);
            v.grid.set_style(style);
        });
        Ok(())
    }

    /// The names assistive technology reads for the previews, by slide in order, in the page's
    /// words; `null` for none (a preview is then read by its number).
    ///
    /// # Errors
    ///
    /// A name that is not text.
    #[wasm_bindgen(js_name = setGridLabels)]
    pub fn set_grid_labels(&self, labels: JsValue) -> Result<(), JsValue> {
        let labels = match labels.is_null() || labels.is_undefined() {
            true => Vec::new(),
            false => Array::from(&labels)
                .iter()
                .map(|v| {
                    v.as_string()
                        .ok_or_else(|| JsValue::from_str("a label is text"))
                })
                .collect::<Result<Vec<_>, _>>()?,
        };
        self.change(|v, _| v.grid.set_labels(labels));
        Ok(())
    }

    /// The previews on the screen at the last frame of the grid layout, each `{ index, x, y,
    /// width, height }` in CSS px from the canvas's top left corner: where the page puts what it
    /// draws over a preview. Empty outside the grid layout.
    #[wasm_bindgen(js_name = gridCells)]
    pub fn grid_cells(&self) -> Array {
        let attached = self.attached.borrow();
        let cells = match attached.view.layout() {
            Layout::Grid => attached.view.grid.cells(),
            Layout::Slide => &[],
        };
        let number = |v: f32| JsValue::from_f64(f64::from(v));
        cells
            .iter()
            .map(|cell| {
                let object = Object::new();
                let rect = cell.rect;
                for (name, value) in [
                    ("index", JsValue::from_f64(cell.index as f64)),
                    ("x", number(rect.min.x)),
                    ("y", number(rect.min.y)),
                    ("width", number(rect.width())),
                    ("height", number(rect.height())),
                ] {
                    // Setting a property of a plain object does not fail.
                    let _ = Reflect::set(&object, &JsValue::from_str(name), &value);
                }
                JsValue::from(object)
            })
            .collect()
    }

    /// What the canvas has drawn so far, counted: `{ drawn, rastered }` are the slides laid out
    /// and drawn, and the pictures rastered and uploaded, since the canvas was attached. A page
    /// reads it to see how much a scroll or an edit made the canvas draw.
    #[wasm_bindgen(js_name = cacheWork)]
    pub fn cache_work(&self) -> JsValue {
        let work = self.attached.borrow().view.canvas.cache().work();
        let object = Object::new();
        for (name, value) in [("drawn", work.drawn), ("rastered", work.rastered)] {
            // Setting a property of a plain object does not fail.
            let _ = Reflect::set(
                &object,
                &JsValue::from_str(name),
                &JsValue::from_f64(value as f64),
            );
        }
        object.into()
    }

    /// Scrolls the grid no farther than it takes to show the slide at `index`.
    #[wasm_bindgen(js_name = scrollGridTo)]
    pub fn scroll_grid_to(&self, index: u32) {
        self.change(|v, _| v.grid.reveal(index as usize));
    }
}

/// The size the page's `size` stands for.
fn grid_size(size: &JsValue) -> Result<GridSize, JsValue> {
    if let Some(name) = size.as_string() {
        return match name.as_str() {
            "small" => Ok(GridSize::Small),
            "medium" => Ok(GridSize::Medium),
            "large" => Ok(GridSize::Large),
            other => Err(JsValue::from_str(&format!("no grid size {other:?}"))),
        };
    }
    match size.as_f64() {
        Some(width) if width.is_finite() => Ok(GridSize::Width(width as f32)),
        _ => Err(JsValue::from_str(
            "a grid size is small, medium, large or a width",
        )),
    }
}

/// The settings and colours the page's `options` give over `settings` and `style`.
fn grid_options(
    options: &JsValue,
    mut settings: crate::GridOptions,
    mut style: GridStyle,
) -> Result<(crate::GridOptions, GridStyle), JsValue> {
    let field = |name: &str| {
        Reflect::get(options, &JsValue::from_str(name))
            .ok()
            .filter(|v| !v.is_undefined())
    };
    let flag = |name: &str| -> Result<Option<bool>, JsValue> {
        field(name)
            .map(|v| {
                v.as_bool()
                    .ok_or_else(|| JsValue::from_str(&format!("{name} is true or false")))
            })
            .transpose()
    };
    if let Some(on) = flag("pickReturnsToSlide")? {
        settings.pick_returns_to_slide = on;
    }
    if let Some(on) = flag("numbers")? {
        settings.numbers = on;
    }
    if let Some(theme) = field("theme") {
        style = match theme.as_string().as_deref() {
            Some("light") => GridStyle::light(),
            Some("dark") => GridStyle::dark(),
            _ => return Err(JsValue::from_str("a theme is light or dark")),
        };
    }
    let colour_of = |name: &str| -> Result<Option<Color32>, JsValue> {
        field(name)
            .map(|v| {
                colour(v).ok_or_else(|| {
                    JsValue::from_str(&format!("{name} is [r, g, b] or [r, g, b, a]"))
                })
            })
            .transpose()
    };
    for (name, slot) in [
        ("background", &mut style.background),
        ("border", &mut style.border),
        ("accent", &mut style.accent),
        ("hover", &mut style.hover),
        ("pending", &mut style.pending),
        ("numberColor", &mut style.number),
    ] {
        if let Some(colour) = colour_of(name)? {
            *slot = colour;
        }
    }
    Ok((settings, style))
}

/// The listener that keeps the page from scrolling by the keys the grid layout takes, which the
/// canvas's own runner leaves to the page (it holds back only the arrows and Space).
pub(super) struct KeyGuard {
    canvas: HtmlCanvasElement,
    listener: Closure<dyn FnMut(KeyboardEvent)>,
}

impl KeyGuard {
    /// Takes the listener off the canvas.
    pub(super) fn remove(self) {
        // Removing a listener that is on the element does not fail.
        let _ = self
            .canvas
            .remove_event_listener_with_callback("keydown", self.listener.as_ref().unchecked_ref());
    }
}

/// Holds back the page's own scrolling by Page Up, Page Down, Home and End while `canvas` shows
/// the grid layout.
pub(super) fn guard_page_keys(
    attached: &Rc<RefCell<Attached>>,
    canvas: &HtmlCanvasElement,
) -> Result<KeyGuard, JsValue> {
    let handle = Rc::clone(attached);
    let listener = Closure::<dyn FnMut(KeyboardEvent)>::new(move |event: KeyboardEvent| {
        let grid = handle
            .try_borrow()
            .is_ok_and(|a| a.view.layout() == Layout::Grid);
        if grid && matches!(event.key().as_str(), "PageUp" | "PageDown" | "Home" | "End") {
            event.prevent_default();
        }
    });
    canvas.add_event_listener_with_callback("keydown", listener.as_ref().unchecked_ref())?;
    Ok(KeyGuard {
        canvas: canvas.clone(),
        listener,
    })
}
