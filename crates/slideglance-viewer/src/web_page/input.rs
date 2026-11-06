//! What a browser page tells the viewer about its canvas and its input, as the web app and the
//! embedding both read it: the canvas kept at its size on the screen, the click counts the
//! browser gives, the keyboard handed over on a tap, the keys the viewer claims from the
//! browser, and the page's preferences. Each listener takes a closure for the page state it
//! reads or writes, so the page chooses where that lives, and is removed when its [`Listener`]
//! is dropped.

use std::any::Any;

use egui::{Context, Key, Modifiers, Rect, pos2};
use js_sys::Function;
use wasm_bindgen::JsCast;
use wasm_bindgen::convert::FromWasmAbi;
use wasm_bindgen::prelude::Closure;
use web_sys::EventTarget;

/// An event listener on a page, taken off its target when dropped.
pub struct Listener {
    target: EventTarget,
    event: &'static str,
    function: Function,
    _closure: Box<dyn Any>,
}

impl Drop for Listener {
    fn drop(&mut self) {
        // Capture listeners are removed with the flag they were added with.
        if let Err(e) = self.target.remove_event_listener_with_callback_and_bool(
            self.event,
            &self.function,
            true,
        ) {
            web_sys::console::error_1(&e);
        }
    }
}

/// Listens for `event` on `target` in the capture phase, so the page's own handlers on the way
/// down do not hide it from the viewer.
fn listen<E: JsCast + FromWasmAbi + 'static>(
    target: &EventTarget,
    event: &'static str,
    handler: impl FnMut(E) + 'static,
) -> Option<Listener> {
    let capture = web_sys::AddEventListenerOptions::new();
    capture.set_capture(true);
    let closure = Closure::<dyn FnMut(E)>::new(handler);
    let function: Function = closure.as_ref().unchecked_ref::<Function>().clone();
    target
        .add_event_listener_with_callback_and_add_event_listener_options(event, &function, &capture)
        .ok()?;
    Some(Listener {
        target: target.clone(),
        event,
        function,
        _closure: Box::new(closure),
    })
}

/// Keeps the backing store of `canvas` at its size on the screen times the device pixel ratio,
/// so a point of the UI is a CSS pixel at every ratio and the viewer fills the canvas: eframe
/// takes the store's size from the browser's device-pixel box, which some browsers report wrongly
/// at load, after a reload or when the ratio changes (another display, a rotation, the
/// browser's zoom). A store that was off is set and the next frame drawn at the size; one that
/// is right is left alone, so a frame costs one layout read.
pub fn fit_canvas(canvas: &web_sys::HtmlCanvasElement, ctx: &Context) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let ratio = window.device_pixel_ratio();
    if !(ratio.is_finite() && ratio > 0.0) {
        return;
    }
    let rect = canvas.get_bounding_client_rect();
    let side = |css: f64| (css * ratio).round().max(1.0) as u32;
    let (width, height) = (side(rect.width()), side(rect.height()));
    if canvas.width() != width || canvas.height() != height {
        canvas.set_width(width);
        canvas.set_height(height);
        ctx.request_repaint();
    }
}

/// Gives the keyboard to the page's text input (the one eframe types through, placed right after
/// the canvas) when a tap lands on the field the last frame drew for text (`text_field`, in CSS
/// pixels of the canvas), and to the canvas when a tap lands elsewhere while neither has it. A
/// touch system shows its on-screen keyboard only for an input focused while the tap is handled,
/// and eframe takes a tap's text only while the canvas or its input has the keyboard; the frame
/// that draws the tap comes after the tap's handler.
pub fn give_keyboard_on_tap(
    canvas: &web_sys::HtmlCanvasElement,
    text_field: impl Fn() -> Option<Rect> + 'static,
) -> Option<Listener> {
    let window = web_sys::window()?;
    let canvas = canvas.clone();
    listen(
        window.as_ref(),
        "touchend",
        move |event: web_sys::TouchEvent| {
            let Some(touch) = event.changed_touches().get(0) else {
                return;
            };
            let bounds = canvas.get_bounding_client_rect();
            let at = pos2(
                (f64::from(touch.client_x()) - bounds.left()) as f32,
                (f64::from(touch.client_y()) - bounds.top()) as f32,
            );
            let on_field = text_field().is_some_and(|field| field.contains(at));
            let text_input = canvas
                .next_element_sibling()
                .and_then(|e| e.dyn_into::<web_sys::HtmlInputElement>().ok());
            let focused = canvas.owner_document().and_then(|d| d.active_element());
            let canvas_element: &web_sys::Element = canvas.unchecked_ref();
            let held = focused.as_ref().is_some_and(|f| {
                f == canvas_element
                    || text_input
                        .as_ref()
                        .is_some_and(|i| f == i.unchecked_ref::<web_sys::Element>())
            });
            let focus = match (on_field, &text_input) {
                (true, Some(input)) => input.focus(),
                _ if !held => canvas.focus(),
                _ => Ok(()),
            };
            if let Err(e) = focus {
                web_sys::console::error_1(&e);
            }
        },
    )
}

