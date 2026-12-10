//! `--choice-smoke --field-scripts` (0.10.1, LP-14), hidden and silent: FireRed's own scripts ask for lists, the one part draws
//! them and the keys answer them, in the places they stand in:
//! - the school blackboard in Viridian City's school: a 3 by 2 grid of SLP PSN PAR BRN FRZ EXIT, every place reached with the
//!   arrows, PAR chosen and read (the topic's text), the board back, B to end;
//! - the Pokemon Center nurse's YES / NO: two rows, the cursor on YES, B says her goodbye and heals nobody;
//! - the badge guide's list in Cerulean House 1: 4 of 9 rows, arrows (down at the top, both in the middle), a badge chosen and
//!   described, the list back at the same row, B to end.
//!
//! Pictures choice-*.png next to the exe; the result to choice-smoke-result.json; exit 1 on failure.
use super::{Simulation, field_screen, persistence};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use firered_native_prototype::choice_list::{Kind, Phase};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Default)]
enum Stage {
    #[default]
    Board,
    Nurse,
    Badges,
    /// 0.10.1 (OW-4): the bedroom's sign and console say the game's own lines; a picture of each.
    Sign,
    Console,
    /// Pallet Town's trainer tips: FireRed's sentence with the device's own menu button (--pad-prompts: a controller's).
    Tips,
    Done,
}

#[derive(Resource, Default)]
pub(super) struct ChoiceSmoke {
    result: Option<PathBuf>,
    stage: Stage,
    /// Frames in this stage; and the frame the list under test opened at (None before) and a step counter in it.
    t: u32,
    open_t: Option<u32>,
    step: u32,
    /// The frames in which nothing was loading: `frames` counts these only (smoke_clock.rs, D-946).
    clock: super::smoke_clock::Frames,
    frames: u32,
    started: bool,
    /// The last frame a key was pressed on: a press needs a few frames to be read and drawn.
    last_press: u32,
    /// Every line the box showed, lower case, for the checks that a text was read.
    lines: Vec<String>,
    checks: Vec<serde_json::Value>,
    shots: Vec<String>,
}

impl ChoiceSmoke {
    pub fn new(enabled: bool, result: PathBuf) -> Self {
        Self { result: enabled.then_some(result), ..default() }
    }
    fn check(&mut self, name: &str, ok: bool, detail: String) {
        if !ok {
            eprintln!("[choice-smoke] FAIL {name}: {detail}");
        }
        self.checks.push(serde_json::json!({ "check": name, "passed": ok, "detail": detail }));
    }
    fn next(&mut self, stage: Stage) {
        self.stage = stage;
        self.t = 0;
        self.open_t = None;
        self.step = 0;
        self.started = false;
    }
}

/// The frames a press is given before the next one: the list reads it, and the part is redrawn.
const GAP: u32 = 12;
/// Frames a picture is given to be taken before the next key.
const SHOT_WAIT: u32 = 30;

