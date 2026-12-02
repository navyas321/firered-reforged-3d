//! `--pc-smoke --actor-scenes` (0.12.0, B-17), hidden and silent: A on the Pokemon Center's PC runs FireRed's own script, played by
//! presses as a player plays it, and every row of the PC's list is picked. The player stands before the PC in Viridian City's
//! Center (the POKeDEX had and the game cleared, so the list has all five rows: the two flags are the only thing set) and presses A:
//! the screen flickers on, "booted up the PC", the menu is asked. Row 1 opens the storage (the boxes screen; B closes it), row 2
//! says the player's PC is not in the game yet, row 3 is PROF. OAK's PC (NO to the rating: its line, and back), row 4 is the
//! HALL OF FAME (its stand-in line, and the PC turns itself off as the Hall's own exit does). Each returns to the menu.
//!
//! Pictures pc-1-menu.png (the screen lit, the five rows), pc-2-boxes.png (the storage) and pc-3-off.png (the screen dark again);
//! the result to pc-smoke-result.json; exit 1 on failure.
use super::{boxes_screen::BoxesScreen, field_screen, persistence, Simulation};
use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};
use firered_native_prototype::{Cell, NORTH};
use std::path::PathBuf;

const MAP: &str = "viridian_center";
/// Before the Center's PC (the cell below it, facing north: lib.rs's own test of A on a PC).
const AT_PC: Cell = Cell(11, 2);
/// FLAG_SYS_POKEDEX_GET and FLAG_SYS_GAME_CLEAR: the two things the list's rows depend on that a new game lacks.
const FLAGS: [u16; 2] = [0x829, 0x82c];
/// The rows picked, in order (the last, the HALL OF FAME, ends the visit).
const PLAN: [usize; 4] = [0, 1, 2, 3];

#[derive(Resource, Default)]
pub(super) struct PcSmoke {
    result: Option<PathBuf>,
    t: u32,
    frames: u32,
    started: bool,
    begun: bool,
    running: bool,
    last_press: u32,
    /// Which of PLAN is next, and the frames the first menu and the boxes have stood.
    step: usize,
    menu_t: Option<u32>,
    boxes_t: Option<u32>,
    checks: Vec<serde_json::Value>,
    shots: Vec<String>,
    taken: [bool; 3],
    lit_seen: bool,
    boxes_seen: bool,
    lines: Vec<String>,
    done: bool,
    finish_at: Option<u32>,
}

const SHOTS: [&str; 3] = ["pc-1-menu", "pc-2-boxes", "pc-3-off"];
const GAP: u32 = 16;
const LIMIT: u32 = 60_000;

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
}

