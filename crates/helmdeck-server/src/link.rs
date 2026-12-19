//! Connection to the game's telemetry service: streams state, lists and triggers actions.
use crate::map::Mapper;
use helmdeck_proto::v1 as pb;
use helmdeck_shared::catalog;
use helmdeck_shared::protocol::{ActionInfo, LinkStatus, TriggerOutcome};
use helmdeck_shared::state::ShipState;
use pb::game_telemetry_service_client::GameTelemetryServiceClient;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::watch;
use tonic::transport::{Channel, Endpoint};
use tonic::{Code, Request};

const DEBOUNCE: Duration = Duration::from_millis(200);
const ACTION_REFRESH: Duration = Duration::from_secs(30);
const MAX_BACKOFF: Duration = Duration::from_secs(5);

pub struct LinkConfig {
    pub addr: String,
    pub passphrase: String,
}

struct Inner {
    addr: String,
    status: watch::Sender<LinkStatus>,
    state: watch::Sender<ShipState>,
    actions: watch::Sender<Vec<ActionInfo>>,
    passphrase: watch::Sender<String>,
    channel: Mutex<Option<Channel>>,
    last: Mutex<HashMap<String, Instant>>,
}

/// Cheap to clone; all clones share one connection.
#[derive(Clone)]
pub struct GameLink {
    inner: Arc<Inner>,
}

fn authed<T>(msg: T, passphrase: &str) -> Request<T> {
    let mut r = Request::new(msg);
    if let Ok(v) = format!("Bearer {passphrase}").parse() {
        r.metadata_mut().insert("authorization", v);
    }
    r
}

/// What the run loop should do after a gRPC error.
enum After {
    WaitForNewPassphrase,
    Retry(Duration),
}

fn classify(code: Code) -> (LinkStatus, After) {
    match code {
        Code::Unauthenticated => (LinkStatus::BadPassphrase, After::WaitForNewPassphrase),
        Code::Unavailable => (LinkStatus::TelemetryUnavailable, After::Retry(Duration::ZERO)),
        Code::ResourceExhausted => (LinkStatus::Connecting, After::Retry(Duration::from_millis(1500))),
        _ => (LinkStatus::GameNotReachable, After::Retry(Duration::ZERO)),
    }
}

impl GameLink {
    pub fn spawn(cfg: LinkConfig) -> GameLink {
        let inner = Arc::new(Inner {
            addr: cfg.addr,
            status: watch::Sender::new(LinkStatus::Connecting),
            state: watch::Sender::new(ShipState::default()),
            actions: watch::Sender::new(Vec::new()),
            passphrase: watch::Sender::new(cfg.passphrase),
            channel: Mutex::new(None),
            last: Mutex::new(HashMap::new()),
        });
        tokio::spawn(run(inner.clone()));
        GameLink { inner }
    }

    pub fn status(&self) -> watch::Receiver<LinkStatus> {
        self.inner.status.subscribe()
    }
    pub fn state(&self) -> watch::Receiver<ShipState> {
        self.inner.state.subscribe()
    }
    pub fn actions(&self) -> watch::Receiver<Vec<ActionInfo>> {
        self.inner.actions.subscribe()
    }

    /// Replace the passphrase; reconnects (and resumes after `BadPassphrase`).
    pub fn set_passphrase(&self, p: String) {
        self.inner.passphrase.send_replace(p);
    }

    /// Trigger a game action on behalf of a deliberate tap.
    pub async fn trigger(&self, action: &str) -> TriggerOutcome {
        let Some(channel) = self.inner.channel.lock().unwrap().clone() else {
            return TriggerOutcome::NotConnected;
        };
        let Some(info) = self.inner.actions.borrow().iter().find(|a| a.action == action).cloned() else {
            return TriggerOutcome::UnknownAction;
        };
        {
            let mut last = self.inner.last.lock().unwrap();
            let now = Instant::now();
            if last.get(action).is_some_and(|t| now.duration_since(*t) < DEBOUNCE) {
                return TriggerOutcome::RateLimited;
            }
            last.insert(action.to_string(), now);
        }
        let hold_ms = if info.holdable { catalog::find(action).and_then(|b| b.hold_ms) } else { None };
        let pass = self.inner.passphrase.borrow().clone();
        let req = authed(pb::TriggerGameActionRequest { action_name: action.to_string(), hold_ms }, &pass);
        let mut client = GameTelemetryServiceClient::new(channel);
        match client.trigger_game_action(req).await {
            Ok(r) => {
                use pb::TriggerGameActionStatus as S;
                match S::try_from(r.into_inner().status).unwrap_or(S::Unspecified) {
                    S::Ok => TriggerOutcome::Ok,
                    S::UnknownAction => TriggerOutcome::UnknownAction,
                    S::MapInactive => TriggerOutcome::MapInactive,
                    S::RateLimited => TriggerOutcome::RateLimited,
                    S::HoldNotAllowed => TriggerOutcome::HoldNotAllowed,
                    S::Filtered => TriggerOutcome::Filtered,
                    S::Failed | S::Unspecified => TriggerOutcome::Failed,
                }
            }
            Err(_) => TriggerOutcome::Failed,
        }
    }
}

fn set_status(inner: &Inner, s: LinkStatus) {
    inner.status.send_if_modified(|cur| {
        let changed = *cur != s;
        *cur = s;
        changed
    });
}

fn clear(inner: &Inner) {
    *inner.channel.lock().unwrap() = None;
    inner.actions.send_replace(Vec::new());
    inner.state.send_replace(ShipState::default());
}

