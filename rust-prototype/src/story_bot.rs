//! QA story bot: `--bot <script.txt>` drives the real game with a tiny command script and
//! logs every map change, dialogue page, battle and script error to stderr ("[bot] ...").
//! It only presses keys (runs before `input`), so it exercises the same paths as a player.
//!
//! Commands (one per line, `#` comments):
//!   walk <up|down|left|right> <steps>   grid steps; stops early if a script takes over
//!   face <dir>                         turn to a direction without a step (no press when already facing it)
//!   a                                  press interact once
//!   talk [seconds]                     keep advancing text until nothing is open
//!   yes | no                           answer a yes/no (or pick choice 1 / 2)
//!   key <KeyCode name>                 press one key (Digit1..Digit4, Escape, Space, ...)
//!   wait <frames>
//!   until <map>                        advance text until the player is on that map
//!   battle                             wait for a battle, use move 1 until it ends
//!   capture <name>                     wait for the scenery to be drawn and uploaded, screenshot to ../captures/bot_<name>.png, wait for the file (no exit)
//!   camera <radians>                   turn the follow camera around the player (0 south of him, 3.14159 north of him looking south)
//!   log                                print map / cell / party / flags summary
//!   setflag <hex>                      set an event flag (a precondition: the story before the proof's own start)
//!   mega                               print the KEY STONE count and the Mega Stones in the bag
//!   end                                exit (report written to ../tmp/bot-report.json)
use super::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};
use std::collections::VecDeque;

#[derive(Resource, Default)]
pub(super) struct Bot {
    pub enabled: bool,
    lines: VecDeque<String>,
    current: Option<(String, u32)>,
    steps_left: u32,
    last_cell: Option<(String, firered_native_prototype::Cell)>,
    stuck: u32,
    quiet: u32,
    last_text: String,
    last_map: String,
    last_error: String,
    errors: Vec<String>,
    log: Vec<String>,
    frame: u32,
    /// The captures of the current `capture`'s file name before it asked for its picture (`flat_check::captures`).
    shots_before: usize,
}

impl Bot {
    pub fn from_args() -> Self {
        let args: Vec<String> = std::env::args().collect();
        let Some(path) = args.iter().position(|a| a == "--bot").and_then(|i| args.get(i + 1)) else { return Self::default() };
        let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("Cannot read bot script {path}: {e}"));
        let lines = text.lines().map(|l| l.split('#').next().unwrap_or("").trim().to_string()).filter(|l| !l.is_empty()).collect();
        Self { enabled: true, lines, ..default() }
    }
    fn note(&mut self, s: String) {
        eprintln!("[bot] {s}");
        self.log.push(s);
    }
}

fn dir_key(d: &str) -> Option<KeyCode> {
    Some(match d {
        "up" => KeyCode::ArrowUp,
        "down" => KeyCode::ArrowDown,
        "left" => KeyCode::ArrowLeft,
        "right" => KeyCode::ArrowRight,
        _ => return None,
    })
}

/// The way a direction name faces, as the game's `facing` holds it.
fn dir_cell(d: &str) -> Option<firered_native_prototype::Cell> {
    Some(match d {
        "up" => firered_native_prototype::NORTH,
        "down" => firered_native_prototype::SOUTH,
        "left" => firered_native_prototype::WEST,
        "right" => firered_native_prototype::EAST,
        _ => return None,
    })
}

/// The arrow key that moves the player `want`, read as main.rs reads the arrows (`camera_direction` at the follow camera's turn in third
/// person and at 0 in the classic view, diagonals only in third person with them on): after `camera <radians>` the down arrow is not south.
/// An error, named, when no arrow gives that way.
fn arrow_for(want: firered_native_prototype::Cell, p: &Preferences) -> Result<KeyCode, String> {
    arrow_at(want, if p.third_person { p.angle } else { 0. }, p.third_person && p.diagonal)
}

fn arrow_at(want: firered_native_prototype::Cell, angle: f32, diagonal: bool) -> Result<KeyCode, String> {
    [(KeyCode::ArrowUp, 0, -1), (KeyCode::ArrowDown, 0, 1), (KeyCode::ArrowLeft, -1, 0), (KeyCode::ArrowRight, 1, 0)]
        .into_iter()
        .find(|(_, x, z)| firered_native_prototype::camera_direction(*x, *z, angle, diagonal) == Some(want))
        .map(|(k, _, _)| k)
        .ok_or_else(|| format!("no arrow moves the player {want:?} at the camera's turn {angle}"))
}

