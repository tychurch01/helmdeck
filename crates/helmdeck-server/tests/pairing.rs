use helmdeck_server::pairing::{Pairing, MAX_MISSES};
use std::sync::{Arc, Mutex};

fn wrong(code: &str) -> String {
    format!("{:06}", (code.parse::<u32>().unwrap() + 1) % 1_000_000)
}

#[test]
fn code_is_single_use() {
    let mut p = Pairing::new(vec![]);
    let code = p.code().to_string();
    assert!(p.pair(&code).is_some());
    assert_ne!(p.code(), code, "code must change after a successful pair");
    assert!(p.pair(&code).is_none(), "old code must not pair a second phone");
}

#[test]
fn code_rotates_after_too_many_misses_across_all_sockets() {
    let shown = Arc::new(Mutex::new(Vec::<String>::new()));
    let s2 = shown.clone();
    let mut p = Pairing::new(vec![]);
    p.set_on_new_code(move |c| s2.lock().unwrap().push(c.to_string()));
    let code = p.code().to_string();
    for _ in 0..MAX_MISSES {
        assert!(p.pair(&wrong(&code)).is_none());
    }
    assert_ne!(p.code(), code, "code must rotate after {MAX_MISSES} misses");
    assert_eq!(shown.lock().unwrap().as_slice(), [p.code().to_string()]);
    assert!(p.pair(&code).is_none(), "the guessed-at code is dead");
}
