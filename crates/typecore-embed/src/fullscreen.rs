//! The browser's full screen and screen wake lock, which a product's own view asks for.
//!
//! The browser lets a page go into full screen only from a person's action, so the call is made
//! at once from the host's own call, not from a frame a moment later. A refusal is an answer, not
//! an error: the view runs in the element at its size.

use std::cell::RefCell;
use std::rc::Rc;

use js_sys::{Function, Promise, Reflect};
use wasm_bindgen::JsCast as _;
use wasm_bindgen::prelude::JsValue;
use wasm_bindgen_futures::JsFuture;

use super::calls::Shared;
use super::frame::EmbedProduct;

/// Asks the browser to take `element` (the page's root when none) into full screen, at once, in
/// the call that runs inside the person's action. `Err` when the element has no full screen;
/// otherwise the Promise the browser answers with, if it gives one.
pub fn request(element: Option<&web_sys::HtmlElement>) -> Result<Option<Promise>, JsValue> {
    let element: JsValue = match element {
        Some(element) => element.clone().into(),
        None => web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.document_element())
            .map(Into::into)
            .ok_or_else(|| JsValue::from_str("no page"))?,
    };
    let request = ["requestFullscreen", "webkitRequestFullscreen"]
        .iter()
        .find_map(|name| {
            Reflect::get(&element, &JsValue::from_str(name))
                .ok()
                .and_then(|f| f.dyn_into::<Function>().ok())
        })
        .ok_or_else(|| JsValue::from_str("the element has no full screen"))?;
    let asked = request.call0(&element)?;
    Ok(asked.dyn_into::<Promise>().ok())
}

/// Waits for the browser's answer to a request.
pub async fn answer(asked: Option<Promise>) -> Result<(), JsValue> {
    if let Some(asked) = asked {
        JsFuture::from(asked).await?;
    }
    Ok(())
}

/// Leaves the browser's full screen, if the page is in it.
pub fn exit() {
    let Some(document) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    if document.fullscreen_element().is_some() {
        document.exit_fullscreen();
    }
}

/// Asks for the screen wake lock (`on`) or lets it go; whether the lock is held after.
pub async fn wake<P: EmbedProduct>(shared: &Rc<RefCell<Shared<P>>>, on: bool) -> bool {
    shared.borrow_mut().wake_wanted = on;
    if !on {
        let held = shared.borrow_mut().wake_lock.take();
        if let Some(held) = held {
            release(&held).await;
        }
        return false;
    }
    // A lock the browser released itself (the page was hidden) is asked for again.
    let held = shared.borrow().wake_lock.clone();
    if let Some(held) = held {
        let released = Reflect::get(&held, &JsValue::from_str("released"))
            .ok()
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        if !released {
            return true;
        }
        shared.borrow_mut().wake_lock = None;
    }
    let Some(window) = web_sys::window() else {
        return false;
    };
    let Ok(lock) = Reflect::get(window.navigator().as_ref(), &JsValue::from_str("wakeLock")) else {
        return false;
    };
    if lock.is_undefined() {
        return false;
    }
    let Some(request) = Reflect::get(&lock, &JsValue::from_str("request"))
        .ok()
        .and_then(|f| f.dyn_into::<Function>().ok())
    else {
        return false;
    };
    let Ok(asked) = request.call1(&lock, &JsValue::from_str("screen")) else {
        return false;
    };
    let Ok(asked) = asked.dyn_into::<Promise>() else {
        return false;
    };
    match JsFuture::from(asked).await {
        Ok(sentinel) => {
            // Asked for again meanwhile, or let go of before the browser answered.
            if !shared.borrow().wake_wanted {
                release(&sentinel).await;
                return false;
            }
            shared.borrow_mut().wake_lock = Some(sentinel);
            true
        }
        Err(_) => false,
    }
}

async fn release(sentinel: &JsValue) {
    let Some(release) = Reflect::get(sentinel, &JsValue::from_str("release"))
        .ok()
        .and_then(|f| f.dyn_into::<Function>().ok())
    else {
        return;
    };
    if let Ok(done) = release.call0(sentinel)
        && let Ok(done) = done.dyn_into::<Promise>()
        && let Err(e) = JsFuture::from(done).await
    {
        web_sys::console::warn_1(&e);
    }
}
