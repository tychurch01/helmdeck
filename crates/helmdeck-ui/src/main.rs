//! Helmdeck phone UI (Leptos, client-side rendered to WASM).
mod view;
mod ws;

use helmdeck_shared::catalog::{Tab, NUDGES};
use helmdeck_shared::protocol::{ActionInfo, ClientMsg, LinkStatus, ServerMsg, TriggerOutcome};
use helmdeck_shared::state::ShipState;
use leptos::prelude::*;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Tab(Tab),
    All,
}

/// Everything the views read, as copyable signals.
#[derive(Clone, Copy)]
pub struct Ui {
    pub online: RwSignal<bool>,
    pub link: RwSignal<Option<LinkStatus>>,
    pub actions: RwSignal<Vec<ActionInfo>>,
    pub ship: RwSignal<ShipState>,
    pub need_pair: RwSignal<bool>,
    pub pair_submitted: RwSignal<bool>,
    pub toast: RwSignal<Option<String>>,
    pub page: RwSignal<Page>,
    pub help: RwSignal<bool>,
    /// Actions pinned to Home (stored on the phone).
    pub pins: RwSignal<Vec<String>>,
    /// Wall clock in ms, ticking once a second, for mission countdowns.
    pub now: RwSignal<f64>,
    pub mission_open: RwSignal<bool>,
}

impl Ui {
    pub fn show_toast(&self, text: String) {
        self.toast.set(Some(text.clone()));
        let toast = self.toast;
        set_timeout(
            move || {
                if toast.get_untracked().as_deref() == Some(text.as_str()) {
                    toast.set(None);
                }
            },
            Duration::from_millis(2200),
        );
    }

    /// Pin or unpin an action on Home.
    pub fn toggle_pin(&self, action: &str) {
        let mut pins = self.pins.get_untracked();
        if let Some(i) = pins.iter().position(|p| p == action) {
            pins.remove(i);
            self.show_toast("Unpinned from Home".into());
        } else {
            pins.push(action.to_string());
            self.show_toast("Pinned to Home".into());
        }
        ws::set_pins(&pins);
        ws::buzz_ms(40);
        self.pins.set(pins);
    }

    pub fn tap(&self, action: &str) {
        ws::buzz();
        ws::send(&ClientMsg::Trigger { action: action.to_string() });
    }
}

fn describe(outcome: TriggerOutcome) -> &'static str {
    match outcome {
        TriggerOutcome::Ok => "OK",
        TriggerOutcome::UnknownAction => "Not available right now",
        TriggerOutcome::MapInactive => "Not available in this seat",
        TriggerOutcome::RateLimited => "Too fast — tap again",
        TriggerOutcome::Failed => "Game reported a failure",
        TriggerOutcome::HoldNotAllowed => "Can't hold this action",
        TriggerOutcome::Filtered => "Blocked by game (menu/cutscene)",
        TriggerOutcome::NotConnected => "Game not connected",
        TriggerOutcome::NotPaired => "Pair this phone first",
    }
}

fn main() {
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(App);
}

#[component]
fn App() -> impl IntoView {
    let ui = Ui {
        online: RwSignal::new(false),
        link: RwSignal::new(None),
        actions: RwSignal::new(Vec::new()),
        ship: RwSignal::new(ShipState::default()),
        need_pair: RwSignal::new(false),
        pair_submitted: RwSignal::new(false),
        toast: RwSignal::new(None),
        page: RwSignal::new(Page::Tab(Tab::Home)),
        help: RwSignal::new(false),
        pins: RwSignal::new(ws::pins()),
        now: RwSignal::new(js_sys::Date::now()),
        mission_open: RwSignal::new(false),
    };
    set_interval(move || ui.now.set(js_sys::Date::now()), Duration::from_secs(1));

    // Per-connection: whether we already offered our stored token.
    let auth_tried = Rc::new(Cell::new(false));

    let tried = auth_tried.clone();
    let on_msg: Rc<dyn Fn(ServerMsg)> = Rc::new(move |msg| match msg {
        ServerMsg::NeedPairing => {
            if !tried.get()
                && let Some(token) = ws::token() {
                    tried.set(true);
                    ws::send(&ClientMsg::Auth { token });
                    return;
                }
            ws::set_token(None);
            if ui.pair_submitted.get_untracked() {
                ui.pair_submitted.set(false);
                ui.show_toast("Wrong code".into());
            }
            ui.need_pair.set(true);
        }
        ServerMsg::Paired { token } => {
            ws::set_token(Some(&token));
            ui.pair_submitted.set(false);
            ui.need_pair.set(false);
        }
        ServerMsg::Link { status } => {
            ui.need_pair.set(false);
            ui.link.set(Some(status));
        }
        ServerMsg::Actions { list } => ui.actions.set(list),
        ServerMsg::State { state } => ui.ship.set(*state),
        ServerMsg::Result { action, outcome } => {
            // Drag controls repeat on purpose; a skipped step there isn't worth a warning.
            let nudge = NUDGES.iter().any(|n| n.up == action || n.down == action);
            if outcome != TriggerOutcome::Ok && !(nudge && outcome == TriggerOutcome::RateLimited) {
                ui.show_toast(describe(outcome).into());
            }
        }
    });

    let on_open: Rc<dyn Fn(bool)> = Rc::new(move |open| {
        auth_tried.set(false);
        ui.online.set(open);
        if !open {
            // Nothing on screen may claim to be live while the PC is unreachable.
            ui.link.set(None);
            ui.ship.set(ShipState::default());
            ui.actions.set(Vec::new());
        }
    });

    ws::connect(on_msg, on_open);
    view::root(ui)
}