/// Whether `a` holds its press back this frame: the player is still turning or stepping, and the game drops an A pressed then. A line or a
/// script holding the keys (`locked`) is what the press is for.
fn press_waits(game: &firered_native_prototype::Game, locked: bool) -> bool {
    !locked && game.busy()
}

/// One frame of `face <dir>`.
#[derive(Debug, PartialEq)]
enum FaceStep {
    /// Press the arrow: he faces another way and the game reads a direction now.
    Press,
    /// Press nothing this frame: he is in continuous movement, where a new direction is a step, not a turn (CheckMovementInputNotOnBike);
    /// the first tick with no direction ends it.
    Wait,
    /// He faces the way asked for.
    Done,
    /// Named: he stepped, or the game takes no direction now (a line, a script or a battle holds the keys).
    Fail(String),
}

/// What `face` does this frame, from the game's own state: `from` is where he stood when the command began, `locked` whether a line, a
/// field script or a battle holds the keys (a press then turns nothing, and waiting would never end).
fn face_step(game: &firered_native_prototype::Game, want: firered_native_prototype::Cell, from: Option<&(String, firered_native_prototype::Cell)>, locked: bool) -> FaceStep {
    let at = (game.map.clone(), game.position);
    if from != Some(&at) || game.motion.is_some() {
        return FaceStep::Fail(format!("the player stepped from {from:?} to {at:?}"));
    }
    if game.facing == want {
        return FaceStep::Done;
    }
    if locked {
        return FaceStep::Fail(format!("the game takes no direction now (a line, a script or a battle), facing {:?}", game.facing));
    }
    if game.continuous() {
        return FaceStep::Wait;
    }
    FaceStep::Press
}

fn key_named(n: &str) -> Option<KeyCode> {
    Some(match n {
        "Space" => KeyCode::Space,
        "Enter" => KeyCode::Enter,
        "Escape" => KeyCode::Escape,
        "Tab" => KeyCode::Tab,
        "Digit1" => KeyCode::Digit1,
        "Digit2" => KeyCode::Digit2,
        "Digit3" => KeyCode::Digit3,
        "Digit4" => KeyCode::Digit4,
        "Digit5" => KeyCode::Digit5,
        "KeyC" => KeyCode::KeyC,
        "KeyX" => KeyCode::KeyX,
        "KeyI" => KeyCode::KeyI,
        "Backspace" => KeyCode::Backspace,
        _ => return dir_key(&n.to_lowercase()),
    })
}

