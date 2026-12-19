//! Ready-made buttons, power switches, drag controls and the adaptive Home screen.
//! Action ids are exactly as the live game lists them (captured 2026-12-19).
use crate::state::{Deploy, MasterMode, OpMode, QtPhase, ShipState};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Home,
    Flight,
    Combat,
    Power,
    Mining,
    Salvage,
    Systems,
}

impl Tab {
    pub const ALL: [Tab; 7] = [Tab::Home, Tab::Flight, Tab::Combat, Tab::Power, Tab::Mining, Tab::Salvage, Tab::Systems];
    pub fn label(self) -> &'static str {
        match self {
            Tab::Home => "Home",
            Tab::Flight => "Flight",
            Tab::Combat => "Combat",
            Tab::Power => "Power",
            Tab::Mining => "Mining",
            Tab::Salvage => "Salvage",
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ButtonDef {
    pub action: &'static str,
    pub label: &'static str,
    pub tab: Tab,
    pub hold_ms: Option<u32>,
    pub indicator: Option<Indicator>,
    /// Needs a 1.2 s press-and-hold so a stray tap can't fire it.
    pub danger: bool,
}

const fn b(action: &'static str, label: &'static str, tab: Tab, indicator: Option<Indicator>) -> ButtonDef {
    ButtonDef { action, label, tab, hold_ms: None, indicator, danger: false }
}

const fn danger(action: &'static str, label: &'static str, tab: Tab) -> ButtonDef {
    ButtonDef { action, label, tab, hold_ms: None, indicator: None, danger: true }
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
    ButtonDef { action: "v_invoke_ping", label: "Ping", tab: T::Combat, hold_ms: Some(1500), indicator: None, danger: false },
    b("v_set_guns_mode", "Guns Mode", T::Combat, None),
    b("v_set_scan_mode", "Scan Mode", T::Combat, None),
    b("v_scanning_trigger_scan", "Scan", T::Combat, None),
    b("v_target_hail", "Hail", T::Combat, None),
    // Power (the on/off switches are in POWER)
    b("v_flightready", "Flight Ready", T::Power, None),
    // Mining
    b("v_set_mining_mode", "Mining Mode", T::Mining, None),
    b("v_toggle_mining_laser_type", "Laser Type", T::Mining, None),
    b("v_mining_use_consumable1", "Module 1", T::Mining, None),
    b("v_mining_use_consumable2", "Module 2", T::Mining, None),
    b("v_mining_use_consumable3", "Module 3", T::Mining, None),
    b("v_mining_use_permanent_modifier", "Perm Module", T::Mining, None),
    danger("v_jettison_volatile_cargo", "Jettison", T::Mining),
    // Salvage
    b("v_set_salvage_mode", "Salvage Mode", T::Salvage, None),
    b("v_salvage_focus_all_heads", "All Heads", T::Salvage, None),
    b("v_salvage_focus_left", "Left Head", T::Salvage, None),
    b("v_salvage_focus_right", "Right Head", T::Salvage, None),
    b("v_salvage_focus_fracture", "Fracture", T::Salvage, None),
    b("v_salvage_focus_disintegrate", "Disintegrate", T::Salvage, None),
    b("v_salvage_cycle_modifiers_focused", "Cycle Mod", T::Salvage, None),
    b("v_salvage_toggle_beam_spacing_axis", "Spacing Axis", T::Salvage, None),
    b("v_salvage_toggle_gimbal_mode", "Gimbal Mode", T::Salvage, None),
    b("v_salvage_reset_gimbal", "Reset Gimbal", T::Salvage, None),
    // Systems
    b("mobiglas", "mobiGlas", T::Systems, None),
    b("v_starmap", "Starmap", T::Systems, None),
    b("v_lights", "Lights", T::Systems, Some(I::Lights)),
    b("v_toggle_all_doors", "Doors", T::Systems, Some(I::DoorsOpen)),
    b("v_toggle_all_doorlocks", "Locks", T::Systems, Some(I::DoorsLocked)),
    b("v_atc_request", "ATC", T::Systems, None),
    b("v_atc_loading_area_request", "Loading Area", T::Systems, None),
    b("v_toggle_docking_request", "Dock Request", T::Systems, None),
    b("v_set_quantum_mode", "QT Mode", T::Systems, None),
    b("v_toggle_qdrive_engagement", "QT Engage", T::Systems, None),
    b("v_set_flight_mode", "Flight Mode", T::Systems, None),
    b("v_light_amplification_toggle", "Night Vision", T::Systems, Some(I::NightVision)),
    b("v_flight_advanced_hud_toggle", "Adv HUD", T::Systems, Some(I::AdvancedHud)),
    b("v_transform_deploy", "Transform", T::Systems, None),
    b("v_transform_retract", "Retract", T::Systems, None),
    b("toggleEquipHelmet", "Helmet", T::Systems, None),
    b("toggle_flashlight", "Flashlight", T::Systems, None),
    b("visor_wipe", "Visor Wipe", T::Systems, None),
    danger("v_eject", "Eject", T::Systems),
    danger("v_emergency_exit", "Emergency Exit", T::Systems),
    danger("v_self_destruct", "Self Destruct", T::Systems),
];

pub fn catalog() -> &'static [ButtonDef] {
    CATALOG
}

pub fn find(action: &str) -> Option<&'static ButtonDef> {
    CATALOG.iter().find(|b| b.action == action)
}

