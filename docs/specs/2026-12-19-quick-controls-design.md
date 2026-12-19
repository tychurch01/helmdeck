# Helmdeck quick controls — design (approved 2026-12-19)

## Intent
Changing things on the ship from the phone should be effortless: one glance, one thumb,
no hunting through tabs. The user's words: "such an easy quality of life thing to change
things on ship". They also want to start and pick missions quickly.

## Constraints (from the game, verified against the live game 2026-12-19)
- The game only accepts named actions (tap, or hold up to 10 s; same action at most once
  per 200 ms). There is no "set value" call, so power levels/pips cannot be set: power is
  on/off only, for 4 groups (ship power, shields, thrusters, weapons). 9 groups are readable.
- Missions are read-only: telemetry gives the one tracked contract (title, giver, current
  objective, done/total, deadline). No action accepts, browses or switches contracts. The
  nearest is opening mobiGlas (`mobiglas`) or the starmap (`v_starmap`).
- Action ids are exact strings from the game (captured list in the plan).

## Approaches
1. Adaptive Home screen built from a pure "what fits now" function over ship state (chosen:
   the phone already knows seat, operator mode, quantum and landing state, so it can show
   the right controls by itself).
2. More static tabs only (rejected: still hunting).
3. Fully user-built layouts (rejected for now: setup work; covered partly by pinning).

## Design
- **Home tab (first, default):** sections chosen from state, each button hidden when the
  game doesn't offer it right now.
  - Pinned (user's own, long-press any button anywhere to pin/unpin; stored on the phone).
  - On foot: mobiGlas, Starmap, Helmet, Flashlight, Visor wipe.
  - In a ship: Power switches always; then by operator mode / state:
    mining → mining controls; salvage → salvage controls + tractor/spacing drag;
    scanning → scan focus drag + scan + ping; quantum mode or QT active → QT engage;
    landed or low (< 1 km) or gear down → Gear, VTOL, Doors, ATC, Docking;
    combat/guns → gimbal, stagger, SCM; otherwise flight basics + speed-limit drag.
- **Mission strip:** pinned under the header when a contract is tracked: current objective,
  done/total, live countdown; tap expands title + giver. Always has a one-tap mobiGlas button
  (also shown on Home when no mission) so reaching contracts is one tap.
- **Power switches:** big on/off switches for Power, Shields, Thrusters, Weapons, lit from real
  state; tapping sends the explicit `set_on`/`set_off` action for the opposite of the shown
  state (no double-toggle). A row of small read-only lights shows the other groups.
- **Drag controls (nudge sliders):** a spring-back track for speed limiter, scan focus,
  tractor distance, salvage beam spacing. Holding the thumb left/right of centre sends one
  down/up step every 260 ms with a short buzz per step; tapping the −/+ ends sends one step.
- **New tabs:** Mining, Salvage (with docking/ATC/hail in Systems), seat modes in Combat.
- **Safety:** Eject, Emergency exit, Self destruct require a 1.2 s press-and-hold.

## Left to the builder
Exact styling, section order inside a state, thresholds other than those above.