#[allow(clippy::too_many_arguments)]
pub(super) fn run(
    mut bot: ResMut<Bot>,
    mut s: ResMut<Simulation>,
    mut field: ResMut<field_screen::Field>,
    battle: Res<battle_screen::Screen>,
    director: Res<super::battle_director::Director>,
    mut session: ResMut<persistence::Session>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    loaded: Res<super::scenery_loaded::SceneryLoaded>,
    asked: Query<(), With<super::flat_check::PendingShot>>,
    mut prefs: ResMut<super::Preferences>,
) {
    if !bot.enabled {
        return;
    }
    bot.frame += 1;
    keys.reset_all();
    // --- observation ---------------------------------------------------------------
    if s.game.map != bot.last_map {
        let m = s.game.map.clone();
        bot.note(format!("map {m} at {:?}", s.game.position));
        bot.last_map = m;
    }
    let text = s.game.dialogue.as_ref().map(|(name, pages, i)| format!("{name}: {}", pages.get(*i).cloned().unwrap_or_default())).unwrap_or_default();
    if !text.is_empty() && text != bot.last_text {
        bot.note(format!("text {}", text.replace('\n', " / ")));
    }
    bot.last_text = text;
    if !session.error.is_empty() && session.error != bot.last_error {
        let e = session.error.clone();
        bot.note(format!("ERROR {e}"));
        bot.errors.push(e.clone());
        bot.last_error = e;
    }
    if bot.frame < 120 || s.dirty {
        return;
    }
    let busy = s.game.dialogue.is_some() || field.active() || s.game.busy();
    // --- current command -----------------------------------------------------------
    if bot.current.is_none() {
        let Some(line) = bot.lines.pop_front() else {
            finish(&mut bot, &s, &session, &mut exit, true);
            return;
        };
        bot.note(format!("> {line}"));
        bot.steps_left = line.split_whitespace().nth(2).and_then(|v| v.parse().ok()).unwrap_or(0);
        bot.last_cell = Some((s.game.map.clone(), s.game.position));
        bot.stuck = 0;
        bot.quiet = 0;
        bot.current = Some((line, 0));
    }
    let (line, t) = bot.current.clone().unwrap();
    let t = t + 1;
    bot.current = Some((line.clone(), t));
    let mut parts = line.split_whitespace();
    let cmd = parts.next().unwrap_or("");
    let arg = parts.next().unwrap_or("");
    let done = |bot: &mut Bot| bot.current = None;
    match cmd {
        // walkto <x> <y>: walk to that cell, whatever a slow frame's extra step did.
        "walkto" => {
            let target = firered_native_prototype::Cell(arg.parse().unwrap_or(i32::MIN), line.split_whitespace().nth(2).and_then(|v| v.parse().ok()).unwrap_or(i32::MIN));
            let cell = (s.game.map.clone(), s.game.position);
            if bot.last_cell.as_ref() != Some(&cell) {
                bot.last_cell = Some(cell);
                bot.stuck = 0;
            } else {
                bot.stuck += 1;
            }
            match toward(s.game.position, target) {
                None => done(&mut bot),
                Some(_) if field.active() || s.game.dialogue.is_some() => {
                    bot.note("walkto interrupted by a script/dialogue".to_string());
                    done(&mut bot);
                }
                Some(_) if bot.stuck > 150 => {
                    let msg = format!("walk blocked at {:?} on the way to {target:?}", s.game.position);
                    bot.note(msg);
                    done(&mut bot);
                }
                Some(way) => match dir_cell(way).ok_or_else(|| format!("no way named {way:?}")).and_then(|want| arrow_for(want, &prefs)) {
                    Ok(k) => keys.press(k),
                    Err(e) => {
                        bot.note(format!("walkto: {e}"));
                        bot.errors.push(e);
                        done(&mut bot);
                    }
                },
            }
        }
        "walk" => {
            let cell = (s.game.map.clone(), s.game.position);
            if bot.last_cell.as_ref() != Some(&cell) {
                bot.last_cell = Some(cell);
                bot.steps_left = bot.steps_left.saturating_sub(1);
                bot.stuck = 0;
            } else {
                bot.stuck += 1;
            }
            if bot.steps_left == 0 {
                done(&mut bot);
            } else if field.active() || s.game.dialogue.is_some() {
                { let msg = format!("walk interrupted by a script/dialogue with {} steps left", bot.steps_left); bot.note(msg); }
                done(&mut bot);
            } else if bot.stuck > 150 {
                { let msg = format!("walk blocked at {:?} with {} steps left", s.game.position, bot.steps_left); bot.note(msg); }
                done(&mut bot);
            } else {
                // The arrow that moves him that way at the camera's turn (after `camera <radians>` the down arrow is not south).
                match dir_cell(arg).ok_or_else(|| format!("no way named {arg:?}")).and_then(|want| arrow_for(want, &prefs)) {
                    Ok(k) => keys.press(k),
                    Err(e) => {
                        let msg = format!("walk {arg}: {e}");
                        bot.note(msg.clone());
                        bot.errors.push(msg);
                        done(&mut bot);
                    }
                }
            }
        }
        // A press turns a player who faces another way (seven ticks on foot before a step) but steps at once when the player already faces
        // that way (12-09: `face down` at Cerulean (10, 7), already facing down, walked into the hole's warp). So the command presses only
        // while the player faces another way and ends on the frame the game says it faces this one, before any step; a step taken is an error.
        "face" => {
            let way = dir_cell(arg).ok_or_else(|| format!("no way named {arg:?}")).and_then(|want| arrow_for(want, &prefs).map(|k| (want, k)));
            let (want, k) = match way {
                Ok(w) => w,
                Err(e) => {
                    let msg = format!("face {arg}: {e}");
                    bot.note(msg.clone());
                    bot.errors.push(msg);
                    done(&mut bot);
                    return;
                }
            };
            let locked = s.game.dialogue.is_some() || s.game.script_locked || field.active() || battle.active;
            match face_step(&s.game, want, bot.last_cell.as_ref(), locked) {
                FaceStep::Press => keys.press(k),
                FaceStep::Wait => {}
                FaceStep::Done => done(&mut bot),
                FaceStep::Fail(e) => {
                    let msg = format!("face {arg}: {e}");
                    bot.note(msg.clone());
                    bot.errors.push(msg);
                    done(&mut bot);
                }
            }
        }
        "a" => {
            if t == 1 && press_waits(&s.game, s.game.dialogue.is_some() || s.game.script_locked || field.active() || battle.active) {
                bot.current = Some((line.clone(), 0));
                return;
            }
            if t == 1 { keys.press(KeyCode::Space); }
            if t > 10 { done(&mut bot); }
        }
        "yes" | "no" => {
            if t == 1 { keys.press(if cmd == "yes" { KeyCode::Digit1 } else { KeyCode::Digit2 }); }
            if t > 10 { done(&mut bot); }
        }
        "key" => {
            if t == 1 { if let Some(k) = key_named(arg) { keys.press(k); } else { bot.note(format!("unknown key {arg}")); } }
            if t > 10 { done(&mut bot); }
        }
        "wait" => {
            if t >= arg.parse().unwrap_or(60) { done(&mut bot); }
        }
        "talk" | "until" => {
            let limit = if cmd == "talk" { arg.parse::<u32>().unwrap_or(40) * 60 } else { 60 * 90 };
            if busy || battle.active {
                bot.quiet = 0;
                if t % 14 == 0 && !battle.active { keys.press(KeyCode::Space); }
            } else {
                bot.quiet += 1;
            }
            let reached = cmd == "until" && s.game.map == arg && !busy;
            if (cmd == "talk" && bot.quiet > 40) || reached {
                done(&mut bot);
            } else if t > limit {
                bot.note(format!("{cmd} timed out (map {}, busy {busy}, battle {})", s.game.map, battle.active));
                done(&mut bot);
            }
        }
        "battle" => {
            if battle.active {
                bot.quiet = 0;
                if t % 20 == 0 {
                    // A page that waits for the button (a person's words, OAK's in the first battle) is passed as a player does.
                    keys.press(if director.waiting_for_button() {
                        KeyCode::Space
                    } else if battle.battle.winner.is_some() {
                        KeyCode::Escape
                    } else {
                        KeyCode::Digit1
                    });
                }
            } else if t > 60 * 120 {
                bot.note("battle timed out".into());
                done(&mut bot);
            } else if bot.quiet > 0 || t > 30 {
                // before the battle starts or after it ended: keep text moving
                if busy && t % 14 == 0 { keys.press(KeyCode::Space); }
                if bot.steps_left == 1 && !busy { bot.quiet += 1; }
                if bot.quiet > 60 { done(&mut bot); }
            }
            if battle.active && bot.steps_left == 0 {
                bot.steps_left = 1;
                bot.note(format!("battle vs {} Lv{}", battle.battle.mons[1].name, battle.battle.mons[1].level));
            }
            if !battle.active && bot.steps_left == 1 && bot.quiet == 0 {
                bot.note(format!("battle over, winner {:?}", battle.battle.winner));
                bot.quiet = 1;
            }
        }
        // The picture is asked for once the game says the place is drawn and on the GPU (`SceneryLoaded::settled`), and the command ends
        // when the file is on disk, so the script goes on (or `end` exits) only after the picture exists. A scene that failed to load
        // is a named error, not a wait.
        "capture" => {
            let path = format!("../captures/bot_{arg}.png");
            if bot.quiet == 0 {
                if t == 1 && !loaded.settled(&s.game.map) {
                    // What it waits for, named, so a run stopped from outside says it.
                    bot.note(format!("capture {arg}: waiting for the scenery of {} ({:?})", s.game.map, loaded.waiting));
                }
                if !loaded.failed.is_empty() {
                    let msg = format!("capture {arg}: scenery failed to load: {:?}", loaded.failed);
                    bot.note(msg.clone());
                    bot.errors.push(msg);
                    done(&mut bot);
                } else if loaded.settled(&s.game.map) {
                    if std::path::Path::new(&path).exists() {
                        if let Err(e) = std::fs::remove_file(&path) {
                            let msg = format!("capture {arg}: cannot remove the old {path}: {e}");
                            bot.note(msg.clone());
                            bot.errors.push(msg);
                            done(&mut bot);
                            return;
                        }
                    }
                    // The captures of this name so far: this one is in once the count has grown (a second `capture` of a name is
                    // not mistaken for the first).
                    match crate::flat_check::captures(std::path::Path::new(&path)) {
                        Ok(n) => {
                            bot.shots_before = n;
                            bot.note(format!("capture {arg}: scenery settled on {}", s.game.map));
                            crate::flat_check::shoot(&mut commands, path);
                            bot.quiet = 1;
                        }
                        Err(e) => {
                            let msg = format!("capture {arg}: {e}");
                            bot.note(msg.clone());
                            bot.errors.push(msg);
                            done(&mut bot);
                        }
                    }
                }
            } else if asked.is_empty() {
                // The picture has left the queue (`PendingShot` is gone once it is taken): the file is on disk, or its capture was seen
                // and the save failed (a named error), or the capture has not come back yet.
                match std::fs::metadata(&path) {
                    Ok(m) => {
                        bot.note(format!("capture {arg}: {path} written, {} bytes", m.len()));
                        done(&mut bot);
                    }
                    Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                        let msg = format!("capture {arg}: {path} cannot be read: {e}");
                        bot.note(msg.clone());
                        bot.errors.push(msg);
                        done(&mut bot);
                    }
                    Err(_) => match crate::flat_check::captures(std::path::Path::new(&path)) {
                        Ok(n) if n > bot.shots_before => {
                            let msg = format!("capture {arg}: the picture was captured but {path} was not written");
                            bot.note(msg.clone());
                            bot.errors.push(msg);
                            done(&mut bot);
                        }
                        // Not on disk and not captured yet: its ScreenshotCaptured has not come back.
                        Ok(_) => {}
                        Err(e) => {
                            let msg = format!("capture {arg}: {e}");
                            bot.note(msg.clone());
                            bot.errors.push(msg);
                            done(&mut bot);
                        }
                    },
                }
            }
        }
        // `camera <radians>`: the follow camera's turn around the player (Preferences::angle; 0 stands it south of the player, pi north
        // of him, looking south), as the player sets it with Q/E or the mouse.
        "camera" => {
            match arg.parse::<f32>() {
                // --bot-classic: the classic camera has no turn (main.rs reads the arrows at angle 0), so the command would change nothing.
                _ if !prefs.third_person => {
                    let msg = "camera: the classic camera (--bot-classic) does not turn".to_string();
                    bot.note(msg.clone());
                    bot.errors.push(msg);
                }
                Ok(a) if a.is_finite() => {
                    prefs.angle = a;
                    bot.note(format!("camera angle {a}"));
                }
                _ => {
                    let msg = format!("camera: {arg:?} is not an angle in radians");
                    bot.note(msg.clone());
                    bot.errors.push(msg);
                }
            }
            done(&mut bot);
        }
        "log" => {
            let party: Vec<String> = session.state.party.iter().map(|m| format!("species{} Lv{} {}hp", m.species, m.level, m.hp)).collect();
            bot.note(format!("state map {} cell {:?} party {party:?} money {} safari balls {} steps {}", s.game.map, s.game.position, session.state.money, session.state.safari_balls, session.state.safari_steps));
            done(&mut bot);
        }
        // 0.17.0: what the bag holds of Mega Evolution (the KEY STONE and the stones by name), for the proofs that start at a person.
        "mega" => {
            let held = |item: &str| session.data.ids.get(item).map_or(0, |&id| session.state.bag.pockets.iter().flatten().filter(|s| s.item == id).map(|s| s.quantity).sum::<u16>());
            let stones: Vec<String> = firered_native_prototype::mega::forms().iter().filter(|f| held(&f.stone) > 0).map(|f| f.stone.clone()).collect();
            bot.note(format!("mega key stone {} stones {stones:?}", held(firered_native_prototype::mega::KEY_STONE)));
            done(&mut bot);
        }
        // A precondition for a proof that starts at a person (the story before it already played): `setflag <hex number>`.
        "setflag" => {
            match line.split_whitespace().nth(1).and_then(|v| u16::from_str_radix(v.trim_start_matches("0x"), 16).ok()) {
                Some(n) => {
                    session.state.events.flag_set(n);
                    // The story before it played through its scripts, which make a person again whose hide flag they clear; the same here.
                    if field.actors.spawn_cleared(&session.state) {
                        field.actors.sync(&mut s.world, &session.state);
                        s.dirty = true;
                    }
                    bot.note(format!("flag {n:#x} set (a precondition)"));
                }
                None => bot.note(format!("unknown command {line}")),
            }
            done(&mut bot);
        }
        "end" => {
            finish(&mut bot, &s, &session, &mut exit, true);
        }
        _ => {
            bot.note(format!("unknown command {line}"));
            done(&mut bot);
        }
    }
}

