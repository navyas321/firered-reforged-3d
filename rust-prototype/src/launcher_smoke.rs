//! `--launcher-smoke` (BL-3014 T2d, design LAUNCHER-title-and-files.md section 7, test 6), hidden and silent,
//! in a fresh folder of its own: NEW GAME, SAVE (SAVE 1), a new area (the autosave), RETURN TO TITLE,
//! CONTINUE (the autosave, newest, still saving to SAVE 1), RETURN TO TITLE, NEW GAME, SAVE with E then Q
//! (SAVE 2, proposed as the first empty one), RETURN TO TITLE, LOAD GAME SAVE 1. It checks the place, the
//! save in use and the files after each step, and never touches the player's saves.
//!
//! Pictures launcher-fresh.png, launcher-save-box.png, launcher-continue.png, launcher-picker.png and
//! launcher-card.png next to the exe; the result to launcher-smoke-result.json; exit 1 on failure.
use super::files::{self, Slot};
use super::{Simulation, launcher, persistence, start_menu};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use std::path::PathBuf;

#[derive(Resource, Default)]
pub(super) struct LauncherSmoke {
    result: Option<PathBuf>,
    /// The fresh folder the saves go in.
    pub saves: PathBuf,
    step: u32,
    /// Frames in this step, and in all.
    t: u32,
    frames: u32,
    /// SAVE 1 as game A saved it, and game A's place then.
    save1: Vec<u8>,
    place1: String,
    /// Frames since SAVE's question came up (None until it does).
    asked: Option<u32>,
    checks: Vec<serde_json::Value>,
    shots: Vec<String>,
}

impl LauncherSmoke {
    pub fn new(enabled: bool, result: PathBuf, saves: PathBuf) -> Self {
        if enabled {
            let _ = std::fs::remove_dir_all(&saves);
            let _ = std::fs::create_dir_all(&saves);
        }
        Self { result: enabled.then_some(result), saves, ..default() }
    }
    fn check(&mut self, name: &str, ok: bool, detail: String) {
        if !ok {
            eprintln!("[launcher-smoke] FAIL {name}: {detail}");
        }
        self.checks.push(serde_json::json!({ "check": name, "passed": ok, "detail": detail }));
    }
    fn next(&mut self) {
        self.step += 1;
        self.t = 0;
        self.asked = None;
    }
}

