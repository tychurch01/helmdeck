//! `cargo xtask dist`: build the phone UI to WASM, then the release exe with it embedded.
use std::path::{Path, PathBuf};
use std::process::Command;

fn cargo() -> Command {
    Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
}

fn run(cmd: &mut Command) {
    let status = cmd.status().expect("failed to run cargo");
    if !status.success() {
        std::process::exit(status.code().unwrap_or(1));
    }
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
}

fn target_dir() -> PathBuf {
    let out = cargo().args(["metadata", "--format-version", "1", "--no-deps"]).output().expect("cargo metadata");
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).expect("metadata json");
    PathBuf::from(v["target_directory"].as_str().expect("target_directory"))
}

fn dist() {
    let root = workspace_root();
    let ui = root.join("crates").join("helmdeck-ui");
    let out = ui.join("dist");

    println!("== building phone UI (wasm32)");
    run(cargo().current_dir(&root).args(["build", "-p", "helmdeck-ui", "--release", "--target", "wasm32-unknown-unknown"]));

    let wasm = target_dir().join("wasm32-unknown-unknown").join("release").join("helmdeck-ui.wasm");
    let _ = std::fs::remove_dir_all(&out);
    std::fs::create_dir_all(&out).unwrap();
    println!("== wasm-bindgen -> {}", out.display());
    wasm_bindgen_cli_support::Bindgen::new()
        .input_path(&wasm)
        .web(true)
        .expect("web target")
        .out_name("helmdeck_ui")
        .typescript(false)
        .generate(&out)
        .expect("wasm-bindgen failed");
    for f in ["index.html", "style.css", "manifest.json"] {
        std::fs::copy(ui.join(f), out.join(f)).unwrap();
    }

    println!("== building helmdeck.exe (release, UI embedded)");
    run(cargo().current_dir(&root).args(["build", "-p", "helmdeck-server", "--release"]));
    println!("== done: {}", target_dir().join("release").join("helmdeck.exe").display());
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("dist") => dist(),
        _ => {
            eprintln!("usage: cargo xtask dist");
            std::process::exit(2);
        }
    }
}
