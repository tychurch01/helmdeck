use futures_util::{SinkExt, StreamExt};
use helmdeck_server::config::Config;
use helmdeck_server::link::{GameLink, LinkConfig};
use helmdeck_server::mock::{demo_actions, MockGame, MockHandle};
use helmdeck_server::pairing::Pairing;
use helmdeck_server::web::router;
use helmdeck_shared::protocol::{ClientMsg, LinkStatus, ServerMsg, TriggerOutcome};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio_tungstenite::tungstenite::Message;

const PASS: &str = "very-secret-passphrase";

struct Env {
    url: String,
    code: String,
    mock: MockHandle,
    saved: Arc<Mutex<Vec<String>>>,
}

async fn env() -> Env {
    let (gaddr, mock) = MockGame::start(PASS, demo_actions()).await;
    let link = GameLink::spawn(LinkConfig { addr: gaddr.to_string(), passphrase: PASS.into() });
    let mut st = link.status();
    tokio::time::timeout(Duration::from_secs(5), st.wait_for(|s| *s == LinkStatus::Connected)).await.unwrap().unwrap();
    let pairing = Arc::new(Mutex::new(Pairing::new(vec![])));
    let code = pairing.lock().unwrap().code().to_string();
    let saved = Arc::new(Mutex::new(vec![]));
    let s2 = saved.clone();
    let app = router(link, pairing, Arc::new(move |t: Vec<String>| *s2.lock().unwrap() = t));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    Env { url: format!("ws://{addr}/ws"), code, mock, saved }
}

type Ws = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

async fn send(ws: &mut Ws, m: ClientMsg) {
    ws.send(Message::Text(serde_json::to_string(&m).unwrap().into())).await.unwrap();
}

async fn recv(ws: &mut Ws, log: &mut Vec<String>) -> ServerMsg {
    loop {
        let m = tokio::time::timeout(Duration::from_secs(5), ws.next()).await.expect("recv timeout").unwrap().unwrap();
        if let Message::Text(t) = m {
            log.push(t.to_string());
            return serde_json::from_str(&t).unwrap();
        }
    }
}

async fn recv_until(ws: &mut Ws, log: &mut Vec<String>, pred: impl Fn(&ServerMsg) -> bool) -> ServerMsg {
    loop {
        let m = recv(ws, log).await;
        if pred(&m) {
            return m;
        }
    }
}

async fn paired(e: &Env, log: &mut Vec<String>) -> (Ws, String) {
    let (mut ws, _) = tokio_tungstenite::connect_async(&e.url).await.unwrap();
    assert_eq!(recv(&mut ws, log).await, ServerMsg::NeedPairing);
    send(&mut ws, ClientMsg::Pair { code: e.code.clone() }).await;
    let token = match recv(&mut ws, log).await {
        ServerMsg::Paired { token } => token,
        other => panic!("expected Paired, got {other:?}"),
    };
    (ws, token)
}

#[tokio::test]
async fn unpaired_socket_cannot_trigger() {
    let e = env().await;
    let mut log = vec![];
    let (mut ws, _) = tokio_tungstenite::connect_async(&e.url).await.unwrap();
    assert_eq!(recv(&mut ws, &mut log).await, ServerMsg::NeedPairing);
    send(&mut ws, ClientMsg::Trigger { action: "v_lights".into() }).await;
    let r = recv_until(&mut ws, &mut log, |m| matches!(m, ServerMsg::Result { .. })).await;
    assert_eq!(r, ServerMsg::Result { action: "v_lights".into(), outcome: TriggerOutcome::NotPaired });
    assert!(e.mock.triggered().is_empty());
}

#[tokio::test]
async fn pair_with_code_returns_token_then_trigger_works() {
    let e = env().await;
    let mut log = vec![];
    let (mut ws, token) = paired(&e, &mut log).await;
    assert_eq!(token.len(), 64);
    assert_eq!(*e.saved.lock().unwrap(), vec![token.clone()]);
    send(&mut ws, ClientMsg::Trigger { action: "v_lights".into() }).await;
    let r = recv_until(&mut ws, &mut log, |m| matches!(m, ServerMsg::Result { .. })).await;
    assert_eq!(r, ServerMsg::Result { action: "v_lights".into(), outcome: TriggerOutcome::Ok });
    assert_eq!(e.mock.triggered(), vec![("v_lights".to_string(), None)]);

    // the token works on a fresh socket
    let (mut ws2, _) = tokio_tungstenite::connect_async(&e.url).await.unwrap();
    assert_eq!(recv(&mut ws2, &mut log).await, ServerMsg::NeedPairing);
    send(&mut ws2, ClientMsg::Auth { token }).await;
    recv_until(&mut ws2, &mut log, |m| matches!(m, ServerMsg::Link { .. })).await;
}

