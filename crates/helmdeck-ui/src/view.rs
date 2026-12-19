//! Views: header, tabs, button grid, pairing and help overlays.
use crate::{ws, Page, Ui};
use helmdeck_shared::catalog::{catalog, find, home, ButtonDef, Item, Nudge, PowerSwitch, Tab, NUDGES, POWER};
use leptos::leptos_dom::helpers::{IntervalHandle, TimeoutHandle};
use std::time::Duration;
use helmdeck_shared::protocol::{ClientMsg, LinkStatus};
use helmdeck_shared::state::QtPhase;
use leptos::html;
use leptos::prelude::*;

const NOTICE: &str = "Helmdeck is unofficial and independent. It is neither endorsed nor supported by \
Roberts Space Industries or Cloud Imperium Games.";

pub fn root(ui: Ui) -> impl IntoView {
    view! {
        <div class="app">
            {header(ui)}
            {mission_strip(ui)}
            {tabs(ui)}
            <main class="grid-wrap">{grid(ui)}</main>
            <footer>{NOTICE}</footer>
            {move || ui.toast.get().map(|t| view! { <div class="toast">{t}</div> })}
            {move || ui.need_pair.get().then(|| pairing(ui))}
            {move || ui.help.get().then(|| help(ui))}
        </div>
    }
}

fn status_text(ui: Ui) -> (&'static str, &'static str) {
    if !ui.online.get() {
        return ("PC offline", "bad");
    }
    match ui.link.get() {
        None | Some(LinkStatus::Connecting) => ("Connecting…", "warn"),
        Some(LinkStatus::Connected) => ("Live", "ok"),
        Some(LinkStatus::ActionsDisabled) => ("Actions off", "warn"),
        Some(LinkStatus::GameNotReachable) => ("Game not reachable", "bad"),
        Some(LinkStatus::BadPassphrase) => ("Wrong passphrase", "bad"),
        Some(LinkStatus::TelemetryUnavailable) => ("Telemetry off", "bad"),
    }
}

fn pct(v: f32) -> String {
    format!("{:.0}%", (v * 100.0).clamp(0.0, 100.0))
}

fn header(ui: Ui) -> impl IntoView {
    let stat = move |label: &'static str, value: Signal<Option<String>>| {
        move || value.get().map(|v| view! { <span class="stat"><b>{label}</b>{v}</span> })
    };
    let s = ui.ship;
    view! {
        <header>
            <button
                class=move || format!("pill {}", status_text(ui).1)
                on:click=move |_| ui.help.update(|h| *h = !*h)
            >
                {move || status_text(ui).0}
            </button>
            <span class="ship">
                {move || {
                    let st = s.get();
                    if st.in_vehicle { st.ship_name } else { "On foot".to_string() }
                }}
            </span>
            {stat("SPD", Signal::derive(move || s.with(|s| s.in_vehicle.then(|| format!("{:.0} m/s", s.speed_ms))))) }
            {stat("ALT", Signal::derive(move || s.with(|s| s.altitude_m.map(|a| if a >= 10_000.0 { format!("{:.1} km", a / 1000.0) } else { format!("{a:.0} m") })))) }
            {stat("H₂", Signal::derive(move || s.with(|s| s.in_vehicle.then(|| pct(s.hydrogen)))))}
            {stat("QT", Signal::derive(move || s.with(|s| s.quantum_fuel.map(pct))))}
            {stat("HULL", Signal::derive(move || s.with(|s| s.hull.map(pct))))}
            {stat("SHD", Signal::derive(move || s.with(|s| s.shield_level.map(pct))))}
            {stat("QD", Signal::derive(move || s.with(|s| s.quantum.as_ref().and_then(|q| match q.phase {
                QtPhase::Aligning => Some(format!("spool {}", pct(q.spool))),
                QtPhase::Traveling => Some(match (q.eta_s, &q.destination) {
                    (Some(e), Some(d)) => format!("{d} {e:.0}s"),
                    (Some(e), None) => format!("{e:.0}s"),
                    _ => "travel".into(),
                }),
                QtPhase::Cooldown => Some("cooldown".into()),
                _ => None,
            }))))}
        </header>
    }
}

