//! `--pc-smoke --actor-scenes` (0.12.0, B-17), hidden and silent: A on the Pokemon Center's PC runs FireRed's own script, played by
//! presses as a player plays it. The player stands before the PC in Viridian City's Center and presses A: the screen flickers
//! on, "booted up the PC", the PC menu is asked (SOMEONE'S PC, the player's PC, LOG OFF; the POKeDEX is not had); the first
//! row opens the storage, which is the boxes screen; B closes it and the menu comes back; LOG OFF turns the screen off.
//!
//! Pictures pc-1-menu.png (the screen lit, the menu), pc-2-boxes.png (the storage) and pc-3-off.png (the screen dark again);
//! the result to pc-smoke-result.json; exit 1 on failure.
use super::{boxes_screen::BoxesScreen, field_screen, persistence, Simulation};
use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};
use firered_native_prototype::{Cell, NORTH};
use std::path::PathBuf;

const MAP: &str = "viridian_center";
/// Before the Center's PC (the cell below it, facing north: lib.rs's own test of A on a PC).
const AT_PC: Cell = Cell(11, 2);

#[derive(Clone, Copy, Debug, PartialEq, Default)]
enum Stage {
    #[default]
    Enter,
    Boot,
    Menu,
    Storage,
    MenuAgain,
    LogOff,
    Done,
}

#[derive(Resource, Default)]
pub(super) struct PcSmoke {
    result: Option<PathBuf>,
    stage: Stage,
    t: u32,
    frames: u32,
    last_press: u32,
    checks: Vec<serde_json::Value>,
    shots: Vec<String>,
    taken: [bool; 3],
    /// What the run has seen: the screen lit, the boxes open, the rows of the menu.
    lit_seen: bool,
    boxes_seen: bool,
    rows: Vec<String>,
}

const SHOTS: [&str; 3] = ["pc-1-menu", "pc-2-boxes", "pc-3-off"];
const GAP: u32 = 16;
const STAGE_FRAMES: u32 = 20_000;

