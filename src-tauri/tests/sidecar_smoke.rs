use std::path::PathBuf;

#[tokio::test]
#[ignore = "spawns real Headless Throne.exe sidecar from src-tauri/binaries"]
async fn live_headless_sidecar_smoke_test() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let bin_dir = manifest_dir.join("binaries");
    assert!(
        bin_dir.join("Throne.exe").exists(),
        "expected Throne.exe in {}",
        bin_dir.display()
    );

    let temp_data_dir = std::env::temp_dir().join(format!(
        "aether-smoke-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&temp_data_dir);
    std::fs::create_dir_all(&temp_data_dir).expect("create temp data dir");

    let (handle, client) = aether_lib::sidecar::start_standalone(bin_dir, temp_data_dir.clone())
        .await
        .expect("start standalone headless Throne sidecar");

    let sidecar_status = handle.status();
    println!("sidecar_status = {sidecar_status:?}");
    assert!(sidecar_status.job_object_active, "Job Object must be active on Windows");
    assert!(sidecar_status.binaries_present, "real binaries must be detected");

    let status = client
        .get_status()
        .await
        .expect("GET /v1/status over encrypted ChaCha20-Poly1305 RPC");
    println!("throne status = {status:?}");
    assert!(
        status.capabilities.headless,
        "Throne must report capabilities.headless == true"
    );

    handle.shutdown().await;
    let _ = std::fs::remove_dir_all(&temp_data_dir);
}
