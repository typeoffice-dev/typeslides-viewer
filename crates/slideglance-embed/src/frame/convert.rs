//! The values of the frameless viewer as JavaScript objects, and the call arguments back.

use js_sys::{Array, Error, Object, Reflect};
use slideglance_font::HostedFace;
use slideglance_viewer::frameless::{
    ArgValue, CallArgs, CallError, CommandInfo, FindState, FrameEvent, FrameState, InkState,
    PresenterData, Problem, Prompt, Properties, ShowState, StrokeInfo,
};
use slideglance_viewer::online_video::OnlineVideo;
use wasm_bindgen::JsCast as _;
use wasm_bindgen::prelude::JsValue;

/// Sets the property `name` of `object` to `value`.
pub(super) fn set_property(object: &Object, name: &str, value: impl Into<JsValue>) {
    set(object, name, value);
}

/// What `goTo(n, { drawn: true })` and `prepare(n)` resolve with: `{ slide }`.
pub(super) fn drawn_slide(slide: usize) -> JsValue {
    let o = Object::new();
    set(&o, "slide", slide as f64);
    o.into()
}

/// What `built()` resolves with, and the `deck-ready` event holds: the slides of the deck.
pub(super) fn built(slides: usize) -> JsValue {
    let o = Object::new();
    set(&o, "slides", slides as f64);
    o.into()
}

/// The `queued` event: a call that needs the presentation built whole waits for it.
pub(super) fn queued(call: &str, command: Option<&str>) -> JsValue {
    let o = Object::new();
    set(&o, "type", "queued");
    set(&o, "call", call);
    set(&o, "command", optional(command));
    o.into()
}

fn set(object: &Object, name: &str, value: impl Into<JsValue>) {
    if let Err(e) = Reflect::set(object, &JsValue::from_str(name), &value.into()) {
        web_sys::console::error_1(&e);
    }
}

fn strings<'a>(items: impl IntoIterator<Item = &'a str>) -> Array {
    items.into_iter().map(JsValue::from_str).collect()
}

fn optional<T: Into<JsValue>>(value: Option<T>) -> JsValue {
    value.map_or(JsValue::NULL, Into::into)
}

/// The state as the object a host reads: `{ slides, hidden, slide, mode, zoom, selection, find,
/// show, showHidden, drawing, problems, ink, dirty, canUndo, canRedo, building, animationTags,
/// effectsPlaying }`.
pub(super) fn state(state: &FrameState) -> JsValue {
    let o = Object::new();
    set(&o, "slides", state.slides as f64);
    let hidden: Array = state
        .hidden
        .iter()
        .map(|&i| JsValue::from_f64(i as f64))
        .collect();
    set(&o, "hidden", hidden);
    set(&o, "slide", state.slide as f64);
    set(&o, "mode", state.mode.name());
    let zoom = Object::new();
    set(&zoom, "fit", state.zoom.fit);
    set(&zoom, "scale", optional(state.zoom.scale.map(f64::from)));
    set(&zoom, "min", f64::from(state.zoom.min));
    set(&zoom, "max", f64::from(state.zoom.max));
    set(&o, "zoom", zoom);
    set(&o, "selection", optional(state.selection.as_deref()));
    set(&o, "find", find(state.find.as_ref()));
    set(&o, "show", show(state.show.as_ref()));
    set(&o, "showHidden", state.show_hidden);
    set(&o, "drawing", state.drawing);
    set(&o, "problems", state.problems as f64);
    set(&o, "ink", ink(state.ink.as_ref()));
    set(&o, "dirty", state.dirty);
    set(&o, "canUndo", state.can_undo);
    set(&o, "canRedo", state.can_redo);
    set(&o, "building", state.building);
    set(&o, "animationTags", state.animation_tags);
    set(&o, "effectsPlaying", state.effects_playing);
    o.into()
}

fn color(rgb: [u8; 3]) -> Array {
    rgb.iter()
        .map(|&c| JsValue::from_f64(f64::from(c)))
        .collect()
}

/// The ink tool that is on as `{ tool, color, width, straightLine, shapes, target, selection }`,
/// or `null` for none.
pub(super) fn ink(ink: Option<&InkState>) -> JsValue {
    let Some(ink) = ink else {
        return JsValue::NULL;
    };
    let o = Object::new();
    set(&o, "tool", ink.tool);
    set(&o, "color", color(ink.color));
    set(&o, "width", ink.width);
    set(&o, "straightLine", ink.straight_line);
    set(&o, "shapes", ink.shapes);
    set(&o, "target", ink.target.name());
    set(&o, "selection", ink.selection as f64);
    o.into()
}