impl PcSmoke {
    pub fn new(enabled: bool, result: PathBuf) -> Self {
        Self { result: enabled.then_some(result), ..default() }
    }
    fn check(&mut self, name: &str, ok: bool, detail: String) {
        if !ok {
            eprintln!("[pc-smoke] FAIL {name}: {detail}");
        }
        self.checks.push(serde_json::json!({ "check": name, "passed": ok, "detail": detail }));
    }
    fn next(&mut self, stage: Stage) {
        self.stage = stage;
        self.t = 0;
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
    mut c: Commands,
    mut sm: ResMut<PcSmoke>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut s: ResMut<Simulation>,
    session: Res<persistence::Session>,
    field: Res<field_screen::Field>,
    boxes: Res<BoxesScreen>,
    mut exit: MessageWriter<AppExit>,
) {
    let Some(path) = sm.result.clone() else { return };
    let sm = &mut *sm;
    if sm.stage == Stage::Done {
        return;
    }
    sm.frames += 1;
    sm.t += 1;
    for k in [KeyCode::Space, KeyCode::ArrowDown, KeyCode::Escape] {
        keys.release(k);
    }
    let shot = |sm: &mut PcSmoke, c: &mut Commands, n: usize| {
        if !sm.taken[n] {
            sm.taken[n] = true;
            c.spawn(Screenshot::primary_window()).observe(save_to_disk(path.with_file_name(format!("{}.png", SHOTS[n]))));
            sm.shots.push(format!("{}.png", SHOTS[n]));
        }
    };
    if sm.t > STAGE_FRAMES {
        let stage = sm.stage;
        sm.check("each part finishes in time", false, format!("stopped in {stage:?}: waiting {}", field.waiting_on()));
        finish(sm, &path, &session, &mut exit);
        return;
    }
    sm.lit_seen |= field.pc.lit();
    sm.boxes_seen |= boxes.open;
    let ready = sm.frames >= sm.last_press + GAP;
    let mut press = |sm: &mut PcSmoke, keys: &mut ButtonInput<KeyCode>, k: KeyCode| {
        keys.press(k);
        sm.last_press = sm.frames;
    };
    let idle = !field.active() && !field.entering() && s.game.map == MAP && s.game.dialogue.is_none() && !s.game.script_locked && s.game.pending_script.is_none() && !boxes.blocks_field();
    let reading = s.game.dialogue.is_some();
    match sm.stage {
        Stage::Enter => {
            if sm.t == 20 {
                s.place(MAP, AT_PC, Some(NORTH));
            }
            if sm.t > 300 && idle {
                sm.next(Stage::Boot);
            }
        }
        // A on the PC; its lines are read on until the menu is asked.
        Stage::Boot => {
            if ready && (idle && sm.t > 20 || reading) {
                press(sm, &mut keys, KeyCode::Space);
            }
            if field.wants_choice() {
                sm.rows = field.choice().map(|l| l.rows.iter().map(|r| r.left.clone()).collect()).unwrap_or_default();
                let me = session.state.player_name().to_string();
                sm.check("the PC menu is SOMEONE'S PC, the player's PC and LOG OFF", sm.rows == ["SOMEONE'S PC".to_string(), format!("{me}'s PC"), "LOG OFF".to_string()], format!("{:?}", sm.rows));
                sm.next(Stage::Menu);
            }
        }
        // The menu stands a moment for its picture, then the first row.
        Stage::Menu => {
            // (The flicker is 42 frames of the game's sixty a second: about 170 of the run's.)
            if sm.t == 260 {
                sm.check("the screen is lit once it has flickered on", field.pc.lit(), String::new());
                shot(sm, &mut c, 0);
            }
            if sm.t > 300 && ready && (field.wants_choice() || reading) {
                press(sm, &mut keys, KeyCode::Space);
            }
            if sm.t > 300 && boxes.open {
                sm.next(Stage::Storage);
            }
        }
        // The storage is the boxes screen; B closes it.
        Stage::Storage => {
            if sm.t == 80 {
                shot(sm, &mut c, 1);
            }
            // B closes the boxes; the script then says "Which PC" again and waits for A.
            if sm.t > 160 && ready {
                press(sm, &mut keys, if boxes.blocks_field() { KeyCode::Escape } else { KeyCode::Space });
            }
            if sm.t > 160 && !boxes.blocks_field() && field.wants_choice() {
                sm.check("the menu comes back after the storage", true, String::new());
                sm.next(Stage::MenuAgain);
            }
        }
        // Down to LOG OFF (the third row), A.
        Stage::MenuAgain => {
            if sm.t > 30 && ready && field.wants_choice() {
                let at = field.choice().map_or(0, |l| l.cursor());
                if at < 2 {
                    press(sm, &mut keys, KeyCode::ArrowDown);
                } else {
                    press(sm, &mut keys, KeyCode::Space);
                    sm.next(Stage::LogOff);
                }
            }
        }
        Stage::LogOff => {
            if idle && sm.t > 100 && !sm.taken[2] {
                sm.check("the screen is dark after LOG OFF", !field.pc.lit(), String::new());
                shot(sm, &mut c, 2);
            }
            if idle && sm.t > 220 {
                sm.check("the screen had been lit and the boxes were open", sm.lit_seen && sm.boxes_seen, format!("{} {}", sm.lit_seen, sm.boxes_seen));
                sm.check("every picture was taken", sm.taken.iter().all(|t| *t), format!("{:?}", sm.taken));
                finish(sm, &path, &session, &mut exit);
            }
        }
        Stage::Done => {}
    }
}

fn finish(sm: &mut PcSmoke, path: &std::path::Path, session: &persistence::Session, exit: &mut MessageWriter<AppExit>) {
    let passed = sm.checks.iter().all(|c| c["passed"] == true) && sm.checks.len() >= 5;
    let json = serde_json::json!({
        "passed": passed,
        "checks": sm.checks,
        "pictures": sm.shots,
        "frames": sm.frames,
        "error": (!session.error.is_empty()).then(|| session.error.clone()),
    });
    let _ = crate::smoke_report::write(path, serde_json::to_string_pretty(&json).unwrap_or_default());
    println!("pc smoke: {}", if passed { "PASS" } else { "FAIL" });
    sm.stage = Stage::Done;
    exit.write(if passed { AppExit::Success } else { AppExit::error() });
}
