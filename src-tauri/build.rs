fn main() {
    tauri_build::build();
    // tauri-build only tracks tauri.conf.json + capabilities; without this the
    // embedded frontend goes stale whenever web/ files change.
    println!("cargo:rerun-if-changed=../web");
}