/// A stroke as `{ slide, tool, color, width, points, pressure, at }`: `points` a `Float32Array`
/// of x and y in slide pixels, `pressure` one of the same length halved or `null`.
pub(super) fn stroke(stroke: &StrokeInfo) -> JsValue {
    let o = Object::new();
    set(&o, "slide", stroke.slide as f64);
    set(&o, "tool", stroke.tool);
    set(&o, "color", color(stroke.color));
    set(&o, "width", stroke.width);
    set(
        &o,
        "points",
        js_sys::Float32Array::from(stroke.points.as_slice()),
    );
    set(
        &o,
        "pressure",
        stroke
            .pressure
            .as_deref()
            .map_or(JsValue::NULL, |p| js_sys::Float32Array::from(p).into()),
    );
    set(&o, "at", optional(stroke.at));
    o.into()
}

/// The show as `{ slide, step, steps, transition, screen, tool, grid, zoomed, digits, idle,
/// media }`, or `null` for none. `slide` is `null` on the end screen, `screen` is `"black"`,
/// `"white"` or `null`, `digits` is the number typed or `null`, `media` is `[{ id, kind, paused,
/// muted }]`.
fn show(show: Option<&ShowState>) -> JsValue {
    let Some(show) = show else {
        return JsValue::NULL;
    };
    let s = Object::new();
    set(&s, "slide", optional(show.slide.map(|i| i as f64)));
    set(&s, "step", show.step as f64);
    set(&s, "steps", show.steps as f64);
    set(&s, "transition", show.transition);
    set(
        &s,
        "screen",
        optional(show.screen.map(|screen| screen.name())),
    );
    set(&s, "tool", show.tool);
    set(&s, "grid", show.grid);
    set(&s, "zoomed", show.zoomed);
    set(
        &s,
        "digits",
        optional((!show.digits.is_empty()).then_some(show.digits.as_str())),
    );
    set(&s, "idle", show.idle);
    let media: Array = show
        .media
        .iter()
        .map(|m| {
            let o = Object::new();
            set(&o, "id", m.id.as_str());
            set(&o, "kind", m.kind);
            set(&o, "paused", m.paused);
            set(&o, "muted", m.muted);
            JsValue::from(o)
        })
        .collect();
    set(&s, "media", media);
    s.into()
}

/// What a presenter's pane reads: `{ slide, step, steps, next, notes, elapsedMs, slideMs }`,
/// `next` being `{ slide, step }` or `null`.
pub(super) fn presenter(data: Option<&PresenterData>) -> JsValue {
    let Some(data) = data else {
        return JsValue::NULL;
    };
    let o = Object::new();
    set(&o, "slide", optional(data.slide.map(|i| i as f64)));
    set(&o, "step", data.step as f64);
    set(&o, "steps", data.steps as f64);
    let next = match data.next {
        Some((slide, step)) => {
            let n = Object::new();
            set(&n, "slide", slide as f64);
            set(&n, "step", step as f64);
            n.into()
        }
        None => JsValue::NULL,
    };
    set(&o, "next", next);
    set(&o, "notes", strings(data.notes.iter().map(String::as_str)));
    set(&o, "elapsedMs", data.elapsed_ms as f64);
    set(&o, "slideMs", data.slide_ms as f64);
    o.into()
}

/// The find as `{ query, count, index }`, or `null` for none.
pub(super) fn find(find: Option<&FindState>) -> JsValue {
    match find {
        Some(find) => {
            let f = Object::new();
            set(&f, "query", find.query.as_str());
            set(&f, "count", find.count as f64);
            set(&f, "index", optional(find.index.map(|i| i as f64)));
            f.into()
        }
        None => JsValue::NULL,
    }
}

fn prompt(prompt: &Prompt) -> Object {
    let o = Object::new();
    set(&o, "type", "prompt");
    set(&o, "kind", prompt.kind.name());
    set(&o, "file", optional(prompt.file.as_deref()));
    if let Some(attempt) = prompt.attempt {
        set(&o, "attempt", f64::from(attempt));
    }
    if let Some(reason) = prompt.reason {
        set(&o, "reason", reason.code());
    }
    o
}

