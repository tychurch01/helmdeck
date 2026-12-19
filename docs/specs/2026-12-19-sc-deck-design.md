# Helmdeck — phone control panel for Star Citizen (design)

Working name "Helmdeck" (licence requires our own name; "SC Deck"/"StarDeck" are taken).
Independent fan project, not affiliated with or endorsed by RSI/CIG.

## Intent
A GameGlass-style touch panel: open a page on a phone/tablet, tap buttons, the ship
does that thing, and the panel shows the ship's real state. Cockpit feel; takes rarely
used binds off the keyboard. Nothing to install on the phone.

## Goals
- One Windows `.exe` on the gaming PC; run it before playing.
- Phone opens it in a browser over home Wi-Fi (QR code + visible address).
- Uses Star Citizen's **official telemetry service** only (decision: telemetry only):
  live state for lights/gauges, actions via `TriggerGameAction`. No keystrokes.
- Ready-made panels (curated default layout).
- Pure Rust end to end, including the build (no `protoc`).

## Non-goals (v1)
- Keystroke injection / fallback; layout editing; remote/internet play; native apps;
  accounts; voice; HOTAS/axis.

## Anti-goals
- Anything that triggers an action without a deliberate tap (licence s.4: display
  updates must never trigger actions; no automation/macros).
- Telemetry or the passphrase leaving the player's own devices; passphrase reaching
  the phone or public code.
- Others on the LAN driving the ship.

## Constraints (from CIG SDK, tag sc-5.0.0)
- Game hosts gRPC (HTTP/2, plaintext) at `127.0.0.1:2942` by default
  (`grpc.client.server.port`). Package `sc.game.telemetry.v1`,
  service `GameTelemetryService`:
  - `TelemetryStream` → server stream of full `TelemetryStreamResponse` frames, ~20 Hz.
  - `ListTriggerableActions` → `{action_name, category, holdable}` (runtime list).
  - `TriggerGameAction{action_name, hold_ms?}` → status
    (OK, UNKNOWN_ACTION, MAP_INACTIVE, RATE_LIMITED, FAILED, HOLD_NOT_ALLOWED, FILTERED).
- Auth: metadata `authorization: Bearer <passphrase>`; player copies passphrase from
  Options > Comms, FOIP, VR & Head Tracking.
- Player must set in `user.cfg`: `server.game.telemetry.enabled = 1`,
  `server.game.telemetry.trigger.actions.enabled = 1`.
- Same action within 200 ms → RATE_LIMITED. Hold = one call with `hold_ms` (≤10 s,
  holdable actions only); no separate down/up.
- SDK crates are git-only and their build needs the `protoc` binary → we vendor the
  `.proto` files (with LICENSE/notices, as the terms allow) and compile them with
  **`protox`** (pure-Rust protobuf compiler) + `tonic-prost-build`.
- Licence (Star Citizen Developer Terms): free, non-commercial, own name/branding,
  "independent / not endorsed" notice, no CIG art/logos, explain what the tool does,
  18+, privacy/support contact, keep data on device, secure secrets.

## Approaches considered
1. **Telemetry only (chosen by user).** Real state, no keybind/focus problems; needs the
   user.cfg settings and a game build with the service.
2. Keystrokes only. No game setup, but blind and keybind-dependent.
3. Telemetry with keystroke fallback. Most robust, more to build.

## Design
### Crates (Cargo workspace)
- `helmdeck-proto`: vendored CIG `.proto` files; `build.rs` uses `protox` →
  `tonic-prost-build` (client only).
- `helmdeck-shared`: panel/button definitions, phone↔PC message types (serde), the
  state summary sent to the phone.
- `helmdeck-ui`: Leptos CSR app → WASM via `trunk`.
- `helmdeck-server`: tokio + axum (phone side) and tonic client (game side). Embeds the
  UI (`rust-embed`) so the release is one exe. Prints address + QR code.
- A mock game server (tonic server, in tests/dev) that streams fake frames and accepts
  actions, so everything is testable without the game.

### Game link (PC)
- Config at `%APPDATA%\helmdeck\config.toml`: game address (default 127.0.0.1:2942),
  passphrase (prompted on first run if missing), web port (7878).
- Keeps one gRPC connection: stream task with reconnect/backoff (stops on
  UNAUTHENTICATED and tells the user to re-enter the passphrase); refreshes the action
  list on connect and every ~30 s / on change of seat.
- Reduces each frame to a small `ShipState` (only fields the panel uses) and pushes it
  to phones at ≤10 Hz, only when it changed.
- Debounces taps per action (200 ms) before calling the game.

### Phone ↔ PC (WebSocket, JSON)
- Client → PC: `Pair{code}`, `Auth{token}`, `Trigger{button_id}`.
- PC → client: `Paired{token}`, `Link{status}` (game connected / not running /
  wrong passphrase / telemetry off), `Actions{available ids}`, `State{ShipState}`,
  `Result{button_id, status}`.
- Phone sends the action name (needed for the All tab); the PC accepts it only if it is
  in the game's current triggerable list and adds `hold_ms` from the catalog when the
  game marks it holdable. Pairing: 6-digit code shown on the PC; token stored in phone
  `localStorage`.

### Phone UI
- Dark, landscape-first, large buttons; tabs: Flight, Combat, Power, Systems, All.
- Header strip: link status, ship name, speed, altitude, quantum fuel/hydrogen.
- Buttons show real state from telemetry (gear, VTOL, decoupled, cruise, lights,
  doors, master mode, power per system, shields). Buttons whose action isn't in the
  game's current triggerable list are greyed out.
- **All** tab: every triggerable action the game reports, grouped by category —
  guarantees coverage even where curated names are wrong.
- Holdable actions use a fixed `hold_ms` from the button definition.
- Haptic tap via `navigator.vibrate` where supported; failure statuses shown as a
  short toast (e.g. "Blocked: in menu").
- Web manifest so "Add to Home Screen" opens full-screen.
- First-run help screen: the two user.cfg lines and where to find the passphrase; plus
  the independent/not-endorsed notice.

### Curated action names
Known from SDK: `v_toggle_landing_system`, `v_master_mode_set_scm`,
`v_master_mode_set_stealth`, `v_invoke_ping`, `v_ifcs_reset_gmeter_max`. The rest are
taken from the game's live `ListTriggerableActions` output; until verified against a
running game, unmatched curated buttons stay greyed out (no guessing at runtime).

## Testing
- Unit: proto decode, frame → ShipState mapping, button→action mapping, debounce,
  pairing/token.
- Integration: server against the mock game server (stream, actions, auth failure,
  reconnect).
- End to end: run against the mock, open the UI in a browser, tap, confirm the mock
  received the action and the UI reflects state. Final in-game check by the user
  (also produces the real action list to finalize curated names).

## Left to the builder
Styling, button order, reconnect timings, QR rendering, exact ShipState field set
beyond those listed.
