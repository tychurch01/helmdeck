//! Views: header, tabs, button grid, pairing and help overlays.
use crate::{ws, Page, Ui};
use helmdeck_shared::catalog::{catalog, ButtonDef, Tab};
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

fn available(ui: Ui, action: &'static str) -> bool {
    ui.actions.with(|a| a.iter().any(|x| x.action == action))
}

fn catalog_button(ui: Ui, b: &'static ButtonDef) -> impl IntoView {
    let class = move || {
        let lit = b.indicator.and_then(|i| ui.ship.with(|s| i.lit(s)));
        let state = match (b.indicator, lit) {
            (None, _) => "plain",
            (Some(_), Some(true)) => "lit",
            (Some(_), Some(false)) => "off",
            (Some(_), None) => "unk",
        };
        format!("btn {state}")
    };
    view! {
        <button class=class disabled=move || !available(ui, b.action) on:click=move |_| ui.tap(b.action)>
            <span class="led"></span>
            <span class="label">{b.label}</span>
            {b.hold_ms.map(|_| view! { <span class="hint">"hold"</span> })}
        </button>
    }
}

fn pretty(action: &str) -> String {
    action.trim_start_matches("v_").replace('_', " ")
}

fn grid(ui: Ui) -> impl IntoView {
    move || match ui.page.get() {
        Page::Tab(t) => view! {
            <div class="grid">
                {catalog().iter().filter(|b| b.tab == t).map(|b| catalog_button(ui, b)).collect_view()}
            </div>
        }
        .into_any(),
        Page::All => {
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
                                .map(|a| {
                                    let name = a.action.clone();
                                    view! {
                                        <button class="btn plain" on:click=move |_| ui.tap(&name)>
                                            <span class="label">{pretty(&a.action)}</span>
                                            {a.holdable.then(|| view! { <span class="hint">"holdable"</span> })}
                                        </button>
                                    }
                                })
                                .collect_view()}
                        </div>
                    }
                })
                .collect_view()
                .into_any()
        }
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