/// Hands `counted` the click count the browser gives each primary press on the canvas (the
/// `mousedown` event's `detail`, counted by the events' own times), for the canvas to tell a
/// double or triple click however late its frame is drawn.
pub fn count_clicks(
    canvas: &web_sys::HtmlCanvasElement,
    counted: impl Fn(u32) + 'static,
) -> Option<Listener> {
    listen(
        canvas.as_ref(),
        "mousedown",
        move |event: web_sys::MouseEvent| {
            if event.button() == 0 {
                counted(u32::try_from(event.detail()).unwrap_or(1).max(1));
            }
        },
    )
}

/// What the browser's pointer events say of a pen: the pressure of the contact it makes, or none
/// when no pen touches the canvas. A mouse and a finger give none: egui reads a finger's own
/// pressure from its touch events, and a mouse has none.
///
/// eframe's web backend hands egui only the button and the position of a pointer, so a pen's
/// pressure (`PointerEvent.pressure`) and the fact that it is a pen reach the viewer only here.
pub fn track_pen(
    canvas: &web_sys::HtmlCanvasElement,
    tracked: impl Fn(Option<f32>) + Clone + 'static,
) -> Vec<Listener> {
    let mut listeners = Vec::new();
    for name in ["pointerdown", "pointermove"] {
        let tracked = tracked.clone();
        listeners.extend(listen(
            canvas.as_ref(),
            name,
            move |event: web_sys::PointerEvent| {
                let touching = event.pointer_type() == "pen" && event.buttons() & 1 == 1;
                tracked(touching.then(|| event.pressure().clamp(0.0, 1.0)));
            },
        ));
    }
    for name in ["pointerup", "pointercancel", "pointerleave"] {
        let tracked = tracked.clone();
        listeners.extend(listen(
            canvas.as_ref(),
            name,
            move |_: web_sys::PointerEvent| tracked(None),
        ));
    }
    listeners
}

/// Keeps the browser's own action for a key from running when `claims` says the key gives a
/// command that runs now ([`crate::Viewer::claims_key`]): find in page for ⌘F, switching tabs for
/// ⌘1, the page's zoom for ⌘+. The key still reaches the viewer, read as eframe reads it (the
/// key's name, else its code; ⌘ or Ctrl as the command modifier), and every key the viewer does
/// not take is left to the browser. A browser that keeps a key for itself (closing the tab)
/// never hands it to the page. `target` is what hears the keys: the window for an app that owns
/// the page, the canvas for one that shares it.
pub fn claim_keys(
    target: &EventTarget,
    claims: impl Fn(Key, Modifiers) -> bool + 'static,
) -> Option<Listener> {
    listen(target, "keydown", move |event: web_sys::KeyboardEvent| {
        let Some(key) = Key::from_name(&event.key()).or(Key::from_name(&event.code())) else {
            return;
        };
        let modifiers = Modifiers {
            alt: event.alt_key(),
            ctrl: event.ctrl_key(),
            shift: event.shift_key(),
            mac_cmd: event.meta_key(),
            command: event.ctrl_key() || event.meta_key(),
        };
        if claims(key, modifiers) {
            event.prevent_default();
        }
    })
}

/// Hands `changed` whether the page is in full screen each time the browser goes into or
/// leaves it (the `fullscreenchange` event), including when the person leaves it with Escape.
pub fn watch_fullscreen(changed: impl Fn(bool) + 'static) -> Option<Listener> {
    let document = web_sys::window()?.document()?;
    let watched = document.clone();
    listen(
        document.as_ref(),
        "fullscreenchange",
        move |_: web_sys::Event| changed(watched.fullscreen_element().is_some()),
    )
}

/// Hands `changed` whether the page is visible each time the browser shows or hides it (the
/// `visibilitychange` event).
pub fn watch_visibility(changed: impl Fn(bool) + 'static) -> Option<Listener> {
    let document = web_sys::window()?.document()?;
    let watched = document.clone();
    listen(
        document.as_ref(),
        "visibilitychange",
        move |_: web_sys::Event| changed(!watched.hidden()),
    )
}

/// Whether the browser asks for reduced motion (`prefers-reduced-motion: reduce`), which the
/// viewer's 「애니메이션과 화면 전환」 follows while it is set to follow the system; `None` when
/// the page cannot ask.
#[must_use]
pub fn reduced_motion() -> Option<bool> {
    let query = web_sys::window()?
        .match_media("(prefers-reduced-motion: reduce)")
        .ok()??;
    Some(query.matches())
}

/// Whether the page's main pointer is a finger (`pointer: coarse`): the viewer then draws its
/// widgets at their touch sizes; `None` when the page cannot ask.
#[must_use]
pub fn coarse_pointer() -> Option<bool> {
    let query = web_sys::window()?.match_media("(pointer: coarse)").ok()??;
    Some(query.matches())
}

/// Whether the page has a pointer next to a finger (`any-pointer: fine`): the setting only a
/// pointer uses is shown then; `None` when the page cannot ask.
#[must_use]
pub fn fine_pointer() -> Option<bool> {
    let query = web_sys::window()?
        .match_media("(any-pointer: fine)")
        .ok()??;
    Some(query.matches())
}

/// The browser's languages, most wanted first (`navigator.languages`).
#[must_use]
pub fn browser_languages() -> Vec<String> {
    let Some(window) = web_sys::window() else {
        return Vec::new();
    };
    window
        .navigator()
        .languages()
        .iter()
        .filter_map(|l| l.as_string())
        .collect()
}
