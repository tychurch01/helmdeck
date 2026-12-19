use helmdeck_shared::catalog::{catalog, Indicator};
use helmdeck_shared::protocol::{ClientMsg, ServerMsg};
use helmdeck_shared::state::{Deploy, ShipState};
use std::collections::HashSet;

#[test]
fn catalog_actions_unique() {
    let mut seen = HashSet::new();
    for b in catalog() {
        assert!(seen.insert(b.action), "duplicate action {}", b.action);
        // Game ids: no spaces; most start with v_, but some (mobiglas, visor_wipe) do not.
        assert!(!b.action.is_empty() && !b.action.contains(' '));
        assert!(b.hold_ms.unwrap_or(0) <= 10_000);
    }
    assert!(catalog().len() >= 30);
}

#[test]
fn client_msg_json_shape() {
    let m = ClientMsg::Trigger { action: "v_lights".into() };
    let j = serde_json::to_string(&m).unwrap();
    assert_eq!(j, r#"{"t":"Trigger","action":"v_lights"}"#);
    let back: ClientMsg = serde_json::from_str(&j).unwrap();
    assert_eq!(back, m);
}

#[test]
fn server_state_roundtrip() {
    let s = ShipState { ship_name: "Test Ship".into(), speed_ms: 12.5, gear: Some(Deploy::Deployed), ..Default::default() };
    let m = ServerMsg::State { state: Box::new(s.clone()) };
    let back: ServerMsg = serde_json::from_str(&serde_json::to_string(&m).unwrap()).unwrap();
    assert_eq!(back, ServerMsg::State { state: Box::new(s) });
}

#[test]
fn gear_lit_when_deploying_or_deployed() {
    let mut s = ShipState::default();
    for (g, want) in [
        (Deploy::Deployed, true),
        (Deploy::Deploying, true),
        (Deploy::Retracted, false),
        (Deploy::Retracting, false),
    ] {
        s.gear = Some(g);
        assert_eq!(Indicator::GearDown.lit(&s), Some(want));
    }
}

#[test]
fn decoupled_lit_is_inverse_of_coupled() {
    let mut s = ShipState { coupled: Some(true), ..Default::default() };
    assert_eq!(Indicator::Decoupled.lit(&s), Some(false));
    s.coupled = Some(false);
    assert_eq!(Indicator::Decoupled.lit(&s), Some(true));
}

#[test]
fn indicator_unknown_when_field_none() {
    let s = ShipState::default();
    for b in catalog() {
        if let Some(ind) = b.indicator {
            assert_eq!(ind.lit(&s), None, "{:?} should be unknown on empty state", ind);
        }
    }
}
