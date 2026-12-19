//! Compact ship state sent to phones, reduced from telemetry frames.
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum GamePhase {
    #[default]
    Unknown,
    FrontEnd,
    Loading,
    InGame,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deploy {
    Retracted,
    Deploying,
    Deployed,
    Retracting,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum MasterMode {
    Nav,
    Scm,
    Stealth,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum QtPhase {
    #[default]
    Off,
    Idle,
    Aligning,
    Traveling,
    Cooldown,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
pub struct Power {
    pub powerplants: bool,
    pub engines: bool,
    pub weapons: bool,
    pub coolers: bool,
    pub life_support: bool,
    pub gravity_generators: bool,
    pub sensors: bool,
    pub shield_generators: bool,
    pub shield_emitters: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Quantum {
    pub phase: QtPhase,
    pub spool: f32,
    pub eta_s: Option<f32>,
    pub destination: Option<String>,
}

/// IFCS-style fields are `Some(active)` when the setting is available, `None` otherwise.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct ShipState {
    pub phase: GamePhase,
    pub menu_open: bool,
    pub in_vehicle: bool,
    pub ship_name: String,
    pub speed_ms: f32,
    pub altitude_m: Option<f32>,
    pub hydrogen: f32,
    pub quantum_fuel: Option<f32>,
    pub gear: Option<Deploy>,
    pub vtol: Option<Deploy>,
    pub coupled: Option<bool>,
    pub cruise: Option<bool>,
    pub speed_limiter: Option<bool>,
    pub g_safe: Option<bool>,
    pub esp: Option<bool>,
    pub gravity_comp: Option<bool>,
    pub proximity_assist: Option<bool>,
    pub stability: Option<bool>,
    pub ifcs_core: Option<bool>,
    pub command: Option<bool>,
    pub wind_comp: Option<bool>,
    pub night_vision: Option<bool>,
    pub advanced_hud: Option<bool>,
    pub lights: Option<bool>,
    pub doors_open: Option<bool>,
    pub doors_locked: Option<bool>,
    pub master_mode: Option<MasterMode>,
    pub master_spooled: bool,
    pub power: Option<Power>,
    pub shield_level: Option<f32>,
    pub shield_faces: Vec<f32>,
    pub hull: Option<f32>,
    pub quantum: Option<Quantum>,
    pub gimbals_locked: Option<bool>,
    pub staggered_fire: Option<bool>,
}
