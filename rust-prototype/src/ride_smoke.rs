//! `--ride-smoke` (R6, design 0.13.0 RD-2 to RD-8), hidden and silent: riding in the field, played with REAL KEY EVENTS through the game's own
//! screens and input, a counted number of frames at a time, and checked against what the game then holds and draws.
//! A Story game on Route 1 with a PIDGEY, an ARCANINE, an ONIX, an AERODACTYL and a RHYHORN in the party:
//! - ENTER, POKéMON, A on the ARCANINE's card: its list reads RIDE (and the PIDGEY's has none); A on RIDE puts RED on that party Pokemon;
//! - the Down arrow held: three steps take the bicycle's ticks (3 x (6+1)), not the walk's;
//! - tall grass ridden until the game starts a real wild battle: the mount is still his through it and after it;
//! - a ledge is jumped (32 ticks); the card of the ridden Pokemon reads GET OFF and A on it gets him off;
//! - the ONIX, the AERODACTYL and the RHYHORN ridden in turn, each in the game's own camera: pictures;
//! - indoors the BAG's USE on the BICYCLE says FireRed's line and nothing changes;
//! - last, Route 3: ridden into a trainer's sight, the "!".
//! Pictures ride-*.png next to the exe; the result to ride-smoke-result.json; exit 1 on failure.
use super::{Preferences, Simulation, bag_screen, battle_screen, field_screen, persistence, ride_field, team_screen};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use firered_native_prototype::Cell;
use firered_native_prototype::core::{OtId, Play, Pokemon};
use std::path::PathBuf;

