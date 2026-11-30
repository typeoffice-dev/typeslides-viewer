//! The values of the frameless viewer as JavaScript objects, and the call arguments back.

use js_sys::{Array, Object, Reflect};
use slideglance_viewer::frameless::{
    ArgValue, CallArgs, CallError, CommandInfo, FindState, FrameEvent, FrameState, InkState,
    PresenterData, Problem, Prompt, Properties, ShowState, StrokeInfo,
};
use wasm_bindgen::JsCast as _;
use wasm_bindgen::prelude::JsValue;

use crate::protocol::convert::{error, optional, set_property, strings};

/// What `goTo(n, { drawn: true })` and `prepare(n)` resolve with: `{ slide }`.
pub(super) fn drawn_slide(slide: usize) -> JsValue {
    let o = Object::new();
    set_property(&o, "slide", slide as f64);
    o.into()
}

/// What `built()` resolves with, and the `deck-ready` event holds: the slides of the deck.
pub(super) fn built(slides: usize) -> JsValue {
    let o = Object::new();
    set_property(&o, "slides", slides as f64);
    o.into()
}

/// The state as the object a host reads: `{ slides, hidden, slide, mode, zoom, selection, find,
/// show, showHidden, drawing, problems, ink, dirty, canUndo, canRedo, building, animationTags,
/// effectsPlaying }`.
pub(super) fn state(state: &FrameState) -> JsValue {
    let o = Object::new();
    set_property(&o, "slides", state.slides as f64);
    let hidden: Array = state
        .hidden
        .iter()
        .map(|&i| JsValue::from_f64(i as f64))
        .collect();
    set_property(&o, "hidden", hidden);
    set_property(&o, "slide", state.slide as f64);
    set_property(&o, "mode", state.mode.name());
    let zoom = Object::new();
    set_property(&zoom, "fit", state.zoom.fit);
    set_property(&zoom, "scale", optional(state.zoom.scale.map(f64::from)));
    set_property(&zoom, "min", f64::from(state.zoom.min));
    set_property(&zoom, "max", f64::from(state.zoom.max));
    set_property(&o, "zoom", zoom);
    set_property(&o, "selection", optional(state.selection.as_deref()));
    set_property(&o, "find", find(state.find.as_ref()));
    set_property(&o, "show", show(state.show.as_ref()));
    set_property(&o, "showHidden", state.show_hidden);
    set_property(&o, "drawing", state.drawing);
    set_property(&o, "problems", state.problems as f64);
    set_property(&o, "ink", ink(state.ink.as_ref()));
    set_property(&o, "dirty", state.dirty);
    set_property(&o, "canUndo", state.can_undo);
    set_property(&o, "canRedo", state.can_redo);
    set_property(&o, "building", state.building);
    set_property(&o, "animationTags", state.animation_tags);
    set_property(&o, "effectsPlaying", state.effects_playing);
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
    set_property(&o, "tool", ink.tool);
    set_property(&o, "color", color(ink.color));
    set_property(&o, "width", ink.width);
    set_property(&o, "straightLine", ink.straight_line);
    set_property(&o, "shapes", ink.shapes);
    set_property(&o, "target", ink.target.name());
    set_property(&o, "selection", ink.selection as f64);
    o.into()
}

