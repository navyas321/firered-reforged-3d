//! D-1039: Setup's recipe table is made here, from the row files (installer/recipes) by tools/join_recipes.py, into OUT_DIR/recipes.json; the
//! game embeds that file (lib.rs RECIPES, re-exported from this crate). It is in no commit. A build with no Python, or a join that fails, stops by
//! name: never an empty or old table.
use std::path::Path;
use std::process::Command;

fn main() {
    let repo = Path::new(&std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets it")).join("..").join("..");
    let (script, rows) = (repo.join("tools").join("join_recipes.py"), repo.join("installer").join("recipes"));
    let out = Path::new(&std::env::var("OUT_DIR").expect("cargo sets it")).join("recipes.json");
    println!("cargo:rerun-if-changed={}", script.display());
    println!("cargo:rerun-if-changed={}", rows.display());
    let run = Command::new("python").arg(&script).arg("--out").arg(&out).output()
        .unwrap_or_else(|e| panic!("recipes: cannot run python to join installer/recipes ({e}): Python must be on the PATH of every build"));
    assert!(run.status.success(), "recipes: tools/join_recipes.py failed: {}{}", String::from_utf8_lossy(&run.stdout), String::from_utf8_lossy(&run.stderr));
}
