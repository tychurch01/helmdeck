//! Reduce a full telemetry frame to the compact `ShipState` the phone needs.
use helmdeck_proto::v1 as pb;
use helmdeck_shared::state::*;

fn avail(a: &Option<pb::Availability>) -> Option<bool> {
    a.as_ref().and_then(|a| a.enabled.then_some(a.active))
}

fn deploy(v: Option<i32>) -> Option<Deploy> {
    use pb::VehicleComponentDeploymentState as D;
    match D::try_from(v?).ok()? {
        D::Retracted => Some(Deploy::Retracted),
        D::Deploying => Some(Deploy::Deploying),
        D::Deployed => Some(Deploy::Deployed),
        D::Retracting => Some(Deploy::Retracting),
        D::Unspecified => None,
    }
}

pub fn map_frame(f: &pb::TelemetryStreamResponse) -> ShipState {
    let mut s = ShipState::default();

    if let Some(g) = &f.game {
        s.phase = match pb::GameState::try_from(g.state).unwrap_or(pb::GameState::Unspecified) {
            pb::GameState::FrontEnd => GamePhase::FrontEnd,
            pb::GameState::Loading => GamePhase::Loading,
            pb::GameState::InGame => GamePhase::InGame,
            pb::GameState::Unspecified => GamePhase::Unknown,
        };
        s.menu_open = g.menu_open;
    }

    if let Some(a) = f.actor.as_ref().and_then(|a| a.state.as_ref()) {
        map_actor(&mut s, a);
    }

    if let Some(w) = &f.weapons
        && let Some(ws) = &w.settings {
            s.gimbals_locked = Some(ws.gimbals_locked);
            s.staggered_fire = Some(ws.staggered_fire);
        }

    let Some(v) = f.vehicle.as_ref().and_then(|v| v.state.as_ref()) else {
        return s;
    };
    s.in_vehicle = true;
    s.ship_name = v.name.clone();
    s.lights = Some(v.lights_enabled);
    s.hull = v.health;

    if let Some(d) = &v.doors {
        use pb::vehicle_door_state::{DoorLockState as L, DoorOpenState as O};
        s.doors_open = match O::try_from(d.open_state).ok() {
            Some(O::Opened) => Some(true),
            Some(O::Closed) => Some(false),
            _ => None,
        };
        s.doors_locked = match L::try_from(d.lock_state).ok() {
            Some(L::Locked) => Some(true),
            Some(L::Unlocked) => Some(false),
            _ => None,
        };
    }

    if let Some(fl) = &v.flight {
        if let Some(st) = &fl.state {
            s.gear = deploy(st.gear);
            s.vtol = deploy(st.vtol);
        }
        if let Some(set) = &fl.settings {
            s.coupled = avail(&set.ifcs_coupled);
            s.cruise = avail(&set.ifcs_cruise_mode);
            s.speed_limiter = avail(&set.ifcs_speed_limiter);
            s.g_safe = avail(&set.ifcs_g_safe);
            s.esp = avail(&set.ifcs_esp);
            s.gravity_comp = avail(&set.ifcs_gravity_compensation);
            s.proximity_assist = avail(&set.ifcs_proximity_assist);
            s.stability = avail(&set.ifcs_stability);
            s.ifcs_core = avail(&set.ifcs_core);
            s.command = avail(&set.ifcs_command_behaviour);
            s.wind_comp = avail(&set.ifcs_wind_compensation);
            s.night_vision = Some(set.flight_light_amplification);
            s.advanced_hud = Some(set.advanced_hud_enabled_scm || set.advanced_hud_enabled_nav);
        }
        if let Some(i) = &fl.instruments {
            s.speed_ms = i.speed;
            s.altitude_m = i.altitude;
            s.hydrogen = i.hydrogen_fuel;
            s.quantum_fuel = i.quantum_fuel;
        }
    }

    if let Some(p) = &v.power {
        s.power = Some(Power {
            powerplants: p.powerplants,
            engines: p.engines,
            weapons: p.weapons,
            coolers: p.coolers,
            life_support: p.life_support,
            gravity_generators: p.gravity_generators,
            sensors: p.sensors,
            shield_generators: p.shield_generators,
            shield_emitters: p.shield_emitters,
        });
    }

    if let Some(sh) = &v.shields {
        s.shield_level = Some(sh.level);
        s.shield_faces = sh.faces.clone();
    }

    if let Some(m) = &v.master_mode {
        use pb::VehicleMasterMode as M;
        s.master_mode = match M::try_from(m.mode).ok() {
            Some(M::Navigation) => Some(MasterMode::Nav),
            Some(M::Scm) => Some(MasterMode::Scm),
            Some(M::Stealth) => Some(MasterMode::Stealth),
            _ => None,
        };
        s.master_spooled = m.spooled;
    }

    if let Some(q) = &v.quantum_travel {
        use pb::QuantumTravelState as Q;
        s.quantum = Some(Quantum {
            phase: match Q::try_from(q.state).unwrap_or(Q::Unspecified) {
                Q::Idle => QtPhase::Idle,
                Q::Aligning => QtPhase::Aligning,
                Q::Traveling => QtPhase::Traveling,
                Q::Cooldown => QtPhase::Cooldown,
                Q::Off | Q::Unspecified => QtPhase::Off,
            },
            spool: q.spool_ratio,
            eta_s: q.eta_seconds,
            destination: q.destination.as_ref().map(|d| d.display_name.clone()),
        });
    }

    s
}

