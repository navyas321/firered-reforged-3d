//! `mod gpu_preprocessing_tests` of `main.rs`, moved out of it whole (tools/split_hot_files.py): nothing here changed.
use super::{Preferences, gpu_preprocessing_for_run, gpu_preprocessing_on, setting_on};
use bevy::prelude::KeyCode;

/// The Workhorse's review: with the setting at 1, the hidden `--no-gpu-preprocessing` wins for the run, and
/// the setting is never written back from it (the game never changes it by itself, D-255).
#[test]
fn the_hidden_switch_wins_for_one_run_and_is_never_saved() {
    let dir = std::env::temp_dir().join(format!("fr3d-gpu-hidden-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config.ini");
    std::fs::write(&path, "[Prototype]\ngpu_preprocessing=1\n").unwrap();
    let p = Preferences::load(path.clone());
    let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert!(!gpu_preprocessing_for_run(&p, &args(&["game.exe", "--launcher-smoke", "--no-gpu-preprocessing"])));
    assert!(gpu_preprocessing_for_run(&p, &args(&["game.exe", "--launcher-smoke"])));
    assert!(p.gpu_preprocessing, "the switch left the setting as it was");
    assert!(Preferences::load(path.clone()).gpu_preprocessing);
    p.save();
    assert!(std::fs::read_to_string(&path).unwrap().contains("gpu_preprocessing=1\n"), "and saving keeps 1");
    // A test run follows its own copy's config.ini: off there is off.
    std::fs::write(&path, "[Prototype]\ngpu_preprocessing=0\n").unwrap();
    assert!(!gpu_preprocessing_for_run(&Preferences::load(path.clone()), &args(&["game.exe", "--launcher-smoke"])));
    let _ = std::fs::remove_dir_all(&dir);
}

/// BL-3098: the start decision, all four cases: on only when the setting is on and the hidden switch is
/// not given.
#[test]
fn the_start_uses_the_setting_unless_the_hidden_switch_is_given() {
    assert!(gpu_preprocessing_on(true, false));
    assert!(!gpu_preprocessing_on(true, true));
    assert!(!gpu_preprocessing_on(false, false));
    assert!(!gpu_preprocessing_on(false, true));
}

/// BL-3098: `gpu_preprocessing=` round-trips through config.ini; a missing line is on; OPTION's row reads it.
#[test]
fn the_setting_round_trips_and_a_missing_line_is_on() {
    let dir = std::env::temp_dir().join(format!("fr3d-gpu-pre-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config.ini");
    std::fs::write(&path, "[Prototype]\nfullscreen=0\n").unwrap();
    let mut p = Preferences::load(path.clone());
    assert!(p.gpu_preprocessing && p.gpu_preprocessing_at_start, "a missing line is on");
    assert!(setting_on(&p, KeyCode::F20));
    p.gpu_preprocessing = false;
    p.save();
    assert!(std::fs::read_to_string(&path).unwrap().contains("gpu_preprocessing=0\n"));
    let p = Preferences::load(path.clone());
    assert!(!p.gpu_preprocessing && !p.gpu_preprocessing_at_start && !setting_on(&p, KeyCode::F20));
    let mut p = p;
    p.gpu_preprocessing = true;
    p.save();
    assert!(Preferences::load(path.clone()).gpu_preprocessing);
    assert!(std::fs::read_to_string(&path).unwrap().contains("gpu_preprocessing=1\n"));
    let _ = std::fs::remove_dir_all(&dir);
}