fn tabs(ui: Ui) -> impl IntoView {
    let tab_btn = move |page: Page, label: &'static str| {
        view! {
            <button
                class=move || if ui.page.get() == page { "tab active" } else { "tab" }
                on:click=move |_| ui.page.set(page)
            >
                {label}
            </button>
        }
    };
    view! {
        <nav class="tabs">
            {Tab::ALL.iter().map(|t| tab_btn(Page::Tab(*t), t.label())).collect_view()}
            {tab_btn(Page::All, "All")}
        </nav>
    }
}

fn available(ui: Ui, action: &str) -> bool {
    ui.actions.with(|a| a.iter().any(|x| x.action == action))
}

fn in_game(ui: Ui) -> bool {
    ui.online.get() && ui.link.get() == Some(LinkStatus::Connected)
}

/// Countdown text for a deadline, e.g. "41:12" or "2h 05m".
fn countdown(ends_at_ms: i64, now_ms: f64) -> String {
    let left = ((ends_at_ms as f64 - now_ms) / 1000.0).max(0.0) as i64;
    if left >= 3600 {
        format!("{}h {:02}m", left / 3600, (left % 3600) / 60)
    } else {
        format!("{}:{:02}", left / 60, left % 60)
    }
}

/// Always-visible mission line under the header, with one tap to mobiGlas.
fn mission_strip(ui: Ui) -> impl IntoView {
    // Only rebuild when the mission itself changes, not on every 20 Hz ship update.
    let mission = Memo::new(move |_| ui.ship.with(|s| s.mission.clone()));
    move || {
        if !in_game(ui) {
            return None;
        }
        let mission = mission.get();
        let glas = view! {
            <button class="glas" disabled=move || !available(ui, "mobiglas") on:click=move |_| ui.tap("mobiglas")>
                "mobiGlas"
            </button>
        };
        Some(match mission {
            None => view! {
                <div class="mission none">
                    <span class="m-main">"No mission tracked — pick one in mobiGlas Contracts"</span>
                    {glas}
                </div>
            }
            .into_any(),
            Some(m) => {
                let timer = m.ends_at_ms.map(|t| view! { <span class="m-time">{move || countdown(t, ui.now.get())}</span> });
                let progress = (m.total > 0).then(|| format!("{}/{}", m.done, m.total));
                // The game sometimes leaves a parameter blank ("Hostiles Remaining: "); drop the dangling colon.
                let objective = m
                    .objective
                    .as_deref()
                    .map(|o| o.trim_end_matches([':', ' ']).to_string())
                    .filter(|o| !o.is_empty())
                    .unwrap_or_else(|| m.title.clone());
                let (title, giver) = (m.title.clone(), m.giver.clone());
                view! {
                    <div class="mission" on:click=move |_| ui.mission_open.update(|o| *o = !*o)>
                        <span class="m-main">"▸ " {objective}</span>
                        {progress.map(|p| view! { <span class="m-prog">{p}</span> })}
                        {timer}
                        {glas}
                        {move || ui.mission_open.get().then(|| view! {
                            <div class="m-more">
                                <b>{title.clone()}</b>
                                {(!giver.is_empty()).then(|| view! { <span>" · " {giver.clone()}</span> })}
                            </div>
                        })}
                    </div>
                }
                .into_any()
            }
        })
    }
}

/// Press-and-hold to fire (dangerous actions) or to pin (everything else).
const PIN_MS: u64 = 550;
const DANGER_MS: u64 = 1200;

