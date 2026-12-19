//! WebSocket connection to the Helmdeck PC server, with auto-reconnect.
use helmdeck_shared::protocol::{ClientMsg, ServerMsg};
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use web_sys::{MessageEvent, WebSocket};

thread_local! {
    static SOCKET: RefCell<Option<WebSocket>> = const { RefCell::new(None) };
}

const TOKEN_KEY: &str = "helmdeck.token";

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

pub fn token() -> Option<String> {
    storage()?.get_item(TOKEN_KEY).ok()?.filter(|t| !t.is_empty())
}

pub fn set_token(t: Option<&str>) {
    if let Some(s) = storage() {
        let _ = match t {
            Some(t) => s.set_item(TOKEN_KEY, t),
            None => s.remove_item(TOKEN_KEY),
        };
    }
}

const PINS_KEY: &str = "helmdeck.pins";

/// Actions the user pinned to Home, stored on this phone only.
pub fn pins() -> Vec<String> {
    storage()
        .and_then(|s| s.get_item(PINS_KEY).ok().flatten())
        .and_then(|j| serde_json::from_str(&j).ok())
        .unwrap_or_default()
}

pub fn set_pins(pins: &[String]) {
    if let (Some(s), Ok(j)) = (storage(), serde_json::to_string(pins)) {
        let _ = s.set_item(PINS_KEY, &j);
    }
}

pub fn send(msg: &ClientMsg) {
    let Ok(text) = serde_json::to_string(msg) else { return };
    SOCKET.with(|s| {
        if let Some(ws) = s.borrow().as_ref()
            && ws.ready_state() == WebSocket::OPEN {
                let _ = ws.send_with_str(&text);
            }
    });
}

fn url() -> String {
    let loc = web_sys::window().unwrap().location();
    let host = loc.host().unwrap_or_default();
    let scheme = if loc.protocol().unwrap_or_default() == "https:" { "wss" } else { "ws" };
    format!("{scheme}://{host}/ws")
}

/// Connect and keep reconnecting. `on_msg` gets every server message,
/// `on_open_change` reports socket up/down.
pub fn connect(on_msg: Rc<dyn Fn(ServerMsg)>, on_open_change: Rc<dyn Fn(bool)>) {
    let Ok(ws) = WebSocket::new(&url()) else {
        schedule_reconnect(on_msg, on_open_change);
        return;
    };

    let m = on_msg.clone();
    let onmessage = Closure::<dyn FnMut(MessageEvent)>::new(move |e: MessageEvent| {
        if let Some(text) = e.data().as_string()
            && let Ok(msg) = serde_json::from_str::<ServerMsg>(&text) {
                m(msg);
            }
    });
    ws.set_onmessage(Some(onmessage.as_ref().unchecked_ref()));
    onmessage.forget();

    let o = on_open_change.clone();
    let onopen = Closure::<dyn FnMut()>::new(move || o(true));
    ws.set_onopen(Some(onopen.as_ref().unchecked_ref()));
    onopen.forget();

    let (m2, o2) = (on_msg.clone(), on_open_change.clone());
    let onclose = Closure::<dyn FnMut()>::new(move || {
        SOCKET.with(|s| *s.borrow_mut() = None);
        o2(false);
        schedule_reconnect(m2.clone(), o2.clone());
    });
    ws.set_onclose(Some(onclose.as_ref().unchecked_ref()));
    onclose.forget();

    SOCKET.with(|s| *s.borrow_mut() = Some(ws));
}

fn schedule_reconnect(on_msg: Rc<dyn Fn(ServerMsg)>, on_open_change: Rc<dyn Fn(bool)>) {
    let cb = Closure::once_into_js(move || connect(on_msg, on_open_change));
    let _ = web_sys::window()
        .unwrap()
        .set_timeout_with_callback_and_timeout_and_arguments_0(cb.unchecked_ref(), 2000);
}

/// Short buzz where supported (Android); silently skipped elsewhere (iOS).
pub fn buzz() {
    buzz_ms(15);
}

pub fn buzz_ms(ms: u32) {
    let Some(w) = web_sys::window() else { return };
    let nav = w.navigator();
    if js_sys::Reflect::has(&nav, &JsValue::from_str("vibrate")).unwrap_or(false) {
        let _ = nav.vibrate_with_duration(ms);
    }
}
