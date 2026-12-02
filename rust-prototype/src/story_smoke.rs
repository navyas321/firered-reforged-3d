//! `--story-smoke` (0.10.0 Y-10), hidden and silent, in a fresh folder of its own: a NEW GAME of the story played as a
//! player plays it, beat by beat in FireRed's order, and a result that says how far it got. It is the play test's tool
//! (BL-3147), not a gate: the result's "reached" lists each beat with the frame it was reached on, "stopped_at" names
//! the first beat it could not reach and why, and "passed" is true only when every beat was reached.
//!
//! It only presses keys, as a player would (Space or Enter for A, the arrows, the digits a battle and a choice read):
//! Oak's welcome is walked as the launcher smoke walks it; a line or a script is read on with A; a YES / NO is answered
//! YES (the starter's nickname too: its name entry is pictured and left with Esc); a battle is fought with the first move. Between those, each beat's acts walk
//! the shortest way by the game's own movement rules (`route`, asked again at every step, so people who walk are met
//! where they stand) and talk to a person found by their script. Nothing is placed or set by hand.
//!
//! The beats and how each is known (what the game shows, never a flag written for the smoke): the names given; home's
//! downstairs; Pallet Town; Oak's walk to his lab; a first Pokémon in the team; the rival's battle; Viridian City; OAK's
//! PARCEL in the BAG (or the POKéDEX already); the POKéDEX (FLAG_SYS_POKEDEX_GET); a battle on Route 22 (the early rival);
//! Route 2 (the old man stood aside); Pewter City; the BOULDERBADGE
//! (FLAG_BADGE01_GET); then (0.12.0 G-1) Route 3's trainers, the Center under Mt. Moon, the cave's three floors by their ladders, a
//! fossil, Route 4 and Cerulean City, and (story_smoke_cascade.rs) the gym's two trainers and MISTY's CASCADEBADGE with TM03. Result
//! story-smoke-result.json beside the exe, with a picture at each beat reached.
//!
//! The smoke trains by ONE rule (G-2, `Goal`), read from the game's own trainer data: before a gym leader, until the lead's level
//! equals the leader's highest Pokémon; before a route or a cave, until it is one above the highest trainer that sees the player on
//! the smoke's own way there. A weak lead goes to the Center it last used, as a player does. The game is played in LEGS when it is
//! long: the state after every beat is left beside the result, FR3D_STORY_FROM starts a run from one (FR3D_STORY_AFTER names the
//! beat it was left after) and FR3D_STORY_LEG_SECONDS ends a run after that many seconds of wall time with its state saved.
use super::{Simulation, battle_screen, field_screen, launcher, persistence, story_smoke_cascade, welcome_screen};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use firered_native_prototype::Cell;
use firered_native_prototype::route::{At, route, step};
use std::path::PathBuf;

