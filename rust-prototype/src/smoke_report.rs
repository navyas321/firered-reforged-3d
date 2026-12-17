//! A smoke's result file says which build and which run wrote it, so an older file can never pass for this
//! run's result (tools/run-smoke.ps1 checks both): when the game starts, the result file of each smoke asked
//! for is deleted, and every result is written with "commit" (the build's, from build.rs) and "started"
//! (when this run began, in milliseconds since 1970).

use std::path::Path;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

/// The commit this build was made from, with "-dirty-" and a hash of the changes if the game's files
/// differed from it (build.rs).
pub const COMMIT: &str = firered_native_prototype::COMMIT;

/// The stamp as the exe's own bytes carry it, between a fixed opening and a closing bracket: the one place a tool
/// reads which build a game file is, without starting it (tools/exe-stamp.ps1 `Get-ExeStamp` finds this text).
/// Nothing else says it; no script computes or types a stamp.
#[used]
pub static BUILD_STAMP_BLOCK: &str = firered_native_prototype::BUILD_STAMP;

/// Each smoke's flag and its result file, next to the exe.
pub const RESULTS: [(&str, &str); 26] = [
    ("--smoke", "smoke-result.json"),
    ("--diagonal-smoke", "smoke-result.json"),
    ("--free-smoke", "smoke-result.json"),
    ("--field-smoke", "field-smoke-result.json"),
    ("--scene-smoke", "scene-smoke-result.json"),
    ("--battle-smoke", "battle-smoke-result.json"),
    ("--pad-smoke", "pad-smoke-result.json"),
    ("--grass-smoke", "grass-smoke-result.json"),
    ("--roam-smoke", "roam-smoke-result.json"),
    ("--battle-flow-smoke", "battle-flow-smoke-result.json"),
    ("--team-smoke", "team-smoke-result.json"),
    ("--service-smoke", "service-smoke-result.json"),
    ("--shop-smoke", "shop-smoke-result.json"),
    ("--launcher-smoke", "launcher-smoke-result.json"),
    ("--report-smoke", "report-smoke-result.json"),
    ("--story-smoke", "story-smoke-result.json"),
    ("--choice-smoke", "choice-smoke-result.json"),
    ("--battle-looks-smoke", "battle-looks-smoke-result.json"),
    ("--bill-smoke", "bill-smoke-result.json"),
    ("--pc-smoke", "pc-smoke-result.json"),
    ("--own-smoke", "own-smoke-result.json"),
    ("--exhibit-smoke", "exhibit-smoke-result.json"),
    ("--ride-smoke", "ride-smoke-result.json"),
    ("--slot-smoke", "slot-smoke-result.json"),
    ("--dense-smoke", "dense-smoke-result.json"),
    ("--stutter-smoke", "stutter-smoke-result.json"),
];

static STARTED: OnceLock<u64> = OnceLock::new();

/// When this run began (milliseconds since 1970), fixed by the first call (`clear`, first thing in main).
pub fn started() -> u64 {
    *STARTED.get_or_init(|| SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64))
}

/// Fixes this run's start time and deletes the result file of each smoke asked for, so a run that stops
/// early (a panic, a hang that is killed) leaves no result at all.
pub fn clear(base: &Path, args: &[String]) {
    started();
    // The linker keeps the stamp text only if something reads it.
    std::hint::black_box(BUILD_STAMP_BLOCK);
    for (flag, file) in RESULTS {
        if args.iter().any(|a| a == flag) {
            let _ = std::fs::remove_file(base.join(file));
        }
    }
}

/// Whether this run is one of the smokes (a smoke's flag is on the command line).
pub fn in_smoke() -> bool {
    let args: Vec<String> = std::env::args().collect();
    RESULTS.iter().any(|(flag, _)| args.iter().any(|a| a == flag))
}

/// Writes a result (a JSON object) with this run's commit and start time added; used like `std::fs::write`.
pub fn write(path: impl AsRef<Path>, json: impl AsRef<[u8]>) -> std::io::Result<()> {
    let out = std::fs::write(path.as_ref(), stamp_for(json.as_ref(), Some(path.as_ref())));
    crate::flat_check::wrote(path.as_ref());
    out
}

/// The result with "commit" and "started" added. Anything that is not a JSON object is kept as it is,
/// and the runner then fails it for having neither.
fn stamp(json: &[u8]) -> Vec<u8> {
    stamp_for(json, None)
}

/// `stamp`, and judged by the pictures saved beside `report` (flat_check).
fn stamp_for(json: &[u8], report: Option<&Path>) -> Vec<u8> {
    match serde_json::from_slice::<serde_json::Value>(json) {
        Ok(serde_json::Value::Object(mut m)) => {
            // A flat picture among those saved fails the result, whatever the smoke said (flat_check).
            if let Some(report) = report {
                crate::flat_check::judge(&mut m, report);
            }
            m.insert("commit".into(), COMMIT.into());
            m.insert("started".into(), started().into());
            serde_json::to_vec_pretty(&m).unwrap_or_else(|_| json.to_vec())
        }
        _ => json.to_vec(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_result_carries_the_build_s_commit_and_the_run_s_start() {
        let out: serde_json::Value = serde_json::from_slice(&stamp(br#"{"passed":true}"#)).unwrap();
        assert_eq!(out["passed"], true);
        assert_eq!(out["commit"], COMMIT);
        assert!(!COMMIT.is_empty());
        assert_eq!(out["started"], started());
        assert!(started() > 1_700_000_000_000, "milliseconds since 1970");
        assert_eq!(stamp(b"not json"), b"not json");
    }

    #[test]
    fn the_exe_carries_its_stamp_in_one_readable_block() {
        assert_eq!(BUILD_STAMP_BLOCK, format!("FR3D-BUILD-STAMP[{COMMIT}]"));
    }

    #[test]
    fn starting_a_smoke_deletes_its_own_result_file_only() {
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-smoke-report-{}", firered_native_prototype::test_run_id()));
        std::fs::create_dir_all(&dir).unwrap();
        for f in ["team-smoke-result.json", "pad-smoke-result.json"] {
            std::fs::write(dir.join(f), r#"{"passed":true}"#).unwrap();
        }
        clear(&dir, &["game.exe".into(), "--team-smoke".into()]);
        assert!(!dir.join("team-smoke-result.json").exists());
        assert!(dir.join("pad-smoke-result.json").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn every_smoke_flag_has_its_result_file_listed() {
        for flag in super::super::TEST_FLAGS.iter().filter(|f| f.ends_with("smoke")) {
            assert!(RESULTS.iter().any(|(f, _)| f == flag), "{flag} is missing from RESULTS");
        }
    }
}
