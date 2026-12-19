//! Ready-made buttons: action names come from the Star Citizen SDK (tag sc-5.0.0).
use crate::state::{Deploy, MasterMode, ShipState};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Flight,
    Combat,
    Power,
    Systems,
}

impl Tab {
    pub const ALL: [Tab; 4] = [Tab::Flight, Tab::Combat, Tab::Power, Tab::Systems];
    pub fn label(self) -> &'static str {
        match self {
            Tab::Flight => "Flight",
            Tab::Combat => "Combat",
            Tab::Power => "Power",
            Tab::Systems => "Systems",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Indicator {
    GearDown,
    VtolDeployed,
    Decoupled,
    SpeedLimiter,
    GSafe,
    Esp,
    GravityComp,
    ProximityAssist,
    Stability,
    IfcsCore,
    Command,
    WindComp,
    NightVision,
    AdvancedHud,
    Lights,
    DoorsOpen,
    DoorsLocked,
    ModeScm,
    ModeStealth,
    PowerMain,
    PowerEngines,
    PowerShields,
    PowerWeapons,
    GimbalsLocked,
    StaggeredFire,
}

fn deployed(d: Option<Deploy>) -> Option<bool> {
    d.map(|d| matches!(d, Deploy::Deployed | Deploy::Deploying))
}

impl Indicator {
    /// `Some(true)` lit, `Some(false)` off, `None` unknown / not available.
    pub fn lit(&self, s: &ShipState) -> Option<bool> {
        use Indicator::*;
        match self {
            GearDown => deployed(s.gear),
            VtolDeployed => deployed(s.vtol),
            Decoupled => s.coupled.map(|c| !c),
            SpeedLimiter => s.speed_limiter,
            GSafe => s.g_safe,
            Esp => s.esp,
            GravityComp => s.gravity_comp,
            ProximityAssist => s.proximity_assist,
            Stability => s.stability,
            IfcsCore => s.ifcs_core,
            Command => s.command,
            WindComp => s.wind_comp,
            NightVision => s.night_vision,
            AdvancedHud => s.advanced_hud,
            Lights => s.lights,
            DoorsOpen => s.doors_open,
            DoorsLocked => s.doors_locked,
            ModeScm => s.master_mode.map(|m| m == MasterMode::Scm),
            ModeStealth => s.master_mode.map(|m| m == MasterMode::Stealth),
            PowerMain => s.power.as_ref().map(|p| p.powerplants),
            PowerEngines => s.power.as_ref().map(|p| p.engines),
            PowerShields => s.power.as_ref().map(|p| p.shield_generators),
            PowerWeapons => s.power.as_ref().map(|p| p.weapons),
            GimbalsLocked => s.gimbals_locked,
            StaggeredFire => s.staggered_fire,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ButtonDef {
    pub action: &'static str,
    pub label: &'static str,
    pub tab: Tab,
    pub hold_ms: Option<u32>,
    pub indicator: Option<Indicator>,
}

const fn b(action: &'static str, label: &'static str, tab: Tab, indicator: Option<Indicator>) -> ButtonDef {
    ButtonDef { action, label, tab, hold_ms: None, indicator }
}

use Indicator as I;
use Tab as T;

static CATALOG: &[ButtonDef] = &[
    // Flight
    b("v_toggle_landing_system", "Gear", T::Flight, Some(I::GearDown)),
    b("v_vtol_toggle", "VTOL", T::Flight, Some(I::VtolDeployed)),
    b("v_ifcs_vector_decoupling_toggle", "Decoupled", T::Flight, Some(I::Decoupled)),
    b("v_ifcs_speed_limiter_toggle", "Limiter", T::Flight, Some(I::SpeedLimiter)),
    b("v_ifcs_toggle_gforce_safety", "G-Safe", T::Flight, Some(I::GSafe)),
    b("v_ifcs_toggle_esp", "ESP", T::Flight, Some(I::Esp)),
    b("v_ifcs_gravity_compensation_toggle", "Grav Comp", T::Flight, Some(I::GravityComp)),
    b("v_ifcs_proximity_assist_toggle", "Prox Assist", T::Flight, Some(I::ProximityAssist)),
    b("v_ifcs_stability_toggle", "Stability", T::Flight, Some(I::Stability)),
    b("v_ifcs_core_toggle", "IFCS Core", T::Flight, Some(I::IfcsCore)),
    b("v_ifcs_command_toggle", "Command", T::Flight, Some(I::Command)),
    b("v_ifcs_wind_compensation_toggle", "Wind Comp", T::Flight, Some(I::WindComp)),
    b("v_ifcs_throttle_swap_mode", "Throttle Swap", T::Flight, None),
    b("v_ifcs_reset_gmeter_max", "Reset G", T::Flight, None),
    // Combat
    b("v_master_mode_set_scm", "SCM", T::Combat, Some(I::ModeScm)),
    b("v_master_mode_set_stealth", "Stealth", T::Combat, Some(I::ModeStealth)),
    b("v_operator_mode_cycle_forward", "Next Mode", T::Combat, None),
    b("v_weapon_gimbals_state_toggle", "Gimbal Lock", T::Combat, Some(I::GimbalsLocked)),
    b("v_weapon_staggered_fire_toggle", "Stagger", T::Combat, Some(I::StaggeredFire)),
    ButtonDef { action: "v_invoke_ping", label: "Ping", tab: T::Combat, hold_ms: Some(1500), indicator: None },
    // Power
    b("v_power_toggle", "Power", T::Power, Some(I::PowerMain)),
    b("v_power_toggle_thrusters", "Engines", T::Power, Some(I::PowerEngines)),
    b("v_power_toggle_shields", "Shields", T::Power, Some(I::PowerShields)),
    b("v_power_toggle_weapons", "Weapons", T::Power, Some(I::PowerWeapons)),
    // Systems
    b("v_lights", "Lights", T::Systems, Some(I::Lights)),
    b("v_toggle_all_doors", "Doors", T::Systems, Some(I::DoorsOpen)),
    b("v_toggle_all_doorlocks", "Locks", T::Systems, Some(I::DoorsLocked)),
    b("v_light_amplification_toggle", "Night Vision", T::Systems, Some(I::NightVision)),
    b("v_flight_advanced_hud_toggle", "Adv HUD", T::Systems, Some(I::AdvancedHud)),
    b("v_transform_deploy", "Transform", T::Systems, None),
    b("v_transform_retract", "Retract", T::Systems, None),
];

pub fn catalog() -> &'static [ButtonDef] {
    CATALOG
}

pub fn find(action: &str) -> Option<&'static ButtonDef> {
    CATALOG.iter().find(|b| b.action == action)
}
