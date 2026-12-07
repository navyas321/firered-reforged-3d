//! `--bill-smoke --actor-scenes` (0.12.0), hidden and silent: BILL's scene in the Sea Cottage on Route 25 played as a player
//! plays it, by presses of A through the runner's own parts. The player stands in front of BILL the Pokemon and talks to
//! him (help me out: yes), he walks into the right machine; the player reads the computer; the cell separator runs (the
//! camera leaves the player and pans to the machines, the lamps and doors of both machines change, the cable's ball runs,
//! BILL steps out of the left machine as himself, the camera comes back); the player talks to him and is given the
//! S.S. TICKET. Where the player stands is set between the three parts (the way there is a walk of the map's own, which
//! other smokes walk); nothing the scene does is set by hand. The cottage is entered through Route 25's door (FireRed's own
//! warp, so the map's OnTransition runs) with the CASCADEBADGE won: no end line is said in the cottage (G-4). After the ticket the
//! player is put in Cerulean City at (27, 30) with it held and walks south through (27, 31), the cell only the ticket frees,
//! onto Route 5, where the end-for-now line is said once.
//!
//! With FR3D_PROMO=1 (0.19.0 promo capture, design/PROMO-start.md shots S1 to S3 in one take) the run starts on Route 25 with PIKACHU
//! out as the follower, walks up to the cottage and in, and plays the scene to the machines, with a frame kept every PROMO_STEP game
//! frames in promo-frames/ beside the result (promo-0000.png on; the frames are joined into a clip outside the repository).
//!
//! Pictures bill-1-pokemon.png (BILL the Pokemon), bill-2-machine.png (him at the machine, its door sliding open),
//! bill-3-cable.png (the cable's ball), bill-4-housing.png (a machine's housing pulsing), bill-5-man.png (BILL the man),
//! bill-6-ticket.png (the ticket's line) and bill-7-route5.png (the end line); the result to bill-smoke-result.json; exit 1 on failure.
use super::{field_screen, persistence, Simulation};
use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};
use firered_native_prototype::teleporter_scene::{DoorGlow, Lamp, LOCALID_CAMERA};
use firered_native_prototype::{Cell, EAST, NORTH, SOUTH};
use std::path::PathBuf;

const MAP: &str = "route25_sea_cottage";
/// Where the player stands for each part: in front of the Pokemon BILL, at the computer, in front of BILL the man.
const BY_CLEFAIRY: Cell = Cell(9, 6);
const AT_COMPUTER: Cell = Cell(4, 6);
const BY_BILL: Cell = Cell(7, 7);
/// Route 25's door to the cottage is the cell (51, 4): the player stands below it and walks north onto it.
const BELOW_DOOR: Cell = Cell(51, 5);
/// Cerulean City: the cell north of the one the S.S. TICKET frees (FireRed puts SLOWBRO and the girl on (26, 31) and (27, 31) without it).
const CERULEAN_NORTH: Cell = Cell(26, 30);
/// Below Cerulean's wall (the only gap in it holds a CUT tree) the road to Route 5: the player is set down there to walk on.
const CERULEAN_SOUTH: Cell = Cell(30, 36);
const BLOCKED: [Cell; 2] = [Cell(26, 31), Cell(27, 31)];
/// The two people (the map's own local ids).
const BILL_MAN: u16 = 1;
const BILL_POKEMON: u16 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Default)]
enum Stage {
    #[default]
    Enter,
    Talk,
    Computer,
    Man,
    Ticket,
    South,
    Done,
}

#[derive(Resource, Default)]
pub(super) struct BillSmoke {
    result: Option<PathBuf>,
    stage: Stage,
    /// Frames in this stage and in all.
    t: u32,
    frames: u32,
    /// A is pressed once to begin a part (the talk); then only to read on.
    begun: bool,
    /// The part's script has been seen running (after A began it): its end is then the field idle again.
    running: bool,
    last_press: u32,
    lines: Vec<String>,
    checks: Vec<serde_json::Value>,
    shots: Vec<String>,
    /// The pictures asked for (index into SHOTS) and the frame of each.
    taken: [bool; 7],
    camera_cells: Vec<[f32; 2]>,
    /// The player was seen on Route 25 before the cottage (the door's warp brought him in).
    via_door: bool,
    /// FR3D_PROMO: PIKACHU follows, and the frames of S1 to S3 are kept.
    promo: bool,
    promo_frames: u32,
}

