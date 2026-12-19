use helmdeck_proto::v1::*;
use helmdeck_server::map::map_frame;
use helmdeck_shared::state::{Deploy, QtPhase};

fn avail(enabled: bool, active: bool) -> Option<Availability> {
    Some(Availability { enabled, active })
}

fn vehicle_frame(state: VehicleState) -> TelemetryStreamResponse {
    TelemetryStreamResponse {
        vehicle: Some(VehicleFrame { state: Some(state) }),
        game: Some(GameFrame { state: GameState::InGame as i32, ..Default::default() }),
        ..Default::default()
    }
}

#[test]
fn maps_gear_speed_name() {
    let f = vehicle_frame(VehicleState {
        name: "Test Ship".into(),
        flight: Some(VehicleFlight {
            state: Some(VehicleFlightState {
                gear: Some(VehicleComponentDeploymentState::Deployed as i32),
                ..Default::default()
            }),
            instruments: Some(VehicleFlightInstruments { speed: 123.0, ..Default::default() }),
            ..Default::default()
        }),
        ..Default::default()
    });
    let s = map_frame(&f);
    assert!(s.in_vehicle);
    assert_eq!(s.ship_name, "Test Ship");
    assert_eq!(s.speed_ms, 123.0);
    assert_eq!(s.gear, Some(Deploy::Deployed));
}

#[test]
fn maps_availability_to_option() {
    let f = vehicle_frame(VehicleState {
        flight: Some(VehicleFlight {
            settings: Some(VehicleFlightSettings {
                ifcs_coupled: avail(true, true),
                ifcs_esp: avail(false, true),
                ifcs_cruise_mode: avail(true, false),
                ..Default::default()
            }),
            ..Default::default()
        }),
        ..Default::default()
    });
    let s = map_frame(&f);
    assert_eq!(s.coupled, Some(true));
    assert_eq!(s.esp, None);
    assert_eq!(s.cruise, Some(false));
}

#[test]
fn frame_without_vehicle_clears_indicators() {
    let f = TelemetryStreamResponse {
        game: Some(GameFrame { state: GameState::InGame as i32, ..Default::default() }),
        ..Default::default()
    };
    let s = map_frame(&f);
    assert!(!s.in_vehicle);
    assert_eq!(s.gear, None);
    assert_eq!(s.lights, None);
    assert_eq!(s.power, None);
    assert_eq!(s.coupled, None);
    assert_eq!(s.master_mode, None);
    assert_eq!(s.phase, helmdeck_shared::state::GamePhase::InGame);
}

#[test]
fn maps_quantum_and_power() {
    let f = vehicle_frame(VehicleState {
        lights_enabled: true,
        power: Some(VehiclePowerState { powerplants: true, engines: true, shield_generators: false, ..Default::default() }),
        quantum_travel: Some(VehicleQuantumTravel {
            state: QuantumTravelState::Traveling as i32,
            spool_ratio: 1.0,
            eta_seconds: Some(42.0),
            destination: Some(LocationName { id: "x".into(), display_name: "Hurston".into() }),
            ..Default::default()
        }),
        ..Default::default()
    });
    let s = map_frame(&f);
    assert_eq!(s.lights, Some(true));
    let p = s.power.unwrap();
    assert!(p.powerplants && p.engines && !p.shield_generators);
    let q = s.quantum.unwrap();
    assert_eq!(q.phase, QtPhase::Traveling);
    assert_eq!(q.eta_s, Some(42.0));
    assert_eq!(q.destination.as_deref(), Some("Hurston"));
}
