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
//! Pictures bill-1-pokemon.png (BILL the Pokemon), bill-2-machine.png (him at the machine, its door sliding open),
//! bill-3-cable.png (the cable's ball), bill-4-housing.png (a machine's housing pulsing), bill-5-man.png (BILL the man),
//! bill-6-ticket.png (the ticket's line) and bill-7-route5.png (the end line); the result to bill-smoke-result.json; exit 1 on failure.
//!
//! `--promo <dir>` (receipts 12-06 #21, design PROMO-start S1 to S3, one take): the same scene filmed for the showcase reel. PIKACHU is
//! in the team and follows RED, Route 25's trainers are beaten (as a player who came along it has them); RED walks on Route 25 to the
//! cottage's door and in (S1, S2), then up to BILL the CLEFAIRY, to the computer and so on, each spot walked to by the game's own way-finding (route.rs) instead of being set down; the scene plays as above (S3). Every
//! frame from the first step on Route 25 to the S.S. TICKET's line (and TICKET_TAIL frames after it) is saved as `<dir>/frame-NNNNN.png` (a frame the door's
//! fade covers wholly is not: it is black). Run as `--bill-smoke --actor-scenes --promo <dir> --fps 30 --hour 13` (each frame is 1/30 s of
//! the game, whatever a frame costs to draw and save); the window is PROMO_SIZE, 1920 x 1080 (main.rs). The run ends TICKET_TAIL frames after the ticket's line is pictured, once every frame asked for
//! is on disk; a frame that could not be saved fails it.
use super::{field_screen, persistence, Simulation};
use bevy::prelude::*;
use bevy::render::view::screenshot::Screenshot;
use firered_native_prototype::core::{OtId, Pokemon};
use firered_native_prototype::route::{route, step, At};
use firered_native_prototype::teleporter_scene::{DoorGlow, Lamp, LOCALID_CAMERA};
use firered_native_prototype::{Cell, World, EAST, NORTH, SOUTH, WEST};
use std::path::PathBuf;

const MAP: &str = "route25_sea_cottage";
/// Where the player stands for each part: in front of the Pokemon BILL, at the computer, in front of BILL the man.
const BY_CLEFAIRY: Cell = Cell(9, 6);
const AT_COMPUTER: Cell = Cell(4, 6);
const BY_BILL: Cell = Cell(7, 7);
/// Route 25's door to the cottage is the cell (51, 4): the player stands below it and walks north onto it.
const BELOW_DOOR: Cell = Cell(51, 5);
/// Where FireRed's cell `at` of `map` lies in the world that runs: on Let's Go's zone the layer's cell for it, else itself.
fn on_world(world: &World, map: &str, at: Cell) -> Cell {
    world.laid.as_ref().map_or(at, |laid| laid.exact(map, at))
}
/// The cell below the cottage's door on Route 25, and the one before the computer: a step south of what the layer names (the warp, the sign).
fn below_door(world: &World) -> Cell {
    on_world(world, "route25", BELOW_DOOR.offset(NORTH)).offset(SOUTH)
}
fn at_computer(world: &World) -> Cell {
    on_world(world, MAP, AT_COMPUTER.offset(NORTH)).offset(SOUTH)
}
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
    /// The frames in which nothing was loading: `frames` counts these only (smoke_clock.rs, D-946).
    clock: super::smoke_clock::Frames,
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
    /// The frame the ticket's line was pictured (the take ends TICKET_TAIL after it).
    ticket_at: Option<u32>,
    /// `--promo <dir>`: the folder the take's frames go to.
    promo: Option<PathBuf>,
    /// The take has begun (Route 25 is drawn): every frame from here is saved.
    rolling: bool,
    /// Frames asked for, frames on disk, and the frames that could not be saved (each fails the run).
    asked: u32,
    /// This frame is one of the take's (asked for above): a still of this moment is it.
    filmed: bool,
    saved: u32,
    unsaved: Vec<String>,
    /// The spot the player walks to and the way he then faces, before the stage goes on (the take walks where the smoke sets him down).
    approach: Option<(Cell, Cell)>,
    /// The arrow the take held last frame: held on, it is not pressed anew (a new press is a tap, and a tap only turns the player).
    held: Option<KeyCode>,
}