fn action_button(ui: Ui, action: String, label: String, b: Option<&'static ButtonDef>, hide_unavailable: bool) -> impl IntoView {
    let danger = b.is_some_and(|b| b.danger);
    let timer: StoredValue<Option<TimeoutHandle>> = StoredValue::new(None);
    let long_fired = StoredValue::new(false);
    let arming = RwSignal::new(false);
    let cancel = move || {
        if let Some(h) = timer.get_value() {
            h.clear();
        }
        timer.set_value(None);
        arming.set(false);
    };
    let a_down = action.clone();
    let on_down = move |_| {
        long_fired.set_value(false);
        let a = a_down.clone();
        if danger {
            arming.set(true);
        }
        let ms = if danger { DANGER_MS } else { PIN_MS };
        let h = set_timeout_with_handle(
            move || {
                long_fired.set_value(true);
                arming.set(false);
                timer.set_value(None);
                if danger { ui.tap(&a) } else { ui.toggle_pin(&a) }
            },
            Duration::from_millis(ms),
        )
        .ok();
        timer.set_value(h);
    };
    let a_click = action.clone();
    let on_click = move |_| {
        cancel();
        if long_fired.get_value() {
            long_fired.set_value(false);
        } else if danger {
            ui.show_toast("Press and hold to confirm".into());
        } else {
            ui.tap(&a_click);
        }
    };
    let a_avail = action.clone();
    let a_pin = action.clone();
    let class = move || {
        let lit = b.and_then(|b| b.indicator).and_then(|i| ui.ship.with(|s| i.lit(s)));
        let state = match (b.and_then(|b| b.indicator), lit) {
            (None, _) => "plain",
            (Some(_), Some(true)) => "lit",
            (Some(_), Some(false)) => "off",
            (Some(_), None) => "unk",
        };
        let pinned = if ui.pins.with(|p| p.contains(&a_pin)) { " pinned" } else { "" };
        let d = if danger { " danger" } else { "" };
        let arm = if arming.get() { " arming" } else { "" };
        format!("btn {state}{pinned}{d}{arm}")
    };
    let a_vis = action.clone();
    let hold_hint = b.and_then(|b| b.hold_ms).is_some();
    move || {
        let ok = available(ui, &a_vis);
        (ok || !hide_unavailable).then(|| {
            let a_avail = a_avail.clone();
            view! {
                <button
                    class=class.clone()
                    disabled=move || !available(ui, &a_avail)
                    on:pointerdown=on_down.clone()
                    on:pointerup=move |_| { if danger { cancel() } }
                    on:pointerleave=move |_| cancel()
                    on:pointercancel=move |_| cancel()
                    on:contextmenu=|e| e.prevent_default()
                    on:click=on_click.clone()
                >
                    <span class="led"></span>
                    <span class="label">{label.clone()}</span>
                    {danger.then(|| view! { <span class="hint">"hold"</span> })}
                    {hold_hint.then(|| view! { <span class="hint">"hold"</span> })}
                </button>
            }
        })
    }
}

fn catalog_button(ui: Ui, b: &'static ButtonDef, hide_unavailable: bool) -> impl IntoView {
    action_button(ui, b.action.to_string(), b.label.to_string(), Some(b), hide_unavailable)
}

/// Big on/off switches for the four power groups the game lets us set, plus read-only lights.
fn power_panel(ui: Ui) -> impl IntoView {
    let power = Memo::new(move |_| ui.ship.with(|s| s.power.clone()));
    let switch = move |p: &'static PowerSwitch| {
        let lit = move || ui.ship.with(|s| p.indicator.lit(s));
        let can = move || available(ui, p.on) || available(ui, p.off);
        view! {
            <button
                class=move || match lit() { Some(true) => "switch on", Some(false) => "switch off", None => "switch unk" }
                disabled=move || !can()
                on:click=move |_| {
                    let a = ui.ship.with(|s| p.action_for(s));
                    ui.tap(a);
                }
            >
                <span class="sw-label">{p.label}</span>
                <span class="sw-track"><span class="sw-knob"></span></span>
                <span class="sw-state">{move || match lit() { Some(true) => "ON", Some(false) => "OFF", None => "—" }}</span>
            </button>
        }
    };
    let lights = move || {
        power.get().map(|p| {
            let items = [
                ("Coolers", p.coolers),
                ("Life support", p.life_support),
                ("Gravity", p.gravity_generators),
                ("Sensors", p.sensors),
                ("Shield emitters", p.shield_emitters),
            ];
            view! {
                <div class="pw-lights">
                    {items
                        .into_iter()
                        .map(|(n, on)| view! { <span class=if on { "pl on" } else { "pl" }>{n}</span> })
                        .collect_view()}
                </div>
            }
        })
    };
    view! {
        <div class="power">
            <div class="switches">{POWER.iter().map(switch).collect_view()}</div>
            {lights}
        </div>
    }
}

/// Spring-back drag control: hold left/right of centre to step down/up, one step every
/// STEP_MS with a buzz; the end buttons send a single step.
const STEP_MS: f64 = 260.0;
const DEAD_PX: f64 = 18.0;

