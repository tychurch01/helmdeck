use helmdeck_server::config::valid_passphrase;
use helmdeck_server::link::{reprompt_on_reject, GameLink, LinkConfig};
use helmdeck_server::mock::{demo_actions, MockGame};
use helmdeck_shared::protocol::LinkStatus;
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[tokio::test]
async fn rejected_passphrase_is_asked_for_again_without_restart() {
    let (addr, _mock) = MockGame::start("secret", demo_actions()).await;
    let link = GameLink::spawn(LinkConfig { addr: addr.to_string(), passphrase: "wrong".into() });
    // The player types a bad line first, then the right passphrase.
    let mut answers = vec!["secret".to_string(), "".to_string()];
    let saved = Arc::new(Mutex::new(Vec::<String>::new()));
    let s2 = saved.clone();
    tokio::spawn(reprompt_on_reject(link.clone(), move || answers.pop(), move |p| s2.lock().unwrap().push(p.to_string())));

    let mut st = link.status();
    tokio::time::timeout(Duration::from_secs(8), st.wait_for(|s| *s == LinkStatus::Connected))
        .await
        .expect("link should recover after the passphrase is re-entered")
        .unwrap();
    assert_eq!(saved.lock().unwrap().as_slice(), ["secret".to_string()], "only the valid entry is saved");
}

#[test]
fn passphrase_rules() {
    assert!(valid_passphrase("abc DEF-123"));
    assert!(!valid_passphrase(""));
    assert!(!valid_passphrase(&"x".repeat(129)));
    assert!(!valid_passphrase("tab\there"));
}