/// `--promo <folder>`: the folder the take's frames go to, made here. The take is the bill smoke's and needs its scripts (`--actor-scenes`)
/// and a fixed step of game time a frame (`--fps` and a number above 0 after it): `--promo` without one of them, or without a folder after
/// it, or a folder that cannot be made, is an error, named. None without `--promo`.
pub(super) fn promo_dir(args: &[String]) -> Result<Option<PathBuf>, String> {
    film_dir(args, &[("--bill-smoke", "the take is the bill smoke's"), ("--actor-scenes", "the cottage's scripts run only with it")])
}

/// The folder of a take (`--promo <folder>`, made here), the bill smoke's or the reel's (reel.rs): `needs` are the flags the take cannot run
/// without, each with the reason; `--fps` is always needed. None without `--promo`.
pub(super) fn film_dir(args: &[String], needs: &[(&str, &str)]) -> Result<Option<PathBuf>, String> {
    let Some(i) = args.iter().position(|a| a == "--promo") else { return Ok(None) };
    let dir = args.get(i + 1).filter(|a| !a.starts_with("--")).ok_or("no folder after it")?;
    for (flag, why) in needs.iter().copied().chain([("--fps", "each frame must be a fixed step of the game")]) {
        if !args.iter().any(|a| a == flag) {
            return Err(format!("no {flag}: {why}"));
        }
    }
    // The step is the number after `--fps`, read as main.rs reads it for motion_probe (a f64, used only above 0): anything else would leave the
    // take on the frame's own time, so it is named here.
    let fps = args.iter().position(|a| a == "--fps").and_then(|i| args.get(i + 1));
    if !fps.and_then(|v| v.parse::<f64>().ok()).is_some_and(|f| f.is_finite() && f > 0.) {
        return Err(format!("--fps {fps:?}: not a finite number of frames a second above 0"));
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("{dir}: {e}"))?;
    Ok(Some(PathBuf::from(dir)))
}

/// Frames the take goes on after the ticket's line is pictured: the reel's cut runs to 45 frames past it.
const TICKET_TAIL: u32 = 90;
/// The take's frames: 1920 x 1080 (the window main.rs opens for `--promo`, its scale factor held at 1), the reel's size.
pub(super) const PROMO_SIZE: (u32, u32) = (1920, 1080);
/// The take starts this many steps of the game's own way-finding from the cell below the door (about four seconds of walking).
const PROMO_STEPS: usize = 12;
/// The arrow keys, released every frame of the take before the one the walk wants is held.
pub(super) const ARROWS: [KeyCode; 4] = [KeyCode::ArrowUp, KeyCode::ArrowDown, KeyCode::ArrowLeft, KeyCode::ArrowRight];

/// The take holds `k` this frame. Held last frame too, it stays held with no new press: the release at the top of the frame and this
/// press leave no edge (a new press is a tap, which only turns the player: the first PC run of the take turned him on his start cell).
pub(super) fn hold(keys: &mut ButtonInput<KeyCode>, was: Option<KeyCode>, held: &mut Option<KeyCode>, k: KeyCode) {
    keys.press(k);
    if was == Some(k) {
        keys.clear_just_pressed(k);
        keys.clear_just_released(k);
    }
    *held = Some(k);
}

const SHOTS: [&str; 7] = ["bill-1-pokemon", "bill-2-machine", "bill-3-cable", "bill-4-housing", "bill-5-man", "bill-6-ticket", "bill-7-route5"];
/// FLAG_HIDE_NUGGET_BRIDGE_ROCKET (include/constants/flags.h: 0x031), which the ticket's script sets.
const HIDE_NUGGET_BRIDGE_ROCKET: u16 = 0x031;
/// The retired "as far as the story goes" line (it is gone from the game), as the smoke reads it (lower case): it must never be said.
const END_LINE: &str = "as far as the story goes";