fn nudge_control(ui: Ui, n: &'static Nudge) -> impl IntoView {
    let start_x = StoredValue::new(None::<f64>);
    let offset = RwSignal::new(0.0f64);
    let last_sent = StoredValue::new(0.0f64);
    let ticker: StoredValue<Option<IntervalHandle>> = StoredValue::new(None);
    let step = move |up: bool| {
        last_sent.set_value(js_sys::Date::now());
        ws::buzz_ms(10);
        ws::send(&ClientMsg::Trigger { action: (if up { n.up } else { n.down }).to_string() });
    };
    let tick = move || {
        let o = offset.get_untracked();
        if o.abs() > DEAD_PX && js_sys::Date::now() - last_sent.get_value() >= STEP_MS {
            step(o > 0.0);
        }
    };
    let release = move || {
        start_x.set_value(None);
        offset.set(0.0);
        if let Some(h) = ticker.get_value() {
            h.clear();
        }
        ticker.set_value(None);
    };
    let usable = move || available(ui, n.up) || available(ui, n.down);
    view! {
        <div class=move || if usable() { "nudge" } else { "nudge disabled" }>
            <span class="n-label">{n.label}</span>
            <div class="n-row">
                <button class="n-end" disabled=move || !usable() on:click=move |_| step(false)>"−"</button>
                <div
                    class="n-track"
                    on:pointerdown=move |e: leptos::ev::PointerEvent| {
                        if !usable() { return; }
                        start_x.set_value(Some(e.client_x() as f64));
                        if let Some(h) = ticker.get_value() { h.clear(); }
                        ticker.set_value(set_interval_with_handle(tick, Duration::from_millis(50)).ok());
                    }
                    on:pointermove=move |e: leptos::ev::PointerEvent| {
                        if let Some(x0) = start_x.get_value() {
                            offset.set((e.client_x() as f64 - x0).clamp(-120.0, 120.0));
                        }
                    }
                    on:pointerup=move |_| release()
                    on:pointercancel=move |_| release()
                    on:pointerleave=move |_| release()
                >
                    <span class="n-hint">"◂ drag ▸"</span>
                    <span class="n-thumb" style=move || format!("transform: translateX({}px)", offset.get())></span>
                </div>
                <button class="n-end" disabled=move || !usable() on:click=move |_| step(true)>"+"</button>
            </div>
        </div>
    }
}

fn pretty(action: &str) -> String {
    action.trim_start_matches("v_").replace('_', " ")
}

fn pinned_button(ui: Ui, action: String) -> AnyView {
    match find(&action) {
        Some(b) => catalog_button(ui, b, true).into_any(),
        None => action_button(ui, action.clone(), pretty(&action), None, true).into_any(),
    }
}

fn home_page(ui: Ui) -> impl IntoView {
    // Sections depend on seat, mode and landing state; speed and altitude change many times a
    // second, and rebuilding on each would cut off a drag or long-press mid-gesture.
    let sections = Memo::new(move |_| ui.ship.with(home));
    move || {
        if !in_game(ui) || ui.actions.with(|a| a.is_empty()) {
            return view! { <p class="empty">"Waiting for the game… controls appear here once you're in."</p> }.into_any();
        }
        let pins = ui.pins.get();
        let pinned = (!pins.is_empty()).then(|| {
            view! {
                <h3 class="cat">"Pinned"</h3>
                <div class="grid">{pins.into_iter().map(|a| pinned_button(ui, a)).collect_view()}</div>
            }
        });
        let sections = sections.get();
        let body = sections
            .into_iter()
            .filter(|sec| {
                sec.items.iter().any(|i| match i {
                    Item::Button(b) => available(ui, b.action),
                    Item::Nudge(n) => available(ui, n.up) || available(ui, n.down),
                    Item::Power => POWER.iter().any(|p| available(ui, p.on) || available(ui, p.off)),
                })
            })
            .map(|sec| {
                let mut buttons = Vec::new();
                let mut wide = Vec::new();
                for item in sec.items {
                    match item {
                        Item::Button(b) => buttons.push(catalog_button(ui, b, true).into_any()),
                        Item::Nudge(n) => {
                            if available(ui, n.up) || available(ui, n.down) {
                                wide.push(nudge_control(ui, n).into_any())
                            }
                        }
                        Item::Power => wide.push(power_panel(ui).into_any()),
                    }
                }
                view! {
                    <h3 class="cat">{sec.title}</h3>
                    {wide}
                    {(!buttons.is_empty()).then(|| view! { <div class="grid">{buttons}</div> })}
                }
            })
            .collect_view();
        view! {
            {pinned}
            {body}
            <p class="tip">"Tip: press and hold any button to pin it here."</p>
        }
        .into_any()
    }
}

