//! Stamps the game with the commit it was built from (FR3D_COMMIT), so each smoke's result file can say which
//! build wrote it (smoke_report.rs; tools/exe-stamp.ps1 reads the stamp out of the exe file): the full commit, with "-dirty-" and a hash of the changes when the game's
//! own files differ from it, or "unknown" without git.
use std::path::Path;
use std::process::Command;

/// The game's own files: a change in any of them since the commit makes the build "-dirty".
const PATHS: [&str; 7] = ["src", "shaders", "app", "app-base", "build.rs", "Cargo.toml", "Cargo.lock"];

fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// The first 12 digits of git's hash of the changes since the commit, so two different sets of uncommitted
/// changes give two different stamps (the stamp is carried in the exe; no script works it out again).
fn changes() -> Option<String> {
    let file = Path::new(&std::env::var("OUT_DIR").ok()?).join("changes.diff");
    let output = format!("--output={}", file.display());
    Command::new("git").args(["diff", "HEAD", &output, "--"]).args(PATHS).status().ok()?.success().then_some(())?;
    let hash = git(&["hash-object", &file.to_string_lossy()])?;
    Some(hash.get(..12)?.to_string())
}

/// T3: the one data folder the game's compiled-in data and the tests read (`FR3D_DATA_DIR`): FR3D_GAME_DATA when it is set (the folder
/// tools/make_data.ps1 made, and CI's own output), else the tree's own `data` folder.
fn game_data() {
    println!("cargo:rerun-if-env-changed=FR3D_GAME_DATA");
    let tree = Path::new(&std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets it")).join("data");
    let dir = match std::env::var_os("FR3D_GAME_DATA").filter(|d| !d.is_empty()) {
        Some(dir) => std::path::absolute(Path::new(&dir)).unwrap_or_else(|e| panic!("FR3D_GAME_DATA {dir:?} is not a path: {e}")),
        None => tree,
    };
    assert!(dir.join("world.json").is_file(), "{} holds no world.json: run tools/make_data.ps1 and set FR3D_GAME_DATA to the folder it prints", dir.display());
    println!("cargo:rustc-env=FR3D_DATA_DIR={}", dir.display());
}

/// D-1039: Setup's recipe table is made here, from the row files (installer/recipes) by tools/join_recipes.py, into OUT_DIR/recipes.json; the
/// game embeds that file (lib.rs RECIPES). It is in no commit. A build with no Python, or a join that fails, stops by name: never an empty or old table.
fn recipes() {
    let repo = Path::new(&std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets it")).join("..");
    let (script, rows) = (repo.join("tools").join("join_recipes.py"), repo.join("installer").join("recipes"));
    let out = Path::new(&std::env::var("OUT_DIR").expect("cargo sets it")).join("recipes.json");
    println!("cargo:rerun-if-changed={}", script.display());
    println!("cargo:rerun-if-changed={}", rows.display());
    let run = Command::new("python").arg(&script).arg("--out").arg(&out).output()
        .unwrap_or_else(|e| panic!("recipes: cannot run python to join installer/recipes ({e}): Python must be on the PATH of every build"));
    assert!(run.status.success(), "recipes: tools/join_recipes.py failed: {}{}", String::from_utf8_lossy(&run.stdout), String::from_utf8_lossy(&run.stderr));
}

fn main() {
    game_data();
    recipes();
    // The last commit that changed the game's own files, not HEAD: a commit to tools, documents or CI
    // leaves the stamp unchanged, so the game is not rebuilt and its smokes' results stay valid
    // Without history for those files, HEAD.
    let last = Command::new("git").args(["log", "-1", "--format=%H", "--"]).args(PATHS).output().ok().filter(|o| o.status.success());
    let last = last.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).filter(|c| !c.is_empty());
    let stamp = match last.or_else(|| git(&["rev-parse", "HEAD"])) {
        Some(commit) => {
            let clean = Command::new("git").args(["diff", "--quiet", "HEAD", "--"]).args(PATHS).status().is_ok_and(|s| s.success());
            if clean { commit } else { format!("{commit}-dirty-{}", changes().unwrap_or_else(|| "unknown".into())) }
        }
        None => "unknown".into(),
    };
    println!("cargo:rustc-env=FR3D_COMMIT={stamp}");
    // Again when the game's files change or the commit moves (a missing path would mean every build).
    for p in PATHS.into_iter().filter(|p| Path::new(p).exists()) {
        println!("cargo:rerun-if-changed={p}");
    }
    let branch = git(&["symbolic-ref", "-q", "HEAD"]);
    for p in ["HEAD", "packed-refs"].into_iter().map(String::from).chain(branch) {
        if let Some(file) = git(&["rev-parse", "--git-path", &p]).filter(|f| Path::new(f).exists()) {
            println!("cargo:rerun-if-changed={file}");
        }
    }
}