#[tokio::test]
async fn wrong_code_rejected() {
    let e = env().await;
    let mut log = vec![];
    let (mut ws, _) = tokio_tungstenite::connect_async(&e.url).await.unwrap();
    recv(&mut ws, &mut log).await;
    let wrong = if e.code == "000000" { "111111" } else { "000000" };
    send(&mut ws, ClientMsg::Pair { code: wrong.into() }).await;
    assert_eq!(recv(&mut ws, &mut log).await, ServerMsg::NeedPairing);
    assert!(e.saved.lock().unwrap().is_empty());
}

#[tokio::test]
async fn garbage_token_needs_pairing() {
    let e = env().await;
    let mut log = vec![];
    let (mut ws, _) = tokio_tungstenite::connect_async(&e.url).await.unwrap();
    recv(&mut ws, &mut log).await;
    send(&mut ws, ClientMsg::Auth { token: "nope".into() }).await;
    assert_eq!(recv(&mut ws, &mut log).await, ServerMsg::NeedPairing);
    send(&mut ws, ClientMsg::Trigger { action: "v_lights".into() }).await;
    let r = recv_until(&mut ws, &mut log, |m| matches!(m, ServerMsg::Result { .. })).await;
    assert!(matches!(r, ServerMsg::Result { outcome: TriggerOutcome::NotPaired, .. }));
}

#[tokio::test]
async fn state_pushed_after_auth() {
    let e = env().await;
    let mut log = vec![];
    let (mut ws, _) = paired(&e, &mut log).await;
    let (mut got_state, mut got_actions) = (false, false);
    while !(got_state && got_actions) {
        match recv(&mut ws, &mut log).await {
            ServerMsg::State { state } if state.in_vehicle => {
                assert_eq!(state.ship_name, "Mock Ship");
                got_state = true;
            }
            ServerMsg::Actions { list } if !list.is_empty() => got_actions = true,
            _ => {}
        }
    }
}

#[tokio::test]
async fn config_roundtrip_keeps_passphrase_out_of_messages() {
    let e = env().await;
    let mut log = vec![];
    let (mut ws, _) = paired(&e, &mut log).await;
    send(&mut ws, ClientMsg::Trigger { action: "v_lights".into() }).await;
    recv_until(&mut ws, &mut log, |m| matches!(m, ServerMsg::Result { .. })).await;
    assert!(log.len() > 3);
    assert!(log.iter().any(|m| m.contains("\"t\":\"State\"")));
    assert!(log.iter().all(|m| !m.contains(PASS)));

    let path = std::env::temp_dir().join(format!("helmdeck-test-{}.toml", std::process::id()));
    let cfg = Config { passphrase: Some(PASS.into()), tokens: vec!["abc".into()], ..Config::default() };
    cfg.save(&path).unwrap();
    let back = Config::load_or_default(&path);
    assert_eq!(back.passphrase.as_deref(), Some(PASS));
    assert_eq!(back.tokens, vec!["abc".to_string()]);
    assert_eq!(back.game_addr, "127.0.0.1:2942");
    assert_eq!(back.web_port, 7878);
    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn cross_site_websocket_is_refused() {
    use tokio_tungstenite::tungstenite::client::IntoClientRequest;
    let e = env().await;
    let mut req = e.url.as_str().into_client_request().unwrap();
    req.headers_mut().insert("origin", "https://evil.example".parse().unwrap());
    assert!(tokio_tungstenite::connect_async(req).await.is_err(), "foreign Origin must be rejected");

    let mut req = e.url.as_str().into_client_request().unwrap();
    let host = req.headers()["host"].to_str().unwrap().to_string();
    req.headers_mut().insert("origin", format!("http://{host}").parse().unwrap());
    assert!(tokio_tungstenite::connect_async(req).await.is_ok(), "same-origin page must connect");
}