fn finish(bot: &mut Bot, s: &Simulation, session: &persistence::Session, exit: &mut MessageWriter<AppExit>, _ok: bool) {
    let report = serde_json::json!({
        "map": s.game.map, "cell": [s.game.position.0, s.game.position.1],
        "party": session.state.party.len(), "errors": bot.errors, "log": bot.log,
    });
    let _ = std::fs::write("../tmp/bot-report.json", report.to_string());
    { let msg = format!("finished on {} {:?}, {} errors", s.game.map, s.game.position, bot.errors.len()); bot.note(msg); }
    bot.enabled = false;
    exit.write(if bot.errors.is_empty() { AppExit::Success } else { AppExit::error() });
}

#[cfg(test)]
mod tests {
    use super::*;
    use firered_native_prototype::{Cell, Game, Input, World, EAST, SOUTH};

    fn world() -> World {
        World::load(&firered_native_prototype::game_data("world.json")).unwrap()
    }

    fn tick(g: &mut Game, w: &World, d: Option<Cell>) {
        g.tick(w, Input { direction: d, ..Default::default() });
    }

    /// `face` through the game's own tick: already facing the way asked is done with no press; facing another way one press turns him in
    /// place (no step); in continuous movement it presses nothing until a tick with no direction ends it; a line, script or battle holding
    /// the keys and a step taken are named failures.
    /// The lab's balls (wave 0, test 2): `face up` then `a` pressed while he still turned, and the press was lost.
    #[test]
    fn a_waits_for_the_turn_the_face_before_it_began() {
        let w = world();
        let mut g = Game::new(&w, "pallet");
        tick(&mut g, &w, Some(SOUTH));
        tick(&mut g, &w, None);
        while g.busy() {
            tick(&mut g, &w, None);
        }
        tick(&mut g, &w, Some(EAST));
        assert_eq!(g.facing, EAST, "he faces east, and face says done");
        assert!(g.busy(), "he is still turning");
        assert!(press_waits(&g, false), "a press now would be lost");
        assert!(!press_waits(&g, true), "a line or a script takes the press");
        while g.busy() {
            tick(&mut g, &w, None);
        }
        assert!(!press_waits(&g, false), "stood still: press");
    }