/// An event as the object `onEvent` gets: `{ type, ... }`.
pub(super) fn event(event: &FrameEvent) -> JsValue {
    let o = match event {
        FrameEvent::State {
            changed,
            state: now,
        } => {
            let o = Object::new();
            set(&o, "type", "state");
            set(&o, "changed", strings(changed.iter().copied()));
            set(&o, "state", state(now));
            o
        }
        FrameEvent::Prompt(asked) => prompt(asked),
        FrameEvent::Refused(refused) => {
            let o = Object::new();
            set(&o, "type", "refused");
            set(&o, "code", refused.code);
            set(&o, "name", optional(refused.name.as_deref()));
            o
        }
        FrameEvent::Opened { slides } => {
            let o = Object::new();
            set(&o, "type", "opened");
            set(&o, "slides", *slides as f64);
            o
        }
        FrameEvent::SlideDrawn(at) => {
            let o = Object::new();
            set(&o, "type", "slideDrawn");
            set(&o, "mode", if at.show { "show" } else { "normal" });
            set(&o, "slide", at.slide as f64);
            set(&o, "step", optional(at.step.map(|step| step as f64)));
            o
        }
        FrameEvent::DeckReady { slides } => {
            let o = Object::new();
            set(&o, "type", "deck-ready");
            set(&o, "slides", *slides as f64);
            o
        }
        FrameEvent::Deck(changes) => {
            let o = Object::new();
            set(&o, "type", "deck");
            set(&o, "all", changes.all);
            let slides: Array = changes
                .slides
                .iter()
                .map(|&i| JsValue::from_f64(i as f64))
                .collect();
            set(&o, "changed", slides);
            o
        }
        FrameEvent::OpenRequest => {
            let o = Object::new();
            set(&o, "type", "open-request");
            o
        }
        FrameEvent::Ink(done) => {
            let o = Object::from(stroke(done));
            set(&o, "type", "ink");
            o
        }
        FrameEvent::InkSaved {
            slide,
            saved,
            ticket,
        } => {
            let o = Object::new();
            set(&o, "type", "ink-saved");
            set(&o, "slide", optional(slide.map(|i| i as f64)));
            set(&o, "saved", *saved);
            set(&o, "ticket", *ticket as f64);
            o
        }
        FrameEvent::InkUnsaved {
            slide,
            code,
            message,
        } => {
            let o = Object::new();
            set(&o, "type", "ink-unsaved");
            set(&o, "slide", optional(slide.map(|i| i as f64)));
            set(&o, "code", *code);
            set(&o, "message", message.as_str());
            o
        }
        FrameEvent::Show { slide, step } => {
            let o = Object::new();
            set(&o, "type", "show");
            set(&o, "slide", *slide as f64);
            set(&o, "step", *step as f64);
            o
        }
        FrameEvent::ShowEnded(reason) => {
            let o = Object::new();
            set(&o, "type", "showEnded");
            set(&o, "reason", reason.name());
            o
        }
        FrameEvent::ShowClicked(click) => {
            let o = Object::new();
            set(&o, "type", "showClicked");
            set(&o, "action", click.action);
            set(&o, "key", optional(click.key.as_deref()));
            o
        }
        FrameEvent::ShowMenu { x, y } => {
            let o = Object::new();
            set(&o, "type", "showMenu");
            set(&o, "x", f64::from(*x));
            set(&o, "y", f64::from(*y));
            o
        }
        FrameEvent::Link(link) => {
            let o = Object::new();
            set(&o, "type", "link");
            set(&o, "kind", link.kind);
            set(&o, "target", link.target.as_str());
            if let Some(slide) = link.slide {
                set(&o, "slide", f64::from(slide));
            }
            o
        }
        FrameEvent::Media(media) => {
            let o = Object::new();
            set(&o, "type", "media");
            set(&o, "phase", media.phase);
            set(&o, "id", media.id.as_str());
            o
        }
        FrameEvent::EffectSelected {
            slide,
            index,
            shape,
        } => super::animations::selected_event(*slide, *index, shape.as_deref()),
        FrameEvent::EffectsEnded(reason) => super::animations::ended_event(*reason),
        FrameEvent::Fullscreen { on, refused } => {
            let o = Object::new();
            set(&o, "type", "fullscreen");
            set(&o, "on", *on);
            set(&o, "refused", *refused);
            o
        }
    };
    o.into()
}

/// The commands as the array `commands()` resolves to: `[{ id, group, enabled, keys }]`.
pub(super) fn commands(infos: &[CommandInfo]) -> JsValue {
    infos
        .iter()
        .map(|info| {
            let o = Object::new();
            set(&o, "id", info.id);
            set(&o, "group", info.group);
            set(&o, "enabled", info.enabled);
            set(&o, "keys", strings(info.keys.iter().map(String::as_str)));
            JsValue::from(o)
        })
        .collect::<Array>()
        .into()
}