/// A frame is kept every this many game frames (the run draws at up to 240 a second: 16 is a 15 per second clip), at most PROMO_MAX of them.
const PROMO_STEP: u32 = 16;
const PROMO_MAX: u32 = 2400;
/// Where S1 starts: on Route 25, a few cells west of the door's cell column, walking east then north to the door (the cell below the door is BELOW_DOOR).
const PROMO_START: Cell = Cell(44, 5);

const SHOTS: [&str; 7] = ["bill-1-pokemon", "bill-2-machine", "bill-3-cable", "bill-4-housing", "bill-5-man", "bill-6-ticket", "bill-7-route5"];
/// FLAG_HIDE_NUGGET_BRIDGE_ROCKET (include/constants/flags.h: 0x031), which the ticket's script sets.
const HIDE_NUGGET_BRIDGE_ROCKET: u16 = 0x031;
/// The story's end line (field_screen STORY_END_LINE), as the smoke reads it (lower case).
const END_LINE: &str = "as far as the story goes";

impl BillSmoke {
    pub fn new(enabled: bool, result: PathBuf) -> Self {
        Self { result: enabled.then_some(result), promo: enabled && std::env::var("FR3D_PROMO").as_deref() == Ok("1"), ..default() }
    }
    fn check(&mut self, name: &str, ok: bool, detail: String) {
        if !ok {
            eprintln!("[bill-smoke] FAIL {name}: {detail}");
        }
        self.checks.push(serde_json::json!({ "check": name, "passed": ok, "detail": detail }));
    }
    fn next(&mut self, stage: Stage) {
        self.stage = stage;
        self.t = 0;
        self.begun = false;
        self.running = false;
    }
}

/// Frames between presses of A: the line is read and drawn between them.
const GAP: u32 = 14;
/// Frames the scene may take before the run says where it stopped (the run draws at up to 240 a second).
const STAGE_FRAMES: u32 = 40_000;