fn map_actor(s: &mut ShipState, a: &pb::ActorState) {
    use pb::{ActorCrewRole as R, ActorLocomotionState as L, ActorOperatorMode as M};
    s.on_foot = matches!(L::try_from(a.locomotion), Ok(L::OnFoot | L::Eva));
    s.seat = match R::try_from(a.crew_role).ok() {
        Some(R::Pilot) => Some(Seat::Pilot),
        Some(R::Gunner) => Some(Seat::Gunner),
        Some(R::Crew) => Some(Seat::Crew),
        _ => None,
    };
    s.op_mode = a.operator_mode.and_then(|m| match M::try_from(m).ok()? {
        M::Inactive => Some(OpMode::Inactive),
        M::Flight => Some(OpMode::Flight),
        M::Combat => Some(OpMode::Combat),
        M::Turret => Some(OpMode::Turret),
        M::Missile => Some(OpMode::Missile),
        M::Scanning => Some(OpMode::Scanning),
        M::Mining => Some(OpMode::Mining),
        M::QuantumNavigation => Some(OpMode::QuantumNav),
        M::Refuel => Some(OpMode::Refuel),
        M::Salvage => Some(OpMode::Salvage),
        M::Unspecified => None,
    });
    s.mission = a.tracked_contract.as_ref().and_then(|c| c.details.as_ref()).map(mission);
}

fn mission(d: &pb::ContractDetails) -> Mission {
    Mission {
        title: d.title.clone(),
        giver: d.giver_name.clone(),
        objective: d.current_objective.as_ref().map(|o| o.text.clone()),
        done: d.objectives_completed,
        total: d.objectives_total,
        ends_at_ms: d.ends_at_unix_ms,
    }
}

/// Stateful mapper: the game sends contract details once per revision, so the last
/// details seen for the current revision are kept until the revision changes.
#[derive(Default)]
pub struct Mapper {
    contract: Option<(u32, Mission)>,
}

impl Mapper {
    pub fn map(&mut self, f: &pb::TelemetryStreamResponse) -> ShipState {
        let mut s = map_frame(f);
        let tracked = f.actor.as_ref().and_then(|a| a.state.as_ref()).and_then(|a| a.tracked_contract.as_ref());
        match tracked {
            None => self.contract = None,
            Some(c) => {
                if let Some(m) = &s.mission {
                    self.contract = Some((c.revision, m.clone()));
                } else if self.contract.as_ref().is_some_and(|(rev, _)| *rev != c.revision) {
                    self.contract = None;
                }
                s.mission = self.contract.as_ref().map(|(_, m)| m.clone());
            }
        }
        s
    }
}