/// The error a call is rejected with: an `Error` carrying `code`, which a host tests.
pub(super) fn error(code: &str, message: &str) -> JsValue {
    let error = Error::new(message);
    if let Err(e) = Reflect::set(&error, &JsValue::from_str("code"), &JsValue::from_str(code)) {
        web_sys::console::error_1(&e);
    }
    error.into()
}

/// The error a refused call is rejected with.
pub(super) fn call_error(error_of: &CallError) -> JsValue {
    let message = match error_of {
        CallError::UnknownCommand(id) => format!("no command {id}"),
        CallError::Disabled(id) => format!("{id} is not enabled now"),
        CallError::BadArguments { id, name } => format!("{id} needs the argument {name}"),
        CallError::Declined(id) => format!("{id} did nothing"),
        CallError::NoPrompt(_) => "no such question is asked".to_owned(),
    };
    error(error_of.code(), &message)
}

/// The arguments of a call from the object a host gave: numbers, strings and booleans by name;
/// anything else is left out.
pub(super) fn call_args(object: &JsValue) -> CallArgs {
    let mut args = CallArgs::none();
    let Some(object) = object.dyn_ref::<Object>() else {
        return args;
    };
    for key in Object::keys(object).iter() {
        let Some(name) = key.as_string() else {
            continue;
        };
        let Ok(value) = Reflect::get(object, &key) else {
            continue;
        };
        let value = match (value.as_f64(), value.as_string(), value.as_bool()) {
            (Some(n), _, _) => ArgValue::Number(n),
            (_, Some(s), _) => ArgValue::Text(s),
            (_, _, Some(b)) => ArgValue::Bool(b),
            _ => continue,
        };
        args = args.with(&name, value);
    }
    args
}

/// The egui events of a key the host hands over: `{ key, code?, shift?, ctrl?, alt?, meta? }`,
/// a press and a release, read as eframe reads a key of the browser (the key's name, else its
/// code; ⌘ or Ctrl as the command modifier).
pub(super) fn key_events(init: &JsValue) -> Result<Vec<egui::Event>, JsValue> {
    let text = |name: &str| {
        Reflect::get(init, &JsValue::from_str(name))
            .ok()
            .and_then(|v| v.as_string())
    };
    let flag = |name: &str| {
        Reflect::get(init, &JsValue::from_str(name))
            .ok()
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
    };
    let key = text("key")
        .and_then(|k| egui::Key::from_name(&k))
        .or_else(|| text("code").and_then(|c| egui::Key::from_name(&c)))
        .ok_or_else(|| error("bad-arguments", "a key has a known key name"))?;
    let modifiers = egui::Modifiers {
        alt: flag("alt"),
        ctrl: flag("ctrl"),
        shift: flag("shift"),
        mac_cmd: flag("meta"),
        command: flag("ctrl") || flag("meta"),
    };
    let event = |pressed| egui::Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers,
    };
    Ok(vec![event(true), event(false)])
}

/// The faces of the hosted index the array `index` describes (`createView`'s `options.hosted`,
/// `view.setHostedFonts`).
pub(super) fn hosted_faces(index: &JsValue) -> Result<Vec<HostedFace>, JsValue> {
    if !Array::is_array(index) {
        return Err(error("bad-arguments", "the hosted index is an array"));
    }
    Array::from(index)
        .iter()
        .enumerate()
        .map(|(at, entry)| {
            hosted_face(&entry)
                .map_err(|why| error("bad-arguments", &format!("hosted[{at}]: {why}")))
        })
        .collect()
}

/// The face the object `entry` describes: `{ families, bold, italic, url, faceIndex?, weight? }`.
fn hosted_face(entry: &JsValue) -> Result<HostedFace, String> {
    let field = |name: &str| {
        Reflect::get(entry, &JsValue::from_str(name))
            .ok()
            .filter(|v| !v.is_undefined() && !v.is_null())
    };
    let url = field("url")
        .and_then(|v| v.as_string())
        .filter(|u| !u.is_empty())
        .ok_or("an entry has a url")?;
    let families: Vec<String> = field("families")
        .filter(Array::is_array)
        .map(|v| {
            Array::from(&v)
                .iter()
                .filter_map(|n| n.as_string())
                .collect()
        })
        .filter(|names: &Vec<String>| !names.is_empty())
        .ok_or("an entry has families")?;
    let flag = |name: &str| field(name).and_then(|v| v.as_bool()).unwrap_or(false);
    let number = |name: &str| field(name).and_then(|v| v.as_f64());
    let face_index = number("faceIndex").map_or(0, |n| n.clamp(0.0, f64::from(u32::MAX)) as u32);
    let face = HostedFace::new(families, flag("bold"), flag("italic"), url, face_index);
    Ok(match number("weight") {
        Some(weight) => face.with_weight(weight.clamp(1.0, 1000.0) as u16),
        None => face,
    })
}

