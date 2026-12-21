//! Windows resources for the setup exe: icon, manifest (per-user, no UAC prompt, DPI-aware) and
//! the version block Windows shows (Task Manager, SmartScreen, file properties). The version comes
//! from the repository's VERSION file, so it never needs editing here.

use std::path::Path;
use std::process::Command;

/// D-1039: Setup's recipe table is made here, from the row files (installer/recipes) by tools/join_recipes.py, into OUT_DIR/recipes.json; notes.rs embeds
/// that file. It is in no commit. A build with no Python, or a join that fails, stops by name: never an empty or old table.
fn recipes(root: &Path) {
    let (script, rows) = (root.join("../tools/join_recipes.py"), root.join("recipes"));
    let out = Path::new(&std::env::var("OUT_DIR").unwrap()).join("recipes.json");
    println!("cargo:rerun-if-changed={}", script.display());
    println!("cargo:rerun-if-changed={}", rows.display());
    let run = Command::new("python").arg(&script).arg("--out").arg(&out).output()
        .unwrap_or_else(|e| panic!("recipes: cannot run python to join installer/recipes ({e}): Python must be on the PATH of every build"));
    assert!(run.status.success(), "recipes: tools/join_recipes.py failed: {}{}", String::from_utf8_lossy(&run.stdout), String::from_utf8_lossy(&run.stderr));
}

fn main() {
    // Asked when the script runs, not when it was compiled: a build folder shared by several work trees keeps the compiled script, and the folder of the
    // tree that compiled it first would give its rows to every other tree.
    let root = std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets it");
    let root = Path::new(&root);
    recipes(root);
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
