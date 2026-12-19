# Ledger — plan: docs/plans/2026-12-19-helmdeck.md
Ruling: no git repo and no commits (user rule: commit only when asked) — skill scripts (task-start/task-done/review-package) need git, so tasks are tracked here by hand and verified with cargo test — cost if wrong: no per-task diff ranges for review.
Pre-flight: T3 consumes T1 v1 types + T2 ShipState (match); T4 consumes T2 LinkStatus/TriggerOutcome/ActionInfo + T3 MockGame (match); T5 consumes T4 GameLink (match); T6 consumes T2 catalog/protocol (match). No conflicts.
Ruling: target-dir moved to short scratchpad path (.cargo/config.toml) — project path exceeds Windows MAX_PATH for linker — cost if wrong: build cache lost on scratchpad cleanup.
Task 1: complete (cargo test -p helmdeck-proto → 1 passed; no C-building deps)
Task 3: complete (cargo test -p helmdeck-server --test map → 4 passed)
Task 3: Ruling: MockGame::start/start_on are async (plan showed sync) — binding a tokio listener needs a runtime — cost if wrong: none.
Task 4: complete (cargo test -p helmdeck-server --test link → 7 passed)
Task 4: Ruling: status ActionsDisabled when telemetry connects but ListTriggerableActions is empty — SDK documents no explicit signal for trigger.actions.enabled=0 — cost if wrong: status pill may say Connected while taps fail.
Task 5: complete (cargo test -p helmdeck-server → 17 passed; helmdeck.exe builds)
Task 5: Ruling: test expectations fixed (Actions arrives before State; unchanged state is not re-sent) — tests assumed wrong order, server behaviour matches spec — cost if wrong: none.
Task 5: Ruling: pairing hardening beyond plan: 500 ms delay per wrong code, socket closed after 5 wrong codes — limits LAN brute force of the 6-digit code — cost if wrong: a fumbling user must reload after 5 typos.
Task 6: complete (cargo xtask dist → exit 0; e2e vs --mock in browser: pair, live state, lit indicators, tap→'Tap: v_lights -> Ok', double tap→RateLimited toast, All tab, token reconnect, help)
Task 6: Ruling: index.html passes module_or_path explicitly — wasm-bindgen 0.2.130 loader has no default wasm URL — cost if wrong: none.
Task 6: Ruling: added --config PATH option — lets tests/demo avoid writing the real %APPDATA% settings — cost if wrong: none.
Task 7: complete (cargo test --workspace → 26 passed; clippy -D warnings clean (host + wasm); dep audit: no cc/ring/openssl, only pure binding -sys crates; release exe e2e verified in Task 6)
Task 7: Ruling: LAN address picker (local-ip-address crate) ranks 192.168 > 172.16/12 > 10/8, drops CGNAT/virtual adapters, lists alternates — route-trick picked the user's VPN (10.2.0.2) — cost if wrong: user may need to try a listed alternate.
Final review: fresh reviewer (opus), verdict "not ready until C1".
Final: fixed C1 pairing brute force — single-use code, rotates after 10 global misses (shown on PC), Origin must match Host — tests pairing::code_is_single_use, pairing::code_rotates_after_too_many_misses_across_all_sockets, web::cross_site_websocket_is_refused RED→GREEN, suite 31/31
Final: fixed I1 passphrase needs restart — PC window re-prompts on BadPassphrase and saves — test reprompt::rejected_passphrase_is_asked_for_again_without_restart RED→GREEN, suite 31/31
Final: fixed I2 stale phone state on disconnect — UI clears ship/actions when socket closes — browser check RED (lit buttons after PC killed) → GREEN (greyed, "On foot"), reconnect verified; no automated test (UI crate is WASM-only)
Final: Ruling: no "allow this phone? y/n" console prompt — single-use + rotating code + Origin check closes the attack; a prompt would block startup flows — cost if wrong: a LAN attacker gets ~10 guesses per code shown.
Final: Ruling: unauthenticated non-browser clients (no Origin header) still allowed — phones' browsers always send Origin; scripts are bounded by the global miss limit — cost if wrong: none beyond C1 bound.
Final: Ruling: plaintext passphrase in %APPDATA% kept (reviewer declined) — DPAPI needs Windows FFI, against the pure-Rust rule — cost if wrong: local malware can read it.
Final: minor (deferred): M1 status flickers to Connecting on each retry; clear() resends empty state
Final: fixed after release: M2 — pill now says "Game not reachable"; help panel and PC window explain user.cfg and the restart (user hit this with no user.cfg)
Final: minor (deferred): M3 ActionsDisabled may show in menus/on foot if the game returns an empty list
Final: minor (deferred): M4 no auth timeout / connection cap / small max message size on unauthenticated sockets
Final: minor (deferred): M5 (partly fixed: save errors now logged, token list read under lock)
Final: minor (deferred): M6 no way to unpair phones except editing config.toml
Final: minor (deferred): M7 ws.rs leaks closures per reconnect attempt (one set per 2 s while PC offline)
Final: minor (deferred): M8 All tab rebuild can drop a tap mid-refresh
Final: minor (deferred): M9 bad --port / --config values silently ignored
Final: minor (deferred): M10 .cargo/config.toml hard-codes a per-user temp target-dir
Final: minor (deferred): M11 README support contact placeholder; no 18+ notice in the UI
Final: minor (deferred): M12 plain HTTP on LAN (disclosed in README)

## Quick controls (branch feat/quick-controls, 2026-12-19)
Task 1: complete — seat, operator mode, tracked mission (Mapper keeps details per revision); tests map 7/7.
Task 2: complete — catalog Home logic, power switches, nudges, Mining/Salvage tabs, danger hold; tests home 10/10.
Task 3: complete — phone Home, mission strip + mobiGlas, switches, drag controls, pinning, hold-to-confirm.
Task 4: complete — workspace 44/44, clippy host + wasm clean; mock checked in browser (switch sends set_on/off, drag 4 steps/1.2 s all Ok, long-press pins without tapping, Self Destruct only on 1.2 s hold, countdown ticks); live game read-only check: on-foot Home + real tracked bounty shown.
Ruling: old test asserted every action starts with v_ — live game has mobiglas, visor_wipe, toggleEquipHelmet, tractor_beam_* — relaxed to "no spaces" — cost if wrong: none.
Ruling: unknown-action link test used v_self_destruct, now a real catalog action — switched to a made-up id — cost if wrong: none.
Ruling: Missions cannot be accepted/selected from outside the game (no such action) — one-tap mobiGlas on the mission strip instead — cost if wrong: user expectation; noted in reply.
Final: self-review (no subagent requested). Found and fixed: Home/mission/power rebuilt on every 20 Hz ship update, which would cut off drags and long-presses in flight — now Memo-gated; verified the drag control keeps its DOM node across updates.
Final: minor (deferred): objective text with a blank game parameter ("Hostiles Remaining: ") shown without the number — trimmed colon only.