fn tab_page(ui: Ui, t: Tab) -> impl IntoView {
    let nudges: Vec<_> = NUDGES.iter().filter(|n| n.tab == t).map(|n| nudge_control(ui, n)).collect();
    view! {
        {(t == Tab::Power).then(|| power_panel(ui))}
        {nudges}
        <div class="grid">
            {catalog().iter().filter(|b| b.tab == t).map(|b| catalog_button(ui, b, false)).collect_view()}
        </div>
    }
}

fn all_page(ui: Ui) -> AnyView {
    let mut list = ui.actions.get();
    list.sort_by(|a, b| (a.category.as_str(), a.action.as_str()).cmp(&(b.category.as_str(), b.action.as_str())));
    if list.is_empty() {
        return view! { <p class="empty">"No actions reported by the game yet."</p> }.into_any();
    }
    let mut cats: Vec<String> = list.iter().map(|a| a.category.clone()).collect();
    cats.dedup();
    cats.into_iter()
        .map(|cat| {
            let items: Vec<_> = list.iter().filter(|a| a.category == cat).cloned().collect();
            view! {
                <h3 class="cat">{if cat.is_empty() { "Other".to_string() } else { cat.clone() }}</h3>
                <div class="grid">
                    {items
                        .into_iter()
                        .map(|a| match find(&a.action) {
                            Some(b) => catalog_button(ui, b, false).into_any(),
                            None => action_button(ui, a.action.clone(), pretty(&a.action), None, false).into_any(),
                        })
                        .collect_view()}
                </div>
            }
        })
        .collect_view()
        .into_any()
}

fn grid(ui: Ui) -> impl IntoView {
    move || match ui.page.get() {
        Page::Tab(Tab::Home) => home_page(ui).into_any(),
        Page::Tab(t) => tab_page(ui, t).into_any(),
        Page::All => all_page(ui),
    }
}

fn pairing(ui: Ui) -> impl IntoView {
    let input: NodeRef<html::Input> = NodeRef::new();
    let submit = move || {
        if let Some(el) = input.get() {
            let code: String = el.value().chars().filter(|c| c.is_ascii_digit()).collect();
            if code.len() == 6 {
                ui.pair_submitted.set(true);
                ws::send(&ClientMsg::Pair { code });
                el.set_value("");
            } else {
                ui.show_toast("Enter the 6-digit code".into());
            }
        }
    };
    view! {
        <div class="overlay">
            <div class="card">
                <h2>"Pair this device"</h2>
                <p>"Enter the 6-digit code shown in the Helmdeck window on your PC."</p>
                <input
                    node_ref=input
                    type="text"
                    inputmode="numeric"
                    maxlength="6"
                    autocomplete="one-time-code"
                    placeholder="000000"
                    on:keydown=move |e| if e.key() == "Enter" { submit() }
                />
                <button class="primary" on:click=move |_| submit()>"Pair"</button>
            </div>
        </div>
    }
}

fn help(ui: Ui) -> impl IntoView {
    view! {
        <div class="overlay" on:click=move |_| ui.help.set(false)>
            <div class="card help" on:click=|e| e.stop_propagation()>
                {move || (ui.online.get() && ui.link.get() == Some(LinkStatus::GameNotReachable)).then(|| view! {
                    <p class="alert">
                        "Helmdeck can't reach the game. Is Star Citizen running, and does "
                        <code>"user.cfg"</code>
                        " contain the two telemetry lines below? The game only reads "
                        <code>"user.cfg"</code>
                        " at startup, so restart it after editing."
                    </p>
                })}
                <h2>"Setup"</h2>
                <ol>
                    <li>"In your Star Citizen install folder, add to " <code>"user.cfg"</code> ":"
                        <pre>"server.game.telemetry.enabled = 1\nserver.game.telemetry.trigger.actions.enabled = 1"</pre>
                    </li>
                    <li>"In game: Options > Comms, FOIP, VR & Head Tracking > copy the Game Telemetry Passphrase."</li>
                    <li>"Paste it into the Helmdeck window on your PC. If you make a new passphrase in game, the window asks for it again."</li>
                    <li>"If Windows Firewall asks, allow Helmdeck on private networks."</li>
                </ol>
                <p class="small">
                    "Buttons light from real game state. Greyed-out buttons aren't available in your current seat. "
                    "The All tab lists every action the game currently allows."
                </p>
                <p class="small">"Telemetry stays on your PC and phone; nothing is sent to the internet."</p>
                <p class="small">{NOTICE}</p>
                <button class="primary" on:click=move |_| ui.help.set(false)>"Close"</button>
            </div>
        </div>
    }
}