/// Plays the keys and checks each step (PreUpdate, after the controller translation).
#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
    mut c: Commands,
    mut sm: ResMut<LauncherSmoke>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut s: ResMut<Simulation>,
    mut title: ResMut<launcher::Launcher>,
    session: Res<persistence::Session>,
    menu: Res<start_menu::StartMenu>,
    mut exit: MessageWriter<AppExit>,
) {
    let Some(path) = sm.result.clone() else { return };
    let sm = &mut *sm;
    sm.frames += 1;
    sm.t += 1;
    for k in [KeyCode::Space, KeyCode::Enter, KeyCode::ArrowDown, KeyCode::ArrowUp, KeyCode::KeyE, KeyCode::KeyQ, KeyCode::Digit1] {
        keys.release(k);
    }
    let shot = |sm: &mut LauncherSmoke, c: &mut Commands, name: &str| {
        c.spawn(Screenshot::primary_window()).observe(save_to_disk(path.with_file_name(format!("{name}.png"))));
        sm.shots.push(format!("{name}.png"));
    };
    let saves = sm.saves.clone();
    let file = |n: usize| files::path(&saves, Slot::Manual(n));
    let autosave = files::path(&saves, Slot::Autosave);
    // Gives up on a step that waits too long, with what it was waiting for.
    if sm.t > 1800 {
        let step = sm.step;
        sm.check(&format!("step {step} finished in time"), false, format!("launcher open {}, menu open {}, map {}", title.open, menu.open, s.game.map));
        sm.step = 99;
    }
    match sm.step {
        // The first start in a fresh folder: NEW GAME, OPTION and QUIT only.
        0 => {
            if sm.t == 60 {
                let entries = launcher::entries(title.newest, false);
                sm.check("a first start shows NEW GAME, OPTION and QUIT", title.open && entries == [launcher::Entry::New, launcher::Entry::Option, launcher::Entry::Quit], format!("open {}, {entries:?}", title.open));
                shot(sm, &mut c, "launcher-fresh");
            } else if sm.t == 80 {
                keys.press(KeyCode::Space);
            } else if sm.t > 80 && !title.open {
                sm.next();
            }
        }
        // Game A: a team, then SAVE from the start menu. SAVE proposes the first empty save, SAVE 1.
        1 | 6 => {
            if session.state.party.is_empty() {
                if sm.t % 30 == 0 {
                    keys.press(KeyCode::Digit1);
                }
                return;
            }
            let want = if sm.step == 1 { 1 } else { 2 };
            if !menu.open && menu.asking.is_none() && !file(want).exists() {
                if sm.t % 20 == 0 {
                    keys.press(KeyCode::Enter);
                }
            } else if menu.open && menu.asking.is_none() {
                if sm.t % 10 == 0 {
                    if menu.current(!session.state.party.is_empty(), session.state.events.flag_get(super::pokedex_screen::POKEDEX_FLAG)) == Some(start_menu::Entry::Save) {
                        keys.press(KeyCode::Space);
                    } else {
                        keys.press(KeyCode::ArrowDown);
                    }
                }
            } else if menu.asking.is_some() {
                // The save box: proposed save, then (game B) E and Q move it and back; then YES (and YES to
                // FireRed's overwrite question if it comes).
                let a = sm.asked.map_or(0, |a| a + 1);
                sm.asked = Some(a);
                match a {
                    20 => {
                        let proposed = session.manual();
                        sm.check(&format!("SAVE proposes SAVE {want}, the first empty save"), proposed == Some(want), format!("{proposed:?}, file {}", session.folder().display()));
                        if sm.step == 1 {
                            shot(sm, &mut c, "launcher-save-box");
                        }
                    }
                    50 if sm.step == 6 => keys.press(KeyCode::KeyE),
                    70 if sm.step == 6 => {
                        let moved = session.manual();
                        sm.check("E moves SAVE's save to SAVE 3", moved == Some(3), format!("{moved:?}"));
                        keys.press(KeyCode::KeyQ);
                    }
                    100 | 130 => keys.press(KeyCode::Space),
                    _ => {}
                }
            } else if file(want).exists() && !menu.open {
                let ok = sm.step == 1 || std::fs::read(file(1)).ok().as_deref() == Some(&sm.save1[..]);
                sm.check(&format!("SAVE writes SAVE {want}"), ok, if sm.step == 1 { "written".into() } else { "SAVE 1 untouched by game B".into() });
                if sm.step == 1 {
                    sm.save1 = std::fs::read(file(1)).unwrap_or_default();
                    sm.place1 = s.game.map.clone();
                    sm.next();
                } else {
                    // Game B saved: back to the title for LOAD GAME.
                    sm.step = 9;
                    sm.t = 0;
                }
            }
        }
        // A new area: the autosave is written, and remembers SAVE 1.
        2 => {
            if sm.t == 10 {
                let spawn = s.world.map("route1").spawn;
                s.place("route1", spawn, None);
            } else if std::fs::read(&autosave).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()).is_some_and(|v| v["exploration_fixture"]["map"] == "route1") {
                let manual = std::fs::read(&autosave).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()).and_then(|v| v["manual"].as_u64());
                sm.check("a new area writes the autosave, which remembers SAVE 1", manual == Some(1), format!("manual {manual:?}"));
                sm.next();
            }
        }
        // RETURN TO TITLE, answering NO to FireRed's save question (steps 3, 7 and 9 alike).
        3 | 7 | 9 => {
            if sm.t == 20 {
                title.ask_return();
            } else if sm.t == 40 {
                keys.press(KeyCode::ArrowDown);
            } else if sm.t == 60 {
                keys.press(KeyCode::Space);
            } else if sm.t > 60 && title.open {
                if sm.step == 3 {
                    sm.check("CONTINUE is the autosave, the newest save", title.newest == Some(Slot::Autosave), format!("{:?}", title.newest));
                }
                sm.next();
            }
        }
        // CONTINUE: the autosave's game, saving to SAVE 1.
        4 => {
            if sm.t == 30 {
                shot(sm, &mut c, "launcher-continue");
            } else if sm.t == 50 {
                keys.press(KeyCode::Space);
            } else if sm.t > 50 && !title.open {
                sm.check("CONTINUE loads the autosave, which saves to SAVE 1", s.game.map == "route1" && session.manual() == Some(1), format!("map {}, save {:?}", s.game.map, session.manual()));
                sm.step = 7;
                sm.t = 0;
            }
        }
        // (Step 7 returns to the title, then:) NEW GAME, after its question.
        8 => {
            match sm.t {
                20 | 30 => keys.press(KeyCode::ArrowDown),
                50 => keys.press(KeyCode::Space),
                70 => {
                    let asking = title.asking();
                    sm.check("NEW GAME asks first when saves exist", asking, format!("{asking}"));
                    keys.press(KeyCode::ArrowUp);
                }
                90 => keys.press(KeyCode::Space),
                t if t > 90 && !title.open => {
                    sm.step = 6;
                    sm.t = 0;
                }
                _ => {}
            }
        }
        // (Step 9 returns to the title, then:) LOAD GAME, SAVE 1.
        10 => {
            match sm.t {
                20 => keys.press(KeyCode::ArrowDown),
                40 => keys.press(KeyCode::Space),
                60 => keys.press(KeyCode::ArrowUp),
                80 => shot(sm, &mut c, "launcher-picker"),
                100 => keys.press(KeyCode::Space),
                120 => shot(sm, &mut c, "launcher-card"),
                140 => keys.press(KeyCode::Space),
                t if t > 140 && !title.open => {
                    sm.check("LOAD GAME SAVE 1 brings back game A", s.game.map == sm.place1 && session.manual() == Some(1), format!("map {} (A at {}), save {:?}", s.game.map, sm.place1, session.manual()));
                    sm.step = 98;
                }
                _ => {}
            }
        }
        98 | 99 => {
            if sm.t < 30 {
                return;
            }
            let passed = sm.checks.iter().all(|c| c["passed"] == true) && sm.step == 98;
            let json = serde_json::json!({
                "passed": passed,
                "checks": sm.checks,
                "pictures": sm.shots,
                "frames": sm.frames,
                "error": (!session.error.is_empty()).then(|| session.error.clone()),
            });
            let _ = crate::smoke_report::write(&path, serde_json::to_string_pretty(&json).unwrap_or_default());
            let _ = std::fs::remove_dir_all(&sm.saves);
            exit.write(if passed { AppExit::Success } else { AppExit::from_code(1) });
            sm.result = None;
        }
        _ => {}
    }
}
