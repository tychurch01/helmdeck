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

fn actor_frame(actor: ActorState) -> TelemetryStreamResponse {
    TelemetryStreamResponse {
        actor: Some(ActorFrame { state: Some(actor), ..Default::default() }),
        game: Some(GameFrame { state: GameState::InGame as i32, ..Default::default() }),
        ..Default::default()
    }
}

fn contract(revision: u32, details: Option<ContractDetails>) -> Option<ActorContract> {
    Some(ActorContract { revision, details })
}

#[test]
fn mission_kept_across_frames_without_details() {
    use helmdeck_server::map::Mapper;
    let mut m = Mapper::default();
    let details = ContractDetails {
        contract_id: "c1".into(),
        title: "Box Delivery".into(),
        giver_name: "Covalex".into(),
        current_objective: Some(ContractObjective { text: "Deliver 3/5 boxes to Area18".into() }),
        objectives_completed: 2,
        objectives_total: 5,
        ends_at_unix_ms: Some(1_900_000_000_000),
    };
    let first = m.map(&actor_frame(ActorState { tracked_contract: contract(7, Some(details)), ..Default::default() }));
    let ms = first.mission.expect("mission on first frame");
    assert_eq!(ms.title, "Box Delivery");
    assert_eq!(ms.giver, "Covalex");
    assert_eq!(ms.objective.as_deref(), Some("Deliver 3/5 boxes to Area18"));
    assert_eq!((ms.done, ms.total), (2, 5));
    assert_eq!(ms.ends_at_ms, Some(1_900_000_000_000));

    // Later frames carry the same revision but no details: keep what we had.
    let later = m.map(&actor_frame(ActorState { tracked_contract: contract(7, None), ..Default::default() }));
    assert_eq!(later.mission.map(|m| m.title), Some("Box Delivery".to_string()));
}

#[test]
fn mission_cleared_when_untracked() {
    use helmdeck_server::map::Mapper;
    let mut m = Mapper::default();
    let d = ContractDetails { title: "X".into(), ..Default::default() };
    m.map(&actor_frame(ActorState { tracked_contract: contract(1, Some(d)), ..Default::default() }));
    let s = m.map(&actor_frame(ActorState::default()));
    assert!(s.mission.is_none());
    // A new revision without details yet must not show the old contract.
    let d = ContractDetails { title: "Y".into(), ..Default::default() };
    m.map(&actor_frame(ActorState { tracked_contract: contract(2, Some(d)), ..Default::default() }));
    let s = m.map(&actor_frame(ActorState { tracked_contract: contract(3, None), ..Default::default() }));
    assert!(s.mission.is_none());
}

#[test]
fn seat_and_operator_mode_mapped() {
    use helmdeck_shared::state::{OpMode, Seat};
    let s = map_frame(&actor_frame(ActorState {
        locomotion: ActorLocomotionState::Seated as i32,
        crew_role: ActorCrewRole::Pilot as i32,
        operator_mode: Some(ActorOperatorMode::Mining as i32),
        ..Default::default()
    }));
    assert!(!s.on_foot);
    assert_eq!(s.seat, Some(Seat::Pilot));
    assert_eq!(s.op_mode, Some(OpMode::Mining));

    let s = map_frame(&actor_frame(ActorState { locomotion: ActorLocomotionState::OnFoot as i32, ..Default::default() }));
    assert!(s.on_foot);
    assert_eq!(s.seat, None);
}
