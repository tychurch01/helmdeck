use helmdeck_server::link::{GameLink, LinkConfig};
use helmdeck_server::mock::{demo_actions, MockGame};
use helmdeck_shared::protocol::{LinkStatus, TriggerOutcome};
use std::time::Duration;
use tokio::sync::watch;

async fn wait_for<T: Clone>(rx: &mut watch::Receiver<T>, secs: u64, pred: impl Fn(&T) -> bool) -> T {
    tokio::time::timeout(Duration::from_secs(secs), async {
        loop {
            {
                let v = rx.borrow_and_update().clone();
                if pred(&v) {
                    return v;
                }
            }
            rx.changed().await.expect("sender dropped");
        }
    })
    .await
    .expect("timed out waiting for condition")
}

async fn connected(pass: &str) -> (GameLink, helmdeck_server::mock::MockHandle) {
    let (addr, mock) = MockGame::start("secret", demo_actions()).await;
    let link = GameLink::spawn(LinkConfig { addr: addr.to_string(), passphrase: pass.into() });
    let mut st = link.status();
    wait_for(&mut st, 5, |s| *s == LinkStatus::Connected).await;
    let mut acts = link.actions();
    wait_for(&mut acts, 5, |a| !a.is_empty()).await;
    (link, mock)
}

#[tokio::test]
async fn streams_state_from_game() {
    let (link, _mock) = connected("secret").await;
    let mut s = link.state();
    let st = wait_for(&mut s, 5, |s| s.in_vehicle).await;
    assert_eq!(st.ship_name, "Mock Ship");
}

#[tokio::test]
async fn trigger_reaches_game() {
    let (link, mock) = connected("secret").await;
    assert_eq!(link.trigger("v_lights").await, TriggerOutcome::Ok);
    assert_eq!(mock.triggered(), vec![("v_lights".to_string(), None)]);
}

#[tokio::test]
async fn hold_sent_for_holdable() {
    let (link, mock) = connected("secret").await;
    assert_eq!(link.trigger("v_invoke_ping").await, TriggerOutcome::Ok);
    assert_eq!(mock.triggered(), vec![("v_invoke_ping".to_string(), Some(1500))]);
}

#[tokio::test]
async fn debounces_repeat_taps() {
    let (link, mock) = connected("secret").await;
    assert_eq!(link.trigger("v_lights").await, TriggerOutcome::Ok);
    assert_eq!(link.trigger("v_lights").await, TriggerOutcome::RateLimited);
    assert_eq!(mock.triggered().len(), 1);
    tokio::time::sleep(Duration::from_millis(250)).await;
    assert_eq!(link.trigger("v_lights").await, TriggerOutcome::Ok);
    assert_eq!(mock.triggered().len(), 2);
}

#[tokio::test]
async fn unknown_action_rejected_locally() {
    let (link, mock) = connected("secret").await;
    assert_eq!(link.trigger("v_not_offered_by_game").await, TriggerOutcome::UnknownAction);
    assert!(mock.triggered().is_empty());
}

#[tokio::test]
async fn bad_passphrase_stops_retrying() {
    let (addr, _mock) = MockGame::start("secret", demo_actions()).await;
    let link = GameLink::spawn(LinkConfig { addr: addr.to_string(), passphrase: "wrong".into() });
    let mut st = link.status();
    wait_for(&mut st, 5, |s| *s == LinkStatus::BadPassphrase).await;
    // stays put rather than flapping
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert_eq!(*link.status().borrow(), LinkStatus::BadPassphrase);
    assert_eq!(link.trigger("v_lights").await, TriggerOutcome::NotConnected);
    link.set_passphrase("secret".into());
    wait_for(&mut st, 5, |s| *s == LinkStatus::Connected).await;
}

#[tokio::test]
async fn connects_when_game_starts_later() {
    let addr = {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        l.local_addr().unwrap()
    };
    let link = GameLink::spawn(LinkConfig { addr: addr.to_string(), passphrase: "secret".into() });
    let mut st = link.status();
    wait_for(&mut st, 5, |s| *s == LinkStatus::GameNotReachable).await;
    let (_a, _mock) = MockGame::start_on(addr, "secret", demo_actions()).await;
    wait_for(&mut st, 8, |s| *s == LinkStatus::Connected).await;
}
