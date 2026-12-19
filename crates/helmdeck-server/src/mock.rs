//! A fake Star Citizen telemetry service for tests and `--mock` demos.
//! Mirrors the real service's auth, 200 ms rate limit and holdable rule.
use helmdeck_proto::v1 as pb;
use pb::game_telemetry_service_server::{GameTelemetryService, GameTelemetryServiceServer};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::oneshot;
use tokio_stream::{Stream, StreamExt};
use tonic::{Request, Response, Status};

struct Inner {
    passphrase: String,
    actions: Vec<pb::TriggerableAction>,
    frame: Mutex<pb::TelemetryStreamResponse>,
    triggered: Mutex<Vec<(String, Option<u32>)>>,
    last: Mutex<HashMap<String, Instant>>,
}

impl Inner {
    fn check(&self, md: &tonic::metadata::MetadataMap) -> Result<(), Status> {
        let want = format!("Bearer {}", self.passphrase);
        match md.get("authorization").and_then(|v| v.to_str().ok()) {
            Some(v) if v == want => Ok(()),
            _ => Err(Status::unauthenticated("bad passphrase")),
        }
    }
}

#[derive(Clone)]
struct Svc(Arc<Inner>);

type FrameStream = Pin<Box<dyn Stream<Item = Result<pb::TelemetryStreamResponse, Status>> + Send>>;

#[tonic::async_trait]
impl GameTelemetryService for Svc {
    type TelemetryStreamStream = FrameStream;

    async fn telemetry_stream(
        &self,
        req: Request<pb::TelemetryStreamRequest>,
    ) -> Result<Response<FrameStream>, Status> {
        self.0.check(req.metadata())?;
        let inner = self.0.clone();
        let mut seq = 0u64;
        let s = tokio_stream::wrappers::IntervalStream::new(tokio::time::interval(Duration::from_millis(50))).map(
            move |_| {
                seq += 1;
                let mut f = inner.frame.lock().unwrap().clone();
                f.header = Some(pb::FrameHeader { sequence: seq, game_time_unix_ms: 0 });
                Ok(f)
            },
        );
        Ok(Response::new(Box::pin(s)))
    }

    async fn trigger_game_action(
        &self,
        req: Request<pb::TriggerGameActionRequest>,
    ) -> Result<Response<pb::TriggerGameActionResponse>, Status> {
        self.0.check(req.metadata())?;
        let r = req.into_inner();
        use pb::TriggerGameActionStatus as S;
        let status = match self.0.actions.iter().find(|a| a.action_name == r.action_name) {
            None => S::UnknownAction,
            Some(a) if r.hold_ms.unwrap_or(0) > 0 && !a.holdable => S::HoldNotAllowed,
            Some(_) => {
                let mut last = self.0.last.lock().unwrap();
                let now = Instant::now();
                match last.get(&r.action_name) {
                    Some(t) if now.duration_since(*t) < Duration::from_millis(200) => S::RateLimited,
                    _ => {
                        last.insert(r.action_name.clone(), now);
                        self.0.triggered.lock().unwrap().push((r.action_name.clone(), r.hold_ms));
                        S::Ok
                    }
                }
            }
        };
        Ok(Response::new(pb::TriggerGameActionResponse { status: status as i32, message: String::new() }))
    }

    async fn list_triggerable_actions(
        &self,
        req: Request<pb::ListTriggerableActionsRequest>,
    ) -> Result<Response<pb::ListTriggerableActionsResponse>, Status> {
        self.0.check(req.metadata())?;
        Ok(Response::new(pb::ListTriggerableActionsResponse { actions: self.0.actions.clone() }))
    }
}

pub struct MockGame;

pub struct MockHandle {
    inner: Arc<Inner>,
    shutdown: Option<oneshot::Sender<()>>,
}

impl MockHandle {
    pub fn set_frame(&self, f: pb::TelemetryStreamResponse) {
        *self.inner.frame.lock().unwrap() = f;
    }
    pub fn triggered(&self) -> Vec<(String, Option<u32>)> {
        self.inner.triggered.lock().unwrap().clone()
    }
    pub fn shutdown(&mut self) {
        if let Some(tx) = self.shutdown.take() {
            let _ = tx.send(());
        }
    }
}

impl Drop for MockHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

impl MockGame {
    /// Start on an ephemeral loopback port.
    pub async fn start(passphrase: &str, actions: Vec<pb::TriggerableAction>) -> (SocketAddr, MockHandle) {
        Self::start_on("127.0.0.1:0".parse().unwrap(), passphrase, actions).await
    }