/// The names of the fonts fetched, as the array `fetchedFonts()` resolves to.
pub(super) fn names(names: &[String]) -> JsValue {
    strings(names.iter().map(String::as_str)).into()
}

/// The files of a folder the object `files` describes: each property a path below the folder
/// and its value the bytes (`Uint8Array`).
pub(super) fn folder(
    files: &JsValue,
) -> Result<std::collections::BTreeMap<String, Vec<u8>>, JsValue> {
    let Some(object) = files.dyn_ref::<Object>() else {
        return Err(error(
            "bad-arguments",
            "the files are an object of paths and bytes",
        ));
    };
    let mut out = std::collections::BTreeMap::new();
    for key in Object::keys(object).iter() {
        let Some(path) = key.as_string() else {
            continue;
        };
        let value = Reflect::get(object, &key)?;
        let bytes = value
            .dyn_into::<js_sys::Uint8Array>()
            .map_err(|_| error("bad-arguments", &format!("{path} is not a Uint8Array")))?;
        out.insert(path, bytes.to_vec());
    }
    Ok(out)
}

/// The diagnostics as the array `problems()` resolves to: `[{ slide, code, text }]`.
pub(super) fn problems(problems: &[Problem]) -> JsValue {
    problems
        .iter()
        .map(|p| {
            let o = Object::new();
            set(&o, "slide", optional(p.slide.map(|i| i as f64)));
            set(&o, "code", p.code);
            set(&o, "text", p.text.as_str());
            JsValue::from(o)
        })
        .collect::<Array>()
        .into()
}

/// The document properties as the object `properties()` resolves to, or `null` for none.
pub(super) fn properties(properties: Option<Properties>) -> JsValue {
    let Some(p) = properties else {
        return JsValue::NULL;
    };
    let o = Object::new();
    set(&o, "title", optional(p.title));
    set(&o, "subject", optional(p.subject));
    set(&o, "author", optional(p.author));
    set(&o, "keywords", optional(p.keywords));
    set(&o, "description", optional(p.description));
    set(&o, "lastModifiedBy", optional(p.last_modified_by));
    set(&o, "created", optional(p.created));
    set(&o, "modified", optional(p.modified));
    o.into()
}

/// The policy for online videos from `createView`'s `options.onlineVideo`: absent or `false` for
/// none, `true` for the built-in providers, or `{ origins: [host or origin, ...] }` for those
/// hosts and their subdomains.
pub(super) fn online_video(option: &JsValue) -> Result<OnlineVideo, JsValue> {
    if option.is_undefined() || option.is_null() || option.as_bool() == Some(false) {
        return Ok(OnlineVideo::Off);
    }
    if option.as_bool() == Some(true) {
        return Ok(OnlineVideo::providers());
    }
    let origins = Reflect::get(option, &JsValue::from_str("origins")).unwrap_or(JsValue::UNDEFINED);
    if !Array::is_array(&origins) {
        return Err(error(
            "bad-arguments",
            "onlineVideo is true or { origins: [hosts] }",
        ));
    }
    let hosts: Vec<String> = Array::from(&origins)
        .iter()
        .filter_map(|o| o.as_string())
        .collect();
    Ok(OnlineVideo::Origins(hosts))
}

