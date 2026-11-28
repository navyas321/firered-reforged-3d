//! Windows resources for the setup exe: icon, manifest (per-user, no UAC prompt, DPI-aware) and
//! the version block Windows shows (Task Manager, SmartScreen, file properties). The version comes
//! from the repository's VERSION file, so it never needs editing here.

use std::path::Path;

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let version_file = root.join("../VERSION");
    println!("cargo:rerun-if-changed={}", version_file.display());
    println!("cargo:rerun-if-changed=assets/setup.rc.in");
    println!("cargo:rerun-if-changed=assets/setup.manifest");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    let version = std::fs::read_to_string(&version_file).unwrap_or_else(|_| "0.0.0".into());
    let version = version.trim();
    let mut parts: Vec<u32> = version.split(['.', '-', '+']).take(3).map(|p| p.parse().unwrap_or(0)).collect();
    parts.resize(3, 0);
    let numeric = format!("{},{},{},0", parts[0], parts[1], parts[2]);
    let assets = root.join("assets").to_string_lossy().replace('\\', "/");
    let template = std::fs::read_to_string(root.join("assets/setup.rc.in")).expect("assets/setup.rc.in");
    let rc = template.replace("@ASSETS@", &assets).replace("@VERSION@", version).replace("@VERSION_NUM@", &numeric);
    let out = Path::new(&std::env::var("OUT_DIR").unwrap()).join("setup.rc");
    std::fs::write(&out, rc).unwrap();
    embed_resource::compile(&out, embed_resource::NONE).manifest_required().unwrap();
}