/// An on/off switch for one power group; sends the explicit set action for the
/// opposite of what the game reports, so a double tap can't flip it twice.
#[derive(Clone, Copy, Debug)]
pub struct PowerSwitch {
    pub label: &'static str,
    pub on: &'static str,
    pub off: &'static str,
    pub indicator: Indicator,
}

impl PowerSwitch {
    pub fn action_for(&self, s: &ShipState) -> &'static str {
        if self.indicator.lit(s) == Some(true) { self.off } else { self.on }
    }
}

pub static POWER: [PowerSwitch; 4] = [
    PowerSwitch { label: "Power", on: "v_power_set_on", off: "v_power_set_off", indicator: I::PowerMain },
    PowerSwitch { label: "Shields", on: "v_power_set_shields_on", off: "v_power_set_shields_off", indicator: I::PowerShields },
    PowerSwitch { label: "Thrusters", on: "v_power_set_thrusters_on", off: "v_power_set_thrusters_off", indicator: I::PowerEngines },
    PowerSwitch { label: "Weapons", on: "v_power_set_weapons_on", off: "v_power_set_weapons_off", indicator: I::PowerWeapons },
];

/// A spring-back drag control that sends one down/up step at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Nudge {
    pub label: &'static str,
    pub down: &'static str,
    pub up: &'static str,
    pub tab: Tab,
}

