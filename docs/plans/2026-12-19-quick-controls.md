# Helmdeck quick controls — plan

Spec: docs/specs/2026-12-19-quick-controls-design.md. Execution: native (user's standing choice), branch feat/quick-controls.

## Global constraints
Pure Rust; no new non-Rust deps. Action ids exactly as the live game lists them (2026-12-19 capture):
mobiglas, v_starmap, toggleEquipHelmet, toggle_flashlight, visor_wipe, v_power_set_{on,off},
v_power_set_{shields,thrusters,weapons}_{on,off}, v_ifcs_speed_limiter_{up,down} (holdable),
v_inc_scan_focus_level, v_dec_scan_focus_level, v_scanning_trigger_scan (holdable),
tractor_beam_vehicle_{increase,decrease}_distance, v_salvage_{increase,decrease}_beam_spacing,
v_salvage_* focus/modifier/gimbal ids, v_mining_use_consumable{1,2,3}, v_mining_use_permanent_modifier,
v_toggle_mining_laser_type, v_jettison_volatile_cargo, v_toggle_docking_request, v_atc_request,
v_atc_loading_area_request, v_target_hail, v_set_{flight,guns,mining,quantum,refuel,salvage,scan}_mode,
v_toggle_qdrive_engagement, v_flightready, v_eject, v_emergency_exit, v_self_destruct.

## Task 1: telemetry → seat, operator mode, tracked mission
- state.rs: `Seat {Pilot,Gunner,Crew}`, `OpMode {Inactive,Flight,Combat,Turret,Missile,Scanning,Mining,QuantumNav,Refuel,Salvage}`,
  `Mission {title,giver,objective:Option<String>,done,total,ends_at_ms:Option<i64>}`; ShipState gains
  `on_foot: bool`, `seat: Option<Seat>`, `op_mode: Option<OpMode>`, `mission: Option<Mission>`.
- map.rs: `Mapper` keeps last contract details per revision (details are sent once per revision);
  `Mapper::map(&mut self, &frame) -> ShipState`. link.rs uses it per session.
- Tests (tests/map.rs): mission_kept_across_frames_without_details; mission_cleared_when_untracked;
  seat_and_operator_mode_mapped.
- Mock: demo actor with a tracked contract; demo actions include all new ids.

## Task 2: catalog — tabs, power switches, nudges, danger, adaptive Home
- Tabs: Home, Flight, Combat, Power, Mining, Salvage, Systems (+ All in UI).
- `ButtonDef.danger: bool` (hold 1.2 s). `PowerSwitch {label, on, off, lit}`; `Nudge {label, down, up}`.
- `home(&ShipState) -> Vec<Section>`, Section = {title, items: Vec<Item>}, Item = Button(action) | Nudge(idx) | Power.
- Tests: home_on_foot_shows_mobiglas; home_mining_seat_shows_mining; home_landed_shows_gear_and_atc;
  home_scanning_shows_scan_nudge; power_switch_sends_opposite.

## Task 3: phone UI
Home page, mission strip with countdown + mobiGlas, power switches, nudge slider (pointer events,
260 ms repeat, buzz per step), long-press pin (localStorage `helmdeck.pins`), hold-to-confirm danger.

## Task 4: verify
cargo test, clippy (host + wasm), --mock in browser at phone size, then the live game; cargo xtask dist.
