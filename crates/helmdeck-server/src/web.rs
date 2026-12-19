//! Phone-facing HTTP server: static UI + WebSocket protocol.
use crate::link::GameLink;
use crate::pairing::Pairing;
use axum::body::Body;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::State;
use axum::http::{header, HeaderMap, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use futures_util::{SinkExt, StreamExt};
use helmdeck_shared::protocol::{ClientMsg, ServerMsg, TriggerOutcome};
use rust_embed::RustEmbed;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::mpsc;

#[derive(RustEmbed)]
#[folder = "../helmdeck-ui/dist"]
#[allow_missing = true]
struct Assets;

pub type TokenSink = Arc<dyn Fn(Vec<String>) + Send + Sync>;

#[derive(Clone)]
struct App {
    link: GameLink,
    pairing: Arc<Mutex<Pairing>>,
    on_new_token: TokenSink,
}

const STATE_INTERVAL: Duration = Duration::from_millis(100); // ≤10 Hz to phones
const MAX_BAD_PAIRS: u32 = 5;

pub fn router(link: GameLink, pairing: Arc<Mutex<Pairing>>, on_new_token: TokenSink) -> Router {
    Router::new()
        .route("/ws", get(ws))
        .fallback(get(asset))
        .with_state(App { link, pairing, on_new_token })
}

async fn asset(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    let path = if path.is_empty() { "index.html" } else { path };
    let (file, path) = match Assets::get(path) {
        Some(f) => (f, path),
        None => match Assets::get("index.html") {
            Some(f) => (f, "index.html"),
            None => return (StatusCode::NOT_FOUND, "UI not built: run `cargo xtask dist`").into_response(),
        },
    };
    let mime = mime_guess::from_path(path).first_or_octet_stream();
    Response::builder()
        .header(header::CONTENT_TYPE, mime.as_ref())
        .header(header::CACHE_CONTROL, "no-cache")
        .body(Body::from(file.data.into_owned()))
        .unwrap()
}

/// A browser always sends Origin; refuse pages from other sites (cross-site WebSocket).
fn same_origin(headers: &HeaderMap) -> bool {
    let Some(origin) = headers.get(header::ORIGIN) else { return true };
    let host = headers.get(header::HOST).and_then(|h| h.to_str().ok());
    let origin_host = origin.to_str().ok().and_then(|o| o.split_once("://")).map(|(_, rest)| rest.trim_end_matches('/'));
    matches!((origin_host, host), (Some(o), Some(h)) if o.eq_ignore_ascii_case(h))
}

async fn ws(upgrade: WebSocketUpgrade, headers: HeaderMap, State(app): State<App>) -> Response {
    if !same_origin(&headers) {
        return (StatusCode::FORBIDDEN, "cross-site connection refused").into_response();
    }
    upgrade.on_upgrade(move |socket| client(socket, app))
}

async fn client(socket: WebSocket, app: App) {
    let (mut sink, mut stream) = socket.split();
    let (out, mut out_rx) = mpsc::channel::<ServerMsg>(64);
    let writer = tokio::spawn(async move {
        while let Some(m) = out_rx.recv().await {
            let Ok(text) = serde_json::to_string(&m) else { continue };
            if sink.send(Message::Text(text.into())).await.is_err() {
                break;
            }
        }
    });

    if authenticate(&mut stream, &out, &app).await {
        serve_paired(&mut stream, &out, &app).await;
    }
    drop(out);
    let _ = writer.await;
}

fn parse(msg: Message) -> Option<ClientMsg> {
    match msg {
        Message::Text(t) => serde_json::from_str(&t).ok(),
        _ => None,
    }
}

/// Until the phone pairs or presents a known token, only Pair/Auth are honoured.
async fn authenticate(
    stream: &mut futures_util::stream::SplitStream<WebSocket>,
    out: &mpsc::Sender<ServerMsg>,
    app: &App,
) -> bool {
    let _ = out.send(ServerMsg::NeedPairing).await;
    let mut bad = 0;
    while let Some(Ok(msg)) = stream.next().await {
        let Some(m) = parse(msg) else { continue };
        match m {
            ClientMsg::Pair { code } => {
                let paired = {
                    let mut p = app.pairing.lock().unwrap();
                    p.pair(&code).map(|t| (t, p.tokens()))
                };
                match paired {
                    Some((token, tokens)) => {
                        (app.on_new_token)(tokens);
                        let _ = out.send(ServerMsg::Paired { token }).await;
                        return true;
                    }
                    None => {
                        bad += 1;
                        tokio::time::sleep(Duration::from_millis(500)).await;
                        if bad >= MAX_BAD_PAIRS {
                            return false;
                        }
                        let _ = out.send(ServerMsg::NeedPairing).await;
                    }
                }
            }
            ClientMsg::Auth { token } => {
                if app.pairing.lock().unwrap().check(&token) {
                    return true;
                }
                let _ = out.send(ServerMsg::NeedPairing).await;
            }
            ClientMsg::Trigger { action } => {
                let _ = out.send(ServerMsg::Result { action, outcome: TriggerOutcome::NotPaired }).await;
            }
        }
    }
    false
}

async fn serve_paired(
    stream: &mut futures_util::stream::SplitStream<WebSocket>,
    out: &mpsc::Sender<ServerMsg>,
    app: &App,
) {
    let mut status = app.link.status();
    let mut actions = app.link.actions();
    let mut state = app.link.state();
    let v = *status.borrow_and_update();
    let _ = out.send(ServerMsg::Link { status: v }).await;
    let v = actions.borrow_and_update().clone();
    let _ = out.send(ServerMsg::Actions { list: v }).await;
    let v = state.borrow_and_update().clone();
    let _ = out.send(ServerMsg::State { state: Box::new(v) }).await;
    let mut tick = tokio::time::interval(STATE_INTERVAL);

    loop {
        tokio::select! {
            msg = stream.next() => {
                let Some(Ok(msg)) = msg else { return };
                if let Some(ClientMsg::Trigger { action }) = parse(msg) {
                    let link = app.link.clone();
                    let out = out.clone();
                    tokio::spawn(async move {
                        let outcome = link.trigger(&action).await;
                        println!("Tap: {action} -> {outcome:?}");
                        let _ = out.send(ServerMsg::Result { action, outcome }).await;
                    });
                }
            }
            r = status.changed() => {
                if r.is_err() { return }
                let v = *status.borrow_and_update();
                let _ = out.send(ServerMsg::Link { status: v }).await;
            }
            r = actions.changed() => {
                if r.is_err() { return }
                let v = actions.borrow_and_update().clone();
                let _ = out.send(ServerMsg::Actions { list: v }).await;
            }
            _ = tick.tick() => {
                if state.has_changed().unwrap_or(false) {
                    let v = state.borrow_and_update().clone();
                    let _ = out.send(ServerMsg::State { state: Box::new(v) }).await;
                }
            }
        }
    }
}