/// The command and arguments `setInk(options)` is: `null` turns the ink off (`pen-off`); an
/// object names the tool (`tool`: `pen`, `highlighter`, `pencil`, `eraser` with `eraser`
/// `stroke`, `partial` or `segment`, or `lasso`) and the options of the call
/// (`color` as `#rrggbb` or `[r, g, b]`, `width`, `eraserSize`, `straightLine`, `shapes`,
/// `holdToStraighten`, `snapToText`, `touch`, `inkTarget`).
pub(super) fn ink_call(options: &JsValue) -> Result<(String, CallArgs), JsValue> {
    let bad = |what: &str| error("bad-arguments", what);
    if options.is_null() || options.is_undefined() {
        return Ok(("pen-off".to_owned(), CallArgs::none()));
    }
    let Some(object) = options.dyn_ref::<Object>() else {
        return Err(bad("setInk takes null or an object"));
    };
    let text = |name: &str| {
        Reflect::get(object, &JsValue::from_str(name))
            .ok()
            .and_then(|v| v.as_string())
    };
    let id = match text("tool").as_deref() {
        None | Some("pen") => "pen",
        Some("highlighter") => "highlighter",
        Some("pencil") => "pencil",
        Some("lasso") => "ink-select",
        Some("eraser") => match text("eraser").as_deref() {
            None | Some("stroke") => "eraser",
            Some("partial") => "part-eraser",
            Some("segment") => "segment-eraser",
            Some(_) => return Err(bad("eraser is stroke, partial or segment")),
        },
        Some(_) => return Err(bad("tool is pen, highlighter, pencil, eraser or lasso")),
    };
    let mut args = call_args(options);
    // The colour as `[r, g, b]` is the hex text the call carries.
    if let Ok(color) = Reflect::get(object, &JsValue::from_str("color"))
        && let Some(array) = color.dyn_ref::<Array>()
    {
        let byte = |i: u32| {
            array
                .get(i)
                .as_f64()
                .filter(|n| (0.0..=255.0).contains(n) && n.fract() == 0.0)
        };
        let (Some(r), Some(g), Some(b)) = (byte(0), byte(1), byte(2)) else {
            return Err(bad("color is #rrggbb or [r, g, b] of whole numbers to 255"));
        };
        args = args.with(
            "color",
            ArgValue::Text(format!("#{:02x}{:02x}{:02x}", r as u8, g as u8, b as u8)),
        );
    }
    Ok((id.to_owned(), args))
}

/// The strokes as the array `inkStrokes` resolves to.
pub(super) fn strokes(strokes: &[StrokeInfo]) -> JsValue {
    strokes.iter().map(stroke).collect::<Array>().into()
}

/// The strokes a host gives back: each `{ tool, color, width, points, pressure, at }` as `stroke`
/// makes it (`slide` is the call's).
pub(super) fn parse_strokes(slide: usize, value: &JsValue) -> Result<Vec<StrokeInfo>, JsValue> {
    let bad = |what: &str| error("bad-arguments", what);
    let Some(list) = value.dyn_ref::<Array>() else {
        return Err(bad("strokes is an array"));
    };
    let floats = |v: &JsValue| -> Option<Vec<f32>> {
        let array = v
            .dyn_ref::<js_sys::Float32Array>()
            .map(js_sys::Float32Array::to_vec);
        array.or_else(|| {
            v.dyn_ref::<Array>()?
                .iter()
                .map(|n| n.as_f64().map(|n| n as f32))
                .collect()
        })
    };
    let mut out = Vec::new();
    for item in list.iter() {
        let get = |name: &str| {
            Reflect::get(&item, &JsValue::from_str(name)).unwrap_or(JsValue::UNDEFINED)
        };
        let tool = match get("tool").as_string().as_deref() {
            Some("pen") => "pen",
            Some("pencil") => "pencil",
            Some("highlighter") => "highlighter",
            _ => return Err(bad("a stroke's tool is pen, pencil or highlighter")),
        };
        let width = match get("width").as_string().as_deref() {
            Some("thin") => "thin",
            Some("thick") => "thick",
            _ => "medium",
        };
        let rgb: Vec<f64> = get("color")
            .dyn_ref::<Array>()
            .map(|a| a.iter().filter_map(|n| n.as_f64()).collect())
            .unwrap_or_default();
        let [r, g, b] = rgb[..] else {
            return Err(bad("a stroke's color is [r, g, b]"));
        };
        let byte = |n: f64| (0.0..=255.0).contains(&n).then_some(n as u8);
        let (Some(r), Some(g), Some(b)) = (byte(r), byte(g), byte(b)) else {
            return Err(bad("a stroke's color is [r, g, b] to 255"));
        };
        let points = floats(&get("points")).ok_or_else(|| bad("a stroke's points are numbers"))?;
        let pressure = match get("pressure") {
            v if v.is_null() || v.is_undefined() => None,
            v => Some(floats(&v).ok_or_else(|| bad("a stroke's pressure is numbers"))?),
        };
        out.push(StrokeInfo {
            slide,
            tool,
            color: [r, g, b],
            width,
            points,
            pressure,
            at: get("at").as_f64(),
        });
    }
    Ok(out)
}