/// A stroke as `{ slide, tool, color, width, points, pressure, at }`: `points` a `Float32Array`
/// of x and y in slide pixels, `pressure` one of the same length halved or `null`.
pub(super) fn stroke(stroke: &StrokeInfo) -> JsValue {
    let o = Object::new();
    set_property(&o, "slide", stroke.slide as f64);
    set_property(&o, "tool", stroke.tool);
    set_property(&o, "color", color(stroke.color));
    set_property(&o, "width", stroke.width);
    set_property(
        &o,
        "points",
        js_sys::Float32Array::from(stroke.points.as_slice()),
    );
    set_property(
        &o,
        "pressure",
        stroke
            .pressure
            .as_deref()
            .map_or(JsValue::NULL, |p| js_sys::Float32Array::from(p).into()),
    );
    set_property(&o, "at", optional(stroke.at));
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
    set_property(&s, "slide", optional(show.slide.map(|i| i as f64)));
    set_property(&s, "step", show.step as f64);
    set_property(&s, "steps", show.steps as f64);
    set_property(&s, "transition", show.transition);
    set_property(
        &s,
        "screen",
        optional(show.screen.map(|screen| screen.name())),
    );
    set_property(&s, "tool", show.tool);
    set_property(&s, "grid", show.grid);
    set_property(&s, "zoomed", show.zoomed);
    set_property(
        &s,
        "digits",
        optional((!show.digits.is_empty()).then_some(show.digits.as_str())),
    );
    set_property(&s, "idle", show.idle);
    let media: Array = show
        .media
        .iter()
        .map(|m| {
            let o = Object::new();
            set_property(&o, "id", m.id.as_str());
            set_property(&o, "kind", m.kind);
            set_property(&o, "paused", m.paused);
            set_property(&o, "muted", m.muted);
            JsValue::from(o)
        })
        .collect();
    set_property(&s, "media", media);
    s.into()
}

/// What a presenter's pane reads: `{ slide, step, steps, next, notes, elapsedMs, slideMs }`,
/// `next` being `{ slide, step }` or `null`.
pub(super) fn presenter(data: Option<&PresenterData>) -> JsValue {
    let Some(data) = data else {
        return JsValue::NULL;
    };
    let o = Object::new();
    set_property(&o, "slide", optional(data.slide.map(|i| i as f64)));
    set_property(&o, "step", data.step as f64);
    set_property(&o, "steps", data.steps as f64);
    let next = match data.next {
        Some((slide, step)) => {
            let n = Object::new();
            set_property(&n, "slide", slide as f64);
            set_property(&n, "step", step as f64);
            n.into()
        }
        None => JsValue::NULL,
    };
    set_property(&o, "next", next);
    set_property(&o, "notes", strings(data.notes.iter().map(String::as_str)));
    set_property(&o, "elapsedMs", data.elapsed_ms as f64);
    set_property(&o, "slideMs", data.slide_ms as f64);
    o.into()
}

/// The find as `{ query, count, index }`, or `null` for none.
pub(super) fn find(find: Option<&FindState>) -> JsValue {
    match find {
        Some(find) => {
            let f = Object::new();
            set_property(&f, "query", find.query.as_str());
            set_property(&f, "count", find.count as f64);
            set_property(&f, "index", optional(find.index.map(|i| i as f64)));
            f.into()
        }
        None => JsValue::NULL,
    }
}

