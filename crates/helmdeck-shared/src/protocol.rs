//! Phone <-> PC WebSocket messages (JSON, tagged by "t").
use crate::state::ShipState;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct ActionInfo {
    pub action: String,
    pub category: String,
    pub holdable: bool,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkStatus {
    Connecting,
    Connected,
    GameNotReachable,
    BadPassphrase,
    TelemetryUnavailable,
    ActionsDisabled,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum TriggerOutcome {
    Ok,
    UnknownAction,
    MapInactive,
    RateLimited,
    Failed,
    HoldNotAllowed,
    Filtered,
    NotConnected,
    NotPaired,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "t")]
pub enum ClientMsg {
    Pair { code: String },
    Auth { token: String },
    Trigger { action: String },
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "t")]
pub enum ServerMsg {
    NeedPairing,
    Paired { token: String },
    Link { status: LinkStatus },
    Actions { list: Vec<ActionInfo> },
    State { state: Box<ShipState> },
    Result { action: String, outcome: TriggerOutcome },
}