    #[test]
    fn face_turns_him_in_place_and_never_steps() {
        let w = world();
        let mut g = Game::new(&w, "pallet");
        let here = |g: &Game| Some((g.map.clone(), g.position));
        // Turn east and let the turn's ticks run out (FireRed's seven on foot), as the field does with no key held.
        tick(&mut g, &w, Some(EAST));
        while g.busy() {
            tick(&mut g, &w, None);
        }
        let from = here(&g);
        assert_eq!(face_step(&g, EAST, from.as_ref(), false), FaceStep::Done, "already facing east: no press");
        assert_eq!(face_step(&g, SOUTH, from.as_ref(), false), FaceStep::Press);
        tick(&mut g, &w, Some(SOUTH));
        assert_eq!((g.facing, g.position, g.motion.is_none()), (SOUTH, from.clone().unwrap().1, true), "one press turns him south in place");
        assert_eq!(face_step(&g, SOUTH, from.as_ref(), false), FaceStep::Done);
        assert!(matches!(face_step(&g, EAST, from.as_ref(), true), FaceStep::Fail(_)), "a line or script holding the keys fails, named");
        // A step east (completes_without_renderer: east of Pallet's start is open): turn east, then hold the key until he lands on the next
        // cell. Landing with the key held leaves him in continuous movement, where a new direction is a step, not a turn. (The turn south's
        // seven ticks run out first: a key during them is not read.)
        while g.busy() {
            tick(&mut g, &w, None);
        }
        tick(&mut g, &w, Some(EAST));
        while g.busy() {
            tick(&mut g, &w, None);
        }
        tick(&mut g, &w, Some(EAST));
        assert!(g.motion.is_some(), "facing east, the held key starts the step");
        while g.busy() {
            tick(&mut g, &w, Some(EAST));
        }
        let start = from.unwrap().1;
        assert_eq!(g.position, start.offset(EAST));
        let after = here(&g);
        assert!(g.continuous(), "the key held across the step keeps him in continuous movement");
        assert_eq!(face_step(&g, SOUTH, after.as_ref(), false), FaceStep::Wait, "in continuous movement face presses nothing");
        tick(&mut g, &w, None);
        assert!(!g.continuous(), "a tick with no direction ends it");
        assert_eq!(face_step(&g, SOUTH, after.as_ref(), false), FaceStep::Press);
        assert!(matches!(face_step(&g, SOUTH, Some(&(g.map.clone(), start)), false), FaceStep::Fail(_)), "a step taken since the command began fails, named");
    }