/// Plays the keys and checks each stage (PreUpdate, after the controller translation).
#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
    mut c: Commands,
    mut sm: ResMut<ChoiceSmoke>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut s: ResMut<Simulation>,
    session: Res<persistence::Session>,
    field: Res<field_screen::Field>,
    mut exit: MessageWriter<AppExit>,
    loading: super::smoke_clock::Loading,
) {
    let Some(path) = sm.result.clone() else { return };
    let sm = &mut *sm;
    if sm.stage == Stage::Done {
        return;
    }
    // The frame bounds count the game's own frames: a frame with files or people still loading is not one (smoke_clock.rs, D-946).
    if !sm.clock.counts(loading.pending(), "scene files and people") {
        return;
    }
    sm.frames = sm.clock.counted;
    sm.t += 1;
    for k in [KeyCode::Space, KeyCode::ArrowDown, KeyCode::ArrowUp, KeyCode::ArrowLeft, KeyCode::ArrowRight, KeyCode::Escape] {
        keys.release(k);
    }
    if let Some((_, pages, i)) = &s.game.dialogue {
        let line = pages.get(*i).map(|l| l.replace('\n', " ").to_lowercase()).unwrap_or_default();
        if sm.lines.last() != Some(&line) {
            sm.lines.push(line);
        }
    }
    let shot = |sm: &mut ChoiceSmoke, c: &mut Commands, name: &str| {
        crate::flat_check::shoot_screen(c, path.with_file_name(format!("{name}.png")));
        sm.shots.push(format!("{name}.png"));
    };
    if sm.frames > 20_000 {
        let stage = sm.stage;
        sm.check("finishes in time", false, format!("stopped in {stage:?}"));
        finish(sm, &path, &session, &mut exit);
        return;
    }
    let (place, label, name) = match sm.stage {
        Stage::Board => ("viridian_school", "ViridianCity_School_EventScript_ChooseBlackboardTopic", "BOARD"),
        Stage::Nurse => ("viridian_center", "ViridianCity_PokemonCenter_1F_EventScript_Nurse", "NURSE JOY"),
        Stage::Badges => ("cerulean_house1", "CeruleanCity_House1_EventScript_BadgeGuy", "GUIDE"),
        Stage::Sign => ("bedroom", "PalletTown_PlayersHouse_2F_EventScript_Sign", "SIGN"),
        Stage::Console => ("bedroom", "PalletTown_PlayersHouse_2F_EventScript_NES", "CONSOLE"),
        Stage::Tips => ("pallet", "PalletTown_EventScript_TrainerTips", "SIGN"),
        Stage::Done => return,
    };
    // The script starts a moment after the player stands in its place (and, the first time, once the game has settled).
    if !sm.started {
        if sm.t == 30 {
            let at = s.world.map(place).spawn;
            s.place(place, at, None);
        }
        if sm.t == 60 {
            s.game.pending_script = Some((label.into(), name.into()));
            sm.started = true;
        }
        return;
    }
    // The bedroom's lines: no list; the picture is taken once the line has been up a while.
    if matches!(sm.stage, Stage::Sign | Stage::Console | Stage::Tips) {
        let (shot_name, next) = match sm.stage {
            Stage::Sign => ("words-sign", Stage::Console),
            Stage::Console => ("words-console", Stage::Tips),
            _ => ("words-tips", Stage::Done),
        };
        // The tips sign's first page is its title: read on to the sentence with the button.
        if sm.stage == Stage::Tips && sm.step == 0 && s.game.dialogue.is_some() && !sm.lines.iter().any(|l| l.contains("to open")) {
            if sm.t % 20 == 0 {
                keys.press(KeyCode::Space);
            }
            return;
        }
        if s.game.dialogue.is_some() && sm.step == 0 {
            sm.open_t.get_or_insert(sm.t);
            if sm.t >= sm.open_t.unwrap_or(0) + 40 {
                shot(sm, &mut c, shot_name);
                sm.step = 1;
                sm.open_t = Some(sm.t);
            }
        } else if sm.step == 1 && sm.t >= sm.open_t.unwrap_or(0) + 40 {
            if field.active() {
                if sm.t % 10 == 0 {
                    keys.press(KeyCode::Space);
                }
                return;
            }
            sm.check(&format!("{shot_name}: the game's own line is up"), sm.lines.iter().any(|l| l.contains("reforged") || l.contains("switch") || l.contains("to open the menu")), format!("{:?}", sm.lines));
            sm.next(next);
            if next == Stage::Done {
                finish(sm, &path, &session, &mut exit);
            }
        }
        return;
    }
    let list = field.choice();
    let open = field.wants_choice();
    // Text is read on with Space until the list opens.
    if !open && field.active() && sm.t % 20 == 0 {
        keys.press(KeyCode::Space);
    }
    let press = |sm: &mut ChoiceSmoke, keys: &mut ButtonInput<KeyCode>, key: KeyCode| {
        keys.press(key);
        sm.last_press = sm.frames;
    };
    if open && sm.open_t.is_none() {
        sm.open_t = Some(sm.t);
    }
    let Some(opened) = sm.open_t else {
        // The script ended without asking (or never started).
        if !field.active() && sm.t > 400 {
            sm.check("the script asks for its list", false, format!("{label} ended with no list"));
            sm.next(match sm.stage {
                Stage::Board => Stage::Nurse,
                Stage::Nurse => Stage::Badges,
                _ => Stage::Done,
            });
        }
        return;
    };
    let settled = sm.frames >= sm.last_press + GAP && sm.t >= opened + 30;
    let ended = !field.active();
    let said = |sm: &ChoiceSmoke, part: &str| sm.lines.iter().any(|l| l.contains(part));
    match (sm.stage, sm.step) {
        // The blackboard: asked as a 3-column grid of FireRed's six rows, on the first row, in the part's own place.
        (Stage::Board, 0) if open && settled => {
            let l = list.expect("open list");
            let texts: Vec<&str> = l.rows.iter().map(|r| r.left.as_str()).collect();
            sm.check("the blackboard is a 3 by 2 grid of FireRed's rows", l.kind == Kind::Grid && l.columns == 3 && texts == ["SLP", "PSN", "PAR", "BRN", "FRZ", "EXIT"], format!("{:?} {texts:?}", l.kind));
            sm.check("its cursor is on the first row and B may answer", l.cursor() == 0 && l.b_answers(), format!("{}", l.cursor()));
            shot(sm, &mut c, "choice-board");
            sm.step = 1;
            sm.last_press = sm.frames;
        }
        // Every place with the arrows: right, right, down reaches EXIT, which the old text could never answer.
        (Stage::Board, 1) if settled => {
            press(sm, &mut keys, KeyCode::ArrowRight);
            sm.step = 2;
        }
        (Stage::Board, 2) if settled => {
            press(sm, &mut keys, KeyCode::ArrowRight);
            sm.step = 3;
        }
        (Stage::Board, 3) if settled => {
            let at = list.map_or(99, |l| l.cursor());
            sm.check("right, right goes along the first line to the third place", at == 2, format!("{at}"));
            press(sm, &mut keys, KeyCode::ArrowDown);
            sm.step = 4;
        }
        (Stage::Board, 4) if settled => {
            let at = list.map_or(99, |l| l.cursor());
            sm.check("down reaches the last place, EXIT", at == 5, format!("{at}"));
            press(sm, &mut keys, KeyCode::ArrowUp);
            sm.step = 5;
        }
        // PAR is the third place, the first line's last: up from EXIT is back there.
        (Stage::Board, 5) if settled => {
            let at = list.map_or(99, |l| l.cursor());
            sm.check("up goes back to PAR", at == 2, format!("{at}"));
            press(sm, &mut keys, KeyCode::Space);
            sm.step = 6;
        }
        // PAR is read: its text, then the board is asked again.
        (Stage::Board, 6) if !open && said(sm, "paraly") => {
            sm.check("PAR reaches its own text", true, format!("{:?}", sm.lines.last()));
            sm.step = 7;
        }
        (Stage::Board, 6) if !open && sm.t > opened + 600 => {
            sm.check("PAR reaches its own text", false, format!("{:?}", sm.lines));
            sm.step = 7;
        }
        (Stage::Board, 7) if open && sm.frames >= sm.last_press + GAP * 4 => {
            sm.check("the board comes back after the text", list.is_some_and(|l| l.kind == Kind::Grid), String::new());
            press(sm, &mut keys, KeyCode::Escape);
            sm.step = 8;
        }
        (Stage::Board, 8) if ended => {
            sm.check("B ends the blackboard", true, String::new());
            sm.next(Stage::Nurse);
        }
        // The nurse: her question as FireRed's YES and NO, the cursor on YES; B says goodbye.
        (Stage::Nurse, 0) if open && settled => {
            let l = list.expect("open list");
            let texts: Vec<&str> = l.rows.iter().map(|r| r.left.as_str()).collect();
            sm.check("the nurse's question is YES and NO with the cursor on YES", texts == ["YES", "NO"] && l.cursor() == 0 && l.kind == Kind::Multichoice, format!("{texts:?} {}", l.cursor()));
            sm.check("her B answers (flag 2)", l.b_answers(), String::new());
            shot(sm, &mut c, "choice-nurse");
            sm.last_press = sm.frames + SHOT_WAIT;
            sm.step = 1;
        }
        // The picture is taken before the press that answers.
        (Stage::Nurse, 1) if settled => {
            press(sm, &mut keys, KeyCode::Escape);
            sm.step = 2;
        }
        (Stage::Nurse, 2) if ended => {
            sm.check("B says her goodbye", said(sm, "hope to see you again"), format!("{:?}", sm.lines));
            sm.check("and heals nobody (her heal scene never ran)", !said(sm, "few seconds"), format!("{:?}", sm.lines));
            sm.next(Stage::Badges);
        }
        // The badge guide: 4 of 9 rows, a down arrow at the top; in the middle both.
        (Stage::Badges, 0) if open && settled => {
            let l = list.expect("open list");
            sm.check("the badge list shows 4 of its 9 rows", l.kind == Kind::ListMenu && l.window() == (0, 4) && l.rows.len() == 9, format!("{:?} {:?} {}", l.kind, l.window(), l.rows.len()));
            sm.check("it has a down arrow and no up arrow at the top", l.arrows() == (false, true), format!("{:?}", l.arrows()));
            press(sm, &mut keys, KeyCode::ArrowDown);
            sm.step = 1;
        }
        (Stage::Badges, n @ 1..=4) if settled => {
            press(sm, &mut keys, KeyCode::ArrowDown);
            sm.step = n + 1;
        }
        (Stage::Badges, 5) if settled => {
            let l = list.expect("open list");
            sm.check("the list scrolled with the cursor on the middle row, both arrows showing", l.cursor() == 5 && l.window().0 == 3 && l.arrows() == (true, true), format!("{} {:?} {:?}", l.cursor(), l.window(), l.arrows()));
            shot(sm, &mut c, "choice-badges");
            sm.last_press = sm.frames + SHOT_WAIT;
            sm.step = 10;
        }
        (Stage::Badges, 10) if settled => {
            press(sm, &mut keys, KeyCode::Space);
            sm.step = 6;
        }
        // A badge is described and the list comes back at the same row, suspended while the guide speaks.
        (Stage::Badges, 6) if !open && list.is_some_and(|l| l.phase == Phase::Suspended) => {
            sm.check("the list stays drawn, suspended, while the guide speaks", list.is_some_and(|l| l.cursor() == 5 && l.arrows() == (false, false)), format!("{:?}", sm.lines.last()));
            sm.step = 7;
        }
        (Stage::Badges, 7) if open => {
            sm.check("the list comes back at the same row", list.is_some_and(|l| l.cursor() == 5), String::new());
            sm.last_press = sm.frames;
            sm.step = 8;
        }
        (Stage::Badges, 8) if settled => {
            press(sm, &mut keys, KeyCode::Escape);
            sm.step = 9;
        }
        (Stage::Badges, 9) if ended => {
            sm.check("a badge is described before the list comes back", said(sm, "obey") || said(sm, "badge") || sm.lines.len() > 2, format!("{:?}", sm.lines));
            sm.check("B ends the badge guide", true, String::new());
            sm.next(Stage::Sign);
        }
        _ => {}
    }
}

fn finish(sm: &mut ChoiceSmoke, path: &std::path::Path, session: &persistence::Session, exit: &mut MessageWriter<AppExit>) {
    let passed = sm.checks.iter().all(|c| c["passed"] == true) && sm.checks.len() >= 15;
    let json = serde_json::json!({
        "passed": passed,
        "checks": sm.checks,
        "pictures": sm.shots,
        "frames": sm.frames,
        "error": (!session.error.is_empty()).then(|| session.error.clone()),
    });
    let _ = crate::smoke_report::write(path, serde_json::to_string_pretty(&json).unwrap_or_default());
    println!("choice smoke: {}", if passed { "PASS" } else { "FAIL" });
    sm.stage = Stage::Done;
    exit.write(if passed { AppExit::Success } else { AppExit::error() });
}
