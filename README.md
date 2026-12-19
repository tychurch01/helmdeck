# Helmdeck

A phone/tablet control panel for Star Citizen. Run `helmdeck.exe` on your gaming PC,
open the page it shows on your phone, and tap buttons to control your ship. The buttons
light from the ship's real state.

> This project is unofficial and independent. It is neither endorsed nor supported by
> Roberts Space Industries or Cloud Imperium Games.

Helmdeck is for Star Citizen and uses the game's official telemetry service, so it's
compatible with the Star Citizen SDK. It never fakes keypresses. It reads ship state
from the game and asks the game to run actions, and only when you tap a button.

## What you need

- Windows 10 or later, Star Citizen with the telemetry service (SDK tag `sc-5.0.0`).
- Phone or tablet on the same home network as the PC.
- You must be 18 or older (Star Citizen Developer Terms, s.4).

## Setup

1. In your Star Citizen install folder, add these lines to `user.cfg` (create it if missing):

   ```
   server.game.telemetry.enabled = 1
   server.game.telemetry.trigger.actions.enabled = 1
   ```

2. Start the game and copy the passphrase from
   **Options > Comms, FOIP, VR & Head Tracking > Game Telemetry Passphrase**.
3. Run `helmdeck.exe`. On first run it asks for the passphrase and saves it to
   `%APPDATA%\helmdeck\config.toml`. That file stays on this PC. If the game later
   rejects it (for example after you make a new one in game), the window asks again.
4. If Windows Firewall asks, allow Helmdeck on **private** networks.
5. Scan the QR code (or type the address) on your phone, then enter the 6-digit pairing
   code shown on the PC. Use "Add to Home Screen" to make it open full-screen.

Options:

```
helmdeck [--mock] [--reset-passphrase] [--port N] [--config PATH]
  --mock              run against a built-in fake game (no Star Citizen needed)
  --reset-passphrase  ask for the telemetry passphrase again (e.g. after regenerating it)
  --port N            web port for phones (default 7878)
  --config PATH       settings file (default %APPDATA%\helmdeck\config.toml)
```

If the printed address doesn't open on your phone (for example because a VPN adapter
was picked), try the other addresses Helmdeck lists under it.

## The panel

- **Header:** link status (tap it for setup help), ship, speed, altitude, hydrogen,
  quantum fuel, hull, shields, quantum drive progress.
- **Mission strip:** your tracked contract's current objective, progress and time left,
  with a one-tap mobiGlas button for picking contracts. (The game doesn't let outside
  tools accept or switch contracts.)
- **Home:** changes with what you're doing. On foot: mobiGlas, starmap, helmet,
  flashlight. In a ship: power switches, then mining, salvage, scanning, combat, quantum
  or landing controls depending on your seat mode and situation, plus seat-mode buttons.
  Buttons the game doesn't currently offer are hidden.
- **Pinning:** press and hold any button (on any tab) to pin it to the top of Home;
  hold again to unpin. Pins are stored on the phone.
- **Power switches:** Power, Shields, Thrusters and Weapons, lit from real game state.
  The game only allows on/off for power, not levels.
- **Drag controls:** speed limit, scan focus, tractor distance and salvage beam spacing.
  Hold the knob left or right to step down or up (one step every quarter second, with a
  buzz); the + and - ends send one step.
- **Flight / Combat / Power / Mining / Salvage / Systems:** ready-made buttons. A lit LED
  means the game reports the system as on; a dashed LED means the game reports nothing
  for it. A greyed-out button means the game doesn't currently allow that action.
- **Safety:** Eject, Emergency Exit, Self Destruct and Jettison need a 1.2 s press-and-hold.
- **All:** every action the game currently allows, grouped by category.
- Ping is a hold action, sent with a fixed 1.5 s hold.
- The phone buzzes on each tap where supported (Android; iOS Safari has no vibration).

## Privacy and security

- Telemetry and your passphrase stay on your PC and phone. Nothing goes to the internet.
- The passphrase is never sent to the phone.
- Phones must pair with the 6-digit code shown on the PC. Each code works once, and
  it is replaced after 10 wrong guesses from any device; the PC window shows the new
  code. After 5 wrong codes a connection is dropped.
- Web pages from other sites can't connect to Helmdeck, even in a browser on this PC.
- The phone link is plain HTTP on your local network; use it only on a network you trust.

## Building (pure Rust)

```
rustup target add wasm32-unknown-unknown
cargo test --workspace
cargo xtask dist      # builds the phone UI to WASM, then helmdeck.exe with it embedded
```

The exe ends up in Cargo's target directory under `release/helmdeck.exe`. On Windows, if
the build fails with path-length errors, point Cargo at a short folder first, e.g.
`$env:CARGO_TARGET_DIR = "C:\hd-target"`.

Crates:

- `helmdeck-proto`: telemetry types compiled from the vendored CIG `.proto` files with
  `protox`, so the build needs no `protoc`.
- `helmdeck-shared`: ship state, button catalog and the phone/PC messages.
- `helmdeck-server`: game link (tonic), phone server (axum), and a mock game for tests.
- `helmdeck-ui`: Leptos app compiled to WebAssembly.
- `xtask`: the `dist` build.

## Licences and notices

- Helmdeck's own code: free to use, share and modify for non-commercial purposes under
  the Helmdeck Free Use Licence (see `LICENSE`). Copyright stays with tychurch01; selling
  it or using it commercially needs written permission.
- `crates/helmdeck-proto/vendor/` holds the unmodified `.proto` files from the Star
  Citizen SDK (tag `sc-5.0.0`), with their `LICENSE` and `NOTICE`. They are covered by the
  Star Citizen Developer Terms and Licence: free, non-commercial use for Star Citizen
  projects only.
- Star Citizen, Roberts Space Industries and Cloud Imperium are trademarks of Cloud
  Imperium Games. Helmdeck uses no CIG logos or artwork.

## Support

Support and privacy questions: open an issue at
https://github.com/tychurch01/helmdeck/issues
