//! `mod play_tests` of `main.rs`, moved out of it whole (tools/split_hot_files.py): nothing here changed.
use super::{Preferences, follow_play};
use firered_native_prototype::core::Play;

/// Y-8 (0.10.0 S-3): a Story game runs FireRed's scripts and the map's scenes and has no quick start; a Free play
/// game has the quick start, and the scripts only with MAP SCENES on (as before 0.10.0).
#[test]
fn the_game_is_played_as_its_save_says() {
    let mut p = Preferences::load(std::env::temp_dir().join("fr3d-no-config-for-play.ini"));
    p.own.scenes = false;
    follow_play(&mut p, Play::Story);
    assert_eq!((p.field_scripts, p.actor_scenes, p.quick_start), (true, true, false));
    follow_play(&mut p, Play::Free);
    assert_eq!((p.field_scripts, p.actor_scenes, p.quick_start), (false, false, true));
    p.own.scenes = true;
    follow_play(&mut p, Play::Free);
    assert_eq!((p.field_scripts, p.actor_scenes, p.quick_start), (true, true, true), "MAP SCENES needs the scripts");
}

/// #110's read, point 1: MAP SCENES off, a Story game, back to the title, FREE PLAY: the scripts and scenes are off,
/// and the preferences file, saved on the way, still says MAP SCENES off (and the scripts and quick start as before).
#[test]
fn a_story_game_never_changes_the_player_s_switches() {
    let path = std::env::temp_dir().join(format!("fr3d-play-prefs-{}.ini", std::process::id()));
    std::fs::write(&path, "[Prototype]\nfield_scripts=0\nactor_scenes=0\nquick_start=1\n").unwrap();
    let mut p = Preferences::load(path.clone());
    p.save();
    let before = std::fs::read_to_string(&path).unwrap();
    follow_play(&mut p, Play::Story);
    assert!(p.actor_scenes && p.field_scripts);
    p.save();
    follow_play(&mut p, Play::Free);
    assert_eq!((p.field_scripts, p.actor_scenes), (false, false), "FREE PLAY after a Story game: as the player set it");
    p.save();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), before, "the preferences file is unchanged");
    assert!(before.contains("actor_scenes=0"));
    let _ = std::fs::remove_file(&path);
}