fn prompt(prompt: &Prompt) -> Object {
    let o = Object::new();
    set_property(&o, "type", "prompt");
    set_property(&o, "kind", prompt.kind.name());
    set_property(&o, "file", optional(prompt.file.as_deref()));
    if let Some(attempt) = prompt.attempt {
        set_property(&o, "attempt", f64::from(attempt));
    }
    if let Some(reason) = prompt.reason {
        set_property(&o, "reason", reason.code());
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
            set_property(&o, "type", "state");
            set_property(&o, "changed", strings(changed.iter().copied()));
            set_property(&o, "state", state(now));
            o
        }
        FrameEvent::Prompt(asked) => prompt(asked),
        FrameEvent::Refused(refused) => {
            let o = Object::new();
            set_property(&o, "type", "refused");
            set_property(&o, "code", refused.code);
            set_property(&o, "name", optional(refused.name.as_deref()));
            o
        }
        FrameEvent::Opened { slides } => {
            let o = Object::new();
            set_property(&o, "type", "opened");
            set_property(&o, "slides", *slides as f64);
            o
        }
        FrameEvent::SlideDrawn(at) => {
            let o = Object::new();
            set_property(&o, "type", "slideDrawn");
            set_property(&o, "mode", if at.show { "show" } else { "normal" });
            set_property(&o, "slide", at.slide as f64);
            set_property(&o, "step", optional(at.step.map(|step| step as f64)));
            o
        }
        FrameEvent::DeckReady { slides } => {
            let o = Object::new();
            set_property(&o, "type", "deck-ready");
            set_property(&o, "slides", *slides as f64);
            o
        }
        FrameEvent::Deck(changes) => {
            let o = Object::new();
            set_property(&o, "type", "deck");
            set_property(&o, "all", changes.all);
            let slides: Array = changes
                .slides
                .iter()
                .map(|&i| JsValue::from_f64(i as f64))
                .collect();
            set_property(&o, "changed", slides);
            o
        }
        FrameEvent::OpenRequest => {
            let o = Object::new();
            set_property(&o, "type", "open-request");
            o
        }
        FrameEvent::Ink(done) => {
            let o = Object::from(stroke(done));
            set_property(&o, "type", "ink");
            o
        }
        FrameEvent::InkSaved {
            slide,
            saved,
            ticket,
        } => {
            let o = Object::new();
            set_property(&o, "type", "ink-saved");
            set_property(&o, "slide", optional(slide.map(|i| i as f64)));
            set_property(&o, "saved", *saved);
            set_property(&o, "ticket", *ticket as f64);
            o
        }
        FrameEvent::InkUnsaved {
            slide,
            code,
            message,
        } => {
            let o = Object::new();
            set_property(&o, "type", "ink-unsaved");
            set_property(&o, "slide", optional(slide.map(|i| i as f64)));
            set_property(&o, "code", *code);
            set_property(&o, "message", message.as_str());
            o
        }
        FrameEvent::Show { slide, step } => {
            let o = Object::new();
            set_property(&o, "type", "show");
            set_property(&o, "slide", *slide as f64);
            set_property(&o, "step", *step as f64);
            o
        }
        FrameEvent::ShowEnded(reason) => {
            let o = Object::new();
            set_property(&o, "type", "showEnded");
            set_property(&o, "reason", reason.name());
            o
        }
        FrameEvent::ShowClicked(click) => {
            let o = Object::new();
            set_property(&o, "type", "showClicked");
            set_property(&o, "action", click.action);
            set_property(&o, "key", optional(click.key.as_deref()));
            o
        }
        FrameEvent::ShowMenu { x, y } => {
            let o = Object::new();
            set_property(&o, "type", "showMenu");
            set_property(&o, "x", f64::from(*x));
            set_property(&o, "y", f64::from(*y));
            o
        }
        FrameEvent::Link(link) => {
            let o = Object::new();
            set_property(&o, "type", "link");
            set_property(&o, "kind", link.kind);
            set_property(&o, "target", link.target.as_str());
            if let Some(slide) = link.slide {
                set_property(&o, "slide", f64::from(slide));
            }
            o
        }
        FrameEvent::Media(media) => {
            let o = Object::new();
            set_property(&o, "type", "media");
            set_property(&o, "phase", media.phase);
            set_property(&o, "id", media.id.as_str());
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
            set_property(&o, "type", "fullscreen");
            set_property(&o, "on", *on);
            set_property(&o, "refused", *refused);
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
            set_property(&o, "id", info.id);
            set_property(&o, "group", info.group);
            set_property(&o, "enabled", info.enabled);
            set_property(&o, "keys", strings(info.keys.iter().map(String::as_str)));
            JsValue::from(o)
        })
        .collect::<Array>()
        .into()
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

/// The diagnostics as the array `problems()` resolves to: `[{ slide, code, text }]`.
pub(super) fn problems(problems: &[Problem]) -> JsValue {
    problems
        .iter()
        .map(|p| {
            let o = Object::new();
            set_property(&o, "slide", optional(p.slide.map(|i| i as f64)));
            set_property(&o, "code", p.code);
            set_property(&o, "text", p.text.as_str());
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
    set_property(&o, "title", optional(p.title));
    set_property(&o, "subject", optional(p.subject));
    set_property(&o, "author", optional(p.author));
    set_property(&o, "keywords", optional(p.keywords));
    set_property(&o, "description", optional(p.description));
    set_property(&o, "lastModifiedBy", optional(p.last_modified_by));
    set_property(&o, "created", optional(p.created));
    set_property(&o, "modified", optional(p.modified));
    o.into()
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