pub static NUDGES: [Nudge; 4] = [
    Nudge { label: "Speed limit", down: "v_ifcs_speed_limiter_down", up: "v_ifcs_speed_limiter_up", tab: T::Flight },
    Nudge { label: "Scan focus", down: "v_dec_scan_focus_level", up: "v_inc_scan_focus_level", tab: T::Combat },
    Nudge {
        label: "Tractor distance",
        down: "tractor_beam_vehicle_decrease_distance",
        up: "tractor_beam_vehicle_increase_distance",
        tab: T::Salvage,
    },
    Nudge { label: "Beam spacing", down: "v_salvage_decrease_beam_spacing", up: "v_salvage_increase_beam_spacing", tab: T::Salvage },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Button(&'static ButtonDef),
    Nudge(&'static Nudge),
    /// The four power switches.
    Power,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    pub title: &'static str,
    pub items: Vec<Item>,
}

fn section(title: &'static str, actions: &[&str]) -> Section {
    Section { title, items: actions.iter().filter_map(|a| find(a)).map(Item::Button).collect() }
}

fn nudge(label: &str) -> Item {
    Item::Nudge(NUDGES.iter().find(|n| n.label == label).expect("nudge"))
}

/// What fits on the Home screen right now, most relevant first. The phone still hides
/// any button the game doesn't currently offer.
pub fn home(s: &ShipState) -> Vec<Section> {
    if s.on_foot || !s.in_vehicle {
        return vec![section("On foot", &["mobiglas", "v_starmap", "toggleEquipHelmet", "toggle_flashlight", "visor_wipe"])];
    }
    let mut out = vec![Section { title: "Power", items: vec![Item::Power] }];
    let quantum = matches!(s.op_mode, Some(OpMode::QuantumNav))
        || s.quantum.as_ref().is_some_and(|q| matches!(q.phase, QtPhase::Aligning | QtPhase::Traveling | QtPhase::Cooldown));
    match s.op_mode {
        Some(OpMode::Mining) => out.push(section(
            "Mining",
            &[
                "v_toggle_mining_laser_type",
                "v_mining_use_consumable1",
                "v_mining_use_consumable2",
                "v_mining_use_consumable3",
                "v_mining_use_permanent_modifier",
                "v_jettison_volatile_cargo",
            ],
        )),
        Some(OpMode::Salvage) => {
            let mut sec = section(
                "Salvage",
                &[
                    "v_salvage_focus_all_heads",
                    "v_salvage_focus_left",
                    "v_salvage_focus_right",
                    "v_salvage_focus_fracture",
                    "v_salvage_focus_disintegrate",
                    "v_salvage_cycle_modifiers_focused",
                    "v_salvage_toggle_gimbal_mode",
                    "v_salvage_reset_gimbal",
                ],
            );
            sec.items.insert(0, nudge("Beam spacing"));
            sec.items.insert(0, nudge("Tractor distance"));
            out.push(sec);
        }
        Some(OpMode::Scanning) => {
            let mut sec = section("Scanning", &["v_scanning_trigger_scan", "v_invoke_ping"]);
            sec.items.insert(0, nudge("Scan focus"));
            out.push(sec);
        }
        Some(OpMode::Combat | OpMode::Turret | OpMode::Missile) => out.push(section(
            "Combat",
            &["v_master_mode_set_scm", "v_weapon_gimbals_state_toggle", "v_weapon_staggered_fire_toggle", "v_invoke_ping", "v_target_hail"],
        )),
        _ => {}
    }
    if quantum {
        out.push(section("Quantum", &["v_toggle_qdrive_engagement", "v_starmap"]));
    }
    let landing = s.gear.is_some_and(|g| g != Deploy::Retracted) || s.altitude_m.is_some_and(|a| a < 1000.0);
    if landing {
        out.push(section(
            "Landing",
            &["v_toggle_landing_system", "v_vtol_toggle", "v_atc_request", "v_toggle_docking_request", "v_toggle_all_doors", "v_toggle_all_doorlocks"],
        ));
    }
    if matches!(s.op_mode, None | Some(OpMode::Flight | OpMode::Inactive | OpMode::QuantumNav)) {
        let mut sec = section("Flight", &["v_ifcs_speed_limiter_toggle", "v_ifcs_vector_decoupling_toggle", "v_ifcs_toggle_gforce_safety", "v_ifcs_proximity_assist_toggle"]);
        sec.items.insert(0, nudge("Speed limit"));
        out.push(sec);
    }
    out.push(section(
        "Modes",
        &["v_set_flight_mode", "v_set_guns_mode", "v_set_scan_mode", "v_set_quantum_mode", "v_set_mining_mode", "v_set_salvage_mode"],
    ));
    out.push(section("Quick", &["mobiglas", "v_starmap", "v_lights", "v_light_amplification_toggle"]));
    out
}

/// Every action Helmdeck can send, with a category and whether it can be held. Used by the
/// demo game so `--mock` offers everything.
pub fn all_actions() -> Vec<(&'static str, &'static str, bool)> {
    let mut v: Vec<_> = CATALOG.iter().map(|b| (b.action, b.tab.label(), b.hold_ms.is_some())).collect();
    for p in &POWER {
        v.push((p.on, "Power", false));
        v.push((p.off, "Power", false));
    }
    for n in &NUDGES {
        v.push((n.down, n.tab.label(), false));
        v.push((n.up, n.tab.label(), false));
    }
    v
}