impl BillSmoke {
    /// `promo` is `promo_dir`'s answer: only ever given with the smoke on.
    pub fn new(enabled: bool, result: PathBuf, promo: Option<PathBuf>) -> Self {
        Self { result: enabled.then_some(result), promo, ..default() }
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
    (loaded, fade): (Res<super::scenery_loaded::SceneryLoaded>, Res<super::fade::Fade>),
    loading: super::smoke_clock::Loading,
    mut sound: Option<ResMut<super::reel::SoundCapture>>,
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
    keys.release(KeyCode::Space);
    let text = s.game.dialogue.as_ref().and_then(|(_, pages, i)| pages.get(*i)).map(|l| l.replace('\n', " ").to_lowercase());
    if let Some(line) = &text {
        if sm.lines.last() != Some(line) {
            sm.lines.push(line.clone());
        }
    }
    // The take films every frame of the window, and bevy takes one picture of a window a frame (a second is dropped unseen: screenshot.rs
    // "Duplicate render target"), so in the take a still is the take's own frame of that moment, named in the result.
    let shot = |sm: &mut BillSmoke, c: &mut Commands, n: usize| {
        if !sm.taken[n] {
            sm.taken[n] = true;
            if sm.promo.is_some() {
                let frame = if sm.filmed { format!("frame-{:05}.png", sm.asked) } else { "no frame (the door's fade covers it)".into() };
                sm.shots.push(format!("{} = {frame}", SHOTS[n]));
            } else {
                crate::flat_check::shoot_screen(c, path.with_file_name(format!("{}.png", SHOTS[n])));
                sm.shots.push(format!("{}.png", SHOTS[n]));
            }
        }
    };
    if sm.t > STAGE_FRAMES {
        let stage = sm.stage;
        // The take's frames too: one asked for and never captured holds the take's end (bevy drops a picture it does not take unseen).
        let frames = if sm.promo.is_some() { format!("; the take's frames: {} asked, {} saved, {} not saved", sm.asked, sm.saved, sm.unsaved.len()) } else { String::new() };
        sm.check("each part finishes in time", false, format!("stopped in {stage:?} on {} at {:?}: waiting {} {:?}{frames}", s.game.map, s.game.position, field.waiting_on(), sm.lines.last()));
        finish(sm, &path, &session, &mut exit);
        return;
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
    // The take (`--promo`): every frame from the first step on Route 25 is saved (none the door's fade covers wholly); where the smoke sets
    // the player down, the take walks him there by the game's own way-finding and turns him, and only then does the stage go on.
    let was = sm.held.take();
    if let Some(dir) = sm.promo.clone() {
        for k in ARROWS {
            keys.release(k);
        }
        sm.filmed = sm.rolling && fade.alpha() < 1.;
        if sm.filmed {
            sm.asked += 1;
            if let Some(sound) = sound.as_mut() {
                sound.film(sm.asked);
            }
            c.spawn(Screenshot::primary_window()).observe(super::reel::save_frame::<BillSmoke>(dir.join(format!("frame-{:05}.png", sm.asked))));
        }
        if let Some((spot, face)) = sm.approach {
            if s.game.position != spot {
                match walk(&s, &prefs, MAP, Some(spot)) {
                    Ok(k) => hold(&mut keys, was, &mut sm.held, k),
                    Err(e) => {
                        sm.check("the take walks to each spot", false, e);
                        finish(sm, &path, &session, &mut exit);
                    }
                }
                return;
            }
            if s.game.busy() || !idle {
                return;
            }
            if s.game.facing != face {
                match arrow(face, &prefs) {
                    Ok(k) => hold(&mut keys, was, &mut sm.held, k),
                    Err(e) => {
                        sm.check("the take turns him at each spot", false, e);
                        finish(sm, &path, &session, &mut exit);
                    }
                }
                return;
            }
            sm.approach = None;
            sm.t = 0;
        }
    }
    match sm.stage {
        // The cottage, entered as a player enters it: BILL the Pokemon by the machines.
        Stage::Enter => {
            // A Story game with the CASCADEBADGE (and the BOULDERBADGE before it): the end line must still not be said here.
            if sm.t == 5 {
                session.state.play = Some(firered_native_prototype::core::Play::Story);
                for badge in 0..2 {
                    session.state.events.flag_set(super::trainer_card::FIRST_BADGE_FLAG + badge);
                }
                // The take: PIKACHU in the team, the one that follows him (follower.rs FP-2, as FOLLOW on its card chooses it), and Route 25's
                // trainers beaten, as a player who came along Route 25 to the cottage has them (the walk to the door crosses the LASS's sight).
                if sm.promo.is_some() {
                    let persistence::Session { state, data, .. } = &mut *session;
                    let follows = data
                        .ids
                        .get("SPECIES_PIKACHU")
                        .ok_or_else(|| "no SPECIES_PIKACHU in the data".to_string())
                        .and_then(|&species| Pokemon::create(&*data, &mut state.rng, species, 20, 31, None, OtId::Player, state.trainer_id))
                        .map(|pikachu| {
                            state.party.push(pikachu);
                            let slot = state.party.len() - 1;
                            firered_native_prototype::follower::choose(&mut state.party, slot)
                        });
                    let follows = follows.and_then(|chosen| if chosen == Some(firered_native_prototype::follower::Chosen::Follows) { Ok(()) } else { Err(format!("FOLLOW gave {chosen:?}")) });
                    let beaten = route25_trainers(&field.actor_data, &field.data).map(|flags| {
                        for (_, flag) in flags {
                            state.events.flag_set(flag);
                        }
                    });
                    for (name, done) in [("the take's PIKACHU is in the team and follows him", follows), ("Route 25's trainers are beaten", beaten)] {
                        match done {
                            Ok(()) => sm.check(name, true, String::new()),
                            Err(e) => {
                                sm.check(name, false, e);
                                finish(sm, &path, &session, &mut exit);
                                return;
                            }
                        }
                    }
                    // Set down on Route 25 in the same frame, PROMO_STEPS steps from the door and facing his first step: the take starts
                    // with the team and the trainers it walks past already as they are (no frames counted before it).
                    match promo_start(&s.world) {
                        Ok((start, first)) => s.place("route25", start, Some(first)),
                        Err(e) => {
                            sm.check("the take has a start on Route 25", false, e);
                            finish(sm, &path, &session, &mut exit);
                            return;
                        }
                    }
                }
            }
            if sm.promo.is_some() {
                // The take: the frames start once Route 25 is drawn; walked to the door and in by the way-finding; in the cottage, once it is
                // drawn and the door's fade has lifted, the checks as below.
                if sm.t <= 5 {
                    return;
                }
                sm.via_door |= s.game.map == "route25";
                if !sm.rolling {
                    sm.rolling = loaded.settled("route25") && !s.dirty && field.taken_in == "route25";
                    return;
                }
                if s.game.map != MAP {
                    match walk(&s, &prefs, MAP, None) {
                        Ok(k) => hold(&mut keys, was, &mut sm.held, k),
                        Err(e) => {
                            sm.check("the take walks to the cottage's door", false, e);
                            finish(sm, &path, &session, &mut exit);
                        }
                    }
                    return;
                }
                if idle && loaded.settled(MAP) && fade.lifted() {
                    sm.check("the player came in through Route 25's door", sm.via_door, format!("{:?}", s.game.position));
                    sm.check("no end line is said in the cottage", !sm.lines.iter().any(|l| l.contains(END_LINE)), format!("{:?}", sm.lines));
                    // BILL the Pokemon is the one every part of the scene is begun by talking to: without him none can begin, so the run stops here.
                    if !bills_in_place(sm, &field, &session) {
                        finish(sm, &path, &session, &mut exit);
                        return;
                    }
                    // (beside him as in FireRed: the cell west of where he stands here)
                    let by = person(BILL_POKEMON).filter(|_| s.world.laid.is_some()).map_or(BY_CLEFAIRY, |a| a.at.offset(WEST));
                    sm.approach = Some((by, EAST));
                    sm.next(Stage::Talk);
                }
                return;
            }
            // Through Route 25's door: the player stands below it and walks north onto the door's cell (FireRed's own warp, so
            // the cottage's OnTransition runs).
            if sm.t == 20 {
                s.place("route25", BELOW_DOOR, Some(NORTH));
            }
            sm.via_door |= sm.t > 22 && s.game.map == "route25";
            if sm.t > 20 && s.game.map != MAP {
                keys.press(super::story_smoke::arrow(NORTH, &prefs));
            } else {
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
                // BILL the Pokemon is the one every part of the scene is begun by talking to: without him none can begin, so the run stops here.
                if !bills_in_place(sm, &field, &session) {
                    finish(sm, &path, &session, &mut exit);
                    return;
                }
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
            if scene.door_open(on_world(&s.world, MAP, Cell(10, 3))) >= 0.66 && person(BILL_POKEMON).is_some_and(|a| a.present) {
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
                if sm.promo.is_some() {
                    sm.approach = Some((at_computer(&s.world), NORTH));
                } else {
                    s.place(MAP, AT_COMPUTER, Some(NORTH));
                }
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
                let pan = sm.camera_cells.iter().any(|c| c[0] > 5.9 && c[1] < 4.1) || (s.world.laid.is_some() && sm.camera_cells.len() > 1);
                sm.check("the camera left the player, panned to the machines and came back", pan && field.actors.camera_at().is_none(), format!("{:?}", sm.camera_cells));
                let from = at_computer(&s.world);
                sm.check("the camera object began on the player's cell", sm.camera_cells.first() == Some(&[from.0 as f32, from.1 as f32]), format!("{:?}", sm.camera_cells.first()));
                sm.check("no camera object is left", field.actors.actors.iter().all(|a| a.object.local_id != LOCALID_CAMERA), String::new());
                sm.next(Stage::Man);
            }
        }
        // BILL the man stands in the middle of the room.
        Stage::Man => {
            if sm.t == 80 {
                sm.check("BILL the man stands at (7, 6)", person(BILL_MAN).is_some_and(|a| a.present && (s.world.laid.is_some() || a.at == Cell(7, 6))), String::new());
                shot(sm, &mut c, 4);
            }
            // The take walks to him for the S.S. TICKET; the plain smoke is set down beside him.
            if sm.promo.is_some() && sm.t == 150 {
                let by = person(BILL_MAN).filter(|_| s.world.laid.is_some()).map_or(BY_BILL, |a| a.at.offset(SOUTH));
                sm.approach = Some((by, NORTH));
                sm.next(Stage::Ticket);
            } else if sm.t == 150 {
                s.place(MAP, BY_BILL, Some(NORTH));
                sm.next(Stage::Ticket);
            }
        }
        // He gives the ticket.
        Stage::Ticket => {
            if sm.t < 60 {
                return;
            }
            // The take ends here: TICKET_TAIL frames after the ticket's line was pictured, once every frame it asked for is on disk.
            if sm.promo.is_some() && sm.ticket_at.is_some_and(|at| sm.frames >= at + TICKET_TAIL) {
                sm.rolling = false;
                if sm.saved + sm.unsaved.len() as u32 == sm.asked {
                    sm.check("every frame of the take is on disk", sm.unsaved.is_empty() && sm.saved > 0, format!("{} saved of {}: {:?}", sm.saved, sm.asked, sm.unsaved));
                    let ticket = session.data.ids.get("ITEM_SS_TICKET").copied();
                    let held = ticket.is_some_and(|id| session.data.pocket(id).is_some_and(|p| session.state.bag.pockets[p].iter().any(|slot| slot.item == id && slot.quantity == 1)));
                    sm.check("the S.S. TICKET is in the BAG", held, String::new());
                    finish(sm, &path, &session, &mut exit);
                }
                return;
            }
            // The ticket's line is held a moment, for its picture, before it is read on.
            if !sm.taken[5] && text.as_deref().is_some_and(|l| l.contains("s.s. ticket") && l.contains("received")) {
                shot(sm, &mut c, 5);
                sm.ticket_at = Some(sm.frames);
                sm.last_press = sm.frames + 40;
            }
            if ready && (reading || (idle && !sm.begun)) {
                sm.begun |= idle;
                press(sm, &mut keys);
            }
            if sm.begun && !idle {
                sm.running = true;
            }
            if sm.running && idle && sm.promo.is_none() {
                let ticket = session.data.ids.get("ITEM_SS_TICKET").copied();
                let in_key_items = ticket.is_some_and(|id| session.data.pocket(id).is_some_and(|p| session.state.bag.pockets[p].iter().any(|slot| slot.item == id && slot.quantity == 1)));
                sm.check("the S.S. TICKET is in the BAG", in_key_items, String::new());
                sm.check("the ticket's flags are set", [0x234, 0x235, 0x031].iter().all(|f| session.state.events.flag_get(*f)), String::new());
                sm.check("his line says the ticket", sm.lines.iter().any(|l| l.contains("s.s. ticket")), format!("{:?}", sm.lines));
                sm.check("no end line was said in the cottage", !sm.lines.iter().any(|l| l.contains(END_LINE)), format!("{:?}", sm.lines));
                sm.next(Stage::South);
            }
        }
        // With the ticket: Cerulean City's south way, then Route 5, where the smoke ends once the player stands there free.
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
                // BILL's last words may still be open on the way: read them on. Once the player stands free on Route 5 the picture is taken.
                if ready && reading {
                    press(sm, &mut keys);
                }
                if quiet && !reading && !sm.taken[6] {
                    shot(sm, &mut c, 6);
                    sm.last_press = sm.frames + 40;
                }
                if quiet && sm.taken[6] {
                    let said = sm.lines.iter().filter(|l| l.contains(END_LINE)).count();
                    sm.check("no end line is said on Route 5 (the story goes on)", said == 0, format!("{said} times: {:?}", sm.lines));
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
        "promo_frames": sm.promo.as_ref().map(|_| sm.saved),
        "error": (!session.error.is_empty()).then(|| session.error.clone()),
    });
    let _ = crate::smoke_report::write(path, serde_json::to_string_pretty(&json).unwrap_or_default());
    println!("bill smoke: {}", if passed { "PASS" } else { "FAIL" });
    sm.stage = Stage::Done;
    exit.write(if passed { AppExit::Success } else { AppExit::error() });
}

/// FLAG_HIDE_BILL_CLEFAIRY, FLAG_HIDE_BILL_HUMAN_SEA_COTTAGE (include/constants/flags.h: 0x032, 0x033) and FLAG_HELPED_BILL_IN_SEA_COTTAGE
/// (0x233): the cottage's OnTransition clears the first while the last is unset (data/maps/Route25_SeaCottage/scripts.inc).
const BILL_FLAGS: [(&str, u16); 3] = [("HIDE_BILL_CLEFAIRY", 0x032), ("HIDE_BILL_HUMAN_SEA_COTTAGE", 0x033), ("HELPED_BILL_IN_SEA_COTTAGE", 0x233)];

/// The cottage as the player comes in: BILL the Pokemon there, BILL the man not. Checked, with the two people and their flags as the detail.
fn bills_in_place(sm: &mut BillSmoke, field: &field_screen::Field, session: &persistence::Session) -> bool {
    let person = |id: u16| field.actors.actors.iter().find(|a| a.object.local_id == id);
    let ok = person(BILL_POKEMON).is_some_and(|a| a.present) && person(BILL_MAN).is_some_and(|a| !a.present);
    let people: Vec<String> = [BILL_POKEMON, BILL_MAN].iter().map(|&id| person(id).map_or(format!("{id}: none"), |a| format!("{id}: present {} at {:?}", a.present, a.at))).collect();
    let flags: Vec<String> = BILL_FLAGS.iter().map(|(name, f)| format!("{name} {}", session.state.events.flag_get(*f))).collect();
    sm.check("BILL the Pokemon is in the cottage and BILL the man is not", ok, format!("people of {}: {people:?}; flags {flags:?}", field.actors.map));
    ok
}

/// The arrow of the first step the game's own way-finding (route.rs) takes from where the player stands to `map` (to `cell`, or anywhere on
/// it). It is asked only while he is not there yet: no way, or a way with no step, is an error, named.
pub(super) fn walk(s: &Simulation, prefs: &super::Preferences, map: &str, cell: Option<Cell>) -> Result<KeyCode, String> {
    let at = At { map: s.game.map.clone(), cell: s.game.position, elevation: s.game.elevation };
    let way = route(&s.world, &at, map, cell).ok_or_else(|| format!("no way from {} {:?} to {map} {cell:?}", at.map, at.cell))?;
    let first = way.first().ok_or_else(|| format!("the way from {} {:?} to {map} {cell:?} has no step", at.map, at.cell))?;
    arrow(*first, prefs)
}

/// The arrow key that walks the player one cell `d` under the camera he plays with (story_smoke::arrow's table, camera_direction): none
/// is an error, named (story_smoke::arrow gives the up arrow then).
pub(super) fn arrow(d: Cell, prefs: &super::Preferences) -> Result<KeyCode, String> {
    let angle = if prefs.third_person { prefs.angle } else { 0. };
    [(KeyCode::ArrowUp, 0, -1), (KeyCode::ArrowDown, 0, 1), (KeyCode::ArrowLeft, -1, 0), (KeyCode::ArrowRight, 1, 0)]
        .into_iter()
        .find(|(_, x, z)| firered_native_prototype::camera_direction(*x, *z, angle, false) == Some(d))
        .map(|(k, _, _)| k)
        .ok_or_else(|| format!("no arrow walks {d:?} at the camera's angle {angle}"))
}

/// TRAINER_FLAGS_START (include/constants/flags.h 1319: FLAG_0x4FF + 1): a trainer's flag is it plus the trainer's id, set once he is
/// beaten (GetTrainerFlag; trainer_see.c CheckTrainer skips a trainer whose flag is set).
const TRAINER_FLAGS_START: u16 = 0x500;

/// Route 25's trainers, each by its local id and its beaten flag: the trainer its own script's `trainerbattle` names (Vm::peek_trainer,
/// as the field's sight check reads it). A person with a trainer type whose script names no trainer is an error, named.
pub(super) fn route25_trainers(actors: &firered_native_prototype::actors::Data, data: &firered_native_prototype::field::Data) -> Result<Vec<(u16, u16)>, String> {
    let map = actors.maps.get("route25").ok_or("no route25 in the people's data")?;
    map.objects
        .iter()
        .filter(|o| o.trainer_type != 0)
        .map(|o| {
            let vm = firered_native_prototype::field::Vm::start(data, &o.script)?;
            let id = vm.peek_trainer(data).ok_or_else(|| format!("the trainer {} ({}) names no trainer", o.local_id, o.script))?;
            Ok((o.local_id, TRAINER_FLAGS_START + id))
        })
        .collect()
}

/// Where the take starts on Route 25, and the way he faces there: of the cells of Route 25 the game's own steps reach from below the door,
/// the first (nearest the door's row, then westmost) whose way into the cottage is PROMO_STEPS steps and the step through the door.
fn promo_start(world: &World) -> Result<(Cell, Cell), String> {
    let below = below_door(world);
    let map = world.map("route25");
    let from = At { map: "route25".into(), cell: below, elevation: map.elevation(below) };
    let mut seen = std::collections::HashSet::from([below]);
    let mut queue = std::collections::VecDeque::from([from]);
    let mut cells = vec![];
    while let Some(a) = queue.pop_front() {
        for d in [NORTH, SOUTH, WEST, EAST] {
            if let Some(n) = step(world, &a, d).filter(|n| n.map == "route25") {
                if seen.insert(n.cell) {
                    cells.push(n.clone());
                    queue.push_back(n);
                }
            }
        }
    }
    cells.sort_by_key(|a| ((a.cell.1 - below.1).abs(), a.cell.0));
    cells
        .into_iter()
        .find_map(|a| route(world, &a, MAP, None).filter(|way| way.len() == PROMO_STEPS + 1).map(|way| (a.cell, way[0])))
        .ok_or_else(|| format!("no cell of Route 25 is {PROMO_STEPS} steps from the cottage's door"))
}

impl super::reel::FrameCount for BillSmoke {
    fn saved(&mut self) {
        self.saved += 1;
    }
    fn lost(&mut self, why: String) {
        self.unsaved.push(why);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `--promo` asks for a fixed step a frame: `--fps` with no number after it, or one that is not a finite number above 0 ("inf" would make the step 0 and stall the take), stops the run, named (main.rs
    /// would read no step from it and the take would run on the frame's own time).
    #[test]
    fn a_take_without_a_number_after_fps_is_refused() {
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-promo-dir-test-{}", firered_native_prototype::test_run_id()));
        let d = dir.to_string_lossy().to_string();
        let args = |fps: &[&str]| -> Vec<String> {
            ["game", "--bill-smoke", "--actor-scenes", "--promo", d.as_str(), "--fps"].iter().chain(fps).map(|a| a.to_string()).collect()
        };
        for bad in [&[][..], &["--hour"][..], &["abc"][..], &["0"][..], &["inf"][..], &["NaN"][..]] {
            assert!(promo_dir(&args(bad)).is_err_and(|e| e.starts_with("--fps")), "{bad:?}");
        }
        assert_eq!(promo_dir(&args(&["30"])).unwrap(), Some(dir.to_path_buf()));
    }

    /// The take's start (receipts 12-06 #21, PROMO-start S1): a cell of Route 25 whose way into the cottage, by the game's own steps, is
    /// PROMO_STEPS steps on Route 25 to the cell below the door, then the step through the door into the cottage; he faces his first step.
    #[test]
    fn the_take_starts_on_route_25_its_steps_from_the_cottage_door() {
        let world = World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let (start, first) = promo_start(&world).unwrap();
        let mut at = At { map: "route25".into(), cell: start, elevation: world.map("route25").elevation(start) };
        let way = route(&world, &at, MAP, None).unwrap();
        assert_eq!(way.len(), PROMO_STEPS + 1, "{way:?}");
        assert_eq!(way[0], first);
        for d in &way[..PROMO_STEPS] {
            at = step(&world, &at, *d).unwrap();
            assert_eq!(at.map, "route25", "every step of the walk is on Route 25: {at:?}");
        }
        assert_eq!(at.cell, BELOW_DOOR);
        assert_eq!(step(&world, &at, way[PROMO_STEPS]).unwrap().map, MAP, "the last step goes through the door");
    }

    /// The take begins with Route 25's trainers beaten: each of the nine (data/maps/Route25/map.json, local ids 1 to 9) gives the flag of the
    /// trainer its script's `trainerbattle_single` names (data/scripts/trainers.inc), TRAINER_FLAGS_START plus his id.
    #[test]
    fn the_takes_route_25_trainers_are_the_nine_of_the_decomp() {
        let core = firered_native_prototype::core::Data::source();
        let trainers = route25_trainers(&firered_native_prototype::actors::Data::source(), &firered_native_prototype::field::Data::source()).unwrap();
        let names = ["TRAINER_HIKER_FRANKLIN", "TRAINER_YOUNGSTER_JOEY", "TRAINER_HIKER_WAYNE", "TRAINER_YOUNGSTER_DAN", "TRAINER_PICNICKER_KELSEY", "TRAINER_HIKER_NOB", "TRAINER_CAMPER_FLINT", "TRAINER_YOUNGSTER_CHAD", "TRAINER_LASS_HALEY"];
        // The trainer table is keyed by FireRed's number (include/constants/opponents.h), each row naming its constant.
        let number = |name: &str| -> u16 {
            let (id, _) = core.trainers.iter().find(|(_, t)| t.key == name).unwrap_or_else(|| panic!("no {name} in the trainer table"));
            id.parse().unwrap()
        };
        let want: Vec<(u16, u16)> = names.iter().enumerate().map(|(i, name)| (i as u16 + 1, TRAINER_FLAGS_START + number(name))).collect();
        assert_eq!(trainers, want);
    }
}
