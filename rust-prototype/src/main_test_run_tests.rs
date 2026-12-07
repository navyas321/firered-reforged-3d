//! `mod test_run_tests` of `main.rs`, moved out of it whole (tools/split_hot_files.py): nothing here changed.
use super::{TEST_FLAGS, test_run};

#[test]
fn every_test_flag_makes_a_silent_test_run_and_play_does_not() {
    let run = |a: &[&str]| test_run(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    for flag in TEST_FLAGS {
        assert!(run(&["game.exe", flag]), "{flag} is not a test run");
    }
    assert!(run(&["game.exe", "--battle-smoke"]) && run(&["game.exe", "--battle-turns"]));
    assert!(!run(&["game.exe"]));
    assert!(!run(&["game.exe", "--fullscreen"]) && !run(&["game.exe", "--windowed"]));
}
