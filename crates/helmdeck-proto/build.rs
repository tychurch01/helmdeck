fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Pure-Rust protobuf compilation (no protoc binary needed).
    println!("cargo:rerun-if-changed=vendor/proto");
    let fds = protox::compile(["sc/game/telemetry/v1/api.proto"], ["vendor/proto"])?;
    tonic_prost_build::configure()
        .build_client(true)
        .build_server(true)
        .compile_fds(fds)?;
    Ok(())
}