/// One thing a beat does, in order.
#[derive(Clone, Copy, Debug)]
pub(super) enum Act {
    /// Walk to the map (to the cell, or anywhere on it). Every trainer that sees the player on the way is fought (the
    /// sighting is the game's own, and a player cannot avoid it); a ladder is a warp, taken as a step.
    Go(&'static str, Option<(i32, i32)>),
    /// Walk up to the person on the map whose script ends so, face them and press A.
    Talk(&'static str, &'static str),
    /// Walk up to the person on the map the player is on whose script ends so (an item ball, a fossil), face them and
    /// press A: the item is taken.
    Take(&'static str),
    /// The answer to every YES / NO question from now on (YES until an act says NO).
    Answer(bool),
    /// Walk up to every trainer on the map the player is on that has not been fought, nearest first, and fight them.
    Spar,
    /// Heal the team at this Pokémon Center: talk to the nurse (across her counter) until every Pokémon is whole.
    Heal(&'static str),
    /// Walk to and fro in the map's tall grass, fighting what comes, until the lead is the level the goal's rule gives
    /// (G-2); heal at the center whenever the lead is below half its HP or a Pokémon has fainted.
    Train(&'static str, Goal, &'static str),
}

/// What a training stop trains for: ONE rule, read from the game's own trainer data (0.12.0 G-2).
#[derive(Clone, Copy, Debug)]
pub(super) enum Goal {
    /// A gym leader or the rival, by the trainer's key (TRAINER_LEADER_BROCK): until the lead's level equals that
    /// trainer's highest Pokémon.
    Leader(&'static str),
    /// A route or a cave, to the map the smoke walks to from where it stands: until the lead is one above the highest
    /// Pokémon among the trainers that see the player on the smoke's own way there (a trainer the way does not pass
    /// does not count).
    Way(&'static str),
}

/// What the smoke looks at to know a beat is reached.
pub(super) struct Seen<'a> {
    pub s: &'a Simulation,
    pub session: &'a persistence::Session,
    pub field: &'a field_screen::Field,
    pub battles_in_lab: u32,
    pub battles_on_route22: u32,
}

pub(super) struct Beat {
    pub name: &'static str,
    pub reached: fn(&Seen) -> bool,
    pub acts: &'static [Act],
}

/// FireRed's order (BL-2872-opening-to-the-pokedex.md; S-3, S-4, S-8).
const BEATS: &[Beat] = &[
    Beat { name: "Oak's welcome names you and your rival", reached: |w| w.session.state.player_name.is_some(), acts: &[] },
    Beat { name: "Downstairs at home", reached: |w| w.s.game.map == "home", acts: &[Act::Go("home", None)] },
    Beat { name: "Out into Pallet Town", reached: |w| w.s.game.map == "pallet", acts: &[Act::Go("pallet", None)] },
    Beat { name: "Oak stops you at the grass and walks you to his lab", reached: |w| w.s.game.map == "lab", acts: &[Act::Go("route1", None)] },
    Beat { name: "You choose your first Pokémon", reached: |w| !w.session.state.party.is_empty(), acts: &[Act::Talk("lab", "BulbasaurBall")] },
    Beat { name: "Your rival's first battle", reached: |w| w.battles_in_lab > 0, acts: &[Act::Go("pallet", None)] },
    Beat { name: "Route 1 to Viridian City", reached: |w| w.s.game.map == "viridian", acts: &[Act::Go("viridian", None)] },
    Beat { name: "OAK's PARCEL at Viridian's mart", reached: |w| has_item(w.session, "ITEM_OAKS_PARCEL") || pokedex(w.session), acts: &[Act::Go("viridian_mart", None)] },
    Beat { name: "Oak's POKéDEX", reached: |w| pokedex(w.session), acts: &[Act::Talk("lab", "ProfOak")] },
    // Route 22's early rival (VAR_MAP_SCENE_ROUTE22 1, set with the POKéDEX): his trigger tiles at the route's east end.
    Beat { name: "Route 22's rival", reached: |w| w.battles_on_route22 > 0, // a trainer battle there (not a wild one)
        acts: &[Act::Go("route22", Some((33, 5)))] },
    // The old man stands aside once the POKéDEX is yours: the road north (Route 2) is open.
    Beat { name: "The old man lets you pass", reached: |w| w.s.game.map == "route2", acts: &[Act::Go("route2", None)] },
    // A player trains before the forest and before Brock, and heals first: so does the smoke, by ONE rule (G-2, Goal).
    Beat {
        name: "Viridian Forest to Pewter City",
        reached: |w| w.s.game.map == "pewter",
        acts: &[Act::Heal("viridian_center"), Act::Train("route2", Goal::Way("pewter"), "viridian_center"), Act::Heal("viridian_center"), Act::Go("pewter", None)],
    },
    Beat {
        name: "Brock's BOULDERBADGE",
        reached: |w| w.session.state.events.flag_get(super::trainer_card::FIRST_BADGE_FLAG),
        acts: &[Act::Heal("pewter_center"), Act::Train("viridian_forest", Goal::Leader("TRAINER_LEADER_BROCK"), "pewter_center"), Act::Heal("pewter_center"), Act::Talk("pewter_gym", "Brock")],
    },
    // 0.12.0 G-1: on from Pewter City to Cerulean City, as a player goes: Route 3 (every trainer that sees the player
    // is fought), the Center at Mt. Moon's door, the cave by its ladders, the fossil, Route 4 down to Cerulean City.
    Beat {
        name: "Route 3's trainers, on to Route 4",
        reached: |w| w.s.game.map == "route4",
        acts: &[Act::Heal("pewter_center"), Act::Train("route3", Goal::Way("route4"), "pewter_center"), Act::Heal("pewter_center"), Act::Go("route4", None)],
    },
    Beat {
        name: "Healed at the Pokémon Center under Mt. Moon",
        reached: |w| w.s.game.map == "route4_center" && healthy(w.session),
        acts: &[Act::Go("route4_center", None), Act::Heal("route4_center")],
    },
    Beat {
        name: "Mt. Moon's first floor",
        reached: |w| w.s.game.map == "mt_moon_1f",
        acts: &[Act::Train("route4", Goal::Way("cerulean"), "route4_center"), Act::Heal("route4_center"), Act::Go("mt_moon_1f", None)],
    },
    Beat { name: "Down the ladder to Mt. Moon's basement", reached: |w| w.s.game.map == "mt_moon_b1f", acts: &[Act::Go("mt_moon_b1f", None)] },
    Beat { name: "Down again, where the Rockets are", reached: |w| w.s.game.map == "mt_moon_b2f", acts: &[Act::Go("mt_moon_b2f", None)] },
    // MIGUEL fights where the fossils lie and lets the player take one first: the YES / NO is answered YES.
    Beat {
        name: "A fossil from Mt. Moon",
        reached: |w| has_item(w.session, "ITEM_DOME_FOSSIL") || has_item(w.session, "ITEM_HELIX_FOSSIL"),
        acts: &[Act::Answer(true), Act::Take("DomeFossil")],
    },
    Beat { name: "Out of Mt. Moon onto Route 4", reached: |w| w.s.game.map == "route4", acts: &[Act::Go("cerulean", None)] },
    Beat { name: "Cerulean City", reached: |w| w.s.game.map == "cerulean", acts: &[Act::Go("cerulean", None)] },
];

/// The beats a run plays, in order: the whole story to the CASCADEBADGE, the first half only (FR3D_STORY_HALF=first, which
/// ends at Cerulean City and leaves its saved state), or the second half alone (FR3D_STORY_FROM names that saved state).
const FIRST_HALF_ENDS: &str = "Cerulean City";


/// A beat not reached in this many frames stops the run (four minutes at the runner's 240 frames a second).
const BEAT_FRAMES: u32 = 240 * 240;
/// The story's moments the smoke pictures (the README's set, 0.10.0), and the frames each must have stood on screen
/// first (the run is at 240 a second): a welcome page shows 12 frames between presses; the choosing panel slides in
/// over a quarter of a second (mon_pic::SLIDE_SECONDS); a trainer's "!" shows while it turns.
const MOMENTS: [&str; 6] = ["story-welcome-nidoran", "story-naming", "story-choosing", "story-trainer-sees", "story-oak-at-table", "story-nickname-entry"];
const MOMENT_FRAMES: [u32; 6] = [10, 6, 100, 30, 90, 20];

fn pokedex(session: &persistence::Session) -> bool {
    session.state.events.flag_get(super::pokedex_screen::POKEDEX_FLAG)
}

pub(super) fn has_item(session: &persistence::Session, name: &str) -> bool {
    let Some(&id) = session.data.ids.get(name) else { return false };
    session.data.pocket(id).is_some_and(|p| session.state.bag.pockets[p].iter().any(|s| s.item == id && s.quantity > 0))
}

/// The lead's level (0 with no team).
pub(super) fn lead_level(session: &persistence::Session) -> u8 {
    session.state.party.first().map_or(0, |m| m.level)
}

/// A trainer's highest Pokémon level, by the game's own trainer data (0 for a trainer it does not have).
fn highest_of(trainer: &firered_native_prototype::core::Trainer) -> u8 {
    trainer.party.iter().map(|p| p.1).max().unwrap_or(0)
}

/// The highest Pokémon level of the trainer with this key (TRAINER_LEADER_MISTY), from the game's trainer data.
pub(super) fn leader_level(session: &persistence::Session, key: &str) -> Option<u8> {
    session.data.trainers.values().find(|t| t.key == key).map(highest_of)
}

/// Whether the trainer's mark (FireRed's 0x500 + its number, set when it is beaten) is set.
fn beaten(session: &persistence::Session, trainer: u16) -> bool {
    session.state.events.flag_get(0x500 + trainer)
}

/// Every trainer that sees the player on the maps of the cells walked: those whose line of sight (its sight in tiles along each
/// way it looks) crosses one of the cells on its map, and has not been beaten. (script, map, highest level).
fn seen_on(field: &field_screen::Field, session: &persistence::Session, way: &[(String, Cell)]) -> Vec<(String, String, u8)> {
    let mut maps: Vec<&str> = Vec::new();
    for (m, _) in way {
        if !maps.contains(&m.as_str()) {
            maps.push(m);
        }
    }
    let mut out = Vec::new();
    for map in maps {
        for st in field.stands_on(map, &session.state) {
            if beaten(session, st.trainer) {
                continue;
            }
            let sees = st.looks.iter().any(|l| {
                (1..=i32::from(st.sight)).any(|d| way.iter().any(|(m, c)| m == map && *c == Cell(st.at.0 + l.0 * d, st.at.1 + l.1 * d)))
            });
            if sees {
                let level = session.data.trainer(st.trainer).map_or(0, highest_of);
                out.push((st.script.clone(), map.to_string(), level));
            }
        }
    }
    out
}

/// The cells the smoke's own way from `at` to the map goes through, each step as the game takes it.
fn way_cells(world: &firered_native_prototype::World, at: &At, map: &str) -> Option<Vec<(String, Cell)>> {
    let path = route(world, at, map, None)?;
    let mut here = at.clone();
    let mut out = vec![(here.map.clone(), here.cell)];
    for d in path {
        here = step(world, &here, d)?;
        out.push((here.map.clone(), here.cell));
    }
    Some(out)
}

/// The level a training stop trains to (G-2) and the line that says how it was read, from the game's own trainer data.
fn goal_level(goal: Goal, world: &firered_native_prototype::World, field: &field_screen::Field, session: &persistence::Session, at: &At) -> Result<(u8, String), String> {
    match goal {
        Goal::Leader(key) => {
            let level = leader_level(session, key).ok_or_else(|| format!("no trainer {key} in the game's trainer data"))?;
            Ok((level, format!("training rule: {key}'s highest Pokemon is level {level}: the lead trains to {level}")))
        }
        Goal::Way(map) => {
            let way = way_cells(world, at, map).ok_or_else(|| format!("no way from {} {:?} to {map}", at.map, at.cell))?;
            let seen = seen_on(field, session, &way);
            let top = seen.iter().map(|t| t.2).max().unwrap_or(0);
            let names: Vec<String> = seen.iter().map(|t| format!("{} Lv{}", t.0, t.2)).collect();
            Ok((top + 1, format!("training rule: on the way from {} to {map} ({} steps) {} trainers see the player, the highest Lv{top} [{}]: the lead trains to {}", at.map, way.len() - 1, seen.len(), names.join(", "), top + 1)))
        }
    }
}

#[derive(Resource, Default)]
pub(super) struct StorySmoke {
    result: Option<PathBuf>,
    saves: PathBuf,
    /// The beats this run plays (the whole story, its first half, or the second half from a saved state), and the saved
    /// state a second-half run starts from.
    beats: Vec<&'static Beat>,
    from: Option<PathBuf>,
    /// The answer to a YES / NO (Act::Answer), and the level the training stop in hand trains to, once its rule is read.
    no: bool,
    goal_level: Option<u8>,
    /// Where the player stood on the frame before (a map left is said with the cell it was left from and the act in hand).
    prev: Option<(String, Cell)>,
    /// The Pokémon Center the smoke last went to (a Heal or Train act names it): where a player who is weak goes, from wherever
    /// the way has taken him.
    center: Option<&'static str>,
    weak: bool,
    /// Take: the map the person is on, kept from where the act began (the way to them may go by ladders over other maps).
    take_map: Option<String>,
    /// A leg: the run ends itself after FR3D_STORY_LEG_SECONDS of wall time, leaving the state it stood at, so a long way is
    /// played in legs that each start from the one before (the machine's heavy place is held for a short time only).
    started: Option<std::time::Instant>,
    leg: bool,
    frames: u32,
    /// The beat being played, the act in it, and frames spent on each.
    beat: usize,
    act: usize,
    beat_t: u32,
    act_t: u32,
    /// For Talk: the cell to stand on and the way to face, once chosen.
    talk_spot: Option<(Cell, Cell)>,
    reached: Vec<serde_json::Value>,
    stopped_at: Option<String>,
    log: Vec<String>,
    last_text: String,
    in_battle: bool,
    battles_in_lab: u32,
    battles_on_route22: u32,
    shots: Vec<String>,
    done: bool,
    /// Train: the two grass cells walked between, which one is next, and the lead's level last seen (a level gained
    /// is progress: the beat's clock starts again).
    grass: Option<(Cell, Cell)>,
    flip: bool,
    lead_level: u8,
    /// Stopped: the frame the result is written on (a few frames on, so the stop's picture is saved first).
    finish_at: Option<u32>,
    /// The moments' pictures (MOMENTS): frames each has stood on screen, and whether it is taken.
    moment_wait: [u32; 6],
    moment_taken: [bool; 6],
    /// Frames the starter's name entry has stood since its picture was asked for (a picture is written some frames after
    /// it is asked for: leaving the entry at once pictured the lab behind it).
    after_naming: u32,
    /// The run was a picture run (FR3D_STORY_UNTIL) and has taken every picture it was asked for.
    pictured: bool,
}

impl StorySmoke {
    pub fn new(enabled: bool, result: PathBuf, saves: PathBuf) -> Self {
        // FR3D_STORY_FROM names the state a second-half run starts from; FR3D_STORY_HALF=first ends the run at Cerulean City.
        let from = std::env::var_os("FR3D_STORY_FROM").map(PathBuf::from);
        let first_only = std::env::var("FR3D_STORY_HALF").is_ok_and(|v| v == "first");
        let mut beats: Vec<&'static Beat> = BEATS.iter().chain(story_smoke_cascade::BEATS.iter()).collect();
        if first_only {
            beats.truncate(BEATS.len());
        }
        if from.is_some() {
            // A run from a saved state plays the beats after the one the state was saved at (FR3D_STORY_AFTER names it; the
            // default is the first half's end, Cerulean City).
            let after = std::env::var("FR3D_STORY_AFTER").unwrap_or_else(|_| FIRST_HALF_ENDS.to_string());
            let at = beats.iter().position(|b| b.name == after).map_or(0, |i| i + 1);
            beats.drain(..at);
        }
        Self { result: enabled.then_some(result), saves, beats, from, ..default() }
    }
    fn note(&mut self, line: String) {
        eprintln!("[story-smoke] {line}");
        self.log.push(line);
    }
}

/// The arrow that walks the player one step `d` on the map: the keys turn with the camera in the third-person view
/// (input's `camera_direction` at the camera's angle), so the arrow is the one whose step at this angle is `d`.
/// The team is whole: every Pokémon at its most HP (none fainted).
pub(super) fn healthy(session: &persistence::Session) -> bool {
    session.state.party.iter().all(|m| m.hp == m.stats[0])
}

/// The lead needs healing before it fights again: below half its HP, any Pokémon fainted, or the lead's damaging moves
/// down to their last few PP (a Center gives them back, as it gives HP).
fn needs_heal(session: &persistence::Session) -> bool {
    let attack_pp = |m: &firered_native_prototype::core::Pokemon| -> u32 {
        m.moves
            .iter()
            .zip(m.pp)
            .filter(|(id, _)| session.data.moves.get(id).and_then(|mv| mv.fields.get("power")).and_then(|p| p.parse::<u32>().ok()).unwrap_or(0) > 0)
            .map(|(_, pp)| u32::from(pp))
            .sum()
    };
    session.state.party.first().is_some_and(|m| m.hp * 2 < m.stats[0] || attack_pp(m) < 10) || session.state.party.iter().any(|m| m.hp == 0)
}

/// The move a player would choose: the usable one with the most power times STAB times FireRed's type chart against
/// the foe (battle::type_matchup), the first on a tie; the first move when none has power.
fn best_move(battle: &battle_screen::Screen) -> KeyCode {
    let (me, foe) = (&battle.battle.mons[0], &battle.battle.mons[1]);
    let score = |i: usize| -> u32 {
        let Some(mv) = me.moves.get(i).and_then(|id| battle.data.moves.get(id)) else { return 0 };
        if me.pp.get(i).copied().unwrap_or(0) == 0 {
            return 0;
        }
        let stab = if me.types.contains(&mv.move_type) { 15 } else { 10 };
        let second = if foe.types[1] != foe.types[0] { firered_native_prototype::battle::type_matchup(mv.move_type, foe.types[1]) } else { 10 };
        u32::from(mv.power) * stab * firered_native_prototype::battle::type_matchup(mv.move_type, foe.types[0]) * second
    };
    let slots = 0..me.moves.len().min(4);
    let best = slots.clone().max_by_key(|&i| (score(i), std::cmp::Reverse(i))).unwrap_or(0);
    if score(best) == 0 {
        // No damaging move has PP left: a player runs from a wild battle (5: RUN); in a trainer's, the first move with
        // PP left, else 1 (with none left the battle has the Pokémon STRUGGLE).
        if battle.battle.is_wild {
            return KeyCode::Digit5;
        }
        let first = slots.clone().find(|&i| me.pp.get(i).copied().unwrap_or(0) > 0).unwrap_or(0);
        return [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4][first];
    }
    [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4][best]
}

/// One step toward talking to the person on `map` whose script ends `script`: walk to a cell beside them, or across
/// a counter from them (MB_COUNTER: FireRed's nurses and clerks are talked to across it), face them and press A.
/// True on the frame A is pressed.
#[allow(clippy::too_many_arguments)]
fn talk(sm: &mut StorySmoke, s: &Simulation, at: &At, map: &str, script: &str, keys: &mut ButtonInput<KeyCode>, p: &super::Preferences) -> bool {
    if s.game.map != map {
        // On the way to the map: to the cell the person is talked to from when it was found on the map (the way may cross
        // other maps by ladders, and a way to "anywhere on the map" can end in a room cut off from them), else to the map.
        let to = sm.talk_spot.map(|(spot, _)| spot);
        if let Some(d) = route(&s.world, at, map, to).or_else(|| route(&s.world, at, map, None)).and_then(|way| way.first().copied()) {
            keys.press(arrow(d, p));
        }
        return false;
    }
    let m = s.world.map(map);
    let Some(person) = m.npcs.iter().find(|n| n.script.ends_with(script)).map(|n| n.at) else {
        if sm.act_t % 600 == 1 {
            sm.note(format!("nobody with a script ending {script} on {map}"));
        }
        return false;
    };
    if sm.talk_spot.is_none() || sm.act_t % 120 == 1 {
        sm.talk_spot = [Cell(0, 1), Cell(0, -1), Cell(-1, 0), Cell(1, 0)]
            .into_iter()
            .flat_map(|d| {
                let face = Cell(-d.0, -d.1);
                let counter = m.behavior(person.offset(d)) == firered_native_prototype::MB_COUNTER;
                std::iter::once((person.offset(d), face)).chain(counter.then_some((person.offset(Cell(2 * d.0, 2 * d.1)), face)))
            })
            .filter_map(|(spot, face)| route(&s.world, at, map, Some(spot)).map(|way| (way.len(), spot, face)))
            .min_by_key(|x| x.0)
            .map(|(_, spot, face)| (spot, face));
    }
    let Some((spot, face)) = sm.talk_spot else { return false };
    if sm.act_t % 600 == 1 {
        let way = route(&s.world, at, map, Some(spot));
        sm.note(format!("walking to talk to {script} on {map}: from {:?} (elevation {}) to {spot:?}, first steps {:?}", at.cell, at.elevation, way.as_ref().map(|w| w.iter().take(6).collect::<Vec<_>>())));
    }
    match route(&s.world, at, map, Some(spot)) {
        Some(way) if !way.is_empty() => {
            keys.press(arrow(way[0], p));
            false
        }
        Some(_) if s.game.facing != face => {
            keys.press(arrow(face, p));
            false
        }
        Some(_) => {
            keys.press(KeyCode::Space);
            true
        }
        None => false,
    }
}

pub(super) fn arrow(d: Cell, p: &super::Preferences) -> KeyCode {
    let angle = if p.third_person { p.angle } else { 0. };
    [(KeyCode::ArrowUp, 0, -1), (KeyCode::ArrowDown, 0, 1), (KeyCode::ArrowLeft, -1, 0), (KeyCode::ArrowRight, 1, 0)]
        .into_iter()
        .find(|(_, x, z)| firered_native_prototype::camera_direction(*x, *z, angle, false) == Some(d))
        .map_or(KeyCode::ArrowUp, |(k, _, _)| k)
}

const PRESSED: [KeyCode; 13] = [
    KeyCode::Space, KeyCode::Enter, KeyCode::Escape, KeyCode::ArrowUp, KeyCode::ArrowDown, KeyCode::ArrowLeft, KeyCode::ArrowRight,
    KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5, KeyCode::Digit6,
];

/// Plays the story (PreUpdate, after the controller translation, before the screens read the keys).
#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
    mut c: Commands,
    mut sm: ResMut<StorySmoke>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    s: Res<Simulation>,
    mut title: ResMut<launcher::Launcher>,
    session: Res<persistence::Session>,
    (field, battle, welcome, roamers, fade, team, evo): (Res<field_screen::Field>, Res<battle_screen::Screen>, Res<welcome_screen::WelcomeScreen>, Res<super::roaming::Roamers>, Res<super::fade::Fade>, Res<super::team_screen::Team>, Res<super::evolution_screen::Evolution>),
    mut exit: MessageWriter<AppExit>,
    p: Res<super::Preferences>,
) {
    let Some(path) = sm.result.clone() else { return };
    let sm = &mut *sm;
    sm.frames += 1;
    for k in PRESSED {
        keys.release(k);
    }
    if sm.done {
        return;
    }
    // The story's moments, one picture each the first time it has stood on screen a few frames: Oak's welcome with
    // NIDORAN out, the name entry, the choosing panel slid in, a trainer's "!" over its sighting. With
    // FR3D_STORY_MOMENTS set (a capture run), the run ends once all four are taken.
    let w = welcome.welcome.as_ref();
    let ready = [
        w.is_some_and(|w| w.nidoran_shown() && w.entry.is_none()),
        w.is_some_and(|w| w.entry.is_some()),
        field.mon_pic.is_some(),
        field.sighting(),
        // OAK back at his table after the lab's scene (VAR_MAP_SCENE_PALLET_TOWN_PROFESSOR_OAKS_LAB 2: the choosing is next).
        s.game.map == "lab" && session.state.events.var_get(0x4055) == Ok(2) && s.game.dialogue.is_none() && !field.active() && fade.alpha() == 0. && !welcome.open_now(),
        // The name entry the script opens for the starter (the answer YES to the nickname question).
        team.naming(),
    ];
    let oak_at_his_table = ready[4];
    for (i, now) in ready.into_iter().enumerate() {
        if sm.moment_taken[i] {
            continue;
        }
        sm.moment_wait[i] = if now { sm.moment_wait[i] + 1 } else { 0 };
        if sm.moment_wait[i] == MOMENT_FRAMES[i] {
            sm.moment_taken[i] = true;
            let shot = format!("{}.png", MOMENTS[i]);
            c.spawn(Screenshot::primary_window()).observe(save_to_disk(path.with_file_name(&shot)));
            sm.note(format!("MOMENT {} (frame {})", MOMENTS[i], sm.frames));
            sm.shots.push(shot);
        }
    }
    // The choosing card is pictured where it stands: while it is up and its picture is not taken, no key is pressed
    // (a run's presses every 12 frames moved on before the card had slid in and stood).
    if field.mon_pic.is_some() && !sm.moment_taken[2] {
        return;
    }
    // OAK at his table after the lab's scene is pictured where he stands: no key until then (the run's next press
    // walked on before the picture's ninety frames had passed, and the picture was never taken).
    if oak_at_his_table && !sm.moment_taken[4] {
        return;
    }
    // The starter's name entry: pictured, left standing until the picture is written, then left with Esc (the name
    // stays the kind's).
    if team.naming() {
        if sm.moment_taken[5] {
            sm.after_naming += 1;
            if sm.after_naming >= 30 && sm.frames % 20 == 0 {
                keys.press(KeyCode::Escape);
            }
        }
        return;
    }
    if sm.finish_at.is_none() && sm.moment_taken.iter().all(|t| *t) && std::env::var_os("FR3D_STORY_MOMENTS").is_some() {
        sm.note("all six moments taken: the capture run ends here".to_string());
        sm.finish_at = Some(sm.frames + 30);
    }
    // FR3D_STORY_UNTIL names moments (comma-separated, by the names of MOMENTS): the run ends once those are pictured,
    // so a picture check of the opening takes a minute and not the whole story (the heavy slot is one game at a time).
    // A name that is not a moment is said in the run's notes and never ends the run early.
    if sm.finish_at.is_none() {
        if let Some(until) = std::env::var_os("FR3D_STORY_UNTIL").and_then(|v| v.into_string().ok()) {
            let wanted: Vec<&str> = until.split(',').map(str::trim).filter(|n| !n.is_empty()).collect();
            let known = wanted.iter().all(|n| MOMENTS.contains(n));
            let taken = wanted.iter().all(|n| MOMENTS.iter().position(|m| m == n).is_some_and(|i| sm.moment_taken[i]));
            if !wanted.is_empty() && known && taken {
                sm.note(format!("the moments asked for are pictured ({until}): the run ends here"));
                sm.pictured = true;
                // Thirty frames more: a picture is written some frames after it is asked for.
                sm.finish_at = Some(sm.frames + 30);
            } else if !known && sm.frames == 1 {
                sm.note(format!("FR3D_STORY_UNTIL names no moment of this run ({until}): the run plays on"));
            }
        }
    }
    if let Some(at) = sm.finish_at {
        if sm.frames >= at {
            finish(sm, &path, &session, &mut exit);
        }
        return;
    }
    // A new game of the story, as NEW GAME starts one, in the run's own saves folder.
    if sm.frames < 30 {
        return;
    }
    if sm.frames == 30 {
        let _ = std::fs::remove_dir_all(&sm.saves);
        let _ = std::fs::create_dir_all(&sm.saves);
        title.base = sm.saves.clone();
        if let Some(from) = sm.from.clone() {
            // The second half: LOAD GAME on the state the first half left at Cerulean City.
            match std::fs::copy(&from, super::files::path(&sm.saves, super::files::Slot::Manual(1))) {
                Ok(_) => {
                    title.pending = Some(launcher::Act::Load(super::files::Slot::Manual(1)));
                    sm.note(format!("LOAD GAME from {}", from.display()));
                }
                Err(e) => {
                    sm.stopped_at = Some(format!("the saved state {} could not be read: {e}", from.display()));
                    sm.finish_at = Some(sm.frames + 30);
                }
            }
            return;
        }
        title.pending = Some(launcher::Act::New(firered_native_prototype::core::Play::Story));
        sm.note("NEW GAME (Story)".into());
        return;
    }
    // What the game says, once per line: the log of the run.
    let text = s.game.dialogue.as_ref().and_then(|(_, pages, i)| pages.get(*i).cloned()).unwrap_or_default();
    if !text.is_empty() && text != sm.last_text {
        sm.note(format!("says: {}", text.replace('\n', " / ")));
    }
    sm.last_text = text.clone();
    if battle.active != sm.in_battle {
        sm.in_battle = battle.active;
        if battle.active {
            if s.game.map == "lab" {
                sm.battles_in_lab += 1;
            }
            if s.game.map == "route22" && !battle.battle.is_wild {
                sm.battles_on_route22 += 1;
            }
            let foe = &battle.battle.mons[1];
            sm.note(format!("battle on {}: {} Lv{}", s.game.map, foe.name, foe.level));
        } else {
            sm.note(format!("battle over: winner {:?}", battle.battle.winner));
            // A battle won or lost is progress: the beat's clock starts again (a hang is a beat that neither fights, changes
            // map nor gains a level in four minutes).
            sm.beat_t = 0;
        }
    }
    if !session.error.is_empty() && !sm.log.iter().any(|l| l.ends_with(&session.error)) {
        let e = session.error.clone();
        sm.note(format!("script error: {e}"));
    }
    sm.beat_t += 1;
    let began = *sm.started.get_or_insert_with(std::time::Instant::now);
    if let Some(limit) = std::env::var("FR3D_STORY_LEG_SECONDS").ok().and_then(|v| v.parse::<u64>().ok()) {
        let calm = !battle.active && s.game.dialogue.is_none() && !field.active() && !s.game.busy() && fade.alpha() == 0.;
        if calm && began.elapsed().as_secs() >= limit {
            let beat = sm.beats[sm.beat].name;
            let at = format!("map {} {:?}, act {}", s.game.map, s.game.position, sm.act);
            if let Ok(bytes) = session.snapshot(&s.game) {
                let _ = std::fs::write(path.with_file_name("story-state-leg.json"), bytes);
            }
            sm.note(format!("LEG ended after {limit} s: beat \"{beat}\", {at}; the state is story-state-leg.json (start the next leg from it, FR3D_STORY_AFTER the last beat reached)"));
            sm.leg = true;
            sm.finish_at = Some(sm.frames + 30);
            return;
        }
    }
    if let Some((m, c)) = sm.prev.clone() {
        if m != s.game.map {
            let act = sm.beats.get(sm.beat).and_then(|b| b.acts.get(sm.act)).map(|a| format!("{a:?}")).unwrap_or_default();
            sm.note(format!("left {m} {c:?} for {} {:?} (act {act}, elevation {})", s.game.map, s.game.position, s.game.elevation));
            sm.beat_t = 0;
        }
    }
    sm.prev = Some((s.game.map.clone(), s.game.position));
    let beat = sm.beats[sm.beat];
    let seen = Seen { s: &s, session: &session, field: &field, battles_in_lab: sm.battles_in_lab, battles_on_route22: sm.battles_on_route22 };
    let busy = welcome.open_now() || battle.active || s.game.dialogue.is_some() || field.active() || s.game.busy();
    // A beat is reached, and pictured, once the screen is shown: after a map change's fade has lifted (a beat met on
    // arrival was pictured black in the dark of the way through).
    if !busy && fade.alpha() == 0. && (beat.reached)(&seen) {
        let name = beat.name;
        sm.note(format!("REACHED {name} (frame {}, map {} {:?})", sm.frames, s.game.map, s.game.position));
        sm.reached.push(serde_json::json!({ "beat": name, "frame": sm.frames, "map": s.game.map }));
        let shot = format!("story-{:02}.png", sm.beat + 1);
        c.spawn(Screenshot::primary_window()).observe(save_to_disk(path.with_file_name(&shot)));
        sm.shots.push(shot);
        // Cerulean City: the first half's end leaves its saved state, where the second half starts (story_smoke_cascade).
        // The state after every beat is left beside the result (a run that dies, as a hidden window's graphics can, starts again
        // from the last one: FR3D_STORY_FROM with FR3D_STORY_AFTER naming that beat).
        {
            let file = format!("story-state-{:02}.json", sm.beat + 1);
            let file = &file;
            match session.snapshot(&s.game) {
                Ok(bytes) => {
                    let _ = std::fs::write(path.with_file_name(file), bytes);
                    sm.note(format!("the state after \"{name}\" is saved ({file})"));
                }
                Err(e) => sm.note(format!("the state after \"{name}\" could not be saved: {e}")),
            }
        }
        sm.beat += 1;
        (sm.act, sm.beat_t, sm.act_t, sm.talk_spot, sm.goal_level, sm.take_map) = (0, 0, 0, None, None, None);
        if sm.beat == sm.beats.len() {
            finish(sm, &path, &session, &mut exit);
        }
        return;
    }
    if sm.beat_t > BEAT_FRAMES {
        // What holds it, part by part, so a stop says why (the field's wait, a script, the lock, a step, a battle).
        let why = format!(
            "not reached in {} frames: map {} {:?}, busy {busy} (field waits {}, script running {}, locked {}, stepping {}, battle {}, pending {:?}), last line {:?}",
            BEAT_FRAMES,
            s.game.map,
            s.game.position,
            field.waiting_on(),
            field.active(),
            s.game.script_locked,
            s.game.motion.is_some(),
            battle.active,
            s.game.pending_script,
            sm.last_text
        );
        sm.stopped_at = Some(format!("{}: {why}", beat.name));
        sm.note(format!("STOPPED at {}: {why}", beat.name));
        c.spawn(Screenshot::primary_window()).observe(save_to_disk(path.with_file_name("story-stopped.png")));
        sm.shots.push("story-stopped.png".into());
        sm.finish_at = Some(sm.frames + 30);
        return;
    }
    // Oak's welcome: the launcher smoke's walk, one press every 12 frames.
    if let Some(w) = &welcome.welcome {
        if sm.frames % 12 == 0 {
            keys.press(welcome_screen::smoke_key(w));
        }
        return;
    }
    if battle.active {
        if sm.frames % 20 == 0 {
            let k = if !battle.learn.is_empty() {
                // "Forget which move?": B is "do not learn", then A.
                if sm.frames % 40 == 0 { KeyCode::Escape } else { KeyCode::Space }
            } else if battle.team.is_some() {
                [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5, KeyCode::Digit6][(sm.frames / 20 % 6) as usize]
            } else if sm.frames % 40 == 0 {
                best_move(&battle)
            } else {
                KeyCode::Space
            };
            keys.press(k);
        }
        return;
    }
    // A level that evolves the lead opens the evolution scene, which holds the field: a player lets it happen (A).
    if evo.blocks_field() || !evo.queue.is_empty() {
        if sm.frames % 14 == 0 {
            keys.press(KeyCode::Space);
        }
        return;
    }
    if field.active() && field.wants_choice() {
        if sm.frames % 20 == 0 {
            // YES to every question, the starter's nickname too (its name entry opens, and is left with Esc); a list of more
            // rows is chosen where its cursor is.
            let two_rows = field.choice().is_some_and(|l| l.direct_keys());
            keys.press(if !two_rows { KeyCode::Space } else if sm.no { KeyCode::Digit2 } else { KeyCode::Digit1 });
        }
        return;
    }
    if busy {
        if sm.frames % 14 == 0 && (s.game.dialogue.is_some() || field.active()) {
            keys.press(KeyCode::Space);
        }
        return;
    }
    // The beat's acts, one after another; when all are done, the beat waits to be reached.
    let Some(act) = beat.acts.get(sm.act).copied() else { return };
    sm.act_t += 1;
    let at = At { map: s.game.map.clone(), cell: s.game.position, elevation: s.game.elevation };
    let next = |sm: &mut StorySmoke| {
        sm.act += 1;
        sm.act_t = 0;
        sm.talk_spot = None;
        sm.goal_level = None;
        sm.take_map = None;
    };
    match act {
        Act::Heal(c) | Act::Train(_, _, c) => sm.center = Some(c),
        _ => {}
    }
    // A player who is weak (below half, a Pokémon down, the damaging moves nearly out of PP) goes to the Center before the next
    // fight, whatever he was doing: a battle is only won with moves that have PP left.
    let weak = needs_heal(&session) && sm.center.is_some() && !matches!(act, Act::Heal(_) | Act::Train(..) | Act::Answer(_));
    if weak != sm.weak {
        sm.weak = weak;
        sm.talk_spot = None;
    }
    if let (true, Some(center)) = (weak, sm.center) {
        if sm.act_t % 600 == 1 {
            sm.note(format!("weak: going to the Center at {center} ({}: {:?})", s.game.map, s.game.position));
        }
        talk(sm, &s, &at, center, "Nurse", &mut keys, &p);
        return;
    }
    match act {
        Act::Go(map, cell) => match route(&s.world, &at, map, cell.map(|(x, y)| Cell(x, y))) {
            Some(path) if path.is_empty() => next(sm),
            Some(path) => {
                if sm.act_t % 1200 == 0 {
                    let left = path.len();
                    sm.note(format!("walking to {map}: at {} {:?} facing {:?}, {left} steps left, next {:?}", at.map, at.cell, s.game.facing, path[0]));
                }
                keys.press(arrow(path[0], &p));
            }
            None => {
                if sm.act_t % 600 == 1 {
                    sm.note(format!("no way from {} {:?} to {map}", at.map, at.cell));
                }
            }
        },
        Act::Talk(map, script) => {
            if talk(sm, &s, &at, map, script, &mut keys, &p) {
                next(sm);
            }
        }
        Act::Take(script) => {
            let map = sm.take_map.get_or_insert_with(|| s.game.map.clone()).clone();
            if talk(sm, &s, &at, &map, script, &mut keys, &p) {
                next(sm);
            }
        }
        Act::Answer(yes) => {
            sm.no = !yes;
            sm.note(format!("every YES / NO is answered {} from here", if yes { "YES" } else { "NO" }));
            next(sm);
        }
        Act::Spar => {
            // The nearest trainer on this map not yet beaten: walk up to it and talk (the leader's own script does not
            // begin with its battle, so it is never one of them).
            let map = s.game.map.clone();
            let mine = field.stands_on(&map, &session.state);
            let mut open: Vec<_> = mine.iter().filter(|st| !beaten(&session, st.trainer)).collect();
            open.sort_by_key(|st| (st.at.0 - at.cell.0).abs() + (st.at.1 - at.cell.1).abs());
            match open.first() {
                None => next(sm),
                Some(st) => {
                    let script = st.script.clone();
                    if sm.act_t % 600 == 1 {
                        sm.note(format!("sparring with {script}"));
                    }
                    talk(sm, &s, &at, &map, &script, &mut keys, &p);
                }
            }
        }
        Act::Heal(center) => {
            if healthy(&session) {
                next(sm);
            } else {
                talk(sm, &s, &at, center, "Nurse", &mut keys, &p);
            }
        }
        Act::Train(map, goal, center) => {
            // The rule's level, read once from the game's trainer data where the stop begins.
            let level = match sm.goal_level {
                Some(l) => l,
                None => match goal_level(goal, &s.world, &field, &session, &at) {
                    Ok((l, line)) => {
                        sm.note(line);
                        sm.goal_level = Some(l);
                        l
                    }
                    Err(e) => {
                        sm.note(format!("training rule could not be read: {e}"));
                        next(sm);
                        return;
                    }
                },
            };
            let lead = session.state.party.first().map_or(0, |m| m.level);
            if lead > sm.lead_level {
                // A level gained is progress: the beat's clock starts again.
                sm.lead_level = lead;
                sm.beat_t = 0;
                sm.note(format!("training on {map}: the lead is level {lead}"));
            }
            if lead >= level {
                sm.grass = None;
                next(sm);
                return;
            }
            if needs_heal(&session) {
                sm.grass = None;
                talk(sm, &s, &at, center, "Nurse", &mut keys, &p);
                return;
            }
            sm.talk_spot = None;
            if s.game.map != map {
                sm.grass = None;
                let first = route(&s.world, &at, map, None).and_then(|way| way.first().copied());
                if sm.act_t % 600 == 1 {
                    sm.note(format!("training on {map}: walking there from {} {:?}, first step {first:?} (busy {busy}, entering {}, facing {:?})", at.map, at.cell, field.entering(), s.game.facing));
                }
                if let Some(d) = first {
                    keys.press(arrow(d, &p));
                }
                return;
            }
            // The wild Pokemon are seen walking about here (roaming): walk into the nearest one, as a player does to
            // battle it. Where they are not, a step in the grass calls them: walk to and fro there.
            if roamers.applies {
                let nearest = roamers
                    .state
                    .all()
                    .iter()
                    .filter_map(|r| route(&s.world, &at, map, Some(r.cell)).map(|way| (way.len(), way)))
                    .min_by_key(|x| x.0);
                if let Some((_, way)) = nearest {
                    if let Some(d) = way.first() {
                        keys.press(arrow(*d, &p));
                    }
                    return;
                }
            }
            // Two side-by-side tall-grass cells (FireRed's land encounter cells) that can be walked to, the nearest.
            if sm.grass.is_none() {
                let m = s.world.map(map);
                // Not where a trainer too strong for the lead would see it (its sight lines): a player trains out of their way.
                let danger: Vec<Cell> = field
                    .stands_on(map, &session.state)
                    .iter()
                    .filter(|st| !beaten(&session, st.trainer) && session.data.trainer(st.trainer).map_or(0, highest_of) > lead)
                    .flat_map(|st| st.looks.iter().flat_map(move |l| (1..=i32::from(st.sight)).map(move |d| Cell(st.at.0 + l.0 * d, st.at.1 + l.1 * d))))
                    .collect();
                let grass = |c: Cell| m.in_bounds(c) && m.encounter_types[c.1 as usize * m.width() + c.0 as usize] == 1 && m.walkable(c) && !danger.contains(&c);
                let mut best: Option<(usize, Cell, Cell)> = None;
                for y in 0..m.height() as i32 {
                    for x in 0..m.width() as i32 {
                        let a = Cell(x, y);
                        for b in [Cell(x + 1, y), Cell(x, y + 1)] {
                            if grass(a) && grass(b) {
                                if let Some(way) = route(&s.world, &at, map, Some(a)) {
                                    if best.as_ref().is_none_or(|(n, _, _)| way.len() < *n) {
                                        best = Some((way.len(), a, b));
                                    }
                                }
                            }
                        }
                    }
                    if best.as_ref().is_some_and(|(n, _, _)| *n < 8) {
                        break;
                    }
                }
                sm.grass = best.map(|(_, a, b)| (a, b));
                if sm.grass.is_none() {
                    if sm.act_t % 600 == 1 {
                        sm.note(format!("no tall grass to train in on {map}"));
                    }
                    return;
                }
            }
            let Some((a, b)) = sm.grass else { return };
            let target = if sm.flip { b } else { a };
            match route(&s.world, &at, map, Some(target)) {
                Some(way) if way.is_empty() => sm.flip = !sm.flip,
                Some(way) => keys.press(arrow(way[0], &p)),
                None => sm.grass = None,
            }
        }
    }
}

fn finish(sm: &mut StorySmoke, path: &std::path::Path, session: &persistence::Session, exit: &mut MessageWriter<AppExit>) {
    sm.done = true;
    // A picture run passes when it took the pictures it was asked for; it proves nothing about the story's beats, and
    // its result says which it was ("picture_run"), so it is never read as a story run.
    let passed = sm.reached.len() == sm.beats.len() || sm.pictured || sm.leg;
    let json = serde_json::json!({
        "passed": passed,
        "picture_run": sm.pictured,
        "leg": sm.leg,
        "beats": sm.beats.iter().map(|b| b.name).collect::<Vec<_>>(),
        "reached": sm.reached,
        "stopped_at": sm.stopped_at,
        "pictures": sm.shots,
        "frames": sm.frames,
        "names": [session.state.player_name.clone(), session.state.rival_name.clone()],
        "error": (!session.error.is_empty()).then(|| session.error.clone()),
        "log": sm.log,
    });
    let _ = crate::smoke_report::write(&path.to_path_buf(), serde_json::to_string_pretty(&json).unwrap_or_default());
    let _ = std::fs::remove_dir_all(&sm.saves);
    exit.write(if passed { AppExit::Success } else { AppExit::from_code(1) });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// G-2 through the real path: the rule reads the game's own trainer data and its own map data, with no number per beat. FireRed's
    /// trainer_parties.h gives BROCK's best Pokémon ONIX at 14 and MISTY's STARMIE at 21; the way from the Center under Mt. Moon to
    /// Cerulean City passes the Rockets (13) and not CRISSY's level-31 team at Route 4's far end (decided for the owner: a trainer the
    /// way does not pass does not count).
    #[test]
    fn the_training_rule_reads_the_game_s_own_trainers_and_ways() {
        let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "pewter");
        let session = persistence::Session::open(Default::default(), false, &mut game, &world);
        let field = field_screen::Field::new(0);
        assert_eq!(leader_level(&session, "TRAINER_LEADER_BROCK"), Some(14));
        assert_eq!(leader_level(&session, "TRAINER_LEADER_MISTY"), Some(21));
        let cell = Cell(7, 7);
        let at = At { map: "route4_center".into(), cell, elevation: world.map("route4_center").elevation(cell) };
        let (level, note) = goal_level(Goal::Way("cerulean"), &world, &field, &session, &at).unwrap();
        assert_eq!(level, 14, "one above the Rockets' 13: {note}");
        assert!(!note.contains("Crissy"), "{note}");
        let (level, _) = goal_level(Goal::Leader("TRAINER_LEADER_MISTY"), &world, &field, &session, &at).unwrap();
        assert_eq!(level, 21);
    }
}
