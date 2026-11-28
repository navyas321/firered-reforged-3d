fn main() {
    // Icon and manifest (per-user, no UAC prompt, DPI-aware) into the exe's resources.
    println!("cargo:rerun-if-changed=assets/setup.rc");
    println!("cargo:rerun-if-changed=assets/setup.manifest");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    embed_resource::compile("assets/setup.rc", embed_resource::NONE).manifest_required().unwrap();
}