async fn refresh_actions(inner: &Inner, channel: &Channel, pass: &str) -> Result<(), tonic::Status> {
    let mut client = GameTelemetryServiceClient::new(channel.clone());
    let list = client
        .list_triggerable_actions(authed(pb::ListTriggerableActionsRequest {}, pass))
        .await?
        .into_inner()
        .actions
        .into_iter()
        .map(|a| ActionInfo { action: a.action_name, category: a.category, holdable: a.holdable })
        .collect::<Vec<_>>();
    // Telemetry works but the game exposes no actions: trigger setting is off.
    set_status(inner, if list.is_empty() { LinkStatus::ActionsDisabled } else { LinkStatus::Connected });
    inner.actions.send_if_modified(|cur| {
        let changed = *cur != list;
        *cur = list;
        changed
    });
    Ok(())
}

async fn run(inner: Arc<Inner>) {
    let mut pass_rx = inner.passphrase.subscribe();
    let mut backoff = Duration::from_millis(500);
    loop {
        let pass = pass_rx.borrow_and_update().clone();
        let after = session(&inner, &pass, &mut pass_rx, &mut backoff).await;
        clear(&inner);
        match after {
            After::WaitForNewPassphrase => {
                if pass_rx.changed().await.is_err() {
                    return;
                }
                backoff = Duration::from_millis(500);
            }
            After::Retry(min) => {
                let wait = backoff.max(min);
                tokio::select! {
                    _ = tokio::time::sleep(wait) => {}
                    r = pass_rx.changed() => if r.is_err() { return },
                }
                backoff = (backoff * 2).min(MAX_BACKOFF);
            }
        }
    }
}

/// One connection attempt and, if it succeeds, the streaming session.
async fn session(
    inner: &Inner,
    pass: &str,
    pass_rx: &mut watch::Receiver<String>,
    backoff: &mut Duration,
) -> After {
    if *inner.status.borrow() != LinkStatus::GameNotReachable {
        set_status(inner, LinkStatus::Connecting);
    }
    let endpoint = match Endpoint::from_shared(format!("http://{}", inner.addr)) {
        Ok(e) => e.connect_timeout(Duration::from_secs(2)),
        Err(_) => {
            set_status(inner, LinkStatus::GameNotReachable);
            return After::Retry(MAX_BACKOFF);
        }
    };
    let channel = match endpoint.connect().await {
        Ok(c) => c,
        Err(_) => {
            set_status(inner, LinkStatus::GameNotReachable);
            return After::Retry(Duration::ZERO);
        }
    };
    let mut client = GameTelemetryServiceClient::new(channel.clone());
    let mut stream = match client.telemetry_stream(authed(pb::TelemetryStreamRequest {}, pass)).await {
        Ok(r) => r.into_inner(),
        Err(e) => {
            let (st, after) = classify(e.code());
            set_status(inner, st);
            return after;
        }
    };
    if let Err(e) = refresh_actions(inner, &channel, pass).await {
        let (st, after) = classify(e.code());
        set_status(inner, st);
        return after;
    }
    *inner.channel.lock().unwrap() = Some(channel.clone());
    *backoff = Duration::from_millis(500);

    let mut refresh = tokio::time::interval(ACTION_REFRESH);
    refresh.tick().await;
    let mut mapper = Mapper::default();
    loop {
        tokio::select! {
            msg = stream.message() => match msg {
                Ok(Some(frame)) => {
                    let seat_changed = frame.events.as_ref().is_some_and(|e| e.events.iter().any(|ev| {
                        use pb::game_event::GameEventType as T;
                        matches!(T::try_from(ev.r#type), Ok(T::ActorEnterSeat | T::ActorLeaveSeat))
                    }));
                    let s = mapper.map(&frame);
                    inner.state.send_if_modified(|cur| {
                        let changed = *cur != s;
                        *cur = s;
                        changed
                    });
                    if seat_changed {
                        let _ = refresh_actions(inner, &channel, pass).await;
                    }
                }
                Ok(None) => {
                    set_status(inner, LinkStatus::GameNotReachable);
                    return After::Retry(Duration::ZERO);
                }
                Err(e) => {
                    let (st, after) = classify(e.code());
                    set_status(inner, st);
                    return after;
                }
            },
            _ = refresh.tick() => {
                if let Err(e) = refresh_actions(inner, &channel, pass).await {
                    let (st, after) = classify(e.code());
                    set_status(inner, st);
                    return after;
                }
            }
            _ = pass_rx.changed() => {
                // New passphrase: reconnect immediately with it.
                return After::Retry(Duration::ZERO);
            }
        }
    }
}

/// Whenever the game rejects the passphrase, ask for a new one with `ask` (run on a
/// blocking thread, e.g. reading stdin) until a valid line arrives, report it to
/// `on_new` (to save it), and hand it to the link. Ends when `ask` returns `None`.
pub async fn reprompt_on_reject<A, S>(link: GameLink, mut ask: A, on_new: S)
where
    A: FnMut() -> Option<String> + Send + 'static,
    S: Fn(&str) + Send + 'static,
{
    let mut st = link.status();
    loop {
        if st.wait_for(|s| *s == LinkStatus::BadPassphrase).await.is_err() {
            return;
        }
        let entered = loop {
            let Ok((a, line)) = tokio::task::spawn_blocking(move || {
                let line = ask();
                (ask, line)
            })
            .await
            else {
                return;
            };
            ask = a;
            let Some(line) = line else { return };
            let p = line.trim().to_string();
            if crate::config::valid_passphrase(&p) {
                break p;
            }
        };
        on_new(&entered);
        link.set_passphrase(entered);
        if st.wait_for(|s| *s != LinkStatus::BadPassphrase).await.is_err() {
            return;
        }
    }
}