/// One thing the script does; the frames between two steps are counted by the steps themselves.
#[derive(Clone, Debug)]
enum Step {
    Wait(u32),
    /// A party and a bag, Story, Route 1.
    Setup,
    Press(KeyCode),
    Shot(&'static str),
    Place(&'static str, i32, i32, Cell),
    Check(&'static str),
    /// The card's menu to the Pokemon in this slot: ENTER, POKéMON, down, A (the cards), A (its list).
    OpenCard(usize),
    /// B this many times (back out of the lists and the menu).
    Back(u32),
    /// Right this many times in the list, then A (RIDE or GET OFF).
    Pick(usize),
    /// Hold a direction until three cells are gone, counting the game's ticks.
    WalkThree(KeyCode),
    /// Walk the arrow into tall grass back and forth until a wild battle starts (a frame budget).
    GrassUntilBattle,
    /// The battle ends (the game's own result is not the point here); a frame later the field is back.
    EndBattle,
    /// Hold a direction until a ledge jump is under way, then take the picture.
    HoldUntilJump(KeyCode, &'static str),
    /// Hold a direction until a trainer has seen him, then take the picture.
    HoldUntilSeen(KeyCode, &'static str),
    /// The map's scripts on (a trainer's sight is a script of the field; the run's other steps are without).
    ScriptsOn,
    /// Until the map's Let's Go scenery is drawn (its scenes built and fitted): a picture before that shows the kit's stand-in trees.
    Scenery,
    /// Stand on Route 3 on a cell in line with a trainer who stands still, two cells beyond his sight, and walk toward him.
    ToTrainer,
    /// The BAG, to the BICYCLE and USE.
    UseBicycle,
}

#[derive(Resource, Default)]
pub(super) struct RideSmoke {
    result: Option<PathBuf>,
    script: Vec<Step>,
    at: usize,
    t: u32,
    frames: u32,
    /// The game's tick count and place when a walk started.
    ticks_from: u64,
    cell_from: Option<Cell>,
    /// The key pressed this step (released next frame), and the sub-step inside a multi-key step.
    sub: u32,
    checks: Vec<serde_json::Value>,
    shots: Vec<String>,
    walked: Option<u64>,
    battle_seen: bool,
    /// A trainer's sight began (seen in whatever step it came: the placement itself may be in a trainer's line).
    sighted: bool,
    /// The key that walks toward the trainer ToTrainer chose.
    chase: Option<KeyCode>,
    done: bool,
}

impl RideSmoke {
    pub fn new(enabled: bool, result: PathBuf) -> Self {
        let mut script = vec![Step::Wait(40), Step::Setup, Step::Wait(60),
            // The map the run starts on is built before the scenery is known to the field; a placement builds it again with it.
            Step::Place("route1", 12, 30, Cell(0, -1)), Step::Scenery, Step::Wait(60)];
        // The ARCANINE (slot 1): RIDE; three steps; grass and a real wild battle; a ledge.
        script.extend([Step::OpenCard(0), Step::Check("the PIDGEY's list has no RIDE"), Step::Back(3), Step::Wait(20)]);
        script.extend([Step::OpenCard(1), Step::Check("the ARCANINE's list reads RIDE"), Step::Shot("ride-01-card-ride")]);
        script.extend([Step::Pick(3), Step::Wait(150), Step::Check("on the ARCANINE"), Step::Shot("ride-02-on")]);
        script.extend([Step::WalkThree(KeyCode::ArrowUp), Step::Check("three steps at the bicycle's ticks"), Step::Shot("ride-03-riding")]);
        script.extend([Step::Place("route1", 11, 8, Cell(0, -1)), Step::Scenery, Step::GrassUntilBattle, Step::Check("a wild battle: the mount is still his"), Step::EndBattle,
            Step::Wait(40), Step::Check("after the battle he is on again"), Step::Shot("ride-04-after-battle")]);
        script.extend([Step::Place("route1", 2, 4, Cell(0, 1)), Step::Scenery, Step::HoldUntilJump(KeyCode::ArrowDown, "ride-05-ledge"), Step::Check("a ledge is a jump of 32 ticks"), Step::Wait(60)]);
        // The big and the small mounts, in the game's own camera.
        // One at a time: the card of a Pokemon offers RIDE only while nobody is ridden, so the one before is got off first.
        script.extend([Step::OpenCard(1), Step::Pick(3), Step::Wait(40), Step::Check("off the ARCANINE")]);
        for (slot, name, check, listed) in [(2, "ride-06-onix", "on the ONIX", "the ONIX's list reads RIDE"), (3, "ride-07-aerodactyl", "on the AERODACTYL", "the AERODACTYL's list reads RIDE"), (4, "ride-08-rhyhorn", "on the RHYHORN", "the RHYHORN's list reads RIDE")] {
            // Where he stands when the card is opened is where RIDE is asked: open ground of Route 1.
            script.extend([Step::Place("route1", 12, 30, Cell(0, -1)), Step::Scenery, Step::Wait(60)]);
            script.extend([Step::OpenCard(slot), Step::Check(listed), Step::Pick(3)]);
            script.extend([Step::Wait(90), Step::Check(check), Step::Shot(name)]);
            if slot < 4 {
                script.extend([Step::OpenCard(slot), Step::Pick(3), Step::Wait(40)]);
            }
        }
        // GET OFF on the ridden one's card.
        script.extend([Step::OpenCard(4), Step::Check("the ridden one's list reads GET OFF"), Step::Shot("ride-09-card-get-off"), Step::Pick(3), Step::Wait(40),
            Step::Check("on foot again"), Step::Shot("ride-10-off")]);
        // Indoors the BICYCLE is refused with FireRed's line.
        script.extend([Step::Place("viridian_center", 7, 8, Cell(0, -1)), Step::Wait(60), Step::UseBicycle, Step::Wait(30), Step::Check("indoors FireRed's line"), Step::Shot("ride-11-refusal")]);
        // Last: ridden into a trainer's sight on Route 3.
        script.extend([Step::Press(KeyCode::Space), Step::Wait(30), Step::ScriptsOn, Step::Place("route3", 38, 6, Cell(-1, 0)), Step::Scenery, Step::Wait(60), Step::OpenCard(1), Step::Pick(3), Step::Wait(30), Step::ToTrainer, Step::Wait(20)]);
        script.extend([Step::HoldUntilSeen(KeyCode::ArrowLeft, "ride-12-trainer"), Step::Wait(10)]);
        Self { result: enabled.then_some(result), script, ..default() }
    }
    fn check(&mut self, name: &str, ok: bool, detail: String) {
        if !ok {
            eprintln!("[ride-smoke] FAIL {name}: {detail}");
        }
        self.checks.push(serde_json::json!({ "check": name, "passed": ok, "detail": detail }));
    }
    fn next(&mut self) {
        self.at += 1;
        self.t = 0;
        self.sub = 0;
    }
}

fn member(session: &mut persistence::Session, species: &str) {
    let id = session.data.ids[species];
    let m = Pokemon::create(&session.data, &mut session.state.rng, id, 20, 31, None, OtId::Player, session.state.trainer_id).expect("a Pokemon");
    session.state.party.push(m);
}

#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
    mut c: Commands,
    mut sm: ResMut<RideSmoke>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut s: ResMut<Simulation>,
    mut p: ResMut<Preferences>,
    mut session: ResMut<persistence::Session>,
    field: Res<field_screen::Field>,
    mut battle: ResMut<battle_screen::Screen>,
    (team, bag, menu, scenes): (Res<team_screen::Team>, Res<bag_screen::BagScreen>, Res<super::start_menu::StartMenu>, Query<(&super::presentation::LetsGoScene, Option<&super::scenery_fit::Fitted>)>),
    mut exit: MessageWriter<AppExit>,
) {
    let Some(path) = sm.result.clone() else { return };
    let sm = &mut *sm;
    if sm.done {
        return;
    }
    sm.frames += 1;
    sm.t += 1;
    for k in [KeyCode::Space, KeyCode::Enter, KeyCode::ArrowDown, KeyCode::ArrowUp, KeyCode::ArrowRight, KeyCode::ArrowLeft, KeyCode::ShiftLeft, KeyCode::KeyE] {
        keys.release(k);
    }
    let shot = |sm: &mut RideSmoke, c: &mut Commands, name: &str| {
        c.spawn(Screenshot::primary_window()).observe(save_to_disk(path.with_file_name(format!("{name}.png"))));
        sm.shots.push(format!("{name}.png"));
    };
    if field.sighting() && !sm.sighted && p.field_scripts {
        sm.sighted = true;
        shot(sm, &mut c, "ride-12-trainer");
    }
    let finish = |sm: &mut RideSmoke, exit: &mut MessageWriter<AppExit>, session: &persistence::Session| {
        let passed = sm.checks.iter().all(|c| c["passed"] == true) && sm.checks.len() >= 14;
        let json = serde_json::json!({ "passed": passed, "checks": sm.checks, "pictures": sm.shots, "frames": sm.frames,
            "error": (!session.error.is_empty()).then(|| session.error.clone()) });
        let _ = crate::smoke_report::write(path.clone(), serde_json::to_string_pretty(&json).unwrap_or_default());
        println!("ride smoke: {}", if passed { "PASS" } else { "FAIL" });
        sm.done = true;
        exit.write(if passed { AppExit::Success } else { AppExit::error() });
    };
    if sm.frames > 30_000 {
        sm.check("finishes in time", false, format!("stopped at step {} {:?}", sm.at, sm.script.get(sm.at)));
        finish(sm, &mut exit, &session);
        return;
    }
    let Some(step) = sm.script.get(sm.at).cloned() else {
        finish(sm, &mut exit, &session);
        return;
    };
    // One key every few frames inside a step, so the game sees each press.
    let beat = sm.t % 6 == 1;
    match step {
        Step::Wait(n) => {
            if sm.t >= n {
                sm.next();
            }
        }
        Step::Setup => {
            session.state.play = Some(Play::Story);
            p.wild_encounters = true;
            p.roaming = false;
            for species in ["SPECIES_PIDGEY", "SPECIES_ARCANINE", "SPECIES_ONIX", "SPECIES_AERODACTYL", "SPECIES_RHYHORN"] {
                member(&mut session, species);
            }
            let bicycle = session.data.ids["ITEM_BICYCLE"];
            let persistence::Session { data, state, .. } = &mut *session;
            let _ = state.bag.add(data, &mut state.events, bicycle, 1);
            s.place("route1", Cell(12, 36), Some(Cell(0, -1)));
            sm.next();
        }
        Step::Place(map, x, y, facing) => {
            s.place(map, Cell(x, y), Some(facing));
            sm.next();
        }
        Step::Press(k) => {
            keys.press(k);
            sm.next();
        }
        Step::Shot(name) => {
            shot(sm, &mut c, name);
            sm.next();
        }
        Step::OpenCard(slot) => {
            // ENTER opens the start menu; Down until the highlighted row IS POKéMON (read by its name: the menu's rows depend on
            // the POKéDEX and the menu keeps the row it was left on), A; Down to the slot, A on the card opens its list.
            // sub: 0 the menu is to be opened, 1 walking its rows, 2.. the team's slots, 1000 done.
            if beat && sm.sub < 1000 {
                let has_team = !session.state.party.is_empty();
                let has_dex = session.state.events.flag_get(super::pokedex_screen::POKEDEX_FLAG);
                match sm.sub as usize {
                    0 => {
                        keys.press(KeyCode::Enter);
                        sm.sub = 1;
                    }
                    1 if !menu.open => keys.press(KeyCode::Enter),
                    1 if menu.current(has_team, has_dex) == Some(super::start_menu::Entry::Pokemon) => {
                        keys.press(KeyCode::Space);
                        sm.sub = 2;
                    }
                    1 => keys.press(KeyCode::ArrowDown),
                    n if n < 2 + slot => {
                        keys.press(KeyCode::ArrowDown);
                        sm.sub += 1;
                    }
                    _ => {
                        keys.press(KeyCode::Space);
                        sm.sub = 1000;
                    }
                }
            } else if sm.sub >= 1000 && sm.t % 6 == 3 {
                sm.next();
            }
        }
        Step::Back(n) => {
            if beat && sm.sub < n {
                keys.press(KeyCode::ShiftLeft);
                sm.sub += 1;
            } else if sm.sub >= n && sm.t % 6 == 3 {
                sm.next();
            }
        }
        Step::Pick(n) => {
            // The card's row is walked by what the screen shows (a press the opening ate must not land the cursor elsewhere): Right
            // until the highlighted action is the n-th, then A.
            // The row differs by Pokemon (a field move of its own comes before SWITCH): RIDE or GET OFF is found by its name.
            let n = team.list().iter().position(|a| matches!(a, team_screen::Action::Ride | team_screen::Action::GetOff)).unwrap_or(n);
            if sm.sub == 0 {
                if beat {
                    match team.mode {
                        team_screen::Mode::Actions(i) if i == n => {
                            keys.press(KeyCode::Space);
                            sm.sub = 1;
                        }
                        team_screen::Mode::Actions(i) if i < n => keys.press(KeyCode::ArrowRight),
                        _ => {}
                    }
                }
            } else if sm.t % 6 == 3 {
                sm.next();
            }
        }
        Step::WalkThree(k) => {
            if sm.t == 1 {
                sm.ticks_from = s.game.ticks;
                sm.cell_from = Some(s.game.position);
            }
            let gone = (s.game.position.0 - sm.cell_from.unwrap_or(s.game.position).0).abs() + (s.game.position.1 - sm.cell_from.unwrap_or(s.game.position).1).abs();
            if gone >= 3 && s.game.motion.is_none() {
                sm.walked = Some(s.game.ticks - sm.ticks_from);
                sm.next();
            } else if sm.t > 600 {
                sm.walked = None;
                sm.next();
            } else {
                keys.press(k);
            }
        }
        Step::GrassUntilBattle => {
            if battle.active {
                sm.battle_seen = true;
                sm.next();
            } else if sm.t > 3000 {
                sm.next();
            } else {
                // Up and down through the grass of Route 1's north patch.
                let up = (sm.t / 90) % 2 == 0;
                keys.press(if up { KeyCode::ArrowUp } else { KeyCode::ArrowDown });
            }
        }
        Step::EndBattle => {
            if sm.t < 30 {
                return;
            }
            battle.active = false;
            sm.next();
        }
        Step::HoldUntilJump(k, name) => {
            if s.game.motion.as_ref().is_some_and(|m| m.jump) {
                sm.walked = s.game.motion.as_ref().map(|m| u64::from(m.duration));
                sm.t = 0;
                shot(sm, &mut c, name);
                sm.next();
            } else if sm.t > 400 {
                sm.walked = None;
                sm.next();
            } else {
                keys.press(k);
            }
        }
        Step::ToTrainer => {
            let map = s.world.map(&s.game.map);
            let mut found = None;
            for a in field.actors.actors.iter().filter(|a| a.present && a.object.trainer_type != 0 && a.facing != Cell(0, 0)) {
                let (f, n) = (a.facing, a.object.trainer_sight as i32);
                let start = Cell(a.at.0 + f.0 * (n + 2), a.at.1 + f.1 * (n + 2));
                let clear = (1..=n + 2).all(|d| map.walkable(Cell(a.at.0 + f.0 * d, a.at.1 + f.1 * d)));
                if clear && map.in_bounds(start) {
                    found = Some((start, f));
                    break;
                }
            }
            match found {
                Some((start, f)) => {
                    sm.chase = Some(match (-f.0, -f.1) {
                        (-1, 0) => KeyCode::ArrowLeft,
                        (1, 0) => KeyCode::ArrowRight,
                        (0, -1) => KeyCode::ArrowUp,
                        _ => KeyCode::ArrowDown,
                    });
                    let map_id = s.game.map.clone();
                    s.place(&map_id, start, Some(Cell(-f.0, -f.1)));
                }
                None => eprintln!("[ride-smoke] no trainer with a clear line to walk along"),
            }
            sm.next();
        }
        Step::Scenery => {
            // Every scene of the map is fitted (a map with none, indoors, is not waited for past a moment).
            let all = scenes.iter().all(|(_, fitted)| fitted.is_some());
            if (all && !scenes.is_empty() && sm.t >= 30) || (scenes.is_empty() && s.world.map(&s.game.map).indoor && sm.t >= 120) || sm.t > 1800 {
                sm.next();
            }
        }
        Step::ScriptsOn => {
            p.field_scripts = true;
            p.actor_scenes = true;
            sm.next();
        }
        Step::HoldUntilSeen(k, name) => {
            let _ = name;
            if sm.sighted {
                sm.check("a trainer sees him while he rides", true, "sighting".into());
                sm.next();
            } else if sm.t > 900 {
                let seers = field.actors.actors.iter().filter(|a| a.present && a.object.trainer_type != 0).map(|a| format!("{}@{:?}f{:?}s{}", a.object.script, a.at, a.facing, a.object.trainer_sight)).collect::<Vec<_>>().join(" ");
                shot(sm, &mut c, "ride-12-no-sighting");
                sm.check("a trainer sees him while he rides", false, format!("no sighting: on {} at {:?}, scripts {}, locked {}, trainers {seers}", s.game.map, s.game.position, p.field_scripts, s.game.script_locked));
                sm.next();
            } else {
                keys.press(sm.chase.unwrap_or(k));
            }
        }
        Step::UseBicycle => {
            // ENTER, down to the row that reads BAG (by its name: the rows depend on the POKéDEX and the menu keeps its last row), A;
            // E until the pocket with the BICYCLE; A on it, A on USE.
            let on_bicycle = bag_screen::items(&session, bag.pocket).iter().any(|(id, _)| *id == session.data.ids["ITEM_BICYCLE"]);
            if !beat {
                return;
            }
            let has_team = !session.state.party.is_empty();
            let has_dex = session.state.events.flag_get(super::pokedex_screen::POKEDEX_FLAG);
            match sm.sub {
                0 => {
                    keys.press(KeyCode::Enter);
                    sm.sub = 1;
                }
                1 if !menu.open => keys.press(KeyCode::Enter),
                1 if menu.current(has_team, has_dex) == Some(super::start_menu::Entry::Bag) => {
                    keys.press(KeyCode::Space);
                    sm.sub = 4;
                }
                1 => keys.press(KeyCode::ArrowDown),
                4..=60 if !on_bicycle => {
                    keys.press(KeyCode::KeyE);
                    sm.sub += 1;
                }
                4..=60 => sm.sub = 100,
                100 | 101 => {
                    keys.press(KeyCode::Space);
                    sm.sub += 1;
                }
                _ => sm.next(),
            }
        }
        Step::Check(name) => {
            let party = &session.state.party;
            let ridden = s.game.mount.and_then(|m| party.get(usize::from(m.slot)).map(|p| (m, p.species, p.personality)));
            let species = |n: &str| session.data.ids[n];
            let (ok, detail) = match name {
                "the PIDGEY's list has no RIDE" => (team.open && team.ride_entry == ride_field::Entry::None && team.cursor == 0, format!("{:?}", team.ride_entry)),
                "the ARCANINE's list reads RIDE" => (team.open && team.ride_entry == ride_field::Entry::Ride && team.cursor == 1, format!("{:?}", team.ride_entry)),
                "the ridden one's list reads GET OFF" => (team.open && team.ride_entry == ride_field::Entry::GetOff && team.cursor == 4, format!("{:?} slot {}", team.ride_entry, team.cursor)),
                "on the ARCANINE" => (ridden.is_some_and(|(m, sp, pid)| sp == species("SPECIES_ARCANINE") && m.pid == pid && m.slot == 1), format!("{:?}", s.game.mount)),
                "the ONIX's list reads RIDE" => (team.open && team.ride_entry == ride_field::Entry::Ride && team.cursor == 2, format!("{:?} slot {} open {}", team.ride_entry, team.cursor, team.open)),
                "the AERODACTYL's list reads RIDE" => (team.open && team.ride_entry == ride_field::Entry::Ride && team.cursor == 3, format!("{:?} slot {} open {}", team.ride_entry, team.cursor, team.open)),
                "the RHYHORN's list reads RIDE" => (team.open && team.ride_entry == ride_field::Entry::Ride && team.cursor == 4, format!("{:?} slot {} open {}", team.ride_entry, team.cursor, team.open)),
                "off the ARCANINE" => (s.game.mount.is_none(), format!("{:?}", s.game.mount)),
                "on the ONIX" => (s.game.mount.is_some_and(|m| m.slot == 2) && s.game.dialogue.is_none(), format!("{:?}", s.game.mount)),
                "on the AERODACTYL" => (s.game.mount.is_some_and(|m| m.slot == 3) && s.game.dialogue.is_none(), format!("{:?}", s.game.mount)),
                "on the RHYHORN" => (s.game.mount.is_some_and(|m| m.slot == 4) && s.game.dialogue.is_none(), format!("{:?}", s.game.mount)),
                "three steps at the bicycle's ticks" => (sm.walked.is_some_and(|t| (21..=36).contains(&t)), format!("{:?} ticks, on foot it is 51", sm.walked)),
                "a wild battle: the mount is still his" => (sm.battle_seen && s.game.mount.is_some() && battle.active, format!("battle {} mount {:?}", battle.active, s.game.mount)),
                "after the battle he is on again" => (sm.battle_seen && s.game.mount.is_some() && !battle.active, format!("mount {:?}", s.game.mount)),
                "a ledge is a jump of 32 ticks" => (sm.walked == Some(32), format!("{:?}", sm.walked)),
                "on foot again" => (s.game.mount.is_none() && !team.open, format!("{:?}", s.game.mount)),
                "indoors FireRed's line" => {
                    let said = s.game.dialogue.as_ref().and_then(|d| d.1.first().cloned()).unwrap_or_default().replace('\n', " ");
                    (said == bag_screen::cant_use_line(session.state.player_name()).replace('\n', " ") && s.game.mount.is_none(), said)
                }
                other => (false, format!("no such check {other}")),
            };
            sm.check(name, ok, detail);
            sm.next();
        }
    }
}
