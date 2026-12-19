use helmdeck_shared::catalog::*;
use helmdeck_shared::state::*;

fn actions(sections: &[Section]) -> Vec<&'static str> {
    sections
        .iter()
        .flat_map(|s| s.items.iter())
        .flat_map(|i| match i {
            Item::Button(b) => vec![b.action],
            Item::Nudge(n) => vec![n.down, n.up],
            Item::Power => POWER.iter().flat_map(|p| [p.on, p.off]).collect(),
        })
        .collect()
}

fn ship() -> ShipState {
    ShipState { in_vehicle: true, seat: Some(Seat::Pilot), altitude_m: Some(20_000.0), speed_ms: 200.0, ..Default::default() }
}

#[test]
fn home_on_foot_shows_mobiglas() {
    let s = ShipState { on_foot: true, ..Default::default() };
    let a = actions(&home(&s));
    assert!(a.contains(&"mobiglas"));
    assert!(a.contains(&"v_starmap"));
    assert!(!a.contains(&"v_power_set_on"));
}

#[test]
fn home_in_ship_always_has_power_and_mobiglas() {
    let a = actions(&home(&ship()));
    assert!(a.contains(&"v_power_set_shields_on"));
    assert!(a.contains(&"mobiglas"));
}

#[test]
fn home_mining_seat_shows_mining() {
    let s = ShipState { op_mode: Some(OpMode::Mining), ..ship() };
    let a = actions(&home(&s));
    assert!(a.contains(&"v_toggle_mining_laser_type"));
    assert!(a.contains(&"v_mining_use_consumable1"));
}

#[test]
fn home_salvage_seat_shows_salvage_nudges() {
    let s = ShipState { op_mode: Some(OpMode::Salvage), ..ship() };
    let a = actions(&home(&s));
    assert!(a.contains(&"tractor_beam_vehicle_increase_distance"));
    assert!(a.contains(&"v_salvage_increase_beam_spacing"));
}

#[test]
fn home_landed_shows_gear_and_atc() {
    let s = ShipState { altitude_m: Some(40.0), speed_ms: 0.0, gear: Some(Deploy::Deployed), ..ship() };
    let a = actions(&home(&s));
    assert!(a.contains(&"v_toggle_landing_system"));
    assert!(a.contains(&"v_atc_request"));
    // High and fast in space: no landing section.
    let a = actions(&home(&ship()));
    assert!(!a.contains(&"v_atc_request"));
}

#[test]
fn home_scanning_shows_scan_nudge() {
    let s = ShipState { op_mode: Some(OpMode::Scanning), ..ship() };
    let a = actions(&home(&s));
    assert!(a.contains(&"v_inc_scan_focus_level"));
    assert!(a.contains(&"v_scanning_trigger_scan"));
}

#[test]
fn home_flying_shows_speed_nudge() {
    let s = ShipState { op_mode: Some(OpMode::Flight), ..ship() };
    let a = actions(&home(&s));
    assert!(a.contains(&"v_ifcs_speed_limiter_up"));
}

#[test]
fn power_switch_sends_opposite() {
    let shields = POWER.iter().find(|p| p.label == "Shields").unwrap();
    let mut s = ship();
    s.power = Some(Power { shield_generators: true, ..Default::default() });
    assert_eq!(shields.action_for(&s), "v_power_set_shields_off");
    s.power = Some(Power::default());
    assert_eq!(shields.action_for(&s), "v_power_set_shields_on");
}

#[test]
fn dangerous_actions_need_hold() {
    for a in ["v_eject", "v_emergency_exit", "v_self_destruct"] {
        assert!(find(a).expect(a).danger, "{a} must be press-and-hold");
    }
}

#[test]
fn every_action_has_a_category() {
    let ids = all_actions();
    for a in ["mobiglas", "v_ifcs_speed_limiter_up", "v_power_set_weapons_off", "v_self_destruct"] {
        assert!(ids.iter().any(|(id, _, _)| *id == a), "{a} missing");
    }
}
