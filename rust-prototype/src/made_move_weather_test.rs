//! BUG-5e1a7cab: a weather's start and its turn's end play one file of Brilliant Diamond's. The start keeps the file's dark; a
//! turn's end does what FireRed's own table says (battle_anim_scripts.s `General_Rain`, `_Sun`, `_Sandstorm`, `_Hail`).
use super::*;

const DARK: &str = r#"{"format":1,"move":{"game":"bdsp","rate":30,"end":80,"steps":[{"at":0,"to":0,"do":"screen_colour_on","visible":1},
    {"at":0,"to":9,"do":"screen_colour","colour":[0,0,0],"alpha":0.6},{"at":0,"to":0,"do":"gauges","visible":0},
    {"at":70,"to":80,"do":"screen_colour","colour":[0,0,0],"alpha":0.0}]},"files":{}}"#;

#[test]
fn a_weathers_start_keeps_its_file_s_dark_and_a_turn_s_end_does_what_fire_red_does() {
    let dir = std::env::temp_dir().join(format!("weather-ends-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("letsgo_effects/made")).expect("folder");
    for n in 0..5 {
        std::fs::write(dir.join(format!("letsgo_effects/made/et{n:03}.json")), DARK).expect("file");
    }
    let found = read(&dir);
    std::fs::remove_dir_all(&dir).expect("gone");
    let at = |name: &str| found[name].stage(40., |_, _| Anchor { pos: [0.; 3], yaw: 0. });
    let dark = 1. - 0.4f32.powf(2.2);
    for start in ["B_ANIM_RAIN_CONTINUES", "B_ANIM_SUN_CONTINUES", "B_ANIM_SANDSTORM_CONTINUES", "B_ANIM_HAIL_CONTINUES"] {
        assert!((at(start).tint[3] - dark).abs() < 1e-4 && at(start).tint[0] == 0., "{start}: {:?}", at(start).tint);
        assert!(at(start).other_boxes, "{start}: no weather takes the health boxes away");
    }
    for name in ["B_ANIM_RAIN_TURN_END", "B_ANIM_HAIL_TURN_END"] {
        assert!((at(name).tint[3] - dark).abs() < 1e-4 && at(name).tint[0] == 0. && at(name).other_boxes, "{name}: {:?}", at(name).tint);
    }
    assert_eq!(at("B_ANIM_SANDSTORM_TURN_END").tint[3], 0., "FireRed's sandstorm darkens nothing");
    // FireRed blends toward white by 6 of 16 on the screen's values: a mid grey comes to 0.6875.
    let sun = at("B_ANIM_SUN_TURN_END").tint;
    let shown = (0.5f32.powf(2.2) * (1. - sun[3]) + sun[3]).powf(1. / 2.2);
    assert!(sun[0] == 1. && sun[1] == 1. && sun[2] == 1. && (shown - 0.6875).abs() < 1e-3, "{sun:?}: {shown}");
}