    pub async fn start_on(
        addr: SocketAddr,
        passphrase: &str,
        actions: Vec<pb::TriggerableAction>,
    ) -> (SocketAddr, MockHandle) {
        let listener = tokio::net::TcpListener::bind(addr).await.expect("bind mock");
        let addr = listener.local_addr().unwrap();
        let inner = Arc::new(Inner {
            passphrase: passphrase.to_string(),
            actions,
            frame: Mutex::new(demo_frame()),
            triggered: Mutex::new(Vec::new()),
            last: Mutex::new(HashMap::new()),
        });
        let (tx, rx) = oneshot::channel();
        let svc = GameTelemetryServiceServer::new(Svc(inner.clone()));
        tokio::spawn(async move {
            let _ = tonic::transport::Server::builder()
                .add_service(svc)
                .serve_with_incoming_shutdown(tokio_stream::wrappers::TcpListenerStream::new(listener), async {
                    let _ = rx.await;
                })
                .await;
        });
        (addr, MockHandle { inner, shutdown: Some(tx) })
    }
}

/// Every ready-made action, plus `v_invoke_ping` marked holdable.
pub fn demo_actions() -> Vec<pb::TriggerableAction> {
    helmdeck_shared::catalog::all_actions()
        .into_iter()
        .map(|(action, category, holdable)| pb::TriggerableAction {
            action_name: action.to_string(),
            category: category.to_string(),
            holdable,
        })
        .collect()
}

/// A plausible ship for demos: landed, gear down, lights on, NAV mode.
pub fn demo_frame() -> pb::TelemetryStreamResponse {
    let on = |a| Some(pb::Availability { enabled: true, active: a });
    pb::TelemetryStreamResponse {
        actor: Some(pb::ActorFrame {
            state: Some(pb::ActorState {
                locomotion: pb::ActorLocomotionState::Seated as i32,
                crew_role: pb::ActorCrewRole::Pilot as i32,
                operator_mode: Some(pb::ActorOperatorMode::Flight as i32),
                tracked_contract: Some(pb::ActorContract {
                    revision: 1,
                    details: Some(pb::ContractDetails {
                        contract_id: "demo".into(),
                        title: "Covalex Local Delivery".into(),
                        giver_name: "Covalex Shipping".into(),
                        current_objective: Some(pb::ContractObjective { text: "Deliver 3/5 boxes to Area18".into() }),
                        objectives_completed: 2,
                        objectives_total: 5,
                        ends_at_unix_ms: std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .ok()
                            .map(|d| d.as_millis() as i64 + 45 * 60 * 1000),
                    }),
                }),
                ..Default::default()
            }),
            ..Default::default()
        }),
        game: Some(pb::GameFrame { state: pb::GameState::InGame as i32, ..Default::default() }),
        vehicle: Some(pb::VehicleFrame {
            state: Some(pb::VehicleState {
                name: "Mock Ship".into(),
                lights_enabled: true,
                doors: Some(pb::VehicleDoorState {
                    open_state: pb::vehicle_door_state::DoorOpenState::Closed as i32,
                    lock_state: pb::vehicle_door_state::DoorLockState::Locked as i32,
                }),
                flight: Some(pb::VehicleFlight {
                    state: Some(pb::VehicleFlightState {
                        is_landed: true,
                        gear: Some(pb::VehicleComponentDeploymentState::Deployed as i32),
                        vtol: None,
                        transformation: None,
                    }),
                    settings: Some(pb::VehicleFlightSettings {
                        ifcs_coupled: on(true),
                        ifcs_esp: on(true),
                        ifcs_gravity_compensation: on(true),
                        ifcs_g_safe: on(true),
                        ifcs_cruise_mode: on(false),
                        ifcs_speed_limiter: on(true),
                        ifcs_proximity_assist: on(true),
                        ifcs_stability: on(true),
                        ifcs_core: on(true),
                        ifcs_command_behaviour: on(false),
                        ifcs_wind_compensation: on(true),
                        ..Default::default()
                    }),
                    instruments: Some(pb::VehicleFlightInstruments {
                        speed: 0.0,
                        hydrogen_fuel: 0.82,
                        quantum_fuel: Some(0.64),
                        altitude: Some(312.0),
                        ..Default::default()
                    }),
                }),
                power: Some(pb::VehiclePowerState {
                    powerplants: true,
                    engines: true,
                    weapons: false,
                    coolers: true,
                    life_support: true,
                    gravity_generators: true,
                    sensors: true,
                    shield_generators: true,
                    shield_emitters: true,
                }),
                shields: Some(pb::VehicleShields { level: 1.0, faces: vec![1.0, 1.0, 0.9, 1.0] }),
                health: Some(0.97),
                master_mode: Some(pb::VehicleMasterModeState {
                    mode: pb::VehicleMasterMode::Navigation as i32,
                    spooled: true,
                }),
                quantum_travel: Some(pb::VehicleQuantumTravel {
                    state: pb::QuantumTravelState::Idle as i32,
                    ..Default::default()
                }),
                ..Default::default()
            }),
        }),
        ..Default::default()
    }
}