#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
    mut c: Commands,
    mut sm: ResMut<PcSmoke>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut s: ResMut<Simulation>,
    mut session: ResMut<persistence::Session>,
    field: Res<field_screen::Field>,
    boxes: Res<BoxesScreen>,
    mut exit: MessageWriter<AppExit>,
) {
    let Some(path) = sm.result.clone() else { return };
    let sm = &mut *sm;
    if sm.done {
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
    if let Some((_, pages, i)) = &s.game.dialogue {
        if let Some(line) = pages.get(*i).map(|l| l.replace('\n', " ").to_lowercase()) {
            if sm.lines.last() != Some(&line) {
                sm.lines.push(line);
            }
        }
    }
    if sm.frames > LIMIT {
        let (step, waiting) = (sm.step, field.waiting_on());
        sm.check("the visit finishes in time", false, format!("stopped at row step {step}: waiting {waiting} {:?}", sm.lines.last()));
        finish(sm, &path, &session, &mut exit);
        return;
    }
    sm.lit_seen |= field.pc.lit();
    sm.boxes_seen |= boxes.open;
    let idle = !field.active() && !field.entering() && s.game.map == MAP && s.game.dialogue.is_none() && !s.game.script_locked && s.game.pending_script.is_none() && !boxes.blocks_field();
    let ready = sm.frames >= sm.last_press + GAP;
    // The player's visit begins: the two flags, the cell before the PC, A.
    if !sm.started {
        if sm.t == 10 {
            for f in FLAGS {
                session.state.events.flag_set(f);
            }
        }
        if sm.t == 20 {
            s.place(MAP, AT_PC, Some(NORTH));
        }
        if sm.t > 300 && idle {
            sm.started = true;
        }
        return;
    }
    if let Some(at) = sm.finish_at {
        // The visit is over: the screen is dark, one picture of it, the result.
        if sm.t >= at {
            sm.check("the screen is dark after the HALL OF FAME's exit", !field.pc.lit(), String::new());
            shot(&mut *sm, &mut c, 2);
        }
        if sm.t >= at + 120 {
            let said = |part: &str| sm.lines.iter().filter(|l| l.contains(part)).count();
            let (player, hall, oak) = (said("not in the game yet"), said("hall of fame is not"), said("closed link to prof. oak"));
            sm.check("the player's PC and the HALL OF FAME each said they are not built, and returned", player >= 2 && hall == 1, format!("{:?}", sm.lines));
            sm.check("PROF. OAK's PC was accessed and its NO closed the link", oak == 1, format!("{:?}", sm.lines));
            sm.check("the screen had been lit and the boxes were open", sm.lit_seen && sm.boxes_seen, format!("{} {}", sm.lit_seen, sm.boxes_seen));
            sm.check("every row of the list was picked", sm.step == PLAN.len(), format!("{}", sm.step));
            sm.check("every picture was taken", sm.taken.iter().all(|t| *t), format!("{:?}", sm.taken));
            finish(sm, &path, &session, &mut exit);
        }
        return;
    }
    let press = |sm: &mut PcSmoke, keys: &mut ButtonInput<KeyCode>, k: KeyCode| {
        keys.press(k);
        sm.last_press = sm.frames;
    };
    if boxes.blocks_field() {
        // The storage: a moment for its picture, then B.
        let at = *sm.boxes_t.get_or_insert(sm.t);
        if sm.t == at + 80 {
            shot(sm, &mut c, 1);
        }
        if sm.t > at + 160 && ready {
            press(sm, &mut keys, KeyCode::Escape);
        }
        return;
    }
    sm.boxes_t = None;
    if field.wants_choice() {
        let Some(list) = field.choice() else { return };
        if list.rows.len() == 5 {
            let me = session.state.player_name().to_string();
            let names: Vec<&str> = list.rows.iter().map(|r| r.left.as_str()).collect();
            if sm.menu_t.is_none() {
                sm.check("the PC menu has all five rows", names == ["SOMEONE'S PC", &format!("{me}'s PC"), "PROF. OAK's PC", "HALL OF FAME", "LOG OFF"], format!("{names:?}"));
            }
            let at = *sm.menu_t.get_or_insert(sm.t);
            // The flicker is 42 frames of the game's sixty a second: about 170 of the run's.
            if sm.t == at + 260 {
                sm.check("the screen is lit once it has flickered on", field.pc.lit(), String::new());
                shot(sm, &mut c, 0);
            }
            if sm.t > at + 300 && ready && sm.step < PLAN.len() {
                if list.cursor() < PLAN[sm.step] {
                    press(sm, &mut keys, KeyCode::ArrowDown);
                } else {
                    press(sm, &mut keys, KeyCode::Space);
                    sm.step += 1;
                    if sm.step == PLAN.len() {
                        sm.running = true;
                    }
                }
            }
        } else if ready {
            // OAK's "have the POKeDEX rated?": NO (B).
            press(sm, &mut keys, KeyCode::Escape);
        }
        return;
    }
    let reading = s.game.dialogue.is_some();
    if ready && (reading || (idle && !sm.begun)) {
        sm.begun |= idle;
        press(sm, &mut keys, KeyCode::Space);
    }
    // The last row ends the visit: the script is over and the field idle again.
    if sm.running && idle && sm.begun && sm.t > 100 {
        sm.finish_at = Some(sm.t);
    }
}

fn finish(sm: &mut PcSmoke, path: &std::path::Path, session: &persistence::Session, exit: &mut MessageWriter<AppExit>) {
    let passed = sm.checks.iter().all(|c| c["passed"] == true) && sm.checks.len() >= 6;
    let json = serde_json::json!({
        "passed": passed,
        "checks": sm.checks,
        "pictures": sm.shots,
        "frames": sm.frames,
        "error": (!session.error.is_empty()).then(|| session.error.clone()),
    });
    let _ = crate::smoke_report::write(path, serde_json::to_string_pretty(&json).unwrap_or_default());
    println!("pc smoke: {}", if passed { "PASS" } else { "FAIL" });
    sm.done = true;
    exit.write(if passed { AppExit::Success } else { AppExit::error() });
}