    /// The arrow for a way follows the camera's turn as main.rs reads the arrows: at 0 the down arrow is south, at pi (the camera north of
    /// him looking south) the up arrow is.
    #[test]
    fn the_arrow_for_a_way_follows_the_camera_turn() {
        assert_eq!(arrow_at(SOUTH, 0., false), Ok(KeyCode::ArrowDown));
        assert_eq!(arrow_at(SOUTH, std::f32::consts::PI, false), Ok(KeyCode::ArrowUp));
        assert_eq!(arrow_at(EAST, std::f32::consts::PI, false), Ok(KeyCode::ArrowLeft));
        assert!(arrow_at(Cell(1, 1), 0., false).is_err(), "no arrow gives a diagonal with diagonals off");
    }

    /// A capture is told from an earlier one of the same name by the count of its rows in the pictures list (`flat_check::captures_in`, the
    /// count `captures` reads from the game's own list): a second picture of a name is one more row, and other names do not count.
    #[test]
    fn a_second_capture_of_a_name_is_told_from_the_first() {
        let file = std::path::Path::new("../captures/bot_a.png");
        let row = |f: &str| (std::path::PathBuf::from(f), 50usize, crate::flat_check::FLAT_BELOW);
        let mut list = vec![row("../captures/bot_b.png")];
        assert_eq!(crate::flat_check::captures_in(&list, file), 0);
        list.push(row("../captures/bot_a.png"));
        assert_eq!(crate::flat_check::captures_in(&list, file), 1);
        list.push(row("../captures/bot_a.png"));
        assert_eq!(crate::flat_check::captures_in(&list, file), 2, "the second capture of the name is one more row");
    }
}

/// The way of the next step from `at` to `to`, across first; None once there.
fn toward(at: firered_native_prototype::Cell, to: firered_native_prototype::Cell) -> Option<&'static str> {
    match (to.0 - at.0, to.1 - at.1) {
        (0, 0) => None,
        (0, dy) => Some(if dy > 0 { "down" } else { "up" }),
        (dx, _) => Some(if dx > 0 { "right" } else { "left" }),
    }
}

#[cfg(test)]
mod walkto_tests {
    use super::toward;
    use firered_native_prototype::Cell;

    /// A leg that names its end cell steers back after a step too many (a slow frame moves two cells on one key).
    #[test]
    fn a_walk_to_a_cell_steers_back_after_a_step_too_many() {
        let to = Cell(15, 18);
        assert_eq!(toward(Cell(13, 18), to), Some("right"));
        assert_eq!(toward(Cell(17, 18), to), Some("left"));
        assert_eq!(toward(Cell(15, 20), to), Some("up"));
        assert_eq!(toward(Cell(15, 17), to), Some("down"));
        assert_eq!(toward(to, to), None);
    }
}