#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
    mut c: Commands,
    mut sm: ResMut<BillSmoke>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut s: ResMut<Simulation>,
    mut session: ResMut<persistence::Session>,
    field: Res<field_screen::Field>,
    prefs: Res<super::Preferences>,
    mut exit: MessageWriter<AppExit>,
) {
    let Some(path) = sm.result.clone() else { return };
    let sm = &mut *sm;
    if sm.stage == Stage::Done {
        return;
    }
    sm.frames += 1;
    sm.t += 1;
    keys.release(KeyCode::Space);
    let text = s.game.dialogue.as_ref().and_then(|(_, pages, i)| pages.get(*i)).map(|l| l.replace('\n', " ").to_lowercase());
    if let Some(line) = &text {
        if sm.lines.last() != Some(line) {
            sm.lines.push(line.clone());
        }
    }
    let shot = |sm: &mut BillSmoke, c: &mut Commands, n: usize| {
        if !sm.taken[n] {
            sm.taken[n] = true;
            c.spawn(Screenshot::primary_window()).observe(save_to_disk(path.with_file_name(format!("{}.png", SHOTS[n]))));
            sm.shots.push(format!("{}.png", SHOTS[n]));
        }
    };
    if sm.t > STAGE_FRAMES {
        let stage = sm.stage;
        sm.check("each part finishes in time", false, format!("stopped in {stage:?} on {} at {:?}: waiting {} {:?}", s.game.map, s.game.position, field.waiting_on(), sm.lines.last()));
        finish(sm, &path, &session, &mut exit);
        return;
    }
    if sm.promo && sm.frames % PROMO_STEP == 0 && sm.promo_frames < PROMO_MAX && matches!(sm.stage, Stage::Enter | Stage::Talk | Stage::Computer) {
        let dir = path.with_file_name("promo-frames");
        let _ = std::fs::create_dir_all(&dir);
        c.spawn(Screenshot::primary_window()).observe(save_to_disk(dir.join(format!("promo-{:04}.png", sm.promo_frames))));
        sm.promo_frames += 1;
    }
    if let Some(at) = field.actors.camera_at() {
        if sm.camera_cells.last() != Some(&at) {
            sm.camera_cells.push(at);
        }
    }
    let idle = !field.active() && !field.entering() && s.game.map == MAP && s.game.dialogue.is_none() && !s.game.script_locked && s.game.pending_script.is_none();
    let scene = &field.teleporter;
    // A is pressed to read on, to answer a question YES (its cursor starts there) and, once, to begin a talk.
    let reading = s.game.dialogue.is_some() || field.wants_choice();
    let press = |sm: &mut BillSmoke, keys: &mut ButtonInput<KeyCode>| {
        keys.press(KeyCode::Space);
        sm.last_press = sm.frames;
    };
    let ready = sm.frames >= sm.last_press + GAP;
    let person = |id: u16| field.actors.actors.iter().find(|a| a.object.local_id == id);
    match sm.stage {
        // The cottage, entered as a player enters it: BILL the Pokemon by the machines.
        Stage::Enter => {
            // A Story game with the CASCADEBADGE (and the BOULDERBADGE before it): the end line must still not be said here.
            if sm.t == 5 {
                session.state.play = Some(firered_native_prototype::core::Play::Story);
                for badge in 0..2 {
                    session.state.events.flag_set(super::trainer_card::FIRST_BADGE_FLAG + badge);
                }
            }
            // Through Route 25's door: the player stands below it and walks north onto the door's cell (FireRed's own warp, so
            // the cottage's OnTransition runs).
            if sm.promo && sm.t == 6 {
                // PIKACHU out as the follower (follower::choose), the way a player sets it with the party's FOLLOW.
                let persistence::Session { data, state, .. } = &mut *session;
                let id = data.ids["SPECIES_PIKACHU"];
                let mon = firered_native_prototype::core::Pokemon::create(data, &mut state.rng, id, 20, 31, None, firered_native_prototype::core::OtId::Player, state.trainer_id).expect("a PIKACHU");
                state.party.push(mon);
                let slot = state.party.len() - 1;
                let _ = firered_native_prototype::follower::choose(&mut state.party, slot);
            }
            if sm.promo && sm.t == 20 {
                // S1: Route 25 outside, walking east along the row below the door, then north through it.
                s.place("route25", PROMO_START, Some(EAST));
            }
            if sm.promo && sm.t > 20 && s.game.map == "route25" && s.game.position.0 < BELOW_DOOR.0 {
                keys.press(super::story_smoke::arrow(EAST, &prefs));
            } else if sm.promo && sm.t > 20 && s.game.map == "route25" && s.game.position == BELOW_DOOR {
                keys.press(super::story_smoke::arrow(NORTH, &prefs));
            }
            if !sm.promo && sm.t == 20 {
                s.place("route25", BELOW_DOOR, Some(NORTH));
            }
            sm.via_door |= sm.t > 22 && s.game.map == "route25";
            if !sm.promo && sm.t > 20 && s.game.map != MAP {
                keys.press(super::story_smoke::arrow(NORTH, &prefs));
            } else if !sm.promo {
                keys.release(super::story_smoke::arrow(NORTH, &prefs));
            }
            if sm.t == 21 + 600 && s.game.map != MAP {
                sm.check("the player walked in through Route 25's door", false, format!("on {} at {:?}", s.game.map, s.game.position));
                finish(sm, &path, &session, &mut exit);
                return;
            }
            // The Pokemon's model is loaded by then (a plain block stands in until it is).
            if sm.t > 700 && idle {
                sm.check("the player came in through Route 25's door", sm.via_door, format!("{:?}", s.game.position));
                sm.check("no end line is said in the cottage", !sm.lines.iter().any(|l| l.contains(END_LINE)), format!("{:?}", sm.lines));
                sm.check("BILL the Pokemon is in the cottage and BILL the man is not", person(BILL_POKEMON).is_some_and(|a| a.present) && person(BILL_MAN).is_some_and(|a| !a.present), String::new());
                s.place(MAP, BY_CLEFAIRY, Some(EAST));
                sm.next(Stage::Talk);
            }
        }
        // The first talk: yes, help me out; he walks to the machine, the door slides, he steps in and is gone.
        Stage::Talk => {
            if sm.t == 30 {
                shot(sm, &mut c, 0);
            }
            if sm.t < 60 {
                return;
            }
            // The door of the right machine, open, and him standing by it.
            if scene.door_open(Cell(10, 3)) >= 0.66 && person(BILL_POKEMON).is_some_and(|a| a.present) {
                shot(sm, &mut c, 1);
            }
            if ready && (reading || (idle && !sm.begun)) {
                sm.begun |= idle;
                press(sm, &mut keys);
            }
            if sm.begun && !idle {
                sm.running = true;
            }
            if sm.running && idle && person(BILL_POKEMON).is_some_and(|a| !a.present) {
                sm.check("he asked for help and walked into the machine, the door slid open and shut", sm.lines.iter().any(|l| l.contains("help me out")) && scene.seen.doors_opened == 0b01 && scene.seen.doors_closed == 0b01, format!("{:?} {:?}", scene.seen, sm.lines));
                s.place(MAP, AT_COMPUTER, Some(NORTH));
                sm.next(Stage::Computer);
            }
        }
        // The computer: the cell separator.
        Stage::Computer => {
            if sm.t < 60 {
                return;
            }
            // The cable's ball on its second cell; a machine's housing red over a fully glowing door.
            if scene.ball() == Some(2) {
                shot(sm, &mut c, 2);
            }
            if scene.lamp(0) == Lamp::Red && scene.door_glow(0) == DoorGlow::Full && field.actors.camera_at().is_some_and(|at| at[0] > 5.) {
                shot(sm, &mut c, 3);
            }
            if ready && (reading || (idle && !sm.begun)) {
                sm.begun |= idle;
                press(sm, &mut keys);
            }
            if sm.begun && !idle {
                sm.running = true;
            }
            if sm.running && idle && person(BILL_MAN).is_some_and(|a| a.present) {
                let seen = &scene.seen;
                let looks = [Lamp::Green.bit() | Lamp::Yellow.bit() | Lamp::Red.bit(); 2];
                sm.check("both machines' lamps went yellow and red and back to green", seen.lamps == looks, format!("{:?}", seen.lamps));
                sm.check("their doors glowed half and full", seen.glows == [DoorGlow::Plain.bit() | DoorGlow::Half.bit() | DoorGlow::Full.bit(); 2], format!("{:?}", seen.glows));
                sm.check("the cable's ball ran its four cells", seen.ball_cells == 0b1111, format!("{:#b}", seen.ball_cells));
                sm.check("both doors opened and shut", seen.doors_opened == 0b11 && seen.doors_closed == 0b11, format!("{:?}", seen));
                let pan = sm.camera_cells.iter().any(|c| c[0] > 5.9 && c[1] < 4.1);
                sm.check("the camera left the player, panned to the machines and came back", pan && field.actors.camera_at().is_none(), format!("{:?}", sm.camera_cells));
                sm.check("the camera object began on the player's cell", sm.camera_cells.first() == Some(&[AT_COMPUTER.0 as f32, AT_COMPUTER.1 as f32]), format!("{:?}", sm.camera_cells.first()));
                sm.check("no camera object is left", field.actors.actors.iter().all(|a| a.object.local_id != LOCALID_CAMERA), String::new());
                sm.next(Stage::Man);
            }
        }
        // BILL the man stands in the middle of the room.
        Stage::Man => {
            if sm.t == 80 {
                sm.check("BILL the man stands at (7, 6)", person(BILL_MAN).is_some_and(|a| a.present && a.at == Cell(7, 6)), String::new());
                shot(sm, &mut c, 4);
            }
            if sm.t == 150 {
                s.place(MAP, BY_BILL, Some(NORTH));
                sm.next(Stage::Ticket);
            }
        }
        // He gives the ticket.
        Stage::Ticket => {
            if sm.t < 60 {
                return;
            }
            // The ticket's line is held a moment, for its picture, before it is read on.
            if !sm.taken[5] && text.as_deref().is_some_and(|l| l.contains("s.s. ticket") && l.contains("received")) {
                shot(sm, &mut c, 5);
                sm.last_press = sm.frames + 40;
            }
            if ready && (reading || (idle && !sm.begun)) {
                sm.begun |= idle;
                press(sm, &mut keys);
            }
            if sm.begun && !idle {
                sm.running = true;
            }
            if sm.running && idle {
                let ticket = session.data.ids.get("ITEM_SS_TICKET").copied();
                let in_key_items = ticket.is_some_and(|id| session.data.pocket(id).is_some_and(|p| session.state.bag.pockets[p].iter().any(|slot| slot.item == id && slot.quantity == 1)));
                sm.check("the S.S. TICKET is in the BAG", in_key_items, String::new());
                sm.check("the ticket's flags are set", [0x234, 0x235, 0x031].iter().all(|f| session.state.events.flag_get(*f)), String::new());
                sm.check("his line says the ticket", sm.lines.iter().any(|l| l.contains("s.s. ticket")), format!("{:?}", sm.lines));
                sm.check("no end line was said in the cottage", !sm.lines.iter().any(|l| l.contains(END_LINE)), format!("{:?}", sm.lines));
                sm.next(Stage::South);
            }
        }
        // With the ticket: Cerulean City's south way, then Route 5, where the end line is said once.
        Stage::South => {
            if sm.t == 20 {
                s.place("cerulean", CERULEAN_NORTH, Some(SOUTH));
            }
            if sm.t == 400 {
                // The blockers FireRed places without the ticket are not there (its OnTransition ran with the flag set).
                let blocked = field.actors.actors.iter().filter(|a| a.present && BLOCKED.contains(&a.at)).count();
                sm.check("SLOWBRO and the girl are not on (26, 31) and (27, 31)", s.game.map == "cerulean" && blocked == 0, format!("{} on {:?}, {blocked} there", s.game.map, BLOCKED));
            }
            // BILL's last words (the cruise ship) may still be open as the player is set down: read them on first.
            if ready && reading && s.game.map != "route5" {
                press(sm, &mut keys);
            }
            if sm.t == 401 {
                s.place("cerulean", CERULEAN_SOUTH, Some(SOUTH));
            }
            if sm.t > 401 && s.game.map == "cerulean" {
                keys.press(super::story_smoke::arrow(SOUTH, &prefs));
            } else {
                keys.release(super::story_smoke::arrow(SOUTH, &prefs));
            }
            if s.game.map == "route5" {
                let quiet = !field.active() && !field.entering() && s.game.dialogue.is_none() && !s.game.script_locked && s.game.pending_script.is_none();
                // The end line, held a moment for its picture, then read on.
                if !sm.taken[6] && text.as_deref().is_some_and(|l| l.contains(END_LINE)) {
                    shot(sm, &mut c, 6);
                    sm.last_press = sm.frames + 40;
                }
                if ready && reading {
                    press(sm, &mut keys);
                }
                if quiet && sm.taken[6] {
                    let said = sm.lines.iter().filter(|l| l.contains(END_LINE)).count();
                    sm.check("the end line is said once, on Route 5", said == 1, format!("{said} times: {:?}", sm.lines));
                    sm.check("FLAG_HIDE_NUGGET_BRIDGE_ROCKET is set", session.state.events.flag_get(HIDE_NUGGET_BRIDGE_ROCKET), String::new());
                    sm.check("every picture was taken", sm.taken.iter().all(|t| *t), format!("{:?}", sm.taken));
                    finish(sm, &path, &session, &mut exit);
                }
            }
        }
        Stage::Done => {}
    }
}

fn finish(sm: &mut BillSmoke, path: &std::path::Path, session: &persistence::Session, exit: &mut MessageWriter<AppExit>) {
    let passed = sm.checks.iter().all(|c| c["passed"] == true) && sm.checks.len() >= 10;
    let json = serde_json::json!({
        "passed": passed,
        "checks": sm.checks,
        "pictures": sm.shots,
        "frames": sm.frames,
        "error": (!session.error.is_empty()).then(|| session.error.clone()),
    });
    let _ = crate::smoke_report::write(path, serde_json::to_string_pretty(&json).unwrap_or_default());
    println!("bill smoke: {}", if passed { "PASS" } else { "FAIL" });
    sm.stage = Stage::Done;
    exit.write(if passed { AppExit::Success } else { AppExit::error() });
}
