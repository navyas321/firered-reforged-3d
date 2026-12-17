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
//! fossil, Route 4 and Cerulean City, and (story_smoke_cascade.rs) the gym's two trainers and MISTY's CASCADEBADGE with TM03; then
//! (0.13.0 T-1, story_smoke_thunder.rs) BILL and the S.S. TICKET, the Rocket behind the robbed house (TM28), Route 5, the Underground
//! Path, Route 6's trainers, Vermilion City, the ticket check, the ship's trainers and the rival, the captain's HM01, the ship leaving,
//! CUT taught and used on the tree, the Gym's switches, its trainers, LT. SURGE, the THUNDERBADGE and TM34. Result
//! story-smoke-result.json beside the exe, with a picture at each beat reached.
//!
//! The smoke trains by ONE rule (G-2, `Goal`), read from the game's own trainer data: before a gym leader, until the lead's level
//! equals the leader's highest Pokémon; before a route or a cave, until it is one above the highest trainer that sees the player on
//! the smoke's own way there. A weak lead goes to the Center it last used, as a player does. The game is played in LEGS when it is
//! long: the state after every beat is left beside the result, FR3D_STORY_FROM starts a run from one (FR3D_STORY_AFTER names the
//! beat it was left after) and FR3D_STORY_LEG_SECONDS ends a run after that many seconds of wall time with its state saved.
//! FR3D_STORY_HALF=first ends the run at Cerulean City, FR3D_STORY_HALF=second at MISTY's CASCADEBADGE; the third half (the
//! THUNDERBADGE) starts from the state the second leaves: FR3D_STORY_FROM=<story-state-04.json of the second half's run>,
//! FR3D_STORY_AFTER=MISTY's CASCADEBADGE.
use super::{Simulation, battle_screen, story_buy, story_heal, field_screen, launcher, persistence, story_smoke_cascade, story_smoke_flute, story_smoke_league, story_smoke_marsh, story_smoke_rainbow, story_smoke_after, story_smoke_sevii, story_smoke_soul, story_smoke_thunder, story_smoke_volcano, welcome_screen};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use firered_native_prototype::Cell;
use firered_native_prototype::route::{At, route, route_surfing, step};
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
    /// Buy healing items at the Mart on this map (D-1014): talk to its clerk, and through the game's own SHOP screen buy the best healing item it sells until the bag holds
    /// five (story_buy.rs). Only the first Mart of a run is shopped at (a leg's route buys at the first one it passes); a bag already holding five buys nothing.
    Buy(&'static str),
    /// Heal the team at this Pokémon Center: talk to the nurse (across her counter) until every Pokémon is whole.
    Heal(&'static str),
    /// Walk to and fro in the map's tall grass, fighting what comes, until the lead is the level the goal's rule gives
    /// (G-2); heal at the center whenever the lead is below half its HP or a Pokémon has fainted.
    Train(&'static str, Goal, &'static str),
    /// Walk up to the person on the map whose script ends so, as they stand now (0.13.0 T-1): a person who has walked is where they
    /// are, one who is not there (hidden, or gone) is not met, and of two with the one script the nearer is. Face them and press A.
    Meet(&'static str, &'static str),
    /// Walk up to the sign, machine or trash can on the map whose script ends so, to the side FireRed has it read from; face it, press A.
    Read(&'static str, &'static str),
    /// The Vermilion Gym's trash cans, read as a player reads them (0.13.0 T-5, T-1): can after can until a line says the first lock
    /// opened, then the cans beside that one, and from the start again when a line says the locks were reset; done on the line that says
    /// the second lock opened. Never a can read from the game's variables.
    Cans,
    /// Teach the lead CUT with the HM from the TM CASE, by the keys: START, BAG, the KEY ITEMS pocket, the TM CASE, USE, the first card,
    /// and A through the questions (a full set of moves forgets the first), then every menu closed with B.
    Teach,
    /// The TOWN MAP opened from the BAG (0.16.0, LEFT-OUT row 56), as a player does it: START, BAG, the KEY ITEMS pocket, the TOWN MAP,
    /// USE; the map is pictured once it has stood on screen, then closed with B and every menu shut.
    TownMap,
    /// The lift's floor panel (0.17.0, the Rocket Hideout): walk up to it, press A, and choose the floor whose row reads so.
    Floor(&'static str),
    /// Out of a lift by its door (a warp to the dynamic warp the floor chosen set): walks to the door cell, which takes the player there.
    LiftDoor,
    /// Walk toward the map (to the cell) with B held, as a player runs (0.17.0, RUNNING SHOES by preset): the smoke only presses the keys,
    /// and writes down how many ticks each step took (16 on foot, 8 running) until SPRINT_STEPS steps are taken.
    Sprint(&'static str, Option<(i32, i32)>),
    /// Silph Co.'s lift (0.19.0): inside the lift (the act walks to its panel and presses A), the floor list is moved to the row of the
    /// floor named (the map) with the arrow keys and chosen with A, as a player does it. The rows are FireRed's own (lift::menu_row).
    Lift(&'static str),
    /// Walk to the map by sea (0.19.0, stretch 7): `Go` for a player who has SURF, to the map or to stand beside the person on it whose script
    /// ends so. The jump onto the water is the player's own: face it, press A (the question is answered by `Act::Answer`), and the way goes
    /// on over the water; the jump onto the land is the step into it.
    Sail(&'static str, Option<&'static str>),
    /// The Seagallop ferry (0.18.0, the Sevii Islands): walk up to the sailor of the map whose script ends so and press A; the destination list the
    /// game opens is answered at the row that reads so (the cursor's keys, A), as the lift's floor is.
    Ferry(&'static str, &'static str, &'static str),
    /// Reach a map, or a person on it (0.19.0: the Pokemon Mansion's doors, BLAINE's quiz): `Unlock(maps, marker, map, who)` walks as `Go`
    /// does; where no way is left, the nearest sign on one of `maps` whose script holds `marker` that can be reached (not the one read
    /// last) is read, as a player presses the switch or the machine that turns the doors; then the way is asked for again. A sign whose
    /// read changed no cell of `maps` is not read again in the act (BLAINE's two machines of a quiz already answered). Done when
    /// the map is reached (`who` None), or when there is a way to stand beside the person of that script on it.
    Unlock(&'static [&'static str], &'static str, &'static str, Option<&'static str>),
    /// Push the boulders of the map into its holes (0.19.0, the Seafoam Islands): the player walks to the map, then, boulder by boulder, to
    /// the cell behind it and into it, by the shortest way (story_smoke_boulders.rs), until no boulder is left that a hole takes. Where no
    /// push is found from where he stands, he walks to a cell beside a boulder from which one is, through other maps if need be.
    Push(&'static str),
    /// Push the boulders of the map aside until the way to the cell is open (S03, Mt. Ember: MtEmber_Exterior's boulders shut the summit
    /// path's door from the way in from Kindle Road, MtEmber_Summit's shut MOLTRES from its door): the player walks to the map, then follows
    /// `story_smoke_boulders::clear`, planned again every frame from the room as it stands; done when `route` reaches the cell.
    Clear(&'static str, (i32, i32)),
    /// Birth Island's triangle of stones (P13), touched until DEOXYS wakes: from the cell `story_smoke_after::triangle_plan` gives for the
    /// stage the game's own VAR_DEOXYS_INTERACTION_NUM says, facing the stones, A; the next touch once the touch's script has ended. A touch
    /// that leaves the stage as it was, or one that sends the puzzle back (FireRed's step caps), stops the leg, named.
    Triangle,
    /// CUT on the Dotted Hole's door (P04, Ruin Valley): walk to the cell (the door is the cell above it), face north, and use CUT from the party card as
    /// a player does: START, POKEMON, the card of a Pokemon that knows CUT, its HM button, CUT. Done when the door's flag is set (the scene played) and
    /// every menu is shut. No tree stands there, so `way_opener` (which knows the Cut trees) never opens it.
    CutDoor(&'static str, (i32, i32)),
    /// ROCK SMASH on the breakable rock standing at the cell of the map: walk to a cell beside it, face it and press A, as a player does with the HM6 and the
    /// badge held (Modern: the Pokemon that knows the move, else the one lent, does it at once, no question). Done when the rock no longer stands.
    /// No beat knew rocks before: `way_opener` knows the Cut trees and the item balls only.
    Smash(&'static str, (i32, i32)),
    /// WATERFALL on the map: surfing, to the water at the foot of the nearest waterfall (`waterfall_feet`), face north and press A; done when the game has said
    /// the move was used and the climb is over (the controls free).
    Waterfall(&'static str),
    /// The Icefall Cave's thin ice (P03, replacing the Grant of HM07): walk to the thin-ice cell of the map, step off it and onto it again, as the cave's own
    /// callback wants (the first step cracks it, the second breaks it and the player falls, `specials_rest::ice_step`). Done when the player is on the floor below
    /// (the map is the third name, the floor below). From there `Go` walks the B1F's sliding ice (route.rs `spin`) to the ladder.
    ThinIce(&'static str, (i32, i32), &'static str),
    /// FLY to a town the player has stood in (owner D-1156): START, the TOWN MAP entry (Modern: the map opens as a FLY map where the technique is on and FireRed allows
    /// FLY here), the cursor to the town's section on the map, A. The flyer is the game's own pick (a team Pokemon that knows FLY, else the lent PIDGEOT). Where the game
    /// would not let the player fly (no HM02 or badge, a cave, an unvisited town) the act is the `Go` it replaced. Done when the player stands on the map the town's fly
    /// spot is on (`town_map::fly_destination`). The map is the town's map id.
    Fly(&'static str),
}

/// Steps a Sprint takes before it is done.
pub(super) const SPRINT_STEPS: usize = 8;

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
    /// A level named (0.16.0 R-12): for a stretch whose hardest foe is not a trainer the way passes (a SNORLAX asleep on the road).
    Level(u8),
}

/// What the smoke looks at to know a beat is reached.
pub(super) struct Seen<'a> {
    pub s: &'a Simulation,
    pub session: &'a persistence::Session,
    pub field: &'a field_screen::Field,
    pub battles_in_lab: u32,
    pub battles_on_route22: u32,
    /// Every line the game has said so far, lower case, a line break a space (a beat known from what the game said).
    pub said: &'a [String],
    /// The map of every trainer battle so far, in order (not the wild ones).
    pub fought: &'a [String],
    /// The TOWN MAP has been open and pictured (Act::TownMap).
    pub town_map_seen: bool,
    /// The ticks each step of the last Sprint took (16 on foot, 8 running).
    pub sprint: &'a [u8],
}

pub(super) struct Beat {
    pub name: &'static str,
    pub reached: fn(&Seen) -> bool,
    pub acts: &'static [Act],
}

/// FireRed's order (BL-2872-opening-to-the-pokedex.md; S-3, S-4, S-8).
/// VAR_MAP_SCENE_ROUTE22 (vars.h 136): 1 once the POKeDEX is given (the early rival waits), 2 after his battle is won
/// (Route22_EventScript_EarlyRival sets it only after the fight), 3 after GIOVANNI (the second fight).
const VAR_MAP_SCENE_ROUTE22: u16 = 0x4054;
const BEATS: &[Beat] = &[
    Beat { name: "Oak's welcome names you and your rival", reached: |w| w.session.state.player_name.is_some(), acts: &[] },
    Beat { name: "Downstairs at home", reached: |w| w.s.game.map == "home", acts: &[Act::Go("home", None)] },
    Beat { name: "Out into Pallet Town", reached: |w| w.s.game.map == "pallet", acts: &[Act::Go("pallet", None)] },
    Beat { name: "Oak stops you at the grass and walks you to his lab", reached: |w| w.s.game.map == "lab", acts: &[Act::Go("route1", None)] },
    Beat { name: "You choose your first Pokémon", reached: |w| !w.session.state.party.is_empty(), acts: &[Act::Talk("lab", "BulbasaurBall")] },
    // The one battle beat that IS reached when the battle starts: the lab fight is trainerbattle_earlyrival with RIVAL_BATTLE_TUTORIAL (3, which holds
    // RIVAL_BATTLE_HEAL_AFTER, battle.h 72-73; PalletTown_ProfessorOaksLab scripts.inc 333, 386, 442), so a loss heals the party and FireRed's story
    // goes on with no whiteout and no rematch.
    Beat { name: "Your rival's first battle", reached: |w| w.battles_in_lab > 0, acts: &[Act::Go("pallet", None)] },
    Beat { name: "Route 1 to Viridian City", reached: |w| w.s.game.map == "viridian", acts: &[Act::Go("viridian", None)] },
    Beat { name: "OAK's PARCEL at Viridian's mart", reached: |w| has_item(w.session, "ITEM_OAKS_PARCEL") || pokedex(w.session), acts: &[Act::Go("viridian_mart", None)] },
    Beat { name: "Oak's POKéDEX", reached: |w| pokedex(w.session), acts: &[Act::Talk("lab", "ProfOak")] },
    // 0.16.0 (LEFT-OUT row 56): the POKéDEX sets the scene in the rival's house: DAISY gives the TOWN MAP, which opens from the BAG.
    Beat { name: "DAISY's TOWN MAP", reached: |w| has_item(w.session, "ITEM_TOWN_MAP"), acts: &[Act::Talk("rival_home", "Daisy")] },
    Beat { name: "The TOWN MAP opened from the BAG", reached: |w| w.town_map_seen, acts: &[Act::TownMap] },
    // Route 22's early rival (VAR_MAP_SCENE_ROUTE22 1, set with the POKéDEX): his trigger tiles at the route's east end. A player trains first
    // (the rival's highest Pokemon, as for the other rivals), and the beat is the fight WON: Route22_EventScript_EarlyRival sets the scene
    // variable to 2 only after the battle (trainerbattle_earlyrival with flags 0 whites out on a loss and the rival comes again).
    Beat { name: "Route 22's rival", reached: |w| matches!(w.session.state.events.var_get(VAR_MAP_SCENE_ROUTE22), Ok(v) if v >= 2),
        acts: &[Act::Buy("viridian_mart"), Act::Heal("viridian_center"), Act::Train("route1", Goal::Leader("TRAINER_RIVAL_ROUTE22_EARLY_CHARMANDER"), "viridian_center"), Act::Heal("viridian_center"), Act::Go("route22", Some((33, 5)))] },
    // The old man stands aside once the POKéDEX is yours: the road north (Route 2) is open.
    Beat { name: "The old man lets you pass", reached: |w| w.s.game.map == "route2", acts: &[Act::Go("route2", None)] },
    // A player trains before the forest and before Brock, and heals first: so does the smoke, by ONE rule (G-2, Goal).
    Beat {
        name: "Viridian Forest to Pewter City",
        reached: |w| w.s.game.map == "pewter",
        acts: &[Act::Buy("viridian_mart"), Act::Heal("viridian_center"), Act::Train("route2", Goal::Way("pewter"), "viridian_center"), Act::Heal("viridian_center"), Act::Go("pewter", None)],
    },
    Beat {
        name: "Brock's BOULDERBADGE",
        reached: |w| w.session.state.events.flag_get(super::trainer_card::FIRST_BADGE_FLAG),
        acts: &[Act::Buy("pewter_mart"), Act::Heal("pewter_center"), Act::Train("viridian_forest", Goal::Leader("TRAINER_LEADER_BROCK"), "pewter_center"), Act::Heal("pewter_center"), Act::Talk("pewter_gym", "Brock")],
    },
    // 0.12.0 G-1: on from Pewter City to Cerulean City, as a player goes: Route 3 (every trainer that sees the player
    // is fought), the Center at Mt. Moon's door, the cave by its ladders, the fossil, Route 4 down to Cerulean City.
    Beat {
        name: "Route 3's trainers, on to Route 4",
        reached: |w| w.s.game.map == "route4",
        acts: &[Act::Buy("pewter_mart"), Act::Heal("pewter_center"), Act::Train("route3", Goal::Way("route4"), "pewter_center"), Act::Heal("pewter_center"), Act::Go("route4", None)],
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
    // 0.16.0 (LEFT-OUT row 57): both fossils are on the floor to be taken; only the picture runs' flags hide them.
    Beat {
        name: "Both fossils lie on Mt. Moon's floor",
        reached: |w| {
            let there = |s: &str| w.field.actors.map == "mt_moon_b2f" && w.field.actors.actors.iter().any(|a| a.object.script.ends_with(s) && a.present);
            w.s.game.map == "mt_moon_b2f" && there("DomeFossil") && there("HelixFossil")
        },
        acts: &[],
    },
    // MIGUEL fights where the fossils lie and lets the player take one first: the YES / NO is answered YES.
    // The fossil is taken on its own floor: a leg that resumes in this beat from a state saved on another floor (BUG-74870235: K03 round 2 stood on
    // mt_moon_1f with act Take, which looks only on the map the player is on) first walks to that floor (Go is done at once when the player is there).
    Beat {
        name: "A fossil from Mt. Moon",
        reached: |w| has_item(w.session, "ITEM_DOME_FOSSIL") || has_item(w.session, "ITEM_HELIX_FOSSIL"),
        acts: &[Act::Answer(true), Act::Go("mt_moon_b2f", None), Act::Take("DomeFossil")],
    },
    Beat { name: "Out of Mt. Moon onto Route 4", reached: |w| w.s.game.map == "route4", acts: &[Act::Go("cerulean", None)] },
    Beat { name: "Cerulean City", reached: |w| w.s.game.map == "cerulean", acts: &[Act::Go("cerulean", None)] },
];

/// RUNNING SHOES by preset (0.17.0), the proof's beats (FR3D_STORY_SHOES=modern | firered): every one is known from how the player moves with B held
/// and from what the game says, never from a flag written by the smoke.
const SHOES_MODERN: &[Beat] = &[Beat {
    name: "Modern: B runs from the first steps, no aide",
    reached: |w| w.sprint.len() >= SPRINT_STEPS && w.sprint.iter().all(|t| *t == 8) && w.s.game.running_shoes && w.session.state.has_running_shoes(),
    acts: &[Act::Sprint("route1", None)],
}];
const SHOES_FIRERED: &[Beat] = &[
    Beat {
        name: "FireRed original: B held does not run before the aide",
        reached: |w| w.sprint.len() >= SPRINT_STEPS && w.sprint.iter().all(|t| *t == 16) && !w.s.game.running_shoes && !w.session.state.has_running_shoes(),
        acts: &[Act::Sprint("pewter", Some((28, 19)))],
    },
    Beat {
        name: "FireRed original: the aide gives the RUNNING SHOES",
        reached: |w| w.session.state.has_running_shoes() && w.s.game.running_shoes && w.said.iter().any(|l| l.contains("running shoes")),
        acts: &[Act::Go("route3", None)],
    },
    Beat {
        name: "FireRed original: B runs after the aide",
        reached: |w| w.sprint.len() >= SPRINT_STEPS && w.sprint.iter().all(|t| *t == 8) && w.s.game.running_shoes,
        acts: &[Act::Sprint("pewter", Some((28, 19)))], // back west from where the aide left him (Route 3)
    },
];

/// The beats a run plays, in order: the whole story to the CASCADEBADGE, the first half only (FR3D_STORY_HALF=first, which
/// ends at Cerulean City and leaves its saved state), or the second half alone (FR3D_STORY_FROM names that saved state).
const FIRST_HALF_ENDS: &str = "Cerulean City";

/// The whole chain of the story's beats, in FireRed's order (the files in the order a run plays them): the one list the play test's
/// route (playtest-route.json, story_route.rs) is checked against and a run takes its beats from.
pub(super) fn chain() -> Vec<&'static Beat> {
    BEATS
        .iter()
        .chain(story_smoke_cascade::BEATS.iter())
        .chain(story_smoke_thunder::BEATS.iter())
        .chain(story_smoke_flute::BEATS.iter())
        .chain(story_smoke_soul::BEATS.iter())
        .chain(story_smoke_marsh::BEATS.iter())
        .chain(story_smoke_volcano::BEATS.iter())
        .chain(story_smoke_sevii::BEATS.iter())
        .chain(story_smoke_league::BEATS.iter())
        .chain(story_smoke_rainbow::BEATS.iter())
        .chain(story_smoke_after::BEATS.iter())
        .collect()
}

/// A fault the run found (0.18.0, the play test's watcher): its kind, the signature that makes the same fault of two runs one record, the words
/// of it, and whether the picture (story-stopped.png) is asked for already. `story_watch::watch` writes the record.
pub(super) struct Fault {
    pub kind: &'static str,
    pub signature: String,
    pub text: String,
    pub picture: bool,
}


/// A beat not reached in this many frames stops the run (four minutes at the runner's 240 frames a second).
const BEAT_FRAMES: u32 = 240 * 240;
/// The same in wall time (audit 12-16): at 2 to 16 frames a second the frames' four minutes outlasted the leg's clock.
const BEAT_SECONDS: f64 = 240.0;

/// The most frames one beat may last however much its battle moves: four times the plain budget (BUG-661f99be: a 30-turn League fight with
/// Pokémon fainting and HP moving took 56,000 frames and was stopped as "no progress" with its last Pokémon at a third). One thing, one number.
const BEAT_CEILING_FRAMES: u32 = 4 * BEAT_FRAMES;

/// What a battle shows of moving on: the turn, both HPs, the foe's name, the player's fainted count and the log's length and last line.
#[derive(Clone, PartialEq, Debug)]
struct BattlePulse {
    turn: u32,
    hp: [u32; 2],
    foe: String,
    down: usize,
    lines: usize,
    last: Option<String>,
}

/// Whether the battle moved since the last frame's pulse (the first pulse of a battle counts as moved).
fn pulse_moved(prev: &mut Option<BattlePulse>, now: Option<BattlePulse>) -> bool {
    let moved = now.is_some() && *prev != now;
    *prev = now;
    moved
}

/// Which clock stopped the beat: the plain budget (nothing changed for that long) or the ceiling (the whole beat, battle moving or not).
fn beat_stop(frames_still: u32, seconds: f64, frames_in_beat: u32) -> Option<&'static str> {
    if frames_in_beat > BEAT_CEILING_FRAMES {
        Some("the ceiling (the whole beat, its battle moving or not)")
    } else if beat_timed_out(frames_still, seconds) {
        Some("no change for the plain budget")
    } else {
        None
    }
}

/// Whether the run has no beat left to play (a resume after the leg's last beat, or every beat reached).
fn no_beat_left(beat: usize, beats: usize) -> bool {
    beat >= beats
}

/// Whether a beat with no progress for `frames` frames over `seconds` of wall time stops the run.
fn beat_timed_out(frames: u32, seconds: f64) -> bool {
    frames > BEAT_FRAMES || (frames > 1 && seconds >= BEAT_SECONDS)
}

/// "No way to the goal and no sign to read" said this many times in one act stops the run at once (audit 12-16): nothing the walker
/// does next changes it, and the run stood to the clock.
const NO_SIGN_REPEATS: u32 = 2;
/// The story's moments the smoke pictures (the README's set, 0.10.0), and the frames each must have stood on screen
/// first (the run is at 240 a second): a welcome page shows 12 frames between presses; the choosing panel slides in
/// over a quarter of a second (mon_pic::SLIDE_SECONDS); a trainer's "!" shows while it turns.
const MOMENTS: [&str; 6] = ["story-welcome-nidoran", "story-naming", "story-choosing", "story-trainer-sees", "story-oak-at-table", "story-nickname-entry"];
const MOMENT_FRAMES: [u32; 6] = [10, 6, 100, 30, 90, 20];

fn pokedex(session: &persistence::Session) -> bool {
    session.state.events.flag_get(super::pokedex_screen::POKEDEX_FLAG)
}

/// Whether a Pokémon of the team knows the move (MOVE_CUT).
pub(super) fn knows_move(session: &persistence::Session, name: &str) -> bool {
    let Some(&id) = session.data.ids.get(name) else { return false };
    session.state.party.iter().any(|m| m.moves.contains(&id))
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

/// Whether the trainer of this key has been BEATEN (FireRed sets 0x500 + its number only when the player wins its battle). A battle beat is
/// reached by this, never by the battle having started: a lost battle (a whiteout) is no beat.
pub(super) fn won(session: &persistence::Session, key: &str) -> bool {
    session.data.trainers.iter().find(|(_, t)| t.key == key).and_then(|(n, _)| n.parse::<u16>().ok()).is_some_and(|n| beaten(session, n))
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
        Goal::Level(level) => Ok((level, format!("training rule: the lead trains to level {level}"))),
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
    /// The frames in which nothing was loading: `frames` counts these only (smoke_clock.rs, D-946).
    clock: super::smoke_clock::Frames,
    frames: u32,
    /// The beat being played, the act in it, and frames spent on each.
    beat: usize,
    act: usize,
    beat_t: u32,
    /// Frames in this beat, whatever moved (the ceiling's clock: reset only when a beat is reached) and the last frame's battle pulse.
    beat_total: u32,
    pulse: Option<BattlePulse>,
    /// When `beat_t` last started from 0 (wall time): `beat_timed_out`'s seconds.
    beat_since: Option<std::time::Instant>,
    /// "No way and no sign to read" said in this act (NO_SIGN_REPEATS).
    no_sign: u32,
    act_t: u32,
    /// Where a `Go` found no way: (map, cell, act_t of the first search, act_t of the last). From the same cell the search is not run again for
    /// 240 frames: it covers the whole world, and run on every frame for a player who has nowhere to go it made the run crawl at about two frames
    /// a second, so the watcher's 7200 frames of nothing took longer than the leg's whole clock (0.18.0 play test, found by the stuck proof).
    no_way: Option<(String, Cell, u32, u32)>,
    /// What the way-opener picked at the last no-way search (way_opener: the map and the script of the Cut tree or item ball that shuts the
    /// way). It is walked to on every frame of the 240-frame wait (no_way_wait), not on the search frames alone.
    opening: Option<(String, String)>,
    /// Turned back by the game (a gate's guard before the drink, the Cycling Road's gate without the bicycle on): a script ran since the last
    /// frame the player was free (`script_ran`), where he stood then (`free_at`), and how often a step onto a cell ended where it began with
    /// a script in between (`bounces`: map, cell, times). At TURNED_BACK times the cell is shut for the walk (route::shut) until the next beat.
    script_ran: bool,
    free_at: Option<At>,
    bounces: Vec<(String, Cell, u8)>,
    /// Weak where no way leads to the Center (the Hideout's B4F beyond the lift, K08): the map and the frame the search is made again at.
    /// Until then the act goes on as it is; a weak player with no way back fights on (and a lost battle wakes him at the Center).
    cut_off: Option<(String, u32)>,
    /// A trainer battle lost in a beat that has no Train act (KOGA's, GIOVANNI's, the League's rooms): the training the lead goes back to
    /// first, at the last training place the story named before this beat, two levels past his own; then the beat's act is played again.
    retrain: Option<Act>,
    /// This frame's act is the League walked again after a loss in it (story_smoke_league::league_detour), not the beat's own: its end
    /// does not move the beat on to its next act.
    detour: bool,
    /// For Talk: the cell to stand on and the way to face, once chosen.
    talk_spot: Option<(Cell, Cell)>,
    /// For Spar: the trainer chosen (beat, act, script), the nearest one a talk spot of which is reached; looked for again every 120 frames.
    spar_pick: Option<(usize, usize, String)>,
    /// For Meet: the act_t its A was pressed at, until the script it starts has run (meet_step).
    met: Option<u32>,
    /// The row a list the game asks for is answered with (Act::Floor), by the cursor's keys.
    pick: Option<&'static str>,
    /// How many times a list was turned to more rows (MORE_ROWS) for the row `pick` names.
    turns: u8,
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
    /// Trainer battles the player lost in the beat in hand (a whiteout): each puts the beat back at its training stop, two levels past the lead's.
    losses: u8,
    /// Act::Triangle: the plan of the eleven touches, the touches done last seen, and the stage a touch was asked at (and whether its script
    /// has begun).
    triangle: Option<Vec<(Cell, Cell)>>,
    triangle_num: u16,
    triangle_asked: Option<(u16, bool)>,
    lost: bool,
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
    /// Every line said (lower case, one line), the last of them as it was said, and the map of every trainer battle (0.13.0 T-1).
    said: Vec<String>,
    last_said: String,
    fought: Vec<String>,
    /// The trash cans read so far (Act::Cans) and where the keys for CUT's teaching (Act::Teach) stand.
    cans: Cans,
    teach: Teach,
    /// D-1029: the MAX REPEL being used through the bag.
    repel: RepelUse,
    /// The run has been to a Mart (Act::Buy): the first one passed is the only one shopped at.
    shopped: bool,
    /// The BAG refused an item the walker picked in this battle (`battle_heals` should have left it out): not opened again until the battle is over.
    bag_refused: bool,
    /// The TOWN MAP: frames it has stood open, and whether its picture is taken.
    tm_frames: u32,
    tm_shot: bool,
    /// The beat (its index) whose still is already taken: the still is taken the first frame the beat's own condition holds and the box shows the whole line.
    still_beat: Option<usize>,
    /// The beat whose condition holds on a lit screen and whose still is not taken yet: `drive` (PreUpdate) says it, `take_still` (after the
    /// box's own update) takes it once the box shows the whole line, so the check reads the state the picture is of.
    still_due: Option<usize>,
    /// What each beat's picture was asked for on: the beat, the map and the screen the game said were up at that frame (`picture_states` of the result).
    still_states: Vec<StillState>,
    /// The ways between two maps (a door, stairs, a ladder, a hole, a warp pad) the leg has gone through and their pictures (way-NNN-*.png, which
    /// the play-test's look sheet ways.jpg collects).
    ways: WayPictures,
    /// Act::Sprint: the ticks each step took, and the cell of the step last counted.
    sprint: Vec<u8>,
    sprint_from: Option<Cell>,
    /// Act::Lift: the floor (a map) the open floor list is to be moved to.
    lift_to: Option<&'static str>,
    /// Act::Unlock: the statue being walked to, and the one read last (its map and cell).
    statue: Option<(String, Cell)>,
    /// How many lines of the battle's own log are in `said` already (the foe's Mega Evolution is known from its line, 0.19.0).
    battle_said: usize,
    /// The battle's count of new logs (`log_starts`) when `battle_said` was counted: a new log is read from its first line.
    battle_starts: u32,
    last_statue: Option<(String, Cell)>,
    /// Act::Unlock: the signs whose read changed no cell of the act's maps, not read again in the act (CinnabarIsland_Gym_EventScript_
    /// DoorAlreadyOpen: the second machine of a quiz answered says "Go on through!" and opens nothing), and the maps' cells (`cells_hash`)
    /// as they were when the last sign was read, to tell.
    spent: Vec<(String, Cell)>,
    read_cells: Option<u64>,
    /// Act::Unlock: the world the walk plans on, its act maps as the game would load them (`UnlockWorld`); made once an act.
    unlock_world: Option<UnlockWorld>,
    /// Act::Push: the cell of the map to walk to when no push is found from where the player stands (story_smoke_boulders::spot).
    push_to: Option<Cell>,
    /// Where this run's first beat stands in the whole chain (None for the RUNNING SHOES proofs, whose beats are their own).
    chain_start: Option<usize>,
    /// The fault the run found and has not written yet, and whether one was found (the result is never a pass then).
    fault: Option<Fault>,
    faulted: bool,
}

#[derive(Default)]
struct Cans {
    /// The can the first lock was found under, and the cans read since the last start (a miss, or the first found).
    first: Option<usize>,
    tried: Vec<usize>,
    /// The can just read, and how many lines had been said when it was.
    pending: Option<usize>,
    mark: usize,
    /// Frames waited for the can's line (the script starts a frame after A, so a reading taken at once sees nothing yet).
    wait: u32,
    done: bool,
}

#[derive(Default)]
pub(super) struct RepelUse {
    /// The bag is being worked for a REPEL (until its menus are shut again).
    going: bool,
}

#[derive(Default)]
struct Teach {
    wait: u32,
    /// The last line the party card said (a note is said once).
    note: String,
    /// No TM CASE in the KEY ITEMS pocket was said once.
    no_case: bool,
    /// No party card marked ABLE was said once.
    no_able: bool,
}

impl StorySmoke {
    pub fn new(enabled: bool, result: PathBuf, saves: PathBuf) -> Self {
        // FR3D_STORY_FROM names the state a second-half run starts from; FR3D_STORY_HALF=first ends the run at Cerulean City.
        let from = std::env::var_os("FR3D_STORY_FROM").map(PathBuf::from);
        let first_only = std::env::var("FR3D_STORY_HALF").is_ok_and(|v| v == "first");
        let second_only = std::env::var("FR3D_STORY_HALF").is_ok_and(|v| v == "second");
        let mut beats = chain();
        let mut chain_start = Some(0);
        let mut bad_after: Option<String> = None;
        if first_only {
            beats.truncate(BEATS.len());
        } else if second_only {
            beats.truncate(BEATS.len() + story_smoke_cascade::BEATS.len());
        }
        // FR3D_STORY_STOP_AFTER names a beat the run ends after (a check of one stretch: the TOWN MAP from a new game).
        if let Some(stop) = std::env::var("FR3D_STORY_STOP_AFTER").ok().and_then(|n| beats.iter().position(|b| b.name == n)) {
            beats.truncate(stop + 1);
        }
        // FR3D_STORY_SHOES: the RUNNING SHOES proof (0.17.0). `modern` is a NEW GAME to Pallet Town and B held; `firered` is LOAD GAME on a
        // saved game of the FireRed original preset in Pewter City (FR3D_STORY_FROM), B held, the aide, B held (the saved game is after BROCK's win, with the aide waiting at the east of the city).
        let shoes = std::env::var("FR3D_STORY_SHOES").ok();
        if shoes.as_deref() == Some("modern") {
            beats = BEATS.iter().take(3).chain(SHOES_MODERN.iter()).collect();
            chain_start = None;
        } else if shoes.as_deref() == Some("firered") {
            beats = SHOES_FIRERED.iter().collect();
            chain_start = None;
        } else if from.is_some() {
            // A run from a saved state plays the beats after the one the state was saved at (FR3D_STORY_AFTER names it; the
            // default is the first half's end, Cerulean City).
            let after = std::env::var("FR3D_STORY_AFTER").unwrap_or_else(|_| FIRST_HALF_ENDS.to_string());
            // A name that is no beat of the chain ends the run at its start (a run from beat 0 would play the story over a state far
            // on): the words say the run could not be made, so the runner files no bug for it.
            match beats.iter().position(|b| b.name == after) {
                Some(i) => {
                    beats.drain(..=i);
                    chain_start = Some(i + 1);
                }
                None => bad_after = Some(format!("FR3D_STORY_AFTER names no beat of the chain ({after:?}): the run could not be read")),
            }
        }
        // A leg the clock cut part-way through a beat plays on at the act it was cut in (FR3D_STORY_ACT, the `act` of its story-progress.json): a cut
        // mid-Train does not walk the Heal trip again. Only a run from a saved state has an act to resume.
        let mut act = 0;
        if let (Some(_), Ok(raw)) = (&from, std::env::var("FR3D_STORY_ACT")) {
            match resume_act(&raw, beats.first().map_or(0, |b| b.acts.len())) {
                Ok(a) => act = a,
                Err(e) => bad_after = Some(e),
            }
        }
        // ... and with the level its Train act trained to (FR3D_STORY_TRAIN_TO): a cut after a lost battle does not send the lead to the same
        // fight at the level that lost.
        let (mut goal_level, mut retrain) = (None, None);
        if let (Some(_), Ok(raw)) = (&from, std::env::var("FR3D_STORY_TRAIN_TO")) {
            match resume_training(beats.first().copied(), act, &raw) {
                Ok((g, r)) => (goal_level, retrain) = (g, r),
                Err(e) => bad_after = Some(e),
            }
        }
        let mut sm = Self { result: enabled.then_some(result), saves, beats, from, chain_start, act, goal_level, retrain, stopped_at: bad_after, ..default() };
        if let Some(level) = goal_level {
            sm.note(format!("training rule: the run the clock cut trained to level {level}: the lead plays on training to {level}"));
        }
        if let Some(Act::Train(map, Goal::Level(level), _)) = retrain {
            sm.note(format!("training rule: the run the clock cut trained on {map} to level {level} after a lost battle: the lead plays on training there first"));
        }
        sm
    }
    /// A fault found: the run ends (the result says it did not pass) and the watcher writes the record with the picture and the state at it.
    /// The first fault of a run is the only one.
    pub(super) fn raise(&mut self, kind: &'static str, signature: String, text: String, picture: bool) {
        if self.faulted {
            return;
        }
        self.faulted = true;
        self.stopped_at.get_or_insert_with(|| format!("{kind}: {text}"));
        self.fault = Some(Fault { kind, signature, text, picture });
        let end = self.frames + 30;
        self.finish_at = Some(self.finish_at.map_or(end, |f| f.max(end)));
    }
    /// What the watcher reads (story_watch.rs): the run has not ended, the fault to write, where the run stands.
    pub(super) fn finishing(&self) -> bool {
        self.done || self.finish_at.is_some()
    }
    pub(super) fn faulted(&self) -> bool {
        self.faulted
    }
    pub(super) fn take_fault(&mut self) -> Option<Fault> {
        self.fault.take()
    }
    pub(super) fn frames(&self) -> u32 {
        self.frames
    }
    pub(super) fn beat_name(&self) -> Option<&'static str> {
        self.beats.get(self.beat).map(|b| b.name)
    }
    /// The beat in hand's place in the whole chain (None when the run's beats are not the chain's, or all are reached).
    pub(super) fn chain_index(&self) -> Option<usize> {
        self.chain_start.filter(|_| self.beat < self.beats.len()).map(|s| s + self.beat)
    }
    pub(super) fn act_index(&self) -> usize {
        self.act
    }
    /// The level the Train act in hand trains to, once its rule is read (a retraining after a loss included); None in any other act. The runner
    /// keeps it with a cut leg and gives it back as FR3D_STORY_TRAIN_TO (`resume_training`).
    pub(super) fn train_to(&self) -> Option<u8> {
        let act = self.retrain.or_else(|| self.beats.get(self.beat).and_then(|b| b.acts.get(self.act)).copied());
        self.goal_level.filter(|_| matches!(act, Some(Act::Train(..))))
    }
    /// The act in hand as the run's own notes name it (`Go("route2", None)`), "none" when the beat has no act left.
    pub(super) fn act_text(&self) -> String {
        self.beats.get(self.beat).and_then(|b| b.acts.get(self.act)).map_or_else(|| "none".to_string(), |a| format!("{a:?}"))
    }
    pub(super) fn acts_in_beat(&self) -> usize {
        self.beats.get(self.beat).map_or(0, |b| b.acts.len())
    }
    pub(super) fn last_said(&self) -> &str {
        &self.last_said
    }
    pub(super) fn reached_count(&self) -> usize {
        self.reached.len()
    }
    pub(super) fn reached_name(&self, i: usize) -> Option<&str> {
        self.reached.get(i).and_then(|r| r["beat"].as_str())
    }
    pub(super) fn log_tail(&self, n: usize) -> Vec<String> {
        self.log.iter().rev().take(n).rev().cloned().collect()
    }
    fn note(&mut self, line: String) {
        eprintln!("[story-smoke] {line}");
        self.log.push(line);
    }
}

/// The arrow that walks the player one step `d` on the map: the keys turn with the camera in the third-person view
/// (input's `camera_direction` at the camera's angle), so the arrow is the one whose step at this angle is `d`.
/// The team is whole, as a Center's nurse leaves it (HealPlayerParty, script_pokemon_util.c 17; core.rs `heal_party`): every
/// Pokémon at its most HP (an egg's HP is not healed, so not asked), no status, and every move at its full PP with its PP UPs
/// (CalculatePPWithBonus). HP alone is not whole (K11, BUG-7395570d): "Healed at Fuchsia's Center" counted at the door with
/// MEWTWO's HP full and CONFUSION at 4 of 25 PP, no nurse was asked, and MEWTWO met KOGA with no PP left.
pub(super) fn healthy(session: &persistence::Session) -> bool {
    session.state.party.iter().all(|m| {
        (m.is_egg || m.hp == m.stats[0]) && m.status == 0 && (0..4).all(|slot| m.pp[slot] >= session.data.max_pp(m.moves[slot], m.pp_bonuses, slot))
    })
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
    session.state.party.first().is_some_and(|m| m.hp * 2 < m.stats[0] || attack_pp(m) < 10) || session.state.party.iter().any(|m| m.hp == 0 && !m.is_egg)
}

/// A row's item restores a living Pokemon's HP: it has the heal-HP bit and not the revive bit. Read from the bits, not from `item_use::kind`, which tests the status
/// bits first: FULL RESTORE (cures all and heals) is `CureAllStatus` there and was never weighed, bought or used (P10 second League); REVIVE (heal and revive bits) is
/// `HealHp` there and would be picked for a living lead.
pub(super) fn heals_living(row: &[u8]) -> bool {
    firered_native_prototype::item_use::heals_hp(row) && row.get(4).is_some_and(|b| b & 0x40 == 0)
}

/// The healing items of a battle BAG list (D-1014) as the walker weighs them: HP restored, with FireRed's price.
pub(super) fn bag_heals(session: &persistence::Session, list: &[(u16, u16)]) -> Vec<story_heal::Heal> {
    use firered_native_prototype::item_use;
    list.iter()
        .filter(|(id, _)| item_use::row(&session.data, *id).is_some_and(heals_living))
        .filter_map(|(id, _)| {
            // An item whose row has no price is not weighed (the dearest-first rule needs one): it is left out, not given a made-up price.
            let price = session.data.items.get(id)?.fields.get("price")?.as_u64()? as u32;
            Some(story_heal::Heal { id: *id, price })
        })
        .collect()
}

/// The healing items the bag holds that would do something for the Pokemon in battle now (`lead`: its HP as the battle has it): the bag's
/// own refusal ("It won't have any effect.", `item_use::would_do_nothing`) is the rule. A REVIVE is a healing item of the Mart's list, but on
/// a Pokemon that stands it does nothing; BUG-6e35eef6 (round 127, Trainer Tower 6F): the dearest was a MAX REVIVE (4000), the walker chose it
/// again and again from the BAG for a lead under half its HP, and the battle stood for 7200 frames.
pub(super) fn battle_heals(session: &persistence::Session, list: &[(u16, u16)], lead: &firered_native_prototype::core::Pokemon) -> Vec<story_heal::Heal> {
    use firered_native_prototype::item_use;
    bag_heals(session, list).into_iter().filter(|h| !item_use::would_do_nothing(&session.data, h.id, lead, 0, None)).collect()
}

/// BUG-cb685be1 (P14, round 133, 12-17): a Master Trainer's duel has no BAG ("no items at all", battle_screen `duel`); the walker pressed the BAG key
/// at every 40th frame for 7200 frames with its Bulbasaur under half (the bag never opens, so `bag_refused` was never set). No duel, no bag.
fn bag_open_to_the_walker(duel: bool) -> bool {
    !duel
}

/// The Pokemon in battle as the bag sees it: its team entry with the HP the battle has now.
fn lead_now(session: &persistence::Session, battle: &battle_screen::Screen) -> Option<firered_native_prototype::core::Pokemon> {
    let mut mon = session.state.party.get(battle.party_slot)?.clone();
    mon.hp = battle.battle.mons[0].hp;
    Some(mon)
}

/// How many healing items the bag holds.
fn held_heals(session: &persistence::Session) -> u32 {
    let list = battle_screen::battle_items(session, 0);
    bag_heals(session, &list).iter().map(|h| list.iter().find(|(id, _)| *id == h.id).map_or(0, |(_, q)| u32::from(*q))).sum()
}

/// What the bag holds of healing items, and what a Mart visit buys of them (D-1014 b): the Mart's stock is weighed as the bag's items are.
fn mart_plan(session: &persistence::Session, shop: &firered_native_prototype::shops::Shop, want: u32) -> (u32, Option<(u16, u32)>) {
    let held = held_heals(session);
    let stock: Vec<(u16, u16)> = shop.stock.iter().map(|i| (*i, 0)).collect();
    (held, story_heal::buy_plan(&bag_heals(session, &stock), session.state.money, held, want))
}

/// Slot `i` is a move DISABLE has shut off (the game says it cannot be used and asks again: a player picks another).
fn usable_not(battle: &battle_screen::Screen, i: usize) -> bool {
    let me = &battle.battle.mons[0];
    battle.battle.disabled_move[0].as_deref().is_some_and(|m| me.moves.get(i).map(String::as_str) == Some(m))
}

/// A move's power, type and effect as the battle plays it: the engine's whole data (battle_all.json, every move FireRed has: D-370), else
/// the screen's own table. That table (battle.json) is the prototype's 52 moves and has no PSYCHIC: read from it alone, MEWTWO's
/// PSYCHIC and FUTURE SIGHT had no power, so every battle was fought with CONFUSION, and with CONFUSION spent the wild MOLTRES was run
/// from (S03.2 on 0ec7f14, BUG-d33f268d: PSYCHIC at 8 PP, "Got away safely!", and MOLTRES flew away).
fn move_facts(battle: &battle_screen::Screen, id: &str) -> Option<(u32, u8, String)> {
    if let Some(m) = firered_native_prototype::engine::active().and_then(|d| d.moves.get(id)) {
        return Some((m.power, firered_native_prototype::battle::type_value(&m.kind).ok()?, m.effect.clone()));
    }
    battle.data.moves.get(id).map(|m| (u32::from(m.power), m.move_type, m.effect.clone()))
}

/// The key the walker presses while a battle's team chooser is open. A trainer's Pokemon that faints the player's opens the chooser
/// behind the line "MEWTWO fainted!" (FireRed: BattleScript_HandleFaintedMon, battle_scripts_1.s 2824-2836, goes straight to
/// openpartyscreen in a trainer battle, after the faint's line), and the chooser takes no key until that line's button is pressed (battle_screen::controls returns while
/// the director is not choosing): A first, then a row (K20.1, LANCE's DRAGONAIR: the walker pressed only rows and stood).
/// The chooser a BAG item opened ("Use on which POKEMON?") takes the Pokemon on the field, by its own row; a send-in tries the
/// rows in turn (the chooser refuses one that is down or already out). None: nothing to press this frame.
pub(super) fn chooser_key(waiting: bool, choosing: bool, item: bool, party_slot: usize, frames: u32) -> Option<KeyCode> {
    const ROWS: [KeyCode; 6] = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5, KeyCode::Digit6];
    if waiting {
        return Some(KeyCode::Space);
    }
    if !choosing {
        return None;
    }
    Some(if item { ROWS[party_slot.min(5)] } else { ROWS[(frames / 20 % 6) as usize] })
}

/// The foe's ability makes it immune to a move of this type: LEVITATE against GROUND through the engine's own grounding test (GRAVITY and SMACK
/// DOWN take it away), VOLT ABSORB (10) against ELECTRIC, WATER ABSORB (11) against WATER, FLASH FIRE (18) against FIRE by ability number. The
/// type chart alone says "hits" for them, and the walker spent twenty turns of EARTHQUAKE on a LEVITATE Gengar (BUG-661f99be).
fn ability_immune(battle: &battle_screen::Screen, move_type: u8) -> bool {
    let foe = &battle.battle.mons[1];
    let kind = |n: &str| firered_native_prototype::battle::type_value(n).ok();
    (Some(move_type) == kind("TYPE_GROUND") && foe.ability == 26 && !firered_native_prototype::engine::arena_trap_catches(&battle.battle, 1))
        || (Some(move_type) == kind("TYPE_ELECTRIC") && foe.ability == 10)
        || (Some(move_type) == kind("TYPE_WATER") && foe.ability == 11)
        || (Some(move_type) == kind("TYPE_FIRE") && foe.ability == 18)
}

/// The move a player would choose: the usable one with the most power times STAB times FireRed's type chart against
/// the foe (battle::type_matchup), the first on a tie; the first move when none has power. A move that strikes two turns
/// later (EFFECT_FUTURE_SIGHT: FUTURE SIGHT, DOOM DESIRE) and fails while one is on its way is the last damaging one chosen.
pub(super) fn best_move(battle: &battle_screen::Screen) -> KeyCode {
    let (me, foe) = (&battle.battle.mons[0], &battle.battle.mons[1]);
    // FireRed's type chart for slot `i`'s move against the foe's types (10 is x1 per type, so 100 is neutral); 0: "It doesn't affect".
    let affects = |i: usize| -> bool {
        me.moves.get(i).and_then(|id| move_facts(battle, id)).map_or(true, |(power, move_type, _)| {
            power == 0 || {
                let second = if foe.types[1] != foe.types[0] { firered_native_prototype::battle::type_matchup(move_type, foe.types[1]) } else { 10 };
                firered_native_prototype::battle::type_matchup(move_type, foe.types[0]) * second > 0
            }
        })
    };
    let score = |i: usize| -> u32 {
        let Some((power, move_type, effect)) = me.moves.get(i).and_then(|id| move_facts(battle, id)) else { return 0 };
        if me.pp.get(i).copied().unwrap_or(0) == 0 || usable_not(battle, i) || power == 0 {
            return 0;
        }
        let second = if foe.types[1] != foe.types[0] { firered_native_prototype::battle::type_matchup(move_type, foe.types[1]) } else { 10 };
        let matchup = firered_native_prototype::battle::type_matchup(move_type, foe.types[0]) * second;
        // "It doesn't affect" the foe (K20.2: PSYCHIC and FUTURE SIGHT on LANCE's Mega GYARADOS, Water/Dark): never chosen while another move hits.
        if matchup == 0 || ability_immune(battle, move_type) {
            return 0;
        }
        if effect == "EFFECT_FUTURE_SIGHT" {
            return 1;
        }
        let stab = if me.types.contains(&move_type) { 15 } else { 10 };
        power * stab * matchup
    };
    let slots = 0..me.moves.len().min(4);
    let best = slots.clone().max_by_key(|&i| (score(i), std::cmp::Reverse(i))).unwrap_or(0);
    if score(best) == 0 {
        // No damaging move that affects the foe has PP left: a player runs from a wild battle (5: RUN); in a trainer's, the first move
        // with PP left that is not one the foe is immune to (a move without power affects it as its effect does), else the first with PP
        // left, else 1 (with none left the battle has the Pokémon STRUGGLE).
        if battle.battle.is_wild {
            return KeyCode::Digit5;
        }
        let left = |i: &usize| me.pp.get(*i).copied().unwrap_or(0) > 0 && !usable_not(battle, *i);
        let first = slots.clone().filter(left).find(|&i| affects(i)).or_else(|| slots.clone().find(left)).unwrap_or(0);
        return [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4][first];
    }
    [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4][best]
}

/// One step toward talking to the person on `map` whose script ends `script`: walk to a cell beside them, or across
/// a counter from them (MB_COUNTER: FireRed's nurses and clerks are talked to across it), face them and press A.
/// True on the frame A is pressed.
#[allow(clippy::too_many_arguments)]
fn talk(sm: &mut StorySmoke, s: &Simulation, at: &At, map: &str, script: &str, keys: &mut ButtonInput<KeyCode>, p: &super::Preferences) -> bool {
    talk_who(sm, s, at, map, Who::Listed(script), keys, p)
}

/// Who a walk-up is to (0.13.0 T-1): a person by their script as the map lists them, a person as they stand now, or a sign (a machine,
/// a trash can) by its script.
#[derive(Clone, Copy)]
enum Who<'a> {
    Listed(&'a str),
    /// Of the people the map lists with a script ending so, the one whose talk spot the walk reaches in the fewest steps (`first_reached`):
    /// what the way-opener walks to, as a player goes to the tree in front of him. K10 on a79354b19b (12-14, BUG-8967bb0f again): out of
    /// ERIKA's gym into its yard, shut by the Cut tree at (40, 35) (CeladonCity/map.json: CUT_TREE at (52, 22), listed first, and (40, 35)),
    /// the walk went for the first listed, at the city's east edge, found no spot of it to walk to and stood at the gym's door, (11, 31),
    /// until the watcher's 7200 frames ran out.
    Reachable(&'a str),
    Now(&'a field_screen::Field, &'a str),
    Sign(&'a str),
    /// A sign by its script at one cell (the Mansion's statues share one script).
    SignAt(&'a str, Cell),
    /// The person of the map with a script ending so who stands at the cell (a breakable rock among its like).
    At(&'a str, Cell),
}

impl Who<'_> {
    fn label(&self) -> &str {
        match self {
            Who::Listed(l) | Who::Reachable(l) | Who::Now(_, l) | Who::Sign(l) | Who::SignAt(l, _) | Who::At(l, _) => *l,
        }
    }
}

/// The cell of the person with a script ending so who stands on the map the player is on now (their hide flag clear), the nearer of
/// two; where they have walked to, not where the map lists them.
fn person_now(field: &field_screen::Field, map: &str, script: &str, from: Cell) -> Option<Cell> {
    if field.actors.map != map {
        return None;
    }
    field.actors.actors.iter().filter(|a| a.present && a.object.script.ends_with(script)).map(|a| a.at).min_by_key(|c| (c.0 - from.0).abs() + (c.1 - from.1).abs())
}

/// Whether a talk spot (`talk_who`: the cell and the way faced there) is one this person is talked to from: beside them, or across a
/// counter (two cells off). A spot kept for another person is not. K09 on 549df225 (12-14, BUG-f8cc5a8b): VENUSAUR cut Celadon's tree
/// at (52, 22) from (51, 22); the gym was still shut and the walker turned to the tree at (40, 35) (CeladonCity/map.json: CUT_TREE at
/// (52, 22) and (40, 35), the gym's door at (11, 30)), but kept (51, 22) facing east, pressed A at the empty cell and stood there until
/// the watcher's 7200 frames ran out: standing, it got one frame in 240 (the Go act's no-way wait) and the spot was found again only
/// on a frame of the 120-frame refresh.
fn spot_faces(spot: (Cell, Cell), person: Cell) -> bool {
    let (at, face) = spot;
    at.offset(face) == person || at.offset(Cell(2 * face.0, 2 * face.1)) == person
}

/// The cells a person is talked to from and the way faced there: beside them, or across a counter (two cells off); only from the side
/// FireRed gives (`only_face`) when it gives one.
fn talk_spots(m: &firered_native_prototype::Map, person: Cell, only_face: Option<Cell>) -> Vec<(Cell, Cell)> {
    [Cell(0, 1), Cell(0, -1), Cell(-1, 0), Cell(1, 0)]
        .into_iter()
        .flat_map(|d| {
            let face = Cell(-d.0, -d.1);
            let counter = m.behavior(person.offset(d)) == firered_native_prototype::MB_COUNTER;
            std::iter::once((person.offset(d), face)).chain(counter.then_some((person.offset(Cell(2 * d.0, 2 * d.1)), face)))
        })
        .filter(|(_, face)| only_face.is_none_or(|f| f == *face))
        .collect()
}

/// The cell of a sign named `script` that an Act::Read reads (`Who::Sign`). A sign of several cells, such as one of Silph Co.'s CARD KEY doors
/// (four bg_events, read from either side), is read at the cell beside the kept spot (`kept`); else at the cell whose spot the walk reaches in
/// the fewest steps (`steps`); else at the first listed. K14.6 on 29c507e698 (12-15): 11F's Door lists (5, 16) first, read only from inside
/// the boardroom at (5, 15), and the walk stood on the west strip for the rest of the leg; from there it is (5, 17), read from (5, 18).
fn read_at<'m>(m: &'m firered_native_prototype::Map, script: &str, kept: Option<(Cell, Cell)>, steps: impl Fn(Cell) -> Option<usize>) -> Option<&'m firered_native_prototype::Sign> {
    let signs = || m.signs.iter().filter(move |g| g.script.ends_with(script));
    let spots = |g: &firered_native_prototype::Sign| talk_spots(m, g.at, g.facing.as_deref().and_then(side)).into_iter().map(|(spot, _)| spot).collect::<Vec<_>>();
    if let Some(g) = kept.and_then(|(at, face)| signs().find(|g| at.offset(face) == g.at)) {
        return Some(g);
    }
    let reached = first_reached(signs().map(|g| g.at), |c| signs().find(|g| g.at == c).map_or_else(Vec::new, spots), steps);
    reached.and_then(|c| signs().find(|g| g.at == c)).or_else(|| signs().next())
}

/// Of several people (`people`), the one a walk-up goes to (`Who::Reachable`): the one with a talk spot (`spots`) the walk reaches in the
/// fewest steps (`steps`: the way's length to a cell, None when no way leads there); None when no spot of any of them is reached.
fn first_reached(people: impl IntoIterator<Item = Cell>, spots: impl Fn(Cell) -> Vec<Cell>, steps: impl Fn(Cell) -> Option<usize>) -> Option<Cell> {
    people.into_iter().filter_map(|p| spots(p).into_iter().filter_map(&steps).min().map(|n| (n, p))).min_by_key(|(n, _)| *n).map(|(_, p)| p)
}

/// The trainer a Spar walks to: of `people` (nearest first) the one whose talk spot is reached in the fewest steps, else the first
/// (P02.3 on fa47bb9, BUG-a5646a91).
fn spar_pick(world: &firered_native_prototype::World, map: &str, at: &At, people: &[(Cell, String)]) -> Option<String> {
    let m = world.map(map);
    first_reached(
        people.iter().map(|(c, _)| *c),
        |c| talk_spots(m, c, None).into_iter().map(|(spot, _)| spot).collect(),
        |c| route(world, at, map, Some(c)).map(|w| w.len()),
    )
    .and_then(|c| people.iter().find(|(p, _)| *p == c).map(|(_, sc)| sc.clone()))
    .or_else(|| people.first().map(|(_, sc)| sc.clone()))
}

/// The battle's own log lines not yet in `said`. The rules clear the log at the start of every turn (Battle::play; `log_starts` counts
/// each new log, as ma0.rs reads it), so a new log is read from its first line: counted by length alone, a turn's log no longer than the
/// turn's before was never said (K17.3 on 589de01, BUG-b06c852e: BLAINE's CHARIZARD Mega Evolved, the line was not said, and the beat stood).
fn said_battle_lines(said: &mut Vec<String>, read: &mut usize, starts: &mut u32, log: &[String], log_starts: u32) {
    if log_starts != *starts || log.len() < *read {
        *starts = log_starts;
        *read = 0;
    }
    for line in log.iter().skip(*read) {
        said.push(line.replace('\n', " ").to_lowercase());
    }
    *read = log.len();
}

/// A leg cut by the clock saves its state only where the game loads it again. Task_DoorWarp (field_fadetransition.c 743-791) walks the
/// player onto the door's own cell (case 1), shuts the door behind him (cases 2 and 3) and only then fades (case 4); the game's sequence
/// (`Game::door_warp`, door_anim.rs's Entering) keeps him there with no step under way and the screen not yet dark, so the calm tests all
/// pass. But a door's cell is collision 1 (Cinnabar's Center door (14, 11), METATILE_General_SlidingSingleDoor 0x062), and the load
/// refuses a save on a cell that is not walkable (persistence.rs 328-331, "Invalid saved location"): K16.9 was cut there and K16.10 could
/// not start. The cut waits until a door's sequence, in or out, is over and he stands on a cell the load takes.
fn a_save_here_loads(game: &firered_native_prototype::Game, world: &firered_native_prototype::World) -> bool {
    game.door_warp.is_none() && game.door_exit.is_none() && world.map(&game.map).terrain_walkable(game.position)
}

/// The game's scripts and its maps' script tables, read once: Act::Unlock's plan runs maps' ON_LOAD scripts and the signs' own.
fn unlock_scripts() -> &'static (firered_native_prototype::field::Data, firered_native_prototype::actors::Data) {
    static SCRIPTS: std::sync::OnceLock<(firered_native_prototype::field::Data, firered_native_prototype::actors::Data)> = std::sync::OnceLock::new();
    SCRIPTS.get_or_init(|| (firered_native_prototype::field::Data::source(), firered_native_prototype::actors::Data::source()))
}

/// Runs a script on `state` (a copy the plan owns) to its end, every YES / NO answered YES (VAR_RESULT, as the walk answers a statue's
/// "Press it?"); each `setmetatile` it asks for goes to `set`, and nothing else it asks for is done. A fault, or no end in 4096 runs of 64
/// commands, stops it there.
fn run_for_plan(
    mut vm: firered_native_prototype::field::Vm,
    core: &firered_native_prototype::core::Data,
    state: &mut firered_native_prototype::core::State,
    mut set: impl FnMut(Cell, u16, bool),
) {
    use firered_native_prototype::field::{Host, Step};
    let scripts = &unlock_scripts().0;
    for _ in 0..4096 {
        match vm.run(scripts, core, state, 64) {
            Ok(Step::End) | Err(_) => return,
            Ok(Step::Host(Host::SetMetatile { x, y, metatile, impassable })) => set(Cell(i32::from(x), i32::from(y)), metatile, impassable),
            Ok(Step::Host(Host::Choice(_))) => {
                let _ = state.events.var_set(0x800D, 1);
            }
            Ok(_) => {}
        }
    }
}

/// A map as FireRed loads it with the flags of `state` (overworld.c LoadMapFromWarp: the layout afresh, then the map's ON_LOAD script,
/// which puts back what the flags say; field_screen.rs's map load does the same): every cell a `setmetatile` changed goes back to the
/// import's (`Map::shipped`), then the ON_LOAD of the map's script table (`actors::Data::table`, tag 1, as the field finds it) runs on a
/// copy of `state` and its `setmetatile`s are made.
fn as_entered(m: &mut firered_native_prototype::Map, state: &firered_native_prototype::core::State, core: &firered_native_prototype::core::Data) {
    let shipped: Vec<(usize, (u16, u16))> = m.shipped.iter().map(|(i, v)| (*i, *v)).collect();
    for (i, (cell, behavior)) in shipped {
        m.cells[i] = cell;
        if let Some(b) = m.behaviors.get_mut(i) {
            *b = behavior;
        }
    }
    let (scripts, actors) = unlock_scripts();
    let mut st = state.clone();
    let Ok(Some(address)) = actors.table(scripts, &m.id, 1, &st) else { return };
    let Ok(vm) = firered_native_prototype::field::Vm::at(scripts, address) else { return };
    run_for_plan(vm, core, &mut st, |c, t, impassable| m.set_metatile(c, t, impassable));
}

/// The flags and variables of a state, hashed: two states the act's maps load alike from hash alike.
fn events_key(state: &firered_native_prototype::core::State) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    state.events.flags.hash(&mut h);
    state.events.vars.hash(&mut h);
    h.finish()
}

/// The act's maps in `plan` (a copy of the world): the one the player stands on (`here`) as it is now, every other as FireRed would load
/// it with the flags of `state` (`as_entered`). With `here` None, every one as loaded.
fn set_unlock_maps(
    plan: &mut firered_native_prototype::World,
    live: &firered_native_prototype::World,
    here: Option<&str>,
    maps: &[&str],
    state: &firered_native_prototype::core::State,
    core: &firered_native_prototype::core::Data,
) {
    for m in maps {
        let mut map = live.map(m).clone();
        if here != Some(*m) {
            as_entered(&mut map, state, core);
        }
        if let Some(slot) = plan.maps.iter_mut().find(|x| x.id == *m) {
            *slot = map;
        }
    }
}

/// Act::Unlock's world (K16.10 on b838bcf, the Pokemon Mansion): the walk plans on a copy of the world whose act maps are as the game
/// would load them. The world's own copy of a floor the player left keeps the cells its last visit's `setmetatile`s made (the field puts a
/// map's layout back only when it is entered), so after the 2F statue was pressed (FLAG_POKEMON_MANSION_SWITCH_STATE set) the 1F, which
/// would load pressed (PokemonMansion_1F_OnLoad), was planned on as it was left, and the walk found no way down to B1F; when the 1F
/// statue cleared the flag again, the 2F was planned on pressed, and the way up to the 3F statue was shut. The copy is made once an act
/// (`key`: the map the player stands on and the flags its other maps were loaded with).
struct UnlockWorld {
    world: firered_native_prototype::World,
    key: Option<(String, u64)>,
}

impl UnlockWorld {
    fn refresh(&mut self, live: &firered_native_prototype::World, here: &str, maps: &[&str], state: &firered_native_prototype::core::State, core: &firered_native_prototype::core::Data) {
        let key = (here.to_string(), events_key(state));
        if self.key.as_ref() != Some(&key) {
            set_unlock_maps(&mut self.world, live, Some(here), maps, state, core);
            self.key = Some(key);
        } else if let Some(slot) = self.world.maps.iter_mut().find(|x| x.id == here && maps.contains(&x.id.as_str())) {
            // The floor he stands on changes as he walks (its people, a statue read): taken as it is now, every frame.
            *slot = live.map(here).clone();
        }
    }
}

/// Every place the walk reaches from `from` on the act's maps and on the goal's map `target` (`route::step`, the walk's own rules), with
/// the fewest steps to each: the way out of the Mansion ends on Cinnabar Island, which is not one of its floors.
fn unlock_reach(world: &firered_native_prototype::World, from: &At, maps: &[&str], target: &str) -> std::collections::HashMap<At, usize> {
    use firered_native_prototype::{EAST, NORTH, SOUTH, WEST};
    let mut seen = std::collections::HashMap::from([(from.clone(), 0usize)]);
    let mut queue = std::collections::VecDeque::from([from.clone()]);
    while let Some(at) = queue.pop_front() {
        let n = seen[&at];
        for d in [NORTH, SOUTH, WEST, EAST] {
            let Some(next) = step(world, &at, d) else { continue };
            if (maps.contains(&next.map.as_str()) || next.map == target) && !seen.contains_key(&next) {
                seen.insert(next.clone(), n + 1);
                queue.push_back(next);
            }
        }
    }
    seen
}

/// Where the people (or item balls) of `target` whose script ends `who` stand: the world's own, and the map's object events. A ball is
/// among the world's people only while the player is on its map (the field's actors), so from the 1F the SECRET KEY's ball on B1F
/// (PokemonMansion_B1F_EventScript_ItemSecretKey, (5, 7)) is found only in the object events.
fn goal_people(world: &firered_native_prototype::World, target: &str, who: &str) -> Vec<Cell> {
    let mut at: Vec<Cell> = world.map(target).npcs.iter().filter(|n| n.script.ends_with(who)).map(|n| n.at).collect();
    let objects: Vec<Cell> = unlock_scripts().1.maps.get(target).map_or_else(Vec::new, |m| m.objects.iter().filter(|o| o.script.ends_with(who)).map(|o| o.at).collect());
    for c in objects {
        if !at.contains(&c) {
            at.push(c);
        }
    }
    at
}

/// The act's goal is reached in `reach`: any cell of `target`, or a cell beside the person (or ball) of `target` whose script ends `who`.
fn unlock_goal(world: &firered_native_prototype::World, reach: &std::collections::HashMap<At, usize>, target: &str, who: Option<&str>) -> bool {
    let spots = [Cell(0, 1), Cell(0, -1), Cell(-1, 0), Cell(1, 0)];
    match who {
        None => reach.keys().any(|a| a.map == target),
        Some(w) => goal_people(world, target, w).iter().any(|c| reach.keys().any(|a| a.map == target && spots.iter().any(|d| a.cell == c.offset(*d)))),
    }
}

/// Act::Unlock's next sign to read when no way leads to the goal: the first of the fewest reads after which a way does, nearest first
/// (a breadth-first search over what each read leaves: the sign's own script run on a copy of the flags, every act map then as it would
/// load). The Mansion's statues all turn one flag, so a statue may have to be pressed again, and the walk must know which: the 1F's,
/// then on B1F its own, the way each read leaves him. None when no reads within
/// 24 states lead there (the walk then reads the nearest sign, as before). `plan`'s act maps are put back as the walk plans on them.
#[allow(clippy::too_many_arguments)]
fn unlock_plan(
    plan: &mut UnlockWorld,
    live: &firered_native_prototype::World,
    state: &firered_native_prototype::core::State,
    core: &firered_native_prototype::core::Data,
    at: &At,
    maps: &[&str],
    marker: &str,
    target: &str,
    who: Option<&str>,
) -> Option<(String, Cell)> {
    let spots = [Cell(0, 1), Cell(0, -1), Cell(-1, 0), Cell(1, 0)];
    let mut queue = std::collections::VecDeque::from([(at.clone(), state.clone(), None::<(String, Cell)>)]);
    let mut seen: std::collections::HashSet<(String, Cell, u64)> = std::collections::HashSet::new();
    let mut found = None;
    let mut expanded = 0;
    while let Some((from, st, first)) = queue.pop_front() {
        expanded += 1;
        if expanded > 24 {
            break;
        }
        set_unlock_maps(&mut plan.world, live, if first.is_none() { Some(at.map.as_str()) } else { None }, maps, &st, core);
        let reach = unlock_reach(&plan.world, &from, maps, target);
        if first.is_some() && unlock_goal(&plan.world, &reach, target, who) {
            found = first;
            break;
        }
        let mut signs: Vec<(usize, String, Cell, At, String)> = maps
            .iter()
            .flat_map(|mp| plan.world.map(mp).signs.iter().filter(|g| g.script.contains(marker)).map(move |g| (*mp, g)))
            .filter_map(|(mp, g)| {
                reach
                    .iter()
                    .filter(|(a, _)| a.map == mp && spots.iter().any(|d| a.cell == g.at.offset(*d)))
                    .min_by_key(|(_, n)| **n)
                    .map(|(a, n)| (*n, mp.to_string(), g.at, a.clone(), g.script.clone()))
            })
            .collect();
        signs.sort_by_key(|x| x.0);
        for (_, mp, cell, spot, script) in signs {
            let Ok(vm) = firered_native_prototype::field::Vm::start(&unlock_scripts().0, &script) else { continue };
            let mut after = st.clone();
            run_for_plan(vm, core, &mut after, |_, _, _| {});
            if seen.insert((mp.clone(), cell, events_key(&after))) {
                queue.push_back((spot, after, first.clone().or(Some((mp, cell)))));
            }
        }
    }
    plan.key = None;
    plan.refresh(live, &at.map, maps, state, core);
    found
}

/// The cells of the maps (metatile, collision and height), hashed: what a switch or a machine changes when it opens or shuts a door
/// (setmetatile), so Act::Unlock can tell a read that opened nothing.
fn cells_hash(world: &firered_native_prototype::World, maps: &[&str]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for m in maps {
        world.map(m).cells.hash(&mut h);
    }
    h.finish()
}

/// Act::Unlock's sign to read: the nearest one on `maps` whose script holds `marker` that a walk from `at` can stand beside, leaving out
/// those in `skip` (its map and its cell).
fn unlock_sign(world: &firered_native_prototype::World, at: &At, maps: &[&str], marker: &str, skip: &[(String, Cell)]) -> Option<(String, Cell)> {
    let spots = [Cell(0, 1), Cell(0, -1), Cell(-1, 0), Cell(1, 0)];
    maps.iter()
        .flat_map(|mp| world.map(mp).signs.iter().map(move |g| (*mp, g)))
        .filter(|(mp, g)| g.script.contains(marker) && !skip.iter().any(|(m, c)| m == mp && *c == g.at))
        .filter_map(|(mp, g)| spots.iter().filter_map(|d| route(world, at, mp, Some(g.at.offset(*d))).map(|w| w.len())).min().map(|n| (n, mp.to_string(), g.at)))
        .min_by_key(|x| x.0)
        .map(|x| (x.1, x.2))
}

/// A Go act's frame at the cell of its last no-way search, under 240 frames after it (`no_way`): None, search again; Some(None), stand;
/// Some(Some(pick)), walk to the way-opener's pick (`opening`). The search is not run on every frame (it covers the whole world), but the walk
/// to the pick is: a route to one person's spot is the walk's own every-frame search. Pressed on the search frames alone, a player who turns
/// before he steps (one press turns him, the next steps) got a step in several hundred frames. K08 on 5ed8c182a7 (12-14, BUG-43ca4bd4): from
/// Hideout B4F's LIFT KEY the way-opener named B2F's MOON STONE (the ball that shuts the corridor to the lift, #1099) and the walk toward it
/// crossed about 30 cells of B4F and B3F's spinners in 36000 frames, until the watcher called it going in circles.
fn no_way_wait<'a>(no_way: Option<&(String, Cell, u32, u32)>, opening: Option<&'a (String, String)>, map: &str, cell: Cell, act_t: u32) -> Option<Option<&'a (String, String)>> {
    no_way.filter(|(m, c, _, last)| m == map && *c == cell && act_t < last + 240).map(|_| opening)
}

/// What the walk talks to when no way leads on: one thing a frame, as a player walks to one thing at a time. A Cut tree standing on this
/// map comes first (`tree`), then the first item ball on the way to the act's goal (`balls`, route::blocking_items: the balls a way of the
/// fewest of them passes, in the order it meets them, over any maps); once the tree is cut it no longer stands and the ball's turn comes. Both walked to in one frame press two arrows and the player
/// stands still: K09 on 0.20.2 (BUG-8967bb0f) left the GAME CORNER into Celadon City, found the gym shut by the Cut trees
/// (CeladonCity/map.json: CUT_TREE at (52, 22) and (40, 35), the gym's door at (11, 30)), walked east to the tree and north to Hideout
/// B2F's TM12 ball in the same frames, and stood at (34, 22) until the watcher's 7200 frames ran out.
fn way_opener(map: &str, tree: bool, balls: &[(String, String)]) -> Option<(String, String)> {
    if tree { Some((map.to_string(), "CutTree".to_string())) } else { balls.first().cloned() }
}

/// The water at the foot of every waterfall of the map, the cell a surfer climbs from facing north: the cell below a waterfall column's lowest cell, when it is
/// water. A column of the world's maps with none (no water below) has no foot.
pub(super) fn waterfall_feet(m: &firered_native_prototype::Map) -> Vec<Cell> {
    let mut feet = Vec::new();
    for y in 0..m.height() as i32 {
        for x in 0..m.width() as i32 {
            let c = Cell(x, y);
            let below = c.offset(firered_native_prototype::SOUTH);
            if m.behavior(c) == firered_native_prototype::MB_WATERFALL && m.behavior(below) != firered_native_prototype::MB_WATERFALL && m.water(below) {
                feet.push(below);
            }
        }
    }
    feet
}

/// The way a player faces to read a sign FireRed gives a side for ("north": facing north, from the cell below it).
fn side(name: &str) -> Option<Cell> {
    match name {
        "north" => Some(firered_native_prototype::NORTH),
        "south" => Some(firered_native_prototype::SOUTH),
        "east" => Some(firered_native_prototype::EAST),
        "west" => Some(firered_native_prototype::WEST),
        _ => None,
    }
}

/// The one rule for every list the smoke is told a row of (Act::Floor, Act::Ferry): the key that takes the cursor a step toward the row
/// named (case aside), A on it; None when no row has that name (the list is some other question, answered by the default below).
fn key_to_row(rows: &[&str], cursor: usize, want: &str) -> Option<KeyCode> {
    let row = rows.iter().position(|r| r.trim().eq_ignore_ascii_case(want.trim()))?;
    Some(if cursor < row { KeyCode::ArrowDown } else if cursor > row { KeyCode::ArrowUp } else { KeyCode::Space })
}

/// The rows of the Seagallop's lists that open more rows: OTHER turns the RAINBOW PASS's list to its other page (seagallop.rs
/// destination_rows), SEVII ISLANDS opens the islands' list from a ticket holder's first one (script_menu.c sMultichoiceList_SeviiNavel,
/// _SeviiBirth, _SeviiNavelBirth).
const MORE_ROWS: [&str; 2] = ["OTHER", "SEVII ISLANDS"];
/// The turns that show every row a ferry offers: from the tickets' list to the islands' (one), and the islands' other page (one).
const MORE_TURNS: u8 = 2;

/// What a key pressed at a list the act names a row of is for (`key_for_row`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Toward {
    /// The row named.
    Row,
    /// A row of MORE_ROWS: the row named is not on this list, and a player looks on the next.
    More,
    /// EXIT: no list of the ferry showed the row (MORE_TURNS turns taken); the leg stops there, named (ferry-row-missing).
    Exit,
}

/// `key_to_row` for a list that may not show the row on its first page, as a player looks for it: the row named when the list has it,
/// else a row of MORE_ROWS while turns are left, else the list's EXIT (a list of places that does not offer the row is left, never
/// answered with another place). None for a list with none of them (some other question, answered by the default).
fn key_for_row(rows: &[&str], cursor: usize, want: &str, turns: u8) -> Option<(KeyCode, Toward)> {
    if let Some(k) = key_to_row(rows, cursor, want) {
        return Some((k, Toward::Row));
    }
    if turns < MORE_TURNS {
        if let Some(k) = MORE_ROWS.iter().find_map(|m| key_to_row(rows, cursor, m)) {
            return Some((k, Toward::More));
        }
    }
    key_to_row(rows, cursor, "EXIT").map(|k| (k, Toward::Exit))
}

#[allow(clippy::too_many_arguments)]
fn talk_who(sm: &mut StorySmoke, s: &Simulation, at: &At, map: &str, who: Who, keys: &mut ButtonInput<KeyCode>, p: &super::Preferences) -> bool {
    talk_who_on(sm, &s.world, &s.game, at, map, who, keys, p)
}

/// `talk_who` on a world of the walk's own (Act::Unlock's `UnlockWorld`): the way there is planned on `world`, the player is `game`.
#[allow(clippy::too_many_arguments)]
fn talk_who_on(sm: &mut StorySmoke, world: &firered_native_prototype::World, game: &firered_native_prototype::Game, at: &At, map: &str, who: Who, keys: &mut ButtonInput<KeyCode>, p: &super::Preferences) -> bool {
    let script = who.label();
    if game.map != map {
        // On the way to the map: to the cell the person is talked to from when it was found on the map (the way may cross
        // other maps by ladders, and a way to "anywhere on the map" can end in a room cut off from them), else to the map.
        let to = sm.talk_spot.map(|(spot, _)| spot);
        if sm.act_t % 600 == 1 {
            let way = route(world, at, map, to).or_else(|| route(world, at, map, None));
            sm.note(format!("on the way to {map} from {:?} on {}: first steps {:?}", at.cell, game.map, way.as_ref().map(|w| w.iter().take(8).collect::<Vec<_>>())));
        }
        if let Some(d) = route(world, at, map, to).or_else(|| route(world, at, map, None)).and_then(|way| way.first().copied()) {
            keys.press(arrow(d, p));
        }
        return false;
    }
    let m = world.map(map);
    // Where the person (or sign) is, and the side the player must face when FireRed gives one.
    let found: Option<(Cell, Option<Cell>)> = match who {
        Who::Listed(l) => m.npcs.iter().find(|n| n.script.ends_with(l)).map(|n| (n.at, None)),
        Who::Reachable(l) => {
            // The one the kept spot faces while it stands there (one search, not one a frame); else the one reached first.
            let people = || m.npcs.iter().filter(|n| n.script.ends_with(l)).map(|n| n.at);
            let kept = sm.talk_spot.and_then(|spot| people().find(|c| spot_faces(spot, *c)));
            kept.or_else(|| first_reached(people(), |c| talk_spots(m, c, None).into_iter().map(|(spot, _)| spot).collect(), |c| route(world, at, map, Some(c)).map(|w| w.len())))
                .or_else(|| people().next())
                .map(|c| (c, None))
        }
        Who::Now(field, l) => person_now(field, map, l, at.cell).map(|c| (c, None)),
        Who::Sign(l) => read_at(m, l, sm.talk_spot, |c| route(world, at, map, Some(c)).map(|w| w.len())).map(|g| (g.at, g.facing.as_deref().and_then(side))),
        Who::SignAt(l, c) => m.signs.iter().find(|g| g.script.contains(l) && g.at == c).map(|g| (g.at, g.facing.as_deref().and_then(side))),
        Who::At(l, c) => m.npcs.iter().find(|n| n.script.ends_with(l) && n.at == c).map(|n| (n.at, None)),
    };
    let Some((person, only_face)) = found else {
        if sm.act_t % 600 == 1 {
            sm.note(format!("nobody (nothing) with a script ending {script} on {map}"));
        }
        return false;
    };
    // A spot kept from another person (spot_faces) is found again now: the way-opener's turn comes one frame in 240 while the player
    // stands (the Go act's no-way wait), so the 120-frame refresh alone may never fall on it.
    if sm.talk_spot.is_none_or(|spot| !spot_faces(spot, person)) || sm.act_t % 120 == 1 {
        sm.talk_spot = talk_spots(m, person, only_face)
            .into_iter()
            .filter_map(|(spot, face)| route(world, at, map, Some(spot)).map(|way| (way.len(), spot, face)))
            .min_by_key(|x| x.0)
            .map(|(_, spot, face)| (spot, face));
    }
    let Some((spot, face)) = sm.talk_spot else {
        if sm.act_t % 600 == 1 {
            sm.note(format!("no spot to talk to {script} at {person:?} on {map} is reached from {:?} (elevation {})", at.cell, at.elevation));
        }
        return false;
    };
    if sm.act_t % 600 == 1 {
        let way = route(world, at, map, Some(spot));
        sm.note(format!("walking to talk to {script} on {map}: from {:?} (elevation {}) to {spot:?}, first steps {:?}", at.cell, at.elevation, way.as_ref().map(|w| w.iter().take(6).collect::<Vec<_>>())));
    }
    match route(world, at, map, Some(spot)) {
        Some(way) if !way.is_empty() => {
            keys.press(arrow(way[0], p));
            false
        }
        Some(_) if game.facing != face => {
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

thread_local! {
    /// The step the last arrow pressed asks for (`arrow`), until the driver reads it on the next frame the player is free.
    static ASKED: std::cell::Cell<Option<Cell>> = const { std::cell::Cell::new(None) };
}

/// A step onto a cell that ends where it began, with a script in between, this many times: the game turns the player back there.
const TURNED_BACK: u8 = 2;

/// Frames a Meet act waits after its A for the script it starts before it walks up and presses again (the press was not taken).
const MEET_WAIT: u32 = 120;

/// What a Meet act does on a frame the player is free.
#[derive(Debug, PartialEq)]
enum MeetStep {
    /// Walk up to the person (as they stand now) and press A.
    Walk,
    /// A pressed and its script not begun yet: nothing.
    Wait,
    /// The script the A started has run: the act is over.
    Done,
}

/// The Meet act's step (`met`: the act_t its A was pressed at; `ran`: a script ran since the last frame the player was free). The act is over
/// once the script its A started has run, not on the frame A is pressed: the game reads the press on a later frame, and an act ended at the
/// press let the next one walk up to the same person and press again. K09 on 5ed8c182a7 (12-14, BUG-f8cc5a8b): the gym's three Meet acts
/// (CeladonCity_Gym/map.json: CUT_TREE at (6, 8), (3, 5) and (9, 6)) pressed A three times at (6, 8) from (6, 9) before its script began;
/// VENUSAUR cut that one tree, no act was left, and the player stood until the watcher's 7200 frames ran out.
fn meet_step(met: Option<u32>, ran: bool, act_t: u32) -> MeetStep {
    match met {
        Some(_) if ran => MeetStep::Done,
        Some(t) if act_t < t + MEET_WAIT => MeetStep::Wait,
        _ => MeetStep::Walk,
    }
}

pub(super) fn arrow(d: Cell, p: &super::Preferences) -> KeyCode {
    ASKED.with(|a| a.set(Some(d)));
    let angle = if p.third_person { p.angle } else { 0. };
    [(KeyCode::ArrowUp, 0, -1), (KeyCode::ArrowDown, 0, 1), (KeyCode::ArrowLeft, -1, 0), (KeyCode::ArrowRight, 1, 0)]
        .into_iter()
        .find(|(_, x, z)| firered_native_prototype::camera_direction(*x, *z, angle, false) == Some(d))
        .map_or(KeyCode::ArrowUp, |(k, _, _)| k)
}

/// Every key the smoke presses, each released at the start of the next frame: `keys.press` of a key that is still held is not a new press (the
/// game reads `just_pressed`), so a key missing here is pressed once and never again (Digit7, the BAG of a battle, was: K05 stood at the Cerulean
/// rival's move menu for good, BUG-683c34d0). A test (`every_key_the_smoke_presses_is_released_each_frame`) reads the story smoke's own code.
const PRESSED: [KeyCode; 15] = [
    KeyCode::Space, KeyCode::Enter, KeyCode::Escape, KeyCode::ArrowUp, KeyCode::ArrowDown, KeyCode::ArrowLeft, KeyCode::ArrowRight,
    KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5, KeyCode::Digit6, KeyCode::Digit7, KeyCode::KeyE,
];
/// The one key the walker holds on purpose: SHIFT is pressed with every step it takes and stays down (the player runs where the map lets him).
const HELD: [KeyCode; 1] = [KeyCode::ShiftLeft];

/// Plays the story (PreUpdate, after the controller translation, before the screens read the keys).
#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
    mut c: Commands,
    mut sm: ResMut<StorySmoke>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    s: Res<Simulation>,
    mut title: ResMut<launcher::Launcher>,
    mut session: ResMut<persistence::Session>,
    (field, battle, welcome, roamers, fade, team, evo, director, blur): (Res<field_screen::Field>, Res<battle_screen::Screen>, Res<welcome_screen::WelcomeScreen>, Res<super::roaming::Roamers>, Res<super::fade::Fade>, Res<super::team_screen::Team>, Res<super::evolution_screen::Evolution>, Res<super::battle_director::Director>, Res<super::battle_blur::Blur>),
    mut exit: MessageWriter<AppExit>,
    p: Res<super::Preferences>,
    (menu, bag, bag_shown, town, shop): (Res<super::start_menu::StartMenu>, Res<super::bag_screen::BagScreen>, Res<super::bag_draw::BagDraw>, Res<super::town_map_screen::TownMapScreen>, Res<super::shop_screen::ShopScreen>),
    loading: super::smoke_clock::Loading,
    stills: Query<(), With<crate::flat_check::PendingShot>>,
) {
    let Some(path) = sm.result.clone() else { return };
    // The walker's own time (its searches for a way, the states it saves, the result it writes): the watcher's slow frames are not the game's
    // when this explains them (story_watch.rs).
    let _own = super::story_watch::WalkerTime::start();
    let sm = &mut *sm;
    // The frame bounds count the game's own frames: a frame with files or people still loading is not one (smoke_clock.rs, D-946).
    if !sm.clock.counts(loading.pending(), "scene files and people") {
        return;
    }
    sm.frames = sm.clock.counted;
    for k in PRESSED {
        keys.release(k);
    }
    if sm.done {
        return;
    }
    // A picture asked for is taken only once the render side has the screen on the GPU (flat_check::release_shots), which can be many frames
    // later: the run holds still until it is taken, so the beat after it does not start, no key is pressed and the run does not end while the
    // picture is still to be taken. The picture shows the state it was asked for on, and the beat's clock does not run while it waits.
    if hold_for_stills(!stills.is_empty(), &sm.shots, path.parent().unwrap_or(std::path::Path::new("")), crate::flat_check::capture_recorded) {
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
            crate::flat_check::shoot(&mut c, path.with_file_name(&shot));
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
            if sm.stopped_at.is_some() {
                sm.finish_at = Some(sm.frames + 30);
                return;
            }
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
        sm.said.push(text.replace('\n', " ").to_lowercase());
        sm.last_said = text.replace('\n', " / ");
    }
    sm.last_text = text.clone();
    if battle.active {
        let StorySmoke { said, battle_said, battle_starts, .. } = &mut *sm;
        said_battle_lines(said, battle_said, battle_starts, &battle.battle.log, battle.battle.log_starts);
    } else {
        sm.battle_said = 0;
    }
    if battle.active != sm.in_battle {
        sm.in_battle = battle.active;
        if battle.active {
            if s.game.map == "lab" {
                sm.battles_in_lab += 1;
            }
            if s.game.map == "route22" && !battle.battle.is_wild {
                sm.battles_on_route22 += 1;
            }
            if !battle.battle.is_wild {
                sm.fought.push(s.game.map.clone());
            }
            let foe = &battle.battle.mons[1];
            sm.note(format!("battle on {} (frame {}): {} Lv{}{}", s.game.map, sm.frames, foe.name, foe.level, if battle.battle.double { " (a DOUBLE battle)" } else { "" }));
        } else {
            sm.note(format!("battle over (frame {}): winner {:?}", sm.frames, battle.battle.winner));
            if battle.battle.winner == Some(1) && !battle.battle.is_wild {
                sm.lost = true;
            }
            {
                let (me, foe) = (&battle.battle.mons[0], &battle.battle.mons[1]);
                let tail: Vec<&str> = battle.battle.log.iter().rev().take(14).map(String::as_str).collect();
                sm.note(format!("  turn {}: {} Lv{} hp {}/{}, foe {} Lv{} hp {}/{}; the last lines, newest first: {}", battle.battle.turn, me.name, me.level, me.hp, me.stats[0], foe.name, foe.level, foe.hp, foe.stats[0], tail.join(" | ")));
            }
            // A battle won or lost is progress: the beat's clock starts again (a hang is a beat that neither fights, changes
            // map nor gains a level in four minutes).
            sm.beat_t = 0;
        }
    }
    if !session.error.is_empty() && !sm.log.iter().any(|l| l.ends_with(&session.error)) {
        let e = session.error.clone();
        sm.note(format!("script error: {e}"));
    }
    // A resume after the leg's last beat (D-1148 keeps the state after the last beat a faulted run reached: K20.7 on fe9f4e1 resumed after
    // "Home in Pallet Town after the credits", BUG-710295de) has no beat left, so nothing in it can show the leg's end or check its proofs: the
    // run stops at once with a fault that says so (never a pass), instead of reading a beat past the end of the list (the panic at
    // `sm.beats[sm.beat]`). The driver resumes the leg from the state after an earlier beat of the faulted run (its story-state-NN.json).
    if no_beat_left(sm.beat, sm.beats.len()) {
        if !sm.faulted {
            let text = format!("the run resumed after its leg's last beat ({} beats left): nothing to play, and the end's proofs cannot be seen; resume from an earlier beat's state", sm.beats.len());
            sm.note(format!("STOPPED: {text}"));
            sm.raise("resume-past-end", "resume-past-end".to_string(), text, false);
        }
        sm.finish_at = Some(sm.frames + 30);
        return;
    }
    sm.beat_t += 1;
    sm.beat_total += 1;
    // A battle that moves (the turn, either side's HP, a Pokémon fainted, the text advancing) is progress: the plain budget starts again.
    let now = battle.active.then(|| BattlePulse {
        turn: battle.battle.turn,
        hp: [battle.battle.mons[0].hp.into(), battle.battle.mons[1].hp.into()],
        foe: battle.battle.mons[1].name.clone(),
        down: session.state.party.iter().filter(|m| m.hp == 0).count(),
        lines: battle.battle.log.len(),
        last: battle.battle.log.last().cloned(),
    });
    if pulse_moved(&mut sm.pulse, now) {
        sm.beat_t = 0;
    }
    // The beat's wall time counts only while the walker is on its own (no battle, no script, as story_watch's): a League battle at 16 frames
    // a second lasts longer than 240 s (K20.4, BUG-52f2e75f).
    if battle.active || field.active() {
        sm.beat_since = None;
    }
    if sm.beat_t == 1 || sm.beat_since.is_none() {
        sm.beat_since = Some(std::time::Instant::now());
    }
    let began = *sm.started.get_or_insert_with(std::time::Instant::now);
    if let Some(limit) = std::env::var("FR3D_STORY_LEG_SECONDS").ok().and_then(|v| v.parse::<u64>().ok()) {
        let calm = !battle.active && s.game.dialogue.is_none() && !field.active() && !s.game.busy() && fade.alpha() == 0. && a_save_here_loads(&s.game, &s.world);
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
            // A door, stair, ladder, hole or pad, not a walk across a map's edge (main.rs `seam`: the same test, no fade, no way through).
            if !s.world.map(&m).connections.iter().any(|k| k.map == s.game.map) {
                sm.ways.changed(&m, &s.game.map);
            }
            sm.beat_t = 0;
        }
    }
    sm.prev = Some((s.game.map.clone(), s.game.position));
    let beat = sm.beats[sm.beat];
    if town.open && !sm.tm_shot {
        sm.tm_frames += 1;
        if sm.tm_frames >= 10 {
            sm.tm_shot = true;
            crate::flat_check::shoot(&mut c, path.with_file_name("story-town-map.png"));
            sm.still_states.push(StillState::of("story-town-map", &s.game.map, picture_screen(battle.active, s.game.dialogue.is_some(), menu.open, bag.open, team.open, town.blocks_field())));
            sm.shots.push("story-town-map.png".into());
            sm.note("the TOWN MAP is open (story-town-map.png)".into());
        }
    }
    // Act::Sprint writes down the ticks of each step taken where the map lets the player run (an indoor map never does: its steps say nothing).
    if matches!(beat.acts.get(sm.act), Some(Act::Sprint(..))) {
        if let Some(m) = &s.game.motion {
            if sm.sprint_from != Some(m.from) && s.world.map(&s.game.map).allow_running {
                sm.sprint_from = Some(m.from);
                sm.sprint.push(m.duration);
                // The picture of the way he moves, taken in the middle of the sprint.
                if sm.sprint.len() == SPRINT_STEPS / 2 {
                    let shot = format!("story-sprint-{:02}.png", sm.beat + 1);
                    crate::flat_check::shoot(&mut c, path.with_file_name(&shot));
                    sm.shots.push(shot);
                }
            }
        }
    }
    let seen = Seen { s: &s, session: &session, field: &field, battles_in_lab: sm.battles_in_lab, battles_on_route22: sm.battles_on_route22, said: &sm.said, fought: &sm.fought, town_map_seen: sm.tm_shot, sprint: &sm.sprint };
    let busy = welcome.open_now() || battle.active || s.game.dialogue.is_some() || field.active() || s.game.busy();
    if s.game.dialogue.is_some() || field.active() {
        sm.script_ran = true;
    }
    // A menu left open is not a beat reached (CUT is known the moment it is learned, with the party card still up).
    let menus = a_menu_is_up(menu.open, bag.open, team.open, town.blocks_field());
    // A beat is reached, and pictured, once the screen is shown: after a map change's fade has lifted (a beat met on
    // arrival was pictured black in the dark of the way through), and after a battle's return has lifted its black (stills7-brock-badge-dark:
    // Brock's BOULDERBADGE is set by the gym's script while the field fades in from the battle, and its still was nearly black).
    // The beat's still shows the beat: it is asked for the first frame the beat's own condition holds on a lit screen (and taken once the box shows the whole line), not when the field is
    // free again (a battle beat was pictured at home after the whiteout, the TOWN MAP beat after the map had closed).
    let lit_now = lit(Covers { fade: fade.alpha(), battle_black: director.player.black, script_fade: field.fade.overlay().1, legendary_black: blur.alpha(), opening_white: opening_white(&director.player) });
    let holds = lit_now && (beat.reached)(&seen);
    // The picture is of the whole line: the box prints it a letter at a time (K02.1's story-01 caught DAISY's line as "A"), so a beat met
    // while a line prints is pictured when the box has finished it. `take_still` decides that after the box's own update of this frame (this
    // system runs before it, so the printer it could read here is the last frame's), and the beat is reached only once its still is taken.
    sm.still_due = (holds && sm.still_beat != Some(sm.beat)).then_some(sm.beat);
    let still_now = sm.still_due.is_some();
    // The picture of a way between two maps is taken the first lit frame after it (the way's fade has lifted), never on a frame a beat's still is
    // asked for (one picture a frame): the way waits for the next lit frame.
    if lit_now && !still_now {
        if let Some(way) = sm.ways.take() {
            crate::flat_check::shoot(&mut c, path.with_file_name(&way.file));
            sm.still_states.push(StillState::of(&way.what, &s.game.map, picture_screen(battle.active, s.game.dialogue.is_some(), menu.open, bag.open, team.open, town.blocks_field())));
            sm.note(format!("the way {} is pictured ({})", way.what, way.file));
            sm.shots.push(way.file);
        }
    }
    // Not while the after-battle evolution scene is up (K02.3 story-02, Brock's BOULDERBADGE: the badge is set by the gym's script while the battle's
    // evolution plays, and the still showed "BULBASAUR is evolving!"): `take_still` waits for it too, and a beat is reached once its still is asked for.
    if beat_is_reached(busy, menus, holds, sm.still_beat, sm.beat) {
        let name = beat.name;
        sm.note(format!("REACHED {name} (frame {}, map {} {:?})", sm.frames, s.game.map, s.game.position));
        sm.reached.push(serde_json::json!({ "beat": name, "frame": sm.frames, "map": s.game.map }));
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
        // What a guard wanted may have been given by now: every cell the walk was turned back at is open again.
        firered_native_prototype::route::open_all();
        sm.bounces.clear();
        (sm.retrain, sm.cut_off) = (None, None);
        sm.sprint.clear();
        sm.sprint_from = None;
        sm.lift_to = None;
        (sm.losses, sm.lost) = (0, false);
        (sm.act, sm.beat_t, sm.act_t, sm.talk_spot, sm.goal_level, sm.take_map, sm.pick, sm.turns) = (0, 0, 0, None, None, None, None, 0);
        sm.beat_total = 0;
        sm.met = None;
        sm.no_way = None;
        if sm.beat == sm.beats.len() {
            // A few frames more, so the last beat's picture is saved before the run ends.
            sm.finish_at = Some(sm.frames + 30);
        }
        return;
    }
    let beat_seconds = sm.beat_since.map_or(0.0, |t| t.elapsed().as_secs_f64());
    if let Some(stop_by) = beat_stop(sm.beat_t, beat_seconds, sm.beat_total) {
        // What holds it, part by part, so a stop says why (the field's wait, a script, the lock, a step, a battle).
        let here = field.stands_on(&s.game.map, &session.state);
        let act = beat.acts.get(sm.act).map(|a| format!("{a:?}")).unwrap_or_else(|| "none (all done, the beat is not seen)".into());
        let why = format!(
            "not reached in {} frames ({beat_seconds:.0} s; stopped by {stop_by}; {} frames in the beat): map {} {:?}, act {} of {} ({act}), busy {busy} (field waits {}, script running {} [{}], locked {}, stepping {}, battle {}, pending {:?}, menus open {menus}), trainers on this map {} (beaten {}), last line {:?}",
            sm.beat_t,
            sm.beat_total,
            s.game.map,
            s.game.position,
            sm.act + 1,
            beat.acts.len(),
            field.waiting_on(),
            field.active(),
            field.script_label,
            s.game.script_locked,
            s.game.motion.is_some(),
            battle.active,
            s.game.pending_script,
            here.len(),
            here.iter().filter(|t| beaten(&session, t.trainer)).count(),
            sm.last_said
        );
        sm.stopped_at = Some(format!("{}: {why}", beat.name));
        sm.note(format!("STOPPED at {}: {why}", beat.name));
        let held_by = if field.script_label.is_empty() { act.clone() } else { field.script_label.clone() };
        sm.raise("beat-timeout", format!("beat-timeout|{}|{held_by}", s.game.map), format!("{}: {why}", beat.name), true);
        crate::flat_check::shoot(&mut c, path.with_file_name("story-stopped.png"));
        sm.still_states.push(StillState::of(&format!("stopped at {}", beat.name), &s.game.map, picture_screen(battle.active, s.game.dialogue.is_some(), menu.open, bag.open, team.open, town.blocks_field())));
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
    if !battle.active {
        sm.bag_refused = false;
    }
    if battle.active {
        if sm.frames % 1200 == 0 {
            sm.note(format!("in battle: winner {:?}, learn {}, team {}, bag {}, switch {:?}, after {}, evolve_after {}, opening {}, error {:?}, last log {:?}", battle.battle.winner, battle.learn.len(), battle.team.is_some(), battle.bag.is_some(), battle.switch_to, battle.after.is_some(), battle.evolve_after.len(), battle.opening.len(), battle.error, battle.battle.log.last()));
        }
        if sm.frames % 20 == 0 {
            let k = if !battle.learn.is_empty() {
                // "Forget which move?": B is "do not learn", then A.
                if sm.frames % 40 == 0 { KeyCode::Escape } else { KeyCode::Space }
            } else if battle.use_next.as_ref().is_some_and(|u| u.shift && u.answer.is_none()) {
                // "Will GRUNT change POKéMON?": the lines before it wait for their button; at the YES/NO box a player who keeps the
                // battler answers NO (2).
                if director.waiting_for_button() {
                    KeyCode::Space
                } else if director.choosing() {
                    KeyCode::Digit2
                } else {
                    return;
                }
            } else if let (Some(open), None) = (&battle.bag, &battle.team) {
                // D-1014: the BAG is up for a healing item, as a player uses it: to the ITEMS pocket, the dearest potion's row of the page,
                // then the team screen asks who (the Pokemon on the field, by its own row: the chooser an item opened has `item` set).
                const ROWS: [KeyCode; 6] = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5, KeyCode::Digit6];
                let list = battle_screen::battle_items(&session, 0);
                let heals = lead_now(&session, &battle).map(|lead| battle_heals(&session, &list, &lead)).unwrap_or_default();
                // The bag showed its refusal for the item picked ("It won't have any effect."): the walker's choice does nothing here. The last
                // guard behind `battle_heals`: back out, and the BAG is not opened again in this battle.
                if open.note.is_some() {
                    sm.bag_refused = true;
                    sm.note(format!("STOPPED USING THE BAG: it refused the item picked ({:?}); backing out", open.note));
                }
                match story_heal::best_heal(&heals) {
                    _ if open.note.is_some() => KeyCode::Escape,
                    None => KeyCode::Escape,
                    Some(_) if open.pocket != 0 => KeyCode::ArrowRight,
                    Some(h) => match story_heal::row_on_page(&list, h.id, open.cursor()) {
                        Some(row) => ROWS[row],
                        None => KeyCode::ArrowDown,
                    },
                }
            } else if let Some(pick) = &battle.team {
                match chooser_key(director.waiting_for_button(), director.choosing(), pick.item.is_some(), battle.party_slot, sm.frames) {
                    Some(k) => k,
                    None => return,
                }
            } else if sm.frames % 40 == 0 {
                let lead = &battle.battle.mons[0];
                if battle.battle.winner.is_none() && !sm.bag_refused && bag_open_to_the_walker(battle.duel) && story_heal::lead_hurt(lead.hp, lead.stats[0]) && lead_now(&session, &battle).is_some_and(|m| !battle_heals(&session, &battle_screen::battle_items(&session, 0), &m).is_empty()) {
                    // D-1014: under half its HP with a healing item in the bag: the BAG (7), as a player opens it.
                    KeyCode::Digit7
                } else {
                    best_move(&battle)
                }
            } else {
                KeyCode::Space
            };
            keys.press(k);
        }
        return;
    }
    // A level that evolves the lead opens the evolution scene, which holds the field: a player lets it happen (A).
    if evolution_up(&evo) {
        if sm.frames % 14 == 0 {
            keys.press(KeyCode::Space);
        }
        return;
    }
    if field.active() && field.wants_choice() {
        if sm.frames % 20 == 0 {
            // A list the beat names a row of (the lift's floors): the cursor goes to that row, and A.
            if let (Some(want), Some(list)) = (sm.pick, field.choice()) {
                let rows: Vec<&str> = list.rows.iter().map(|r| r.left.as_str()).collect();
                if let Some((k, toward)) = key_for_row(&rows, list.cursor(), want, sm.turns) {
                    // No page of the list offers the row: the leg cannot go on that way. It stops here, named, with the picture (the list is
                    // left by EXIT as a player leaves it), not after a beat's time runs out.
                    if toward == Toward::Exit {
                        if !sm.faulted {
                            let text = format!("the list offers no row \"{want}\" on any of its pages ({rows:?})");
                            sm.note(format!("STOPPED: {text}"));
                            sm.raise("ferry-row-missing", format!("ferry-row-missing|{}|{want}", s.game.map), text, true);
                            crate::flat_check::shoot(&mut c, path.with_file_name("story-stopped.png"));
                            sm.shots.push("story-stopped.png".into());
                        }
                        keys.press(k);
                        return;
                    }
                    if k == KeyCode::Space && toward == Toward::More {
                        sm.turns += 1;
                    }
                    keys.press(k);
                    return;
                }
            }
            // YES to every question, the starter's nickname too (its name entry opens, and is left with Esc); a list of more
            // rows is chosen where its cursor is.
            let two_rows = field.choice().is_some_and(|l| l.direct_keys());
            // The lift's floor list: the cursor goes to the row of the floor the act names, then A.
            let lift_key = match (sm.lift_to, field.choice()) {
                (Some(floor), Some(list)) if !two_rows => {
                    let row = usize::from(firered_native_prototype::lift::menu_row(Some(floor)));
                    match list.cursor().cmp(&row) {
                        std::cmp::Ordering::Less => Some(KeyCode::ArrowDown),
                        std::cmp::Ordering::Greater => Some(KeyCode::ArrowUp),
                        std::cmp::Ordering::Equal => {
                            sm.lift_to = None;
                            Some(KeyCode::Space)
                        }
                    }
                }
                _ => None,
            };
            keys.press(if let Some(k) = lift_key { k } else if !two_rows { KeyCode::Space } else if sm.no { KeyCode::Digit2 } else { KeyCode::Digit1 });
        }
        return;
    }
    // D-1014 (b): the SHOP is open from the clerk Act::Buy talked to: its keys are the shop's (story_buy.rs), not the A that reads a script's lines on.
    if shop.shop.open && matches!(sm.beats.get(sm.beat).and_then(|b| b.acts.get(sm.act)), Some(Act::Buy(_))) {
        sm.shopped = true;
        let want = match sm.beats.get(sm.beat).and_then(|b| b.acts.get(sm.act)) {
            Some(Act::Buy(mart)) => story_buy::want_at(mart),
            _ => story_buy::WANT,
        };
        if sm.frames % 20 == 0 {
            keys.press(story_buy::key(&shop.shop, mart_plan(&session, &shop.shop, want).1));
        }
        return;
    }
    if busy {
        // No press on the frame a still is asked for: the picture is taken at the end of this frame, and a press now turns the printed page
        // (main.rs `input` sees the printer done) before it is, so the still would show the next page.
        if space_press_due(sm.frames, s.game.dialogue.is_some() || field.active(), !town.open || sm.tm_shot, still_now) {
            keys.press(KeyCode::Space);
        }
        return;
    }
    // A trainer battle lost: the player is at the Center again, and goes back to training, two levels past the lead's (never past
    // MAX_LEVEL). Read before the acts below: a leader's fight is its beat's last act, a Talk that is done when the talk ends and the
    // battle begins, so a loss there came with every act done and was never seen (K11.2, BUG-7395570d: white-out at KOGA, and the run
    // stood in Fuchsia's Center). The act that fought is played again; with every act done, that is the beat's last.
    if std::mem::take(&mut sm.lost) {
        sm.losses = sm.losses.saturating_add(1);
        (sm.act, sm.act_t, sm.talk_spot) = (sm.act.min(beat.acts.len().saturating_sub(1)), 0, None);
        // P10 round 117 (the second League): the beat's Buy was passed inside a room, and the run stands in the Plateau's Center after each white-out: shop now, then the fight again.
        // A later loss shops again: the first shop's `shopped` stood for good, so a second white-out started with an empty bag (P10_11: three losses, one shop). The
        // Buy itself passes at once when the bag already holds the want, or when the money buys nothing more (the shop sets `shopped` again).
        let mart = first_buy(beat.acts).and_then(|i| if let Act::Buy(m) = beat.acts[i] { Some(m) } else { None });
        if loss_shops_again(sm.shopped, held_heals(&session), mart.map_or(story_buy::WANT, story_buy::want_at)) {
            if let Some(i) = first_buy(beat.acts) {
                sm.shopped = false;
                (sm.act, sm.act_t) = (i, 0);
                sm.note("lost a trainer battle: the beat's Buy first (the bag has no healing item)".to_string());
                return;
            }
        }
        if let Some(i) = beat.acts.iter().position(|a| matches!(a, Act::Train(..))) {
            (sm.act, sm.act_t, sm.goal_level) = (i, 0, None);
            sm.no_way = None;
            sm.note(format!("lost a trainer battle ({} in this beat): back to training, two levels past the lead's", sm.losses));
            return;
        }
        // No Train act in this beat: the same fight at the same level is lost again, for ever. The lead trains where the story last
        // trained before this beat, two levels past his own, and then the act is played again.
        if let Some((map, center)) = last_training(beat.name) {
            let level = retrain_level(session.state.party.first().map_or(0, |m| m.level));
            sm.retrain = Some(Act::Train(map, Goal::Level(level), center));
            (sm.goal_level, sm.no_way) = (None, None);
            sm.note(format!("lost a trainer battle ({} in this beat, which has no training of its own): training on {map} to level {level} first", sm.losses));
            return;
        }
    }
    // The beat's acts, one after another; when all are done, the beat waits to be reached.
    let own = sm.retrain.or_else(|| beat.acts.get(sm.act).copied());
    // After a loss in the League the rooms are walked again, one after another, to the room the act names (K20.2).
    let detour = match own {
        Some(Act::Go(m, _) | Act::Talk(m, _)) => story_smoke_league::league_detour(&s.game.map, m, |f| session.state.events.flag_get(f)),
        _ => None,
    };
    if detour.is_some() != sm.detour {
        sm.detour = detour.is_some();
        (sm.act_t, sm.talk_spot, sm.no_way) = (0, None, None);
        if let Some(d) = detour {
            sm.note(format!("the League again, after a loss in it: {d:?} on the way to the act's room"));
        }
    }
    let Some(act) = detour.or(own) else { return };
    sm.act_t += 1;
    let at = At { map: s.game.map.clone(), cell: s.game.position, elevation: s.game.elevation };
    // Turned back: the last free frame asked for a step, a script ran, and the player stands where he stood. A guard's "you can't pass"
    // is that; the world's collision does not know it, so the walk would ask for the same step for ever. The second time, the cell is
    // shut for the walk and another way is found (the Underground Path round Saffron City).
    let asked = ASKED.with(|a| a.take());
    let ran = std::mem::take(&mut sm.script_ran);
    if let (Some(d), true, Some(from)) = (asked, ran, sm.free_at.clone().filter(|f| *f == at)) {
        if let Some(to) = step(&s.world, &from, d) {
            let times = match sm.bounces.iter_mut().find(|(m, c, _)| *m == to.map && *c == to.cell) {
                Some(b) => {
                    b.2 = b.2.saturating_add(1);
                    b.2
                }
                None => {
                    sm.bounces.push((to.map.clone(), to.cell, 1));
                    1
                }
            };
            if times == TURNED_BACK && firered_native_prototype::route::shut(&to.map, to.cell) {
                sm.note(format!("turned back {times} times at {} {:?} (from {:?}): that cell is shut for the walk until the next beat", to.map, to.cell, at.cell));
                (sm.no_way, sm.talk_spot) = (None, None);
            }
        }
    }
    sm.free_at = Some(at.clone());
    let next = |sm: &mut StorySmoke| {
        // A detour's act ended: the beat's own act is still the one to play once the detour is over.
        if !sm.detour {
            sm.act += 1;
        }
        sm.act_t = 0;
        sm.no_way = None;
        sm.pick = None;
        sm.turns = 0;
        sm.talk_spot = None;
        sm.met = None;
        sm.goal_level = None;
        sm.no_sign = 0;
        sm.take_map = None;
        sm.spent.clear();
        sm.read_cells = None;
        sm.unlock_world = None;
        sm.push_to = None;
    };
    match act {
        Act::Heal(c) | Act::Train(_, _, c) => sm.center = Some(c),
        _ => {}
    }
    if sm.center.is_none() {
        let index = sm.act;
        sm.center = sm.chain_index().and_then(|i| last_center(i, index));
    }
    // A player who is weak (below half, a Pokémon down, the damaging moves nearly out of PP) goes to the Center before the next
    // fight, whatever he was doing: a battle is only won with moves that have PP left.
    let weak = needs_heal(&session) && sm.center.is_some() && !matches!(act, Act::Heal(_) | Act::Train(..) | Act::Answer(_) | Act::Teach);
    if weak != sm.weak {
        sm.weak = weak;
        sm.talk_spot = None;
    }
    if let (true, Some(center)) = (weak, sm.center) {
        let known = sm.cut_off.as_ref().is_some_and(|(m, until)| *m == at.map && sm.frames < *until);
        if !known && s.game.map != center && route(&s.world, &at, center, None).is_none() {
            sm.cut_off = Some((at.map.clone(), sm.frames + 3600));
            sm.note(format!("weak, but no way leads from {} {:?} to the Center at {center}: the act goes on", at.map, at.cell));
        } else if !known {
            sm.cut_off = None;
            if sm.act_t % 600 == 1 {
                sm.note(format!("weak: going to the Center at {center} ({}: {:?})", s.game.map, s.game.position));
            }
            talk(sm, &s, &at, center, "Nurse", &mut keys, &p);
            return;
        }
    }
    // D-1029: a made bag holds MAX REPELs: outdoors, with none active, one is used through the START menu and the BAG, as a player does (when its
    // effect wears off the game says so and the next frame uses another). Never while teaching, and never in a beat that still has a Train act
    // to play (this act or a later one): a repel lasts 250 steps and a working repel keeps away the wild battles training needs.
    if sm.retrain.is_none() && repel_allowed(beat.acts, sm.act) && !s.world.map(&at.map).indoor && repel(&mut sm.repel, &session, &menu, &bag, &team, &mut keys) {
        return;
    }
    // Act::Fly flies only where the game lets the player (the badge and HM02 held, FLY allowed on this map, the town visited and on the page shown); otherwise it is the walk
    // it replaced (owner D-1156: a play test hands out nothing the story did not give, and a leg must not stall on a missing HM).
    let act = match act {
        Act::Fly(to) if !can_fly(&session, &s, to) => {
            if sm.act_t == 0 {
                sm.note(format!("walked: no HM02, no badge or no way to FLY to {to} from {} (the walk the Fly replaces)", at.map));
            }
            // The walk needs SURF where the way crosses water (P11 from the Plateau: Route 23 by sea, BUG-95fd1974): where no walk leads there and a sail does, it is the sail.
            if fly_walk_needs_sea(&s.world, &at, to) { Act::Sail(to, None) } else { Act::Go(to, None) }
        }
        a => a,
    };
    match act {
        Act::Go(map, cell) => match (if let Some(pick) = no_way_wait(sm.no_way.as_ref(), sm.opening.as_ref(), &at.map, at.cell, sm.act_t) {
            if let Some((here, script)) = pick.cloned() {
                talk_who(sm, &s, &at, &here, Who::Reachable(&script), &mut keys, &p);
            }
            return;
        } else {
            route(&s.world, &at, map, cell.map(|(x, y)| Cell(x, y)))
        }) {
            Some(path) if path.is_empty() => next(sm),
            Some(path) => {
                sm.no_way = None;
                if sm.act_t % 1200 == 0 {
                    let left = path.len();
                    sm.note(format!("walking to {map}: at {} {:?} facing {:?}, {left} steps left, next {:?}", at.map, at.cell, s.game.facing, path[0]));
                }
                keys.press(arrow(path[0], &p));
            }
            None => {
                let first = match &sm.no_way {
                    Some((m, c, first, _)) if *m == at.map && *c == at.cell => *first,
                    _ => sm.act_t,
                };
                sm.no_way = Some((at.map.clone(), at.cell, first, sm.act_t));
                if sm.act_t == first || (sm.act_t - first) % 1200 == 0 {
                    let dirs: Vec<String> = [firered_native_prototype::NORTH, firered_native_prototype::SOUTH, firered_native_prototype::WEST, firered_native_prototype::EAST]
                        .iter()
                        .map(|d| format!("{d:?} {:?}", step(&s.world, &at, *d).map(|a| (a.map, a.cell))))
                        .collect();
                    // What the walk can reach on this map alone: how many cells, the corners, and the lowest rows (the lift's door is at the bottom of B1F).
                    let mut seen = std::collections::HashSet::from([at.cell]);
                    let mut queue = std::collections::VecDeque::from([at.clone()]);
                    while let Some(a) = queue.pop_front() {
                        for d in [firered_native_prototype::NORTH, firered_native_prototype::SOUTH, firered_native_prototype::WEST, firered_native_prototype::EAST] {
                            if let Some(n) = step(&s.world, &a, d).filter(|n| n.map == at.map) {
                                if seen.insert(n.cell) {
                                    queue.push_back(n);
                                }
                            }
                        }
                    }
                    let (xs, ys): (Vec<i32>, Vec<i32>) = (seen.iter().map(|c| c.0).collect(), seen.iter().map(|c| c.1).collect());
                    let edge: Vec<String> = seen.iter().filter(|c| c.1 == ys.iter().copied().max().unwrap_or(0)).map(|c| format!("{c:?} south {:?}", firered_native_prototype::collision(&s.world, &at.map, *c, at.elevation, firered_native_prototype::SOUTH))).collect();
                    let people: Vec<String> = s.world.map(&at.map).npcs.iter().map(|n| format!("{} {:?} el{}", n.script.rsplit('_').next().unwrap_or(""), n.at, n.elevation)).collect();
                    sm.note(format!("the maps the walk reaches from here and their cells: {:?}", firered_native_prototype::route::reach_report(&s.world, &at)));
                    sm.note(format!("what stops the walk on rocket_hideout_b2f: {:?}", firered_native_prototype::route::frontier_report(&s.world, &at, "rocket_hideout_b2f")));
                    sm.note(format!("the lowest reached cells: {}; the map's people now: {}", edge.join(", "), people.join(", ")));
                    sm.note(format!("on this map alone {} cells are reached, x {:?}..{:?}, y {:?}..{:?}", seen.len(), xs.iter().min(), xs.iter().max(), ys.iter().min(), ys.iter().max()));
                    sm.note(format!("no way from {} {:?} (elevation {}) to {map}; the steps from here: {}", at.map, at.cell, at.elevation, dirs.join(", ")));
                }
                // A Cut tree grows back at every map load (its hide flag is a temporary one): when it shuts the way, a player cuts it again.
                // An item ball in a corridor shuts the way until it is taken: a player takes the one on his way (FireRed's Hideout B2F has
                // the MOON STONE in the corridor its lift's door is reached by), not every ball beside his walk (BUG-8231613e).
                // One of them a frame (way_opener): both walked to at once press two arrows and the player stands still.
                let tree = person_now(&field, &at.map, "CutTree", at.cell).is_some();
                let goal = cell.map(|(x, y)| Cell(x, y));
                let balls = if tree { Vec::new() } else { firered_native_prototype::route::blocking_items(&s.world, &at, map, goal) };
                sm.opening = way_opener(&at.map, tree, &balls);
                if let Some((here, script)) = sm.opening.clone() {
                    if !tree && sm.act_t % 600 == 1 {
                        sm.note(format!("an item ball shuts the way: taking {script} on {here}"));
                    }
                    talk_who(sm, &s, &at, &here, Who::Reachable(&script), &mut keys, &p);
                }
            }
        },
        Act::Sail(map, who) => {
            let found = match sail_route(&s.world, &at, map, who) {
                Ok(found) => found,
                Err(why) => {
                    if sm.act_t % 600 == 1 {
                        sm.note(why);
                    }
                    None
                }
            };
            match found {
                Some(path) if path.is_empty() => next(sm),
                Some(path) => {
                    let d = path[0];
                    let wet = |c: Cell| s.world.destination(&at.map, c).is_some_and(|(m, to)| firered_native_prototype::surfable_behavior(s.world.map(&m).behavior(to)));
                    if sm.act_t % 1200 == 0 {
                        sm.note(format!("sailing to {map}: at {} {:?} facing {:?}, {} steps left, next {d:?}", at.map, at.cell, s.game.facing, path.len()));
                    }
                    if s.game.surf.is_none() && !wet(at.cell) && wet(at.cell.offset(d)) {
                        // The jump onto the water: face it, then A at it (surf.rs interact_water); the question is answered by the smoke's own answer.
                        if s.game.facing != d {
                            keys.press(arrow(d, &p));
                        } else if sm.frames % 14 == 0 {
                            keys.press(KeyCode::Space);
                        }
                    } else {
                        keys.press(arrow(d, &p));
                    }
                }
                None => {
                    if sm.act_t % 600 == 1 {
                        sm.note(format!("no way by sea from {} {:?} to {map}", at.map, at.cell));
                    }
                }
            }
        }
        Act::Triangle => {
            use firered_native_prototype::legend::{FLAG_DEOXYS_AWAKENED, VAR_NUM};
            let map = story_smoke_after::TRIANGLE_MAP;
            let events = &session.state.events;
            let stop = |sm: &mut StorySmoke, c: &mut Commands, sig: String, text: String| {
                sm.note(format!("STOPPED: {text}"));
                sm.raise("triangle", sig, text, true);
                crate::flat_check::shoot(c, path.with_file_name("story-stopped.png"));
                sm.shots.push("story-stopped.png".into());
            };
            if sm.faulted {
                return;
            }
            if events.flag_get(FLAG_DEOXYS_AWAKENED) {
                // The eleventh touch woke DEOXYS: its battle is the script's, and the beat's flags say when it is over.
                next(sm);
            } else if s.game.map != map {
                if let Some(d) = route(&s.world, &at, map, None).and_then(|way| way.first().copied()) {
                    keys.press(arrow(d, &p));
                }
            } else {
                let num = match events.var_get(VAR_NUM) {
                    Ok(n) => n,
                    Err(e) => return stop(sm, &mut c, format!("triangle|{map}|var"), format!("VAR_DEOXYS_INTERACTION_NUM cannot be read: {e}")),
                };
                if sm.triangle.is_none() {
                    match story_smoke_after::triangle_plan(&s.world) {
                        Ok(plan) => sm.triangle = Some(plan),
                        Err(e) => return stop(sm, &mut c, format!("triangle|{map}|plan"), e),
                    }
                }
                if num < sm.triangle_num {
                    return stop(sm, &mut c, format!("triangle|{map}|reset"), format!("the triangle went back to its start: {} touches done, now {num}", sm.triangle_num));
                }
                sm.triangle_num = num;
                match sm.triangle_asked {
                    // A was pressed at this stage: wait for its script to begin, then to end.
                    Some((asked, false)) if asked == num => {
                        if field.active() {
                            sm.triangle_asked = Some((asked, true));
                        }
                        return;
                    }
                    Some((asked, true)) if asked == num => {
                        if !field.active() {
                            stop(sm, &mut c, format!("triangle|{map}|stayed"), format!("the touch at stage {num} left the stones where they were"));
                        }
                        return;
                    }
                    _ => sm.triangle_asked = None,
                }
                if field.active() {
                    return;
                }
                let Some(&(spot, face)) = sm.triangle.as_ref().and_then(|plan| plan.get(usize::from(num))) else {
                    return stop(sm, &mut c, format!("triangle|{map}|stage"), format!("no planned touch for stage {num}"));
                };
                match route(&s.world, &at, map, Some(spot)) {
                    Some(way) if !way.is_empty() => keys.press(arrow(way[0], &p)),
                    Some(_) if s.game.facing != face => keys.press(arrow(face, &p)),
                    Some(_) => {
                        keys.press(KeyCode::Space);
                        sm.triangle_asked = Some((num, false));
                    }
                    None => stop(sm, &mut c, format!("triangle|{map}|way"), format!("no way from {:?} to the touch cell {spot:?} of stage {num}", at.cell)),
                }
            }
        }
        Act::Push(map) => {
            let plan = if s.game.map == map { super::story_smoke_boulders::plan(&s.world, map, at.cell) } else { None };
            match plan {
                Some(presses) => {
                    sm.push_to = None;
                    keys.press(arrow(presses[0], &p));
                }
                None if s.game.map != map && sm.push_to.is_none() => {
                    if let Some(d) = route(&s.world, &at, map, None).and_then(|way| way.first().copied()) {
                        keys.press(arrow(d, &p));
                    }
                }
                None => {
                    // No push from where he stands: to a cell of the map from which one is, through other maps if need be (K16.4: the
                    // Seafoam Islands' B1F, whose boulder at 22,8 is reached from the ladder's part only through the 1F).
                    if sm.push_to.is_none_or(|c| s.game.map == map && at.cell == c) {
                        sm.push_to = super::story_smoke_boulders::spot(&s.world, map, &at);
                        if let Some(c) = sm.push_to {
                            sm.note(format!("no push from {} {:?}: to {c:?} on {map}, from where one is", at.map, at.cell));
                        }
                    }
                    match sm.push_to {
                        Some(c) => match route(&s.world, &at, map, Some(c)).and_then(|way| way.first().copied()) {
                            Some(d) => keys.press(arrow(d, &p)),
                            None => sm.push_to = None,
                        },
                        None => {
                            // What the act leaves (K19.2, BUG-a8d01daf: the 3F's boulder at (33, 18) was left with no note): each boulder of the
                            // map as the plan reads it.
                            let m = s.world.map(map);
                            let left: Vec<String> = m.npcs.iter().filter(|n| n.pushable()).map(|n| format!("{:?} (invisible {}, leaving {:?}, behaviour {:#x})", n.at, n.invisible, n.leaving, m.behavior(n.at))).collect();
                            sm.note(format!("no push left on {map} from {} {:?}; its boulders: {}", at.map, at.cell, left.join(", ")));
                            next(sm)
                        }
                    }
                }
            }
        }
        Act::Clear(map, (x, y)) => {
            let target = Cell(x, y);
            if s.game.map != map {
                // P02.5 (BUG-919c222c): a walk with no way said nothing and the stall watch alone stopped it; the act now says which.
                match route(&s.world, &at, map, None).and_then(|way| way.first().copied()) {
                    Some(d) => {
                        if sm.act_t % 600 == 1 {
                            sm.note(format!("on the way to {map} from {} {:?}: pressing {d:?}, facing {:?}", at.map, at.cell, s.game.facing));
                        }
                        keys.press(arrow(d, &p));
                    }
                    None if sm.act_t % 600 == 1 => sm.note(format!("no way from {} {:?} to {map}", at.map, at.cell)),
                    None => {}
                }
            } else if route(&s.world, &at, map, Some(target)).is_some() {
                next(sm);
            } else {
                match super::story_smoke_boulders::clear(&s.world, map, at.cell, target) {
                    Some(presses) => keys.press(arrow(presses[0], &p)),
                    None => {
                        if sm.act_t % 600 == 1 {
                            sm.note(format!("no pushes open the way from {:?} to {target:?} on {map}", at.cell));
                        }
                    }
                }
            }
        }
        Act::Unlock(maps, marker, target, who) => {
            // The walk plans on the act's maps as the game would load them (`UnlockWorld`), never on a floor's copy as it was left.
            let mut plan = sm.unlock_world.take().unwrap_or_else(|| UnlockWorld { world: s.world.clone(), key: None });
            plan.refresh(&s.world, &s.game.map, maps, &session.state, &session.data);
            let spots = [Cell(0, 1), Cell(0, -1), Cell(-1, 0), Cell(1, 0)];
            let reach: Option<(Option<Cell>, usize)> = {
                let (w, from) = (&plan.world, &at);
                match who {
                    None => route(w, from, target, None).map(|r| (r.first().copied(), r.len())),
                    Some(name) => goal_people(w, target, name)
                        .iter()
                        .flat_map(|c| spots.iter().filter_map(move |d| route(w, from, target, Some(c.offset(*d)))))
                        .min_by_key(|r| r.len())
                        .map(|r| (r.first().copied(), r.len())),
                }
            };
            match reach {
                Some((first, n)) => {
                    if (who.is_none() && n == 0) || (who.is_some() && at.map == target) {
                        next(sm);
                    } else if let Some(d) = first {
                        sm.statue = None;
                        keys.press(arrow(d, &p));
                    }
                }
                None => {
                    if sm.statue.is_none() {
                        let now = cells_hash(&s.world, maps);
                        if let (Some(then), Some(last)) = (sm.read_cells.take(), sm.last_statue.clone()) {
                            if then == now && !sm.spent.contains(&last) {
                                sm.note(format!("the {marker} sign at {:?} on {} opened nothing: it is not read again in this act", last.1, last.0));
                                sm.spent.push(last);
                            }
                        }
                        // Several floors (the Mansion): the sign the fewest reads to the goal start with (`unlock_plan`). One map (BLAINE's
                        // quiz, whose wrong answers open a door only through the trainer's battle): the nearest sign not read, as K17 played it.
                        let planned = if maps.len() > 1 { unlock_plan(&mut plan, &s.world, &session.state, &session.data, &at, maps, marker, target, who) } else { None };
                        if let Some((mp, c)) = &planned {
                            sm.note(format!("no way to {target} yet: the {marker} sign at {c:?} on {mp} is the first of the fewest reads that open one"));
                        }
                        let spent = sm.spent.clone();
                        let and_last: Vec<(String, Cell)> = spent.iter().cloned().chain(sm.last_statue.clone()).collect();
                        sm.statue = planned.or_else(|| unlock_sign(&plan.world, &at, maps, marker, &and_last)).or_else(|| unlock_sign(&plan.world, &at, maps, marker, &spent));
                        sm.talk_spot = None;
                        if sm.statue.is_none() && sm.act_t % 600 == 1 {
                            sm.note(format!("no way to {target} and no {marker} sign to read from {} {:?}", at.map, at.cell));
                            sm.no_sign += 1;
                            if sm.no_sign >= NO_SIGN_REPEATS && !sm.faulted {
                                let text = format!("no way to {target} and no {marker} sign to read from {} {:?}, said {} times in this act", at.map, at.cell, sm.no_sign);
                                sm.note(format!("STOPPED: {text}"));
                                sm.raise("no-way", format!("no-way|{}|{target}", at.map), text, true);
                                crate::flat_check::shoot(&mut c, path.with_file_name("story-stopped.png"));
                                sm.shots.push("story-stopped.png".into());
                                sm.finish_at = Some(sm.frames + 30);
                                return;
                            }
                        }
                    }
                    if let Some((mp, c)) = sm.statue.clone() {
                        if talk_who_on(sm, &plan.world, &s.game, &at, &mp, Who::SignAt(marker, c), &mut keys, &p) {
                            sm.note(format!("read the {marker} sign at {c:?} on {mp}"));
                            sm.read_cells = Some(cells_hash(&s.world, maps));
                            sm.last_statue = Some((mp, c));
                            sm.statue = None;
                            sm.talk_spot = None;
                        }
                    }
                }
            }
            if sm.act < beat.acts.len() && matches!(beat.acts.get(sm.act), Some(Act::Unlock(..))) {
                sm.unlock_world = Some(plan);
            }
        }
        Act::Talk(map, script) => {
            if talk(sm, &s, &at, map, script, &mut keys, &p) {
                next(sm);
            }
        }
        Act::Take(script) => {
            let map = sm.take_map.get_or_insert_with(|| s.game.map.clone()).clone();
            // A thing the map lists is taken as listed; an own scene's thing (the Power Plant's MELTAN ball, own-scenes.json) is not in the
            // world's copy of the map, only in the live field once its flags hold: it is taken as it stands (BUG-07c6b16b again, P15 round 132).
            let listed = s.world.map(&map).npcs.iter().any(|n| n.script.ends_with(script));
            let done = if listed { talk(sm, &s, &at, &map, script, &mut keys, &p) } else { talk_who(sm, &s, &at, &map, Who::Now(&field, script), &mut keys, &p) };
            if done {
                next(sm);
            }
        }
        Act::Meet(map, script) => match meet_step(sm.met, ran, sm.act_t) {
            MeetStep::Done => next(sm),
            MeetStep::Wait => {}
            MeetStep::Walk => {
                sm.met = None;
                if talk_who(sm, &s, &at, map, Who::Now(&field, script), &mut keys, &p) {
                    sm.met = Some(sm.act_t);
                }
            }
        },
        Act::Read(map, script) => {
            if talk_who(sm, &s, &at, map, Who::Sign(script), &mut keys, &p) {
                next(sm);
            }
        }
        Act::Lift(floor) => {
            sm.lift_to = Some(floor);
            if talk_who(sm, &s, &at, "silph_co_elevator", Who::Sign("FloorSelect"), &mut keys, &p) {
                next(sm);
            }
        }
        Act::Cans => {
            if sm.act_t % 600 == 1 {
                sm.note(format!("gym switches: temp vars {:?} {:?}, flag temp1 {}, both {}", session.state.events.var_get(0x4000), session.state.events.var_get(0x4001), session.state.events.flag_get(1), session.state.events.flag_get(0x264)));
            }
            if cans(sm, &s, &at, &mut keys, &p) {
                next(sm);
            }
        }
        Act::Teach => {
            if teach(sm, &session, &menu, &bag, &bag_shown, &team, &mut keys) {
                next(sm);
            }
        }
        Act::CutDoor(map, (x, y)) => {
            let shut = !menu.open && !bag.open && !team.open;
            let opened = session.state.events.flag_get(firered_native_prototype::field_move::FLAG_USED_CUT_ON_RUIN_VALLEY_BRAILLE);
            let stand = Cell(x, y);
            if sm.teach.wait > 0 {
                sm.teach.wait -= 1;
            } else if opened && shut {
                next(sm);
            } else if shut && !opened && s.game.script_locked {
            } else if shut && !opened && (s.game.map != map || s.game.position != stand) {
                match route(&s.world, &at, map, Some(stand)) {
                    Some(path) if !path.is_empty() => keys.press(arrow(path[0], &p)),
                    Some(_) => {}
                    None => {
                        if sm.act_t % 600 == 1 {
                            sm.note(format!("no way from {} {:?} to {map} {:?}", at.map, at.cell, stand));
                        }
                    }
                }
            } else if shut && !opened && s.game.facing != firered_native_prototype::NORTH {
                // The door's cell is a wall: the arrow only turns the player to face it.
                keys.press(arrow(firered_native_prototype::NORTH, &p));
                sm.teach.wait = 8;
            } else {
                if let Some(note) = &team.note {
                    if *note != sm.teach.note {
                        sm.teach.note = note.clone();
                        sm.note(format!("CUT on the door: the party card says {note:?}"));
                    }
                }
                let rules_cut = firered_native_prototype::field_move::CUT;
                let cutters: Vec<bool> = session.state.party.iter().map(|m| super::team_screen::card_moves(&session.data, m).contains(&rules_cut)).collect();
                let screen = DoorScreen {
                    menu: menu.open,
                    on_pokemon: menu.current(!session.state.party.is_empty(), session.state.events.flag_get(super::pokedex_screen::POKEDEX_FLAG)) == Some(super::start_menu::Entry::Pokemon),
                    bag: bag.open,
                    team: team.open,
                    card: match team.mode {
                        super::team_screen::Mode::List => DoorCard::List,
                        super::team_screen::Mode::Actions(i) => DoorCard::Actions(i),
                        super::team_screen::Mode::HmMenu(i) => DoorCard::Hm(i),
                        _ => DoorCard::Other,
                    },
                    cursor: team.cursor,
                    cutter: cutters.iter().position(|c| *c),
                    hm_button: team.actions.iter().position(|a| *a == super::team_screen::Action::Hm),
                    cut_row: team.hm_moves.iter().position(|k| *k == rules_cut),
                    opened,
                };
                if let Some(key) = door_key(&screen) {
                    keys.press(key);
                    sm.teach.wait = 14;
                }
            }
        }
        Act::Smash(map, (x, y)) => {
            let rock = Cell(x, y);
            // The rock stands while the map's actors list it present; before the map is loaded it is not known (the walk goes on).
            let standing = field.actors.map == map && field.actors.actors.iter().any(|a| a.present && a.at == rock && a.object.script.ends_with("RockSmash"));
            if s.game.map == map && field.actors.map == map && !standing {
                next(sm);
            } else if sm.met.is_some_and(|t| sm.act_t < t + MEET_WAIT) {
                // The press is taken or not: wait for its script before pressing again.
            } else if talk_who(sm, &s, &at, map, Who::At("RockSmash", rock), &mut keys, &p) {
                sm.met = Some(sm.act_t);
            }
        }
        Act::Waterfall(map) => {
            let climbed = s.game.map == map && !s.game.climbing && s.game.surf.is_some() && sm.said.iter().any(|l| l.contains("used waterfall"));
            if climbed {
                next(sm);
            } else if sm.met.is_some_and(|t| sm.act_t < t + MEET_WAIT) {
                // The press is taken or not: wait for the climb before pressing again.
            } else if s.game.map != map {
                // On the way to the map: by sea (the foot of the fall is water), as Sail goes, with the jump onto the water as Sail does it (P03, BUG-b598c2a0: from the town's quay the press was an arrow only).
                if let Some(d) = route_surfing(&s.world, &at, map, None).and_then(|w| w.first().copied()) {
                    let wet = |c: Cell| s.world.destination(&at.map, c).is_some_and(|(m, to)| firered_native_prototype::surfable_behavior(s.world.map(&m).behavior(to)));
                    if s.game.surf.is_none() && !wet(at.cell) && wet(at.cell.offset(d)) {
                        if s.game.facing != d {
                            keys.press(arrow(d, &p));
                        } else if sm.frames % 14 == 0 {
                            keys.press(KeyCode::Space);
                        }
                    } else {
                        keys.press(arrow(d, &p));
                    }
                }
            } else {
                let feet = waterfall_feet(s.world.map(map));
                let way = feet.iter().filter_map(|f| route_surfing(&s.world, &at, map, Some(*f)).map(|w| (w.len(), *f, w))).min_by_key(|x| x.0);
                match way {
                    Some((_, _, path)) if !path.is_empty() => {
                        let d = path[0];
                        let wet = |c: Cell| s.world.destination(&at.map, c).is_some_and(|(m, to)| firered_native_prototype::surfable_behavior(s.world.map(&m).behavior(to)));
                        if s.game.surf.is_none() && !wet(at.cell) && wet(at.cell.offset(d)) {
                            // The jump onto the water, as Sail does it.
                            if s.game.facing != d {
                                keys.press(arrow(d, &p));
                            } else if sm.frames % 14 == 0 {
                                keys.press(KeyCode::Space);
                            }
                        } else {
                            keys.press(arrow(d, &p));
                        }
                    }
                    Some(_) if s.game.surf.is_some() && s.game.facing != firered_native_prototype::NORTH => keys.press(arrow(firered_native_prototype::NORTH, &p)),
                    Some(_) if s.game.surf.is_some() => {
                        keys.press(KeyCode::Space);
                        sm.met = Some(sm.act_t);
                    }
                    Some(_) => {}
                    None => {
                        if sm.act_t % 600 == 1 {
                            sm.note(format!("no way by sea from {} {:?} to a waterfall's foot on {map}", at.map, at.cell));
                        }
                    }
                }
            }
        }
        Act::ThinIce(map, (x, y), below) => {
            let target = Cell(x, y);
            if at.map == below {
                next(sm);
            } else if at.map == map && at.cell == target {
                // On the cracked ice: off it to a cell that is not thin ice, then back on.
                let off = [firered_native_prototype::NORTH, firered_native_prototype::SOUTH, firered_native_prototype::WEST, firered_native_prototype::EAST]
                    .into_iter()
                    .find(|d| step(&s.world, &at, *d).is_some_and(|n| n.map == at.map && !firered_native_prototype::specials_rest::ICE_COORDS.contains(&(n.cell.0, n.cell.1))));
                if let Some(d) = off {
                    keys.press(arrow(d, &p));
                }
            } else {
                match route(&s.world, &at, map, Some(target)) {
                    Some(path) if !path.is_empty() => keys.press(arrow(path[0], &p)),
                    Some(_) => {}
                    None => {
                        if sm.act_t % 600 == 1 {
                            sm.note(format!("no way from {} {:?} to the thin ice {:?} of {map}", at.map, at.cell, target));
                        }
                    }
                }
            }
        }
        Act::Ferry(map, script, row) => {
            sm.pick = Some(row);
            if talk(sm, &s, &at, map, script, &mut keys, &p) {
                next(sm);
                sm.pick = Some(row);
            }
        }
        Act::Floor(label) => {
            sm.pick = Some(label);
            if talk_who(sm, &s, &at, "rocket_hideout_elevator", Who::Sign("_FloorSelect"), &mut keys, &p) {
                // The sign is read: the script runs on its own (the list is answered at the row picked), and the beat goes on to the door.
                next(sm);
                sm.pick = Some(label);
            }
        }
        Act::LiftDoor => {
            let doors = s.world.map(&at.map).dynamic_warps.clone();
            if doors.is_empty() {
                next(sm);
            } else if let Some(way) = doors.iter().filter_map(|d| route(&s.world, &at, &at.map, Some(*d))).min_by_key(|w| w.len()) {
                keys.press(arrow(way.first().copied().unwrap_or(firered_native_prototype::SOUTH), &p));
            }
        }
        Act::TownMap => {
            if town_map(sm, &session, &menu, &bag, &bag_shown, &town, &mut keys) {
                next(sm);
            }
        }
        Act::Fly(to) => {
            if fly_by_map(sm, &session, &s, &menu, &town, &mut keys, to) {
                next(sm);
            }
        }
        Act::Sprint(map, cell) => {
            if sm.sprint.len() >= SPRINT_STEPS {
                let line = format!(
                    "B held for {} steps on {}: ticks per step {:?}; the movement gate {}, the player's flag {}",
                    sm.sprint.len(), s.game.map, sm.sprint, s.game.running_shoes, session.state.has_running_shoes()
                );
                sm.note(line);
                next(sm);
            } else {
                match route(&s.world, &at, map, cell.map(|(x, y)| Cell(x, y))) {
                    Some(path) if path.is_empty() => next(sm),
                    Some(path) => {
                        keys.press(KeyCode::ShiftLeft);
                        keys.press(arrow(path[0], &p));
                    }
                    None => {
                        if sm.act_t % 600 == 1 {
                            sm.note(format!("no way from {} {:?} to {map}", at.map, at.cell));
                        }
                    }
                }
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
            // The nearest one is not always one the walk reaches (P02.3 on fa47bb9, BUG-a5646a91: JOCELYN, nearest on Mt. Ember's far side of the
            // boulders, was walked to forever while the two Rockets of the beat stood in reach): the nearest one a talk spot of which is reached, kept
            // for 120 frames; the nearest alone when none is.
            let kept = sm.spar_pick.as_ref().filter(|(b, a, sc)| (*b, *a) == (sm.beat, sm.act) && open.iter().any(|st| &st.script == sc)).map(|(_, _, sc)| sc.clone());
            let pick = match kept {
                Some(sc) if sm.act_t % 120 != 1 => Some(sc),
                _ => {
                    let people: Vec<(Cell, String)> = open.iter().map(|st| (Cell(st.at.0, st.at.1), st.script.clone())).collect();
                    spar_pick(&s.world, &map, &at, &people)
                }
            };
            sm.spar_pick = pick.clone().map(|sc| (sm.beat, sm.act, sc));
            match open.iter().find(|st| Some(&st.script) == pick.as_ref()) {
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
        Act::Buy(mart) => {
            let want = story_buy::want_at(mart);
            let (held, _) = mart_plan(&session, &shop.shop, want);
            // P10 round 116 (BUG-1983d6ac): inside a League room (the doors shut behind him) there is no way to the Plateau's Mart: the act is passed, not waited for for ever.
            let no_way = no_way_to(&s.world, &at, mart);
            if sm.shopped || held >= want || no_way {
                sm.shopped = sm.shopped || !no_way;
                next(sm);
            } else {
                talk(sm, &s, &at, mart, "Clerk", &mut keys, &p);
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
                        // After a loss the lead is trained two levels past what lost.
                        let lead = session.state.party.first().map_or(0, |m| m.level);
                        let l = if sm.losses > 0 { l.max(retrain_level(lead)) } else { l };
                        sm.note(line);
                        sm.goal_level = Some(l);
                        l
                    }
                    Err(e) => {
                        sm.note(format!("training rule could not be read: {e}"));
                        if sm.retrain.take().is_none() {
                            next(sm);
                        }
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
            if goal_met(lead, level) {
                sm.grass = None;
                if sm.retrain.take().is_some() {
                    // The training after a lost battle is done: the beat's own act is played again from its start.
                    (sm.act_t, sm.goal_level, sm.talk_spot) = (0, None, None);
                } else {
                    next(sm);
                }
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
                } else if person_now(&field, &at.map, "CutTree", at.cell).is_some() {
                    // As `Go` does: a Cut tree that grew back at the map's load shuts the way to the training place, and a player cuts it again.
                    let here = at.map.clone();
                    talk(sm, &s, &at, &here, "CutTree", &mut keys, &p);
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
                    // Route 9's tree stands between the way in and all of its grass, and grows back at every map load (K07): a player cuts it again.
                    if person_now(&field, &at.map, "CutTree", at.cell).is_some() {
                        let here = at.map.clone();
                        talk(sm, &s, &at, &here, "CutTree", &mut keys, &p);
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

/// The Vermilion Gym's switches as a player finds them (0.13.0 T-5, T-1): one trash can read at a time, what it says known from the
/// lines the game said, never from its variables. Nothing says which can holds a switch, so the first is looked for can by can, nearest
/// first; the second is always beside the first, so only the cans beside it are read; a miss resets both locks and the cans change, so
/// the player starts again. True when a line said the second lock opened.
fn cans(sm: &mut StorySmoke, s: &Simulation, at: &At, keys: &mut ButtonInput<KeyCode>, p: &super::Preferences) -> bool {
    const GYM: &str = "vermilion_gym";
    if s.game.map != GYM {
        if let Some(d) = route(&s.world, at, GYM, None).and_then(|way| way.first().copied()) {
            keys.press(arrow(d, p));
        }
        return false;
    }
    if sm.cans.pending.is_some() && sm.said.len() <= sm.cans.mark && sm.cans.wait < 60 {
        sm.cans.wait += 1;
        return false;
    }
    if let Some(n) = sm.cans.pending.take() {
        let said = sm.said[sm.cans.mark.min(sm.said.len())..].join(" ");
        if said.contains("second electric lock opened") {
            sm.cans.done = true;
            sm.note(format!("trash can {n}: the second lock opened"));
        } else if said.contains("locks were reset") {
            sm.cans.first = None;
            sm.beat_t = 0; // a lock opened or reset is progress: the beat's clock starts again (one guess at the second can per first, a third of the time right)
            sm.cans.tried.clear();
            sm.note(format!("trash can {n}: only trash, the locks were reset (the cans have changed)"));
        } else if said.contains("first electric lock opened") {
            sm.cans.first = Some(n);
            sm.beat_t = 0; // a lock opened or reset is progress: the beat's clock starts again (one guess at the second can per first, a third of the time right)
            sm.cans.tried.clear();
            sm.cans.tried.push(n);
            sm.note(format!("trash can {n}: the first lock opened"));
        } else {
            sm.cans.tried.push(n);
            sm.note(format!("trash can {n}: {}", if said.is_empty() { "nothing was said" } else { "only trash" }));
        }
    }
    if sm.cans.done {
        return true;
    }
    let cans: Vec<(usize, Cell)> = s
        .world
        .map(GYM)
        .signs
        .iter()
        .filter_map(|g| g.script.rsplit_once("_TrashCan").and_then(|(_, n)| n.parse::<usize>().ok()).map(|n| (n, g.at)))
        .collect();
    // The second switch is beside the first in FireRed's own grid of 15 cans (SetVermilionTrashCans: five to a row, the next is +1 in the
    // row, the one below +5; never across a row's end). The numbers are the cans' own, not their cells (the rows are not two cells apart).
    let beside = |n: usize| match sm.cans.first {
        Some(f) => n.abs_diff(f) == 5 || (n.abs_diff(f) == 1 && (n - 1) / 5 == (f - 1) / 5),
        None => true,
    };
    let mut open: Vec<(usize, Cell)> = cans.iter().copied().filter(|(n, _)| !sm.cans.tried.contains(n) && beside(*n)).collect();
    open.sort_by_key(|(_, c)| (c.0 - at.cell.0).abs() + (c.1 - at.cell.1).abs());
    let Some(&(n, _)) = open.first() else {
        // Every can that could hold it was read and none did: read them again (a reading that said nothing is not a miss).
        sm.cans.tried.clear();
        if let Some(f) = sm.cans.first {
            sm.cans.tried.push(f);
        }
        return false;
    };
    let label = format!("_TrashCan{n}");
    if talk_who(sm, s, at, GYM, Who::Sign(&label), keys, p) {
        sm.cans.pending = Some(n);
        sm.talk_spot = None; // the next can is another person: its own spot, not the last one's
        sm.cans.mark = sm.said.len();
        sm.cans.wait = 0;
    }
    false
}

/// FireRed's repel counter (VAR_REPEL_STEP_COUNT): above 0 a REPEL is active.
const VAR_REPEL_STEP_COUNT: u16 = 0x4020;

/// Whether a REPEL is active in the state.
fn repel_active(session: &persistence::Session) -> bool {
    session.state.events.var_get(VAR_REPEL_STEP_COUNT).unwrap_or_else(|e| panic!("VAR_REPEL_STEP_COUNT (0x4020) cannot be read: {e}")) != 0
}

/// Uses a MAX REPEL through the bag when none is active and the bag holds one (D-1029). True while it holds the frame (its keys, the menus it
/// opened still to be shut); false when there is nothing to do. Each frame it reads the screens as they are and presses the one key that
/// goes on from there (the keys are released every frame): no count of frames stands in for a screen. A screen the BAG should not be on, an
/// item the ITEMS pocket does not list, or a USE that leaves no REPEL working stops the run with a named error.
pub(super) fn repel(
    state: &mut RepelUse,
    session: &persistence::Session,
    menu: &super::start_menu::StartMenu,
    bag: &super::bag_screen::BagScreen,
    team: &super::team_screen::Team,
    keys: &mut ButtonInput<KeyCode>,
) -> bool {
    let shut = !menu.open && !bag.open && !team.open;
    if !state.going {
        if repel_active(session) || !has_item(session, "ITEM_MAX_REPEL") {
            return false;
        }
        state.going = true;
    }
    if repel_active(session) {
        // Used: B leaves the line, the list, the pocket and the menu in turn.
        if shut {
            state.going = false;
            return false;
        }
        keys.press(KeyCode::Escape);
        return true;
    }
    if bag.open {
        if let super::bag_screen::Mode::Message(line) = &bag.mode {
            panic!("using MAX REPEL: USE in the BAG said {line:?} and VAR_REPEL_STEP_COUNT is still 0");
        }
        // The ITEMS pocket (0); the pockets turn with E.
        if bag.pocket != 0 {
            keys.press(KeyCode::KeyE);
            return true;
        }
        let id = *session.data.ids.get("ITEM_MAX_REPEL").unwrap_or_else(|| panic!("using MAX REPEL: the game's data has no ITEM_MAX_REPEL"));
        let want = super::bag_screen::items(session, 0)
            .iter()
            .position(|(item, _)| *item == id)
            .unwrap_or_else(|| panic!("using MAX REPEL: the state holds one but the ITEMS pocket does not list it"));
        match &bag.mode {
            // A on the item opens its choices (USE first), A on USE uses it.
            super::bag_screen::Mode::Actions(_) => keys.press(KeyCode::Space),
            super::bag_screen::Mode::List if bag.cursors[0] < want => keys.press(KeyCode::ArrowDown),
            super::bag_screen::Mode::List if bag.cursors[0] > want => keys.press(KeyCode::ArrowUp),
            super::bag_screen::Mode::List => keys.press(KeyCode::Space),
            other => panic!("using MAX REPEL: the BAG is on {other:?}, which the act never opens"),
        }
    } else if menu.open {
        let has_dex = session.state.events.flag_get(super::pokedex_screen::POKEDEX_FLAG);
        if menu.current(!session.state.party.is_empty(), has_dex) == Some(super::start_menu::Entry::Bag) {
            keys.press(KeyCode::Space);
        } else {
            keys.press(KeyCode::ArrowDown);
        }
    } else {
        keys.press(KeyCode::Enter);
    }
    true
}

/// Whether the Repel act may run at act `at` of a beat: not for the teaching, and not while the beat has a Train act still to play (at `at` or
/// after), because a repel used by an earlier act lasts 250 steps into the training and keeps away the wild battles it needs.
fn repel_allowed(acts: &[Act], at: usize) -> bool {
    !matches!(acts.get(at), Some(Act::Teach)) && !acts.iter().skip(at).any(|a| matches!(a, Act::Train(..)))
}

/// The highest level a Pokémon reaches (include/constants/pokemon.h 187, MAX_LEVEL).
const MAX_LEVEL: u8 = 100;

/// The level the lead trains to after a lost battle: two past his own, never past MAX_LEVEL. A level-100 lead (the fast team's MEWTWO) can
/// gain none, so his goal is met at once and the fight is played again with the team the white-out healed (K11.2, BUG-7395570d: 102 was
/// a goal no training meets).
fn retrain_level(lead: u8) -> u8 {
    lead.saturating_add(2).min(MAX_LEVEL)
}

/// Whether the training goal is met: the lead's level is AT or ABOVE the level the rule names (D-1029: a lead above it, a given MEWTWO, trains no more).
fn goal_met(lead: u8, level: u8) -> bool {
    lead >= level
}

/// The first party card the chooser marks ABLE (None when none is).
fn able_card(verdicts: &[Option<&str>]) -> Option<usize> {
    verdicts.iter().position(|v| *v == Some("ABLE"))
}

/// CUT taught from the HM, as a player does it, by the keys (0.13.0 T-3, T-1): START opens the menu, the cursor goes to the
/// BAG, the KEY ITEMS pocket, the TM CASE, USE; the TM CASE lists the HM, USE again; the party card asks who (the first card the chooser marks
/// ABLE, D-1029), and A goes on through the questions (a full set of moves: the first is forgotten). True when a Pokémon of the team knows CUT
/// and every menu is shut.
/// What the party card shows to `door_key`, as plain values.
#[derive(Clone, Copy, Debug, PartialEq)]
enum DoorCard {
    List,
    Actions(usize),
    Hm(usize),
    Other,
}

/// The screens `door_key` reads (Act::CutDoor): which are up, the card's mode and cursor, the first card that lists CUT, the place of the HM
/// button among the highlighted card's buttons and of CUT among its HM rows.
#[derive(Clone, Copy, Debug)]
struct DoorScreen {
    menu: bool,
    on_pokemon: bool,
    bag: bool,
    team: bool,
    card: DoorCard,
    cursor: usize,
    cutter: Option<usize>,
    hm_button: Option<usize>,
    cut_row: Option<usize>,
    opened: bool,
}

/// The key a player presses next to use CUT on the door from the party card, or none: START, POKEMON, the cursor to a Pokemon that knows CUT and
/// A, the row of the buttons to HM and A, the HM list to CUT and A; every menu shut with B once the door is open, and when no card lists CUT.
fn door_key(d: &DoorScreen) -> Option<KeyCode> {
    let toward = |at: usize, want: usize, less: KeyCode, more: KeyCode| match at.cmp(&want) {
        std::cmp::Ordering::Less => less,
        std::cmp::Ordering::Greater => more,
        std::cmp::Ordering::Equal => KeyCode::Space,
    };
    if d.opened || d.bag {
        return Some(KeyCode::Escape);
    }
    if d.team {
        let Some(cutter) = d.cutter else { return Some(KeyCode::Escape) };
        return Some(match d.card {
            DoorCard::List => toward(d.cursor, cutter, KeyCode::ArrowDown, KeyCode::ArrowUp),
            DoorCard::Actions(i) => match d.hm_button {
                Some(hm) => toward(i, hm, KeyCode::ArrowRight, KeyCode::ArrowLeft),
                None => KeyCode::Escape,
            },
            DoorCard::Hm(i) => match d.cut_row {
                Some(row) => toward(i, row, KeyCode::ArrowDown, KeyCode::ArrowUp),
                None => KeyCode::Escape,
            },
            DoorCard::Other => KeyCode::Escape,
        });
    }
    if d.menu {
        return Some(if d.on_pokemon { KeyCode::Space } else { KeyCode::ArrowDown });
    }
    Some(KeyCode::Enter)
}

fn teach(
    sm: &mut StorySmoke,
    session: &persistence::Session,
    menu: &super::start_menu::StartMenu,
    bag: &super::bag_screen::BagScreen,
    shown: &super::bag_draw::BagDraw,
    team: &super::team_screen::Team,
    keys: &mut ButtonInput<KeyCode>,
) -> bool {
    if let Some(note) = &team.note {
        if *note != sm.teach.note {
            sm.teach.note = note.clone();
            sm.note(format!("teaching CUT: the party card says {note:?}"));
        }
    }
    if sm.teach.wait > 0 {
        sm.teach.wait -= 1;
        return false;
    }
    let shut = !menu.open && !bag.open && !team.open;
    if knows_move(session, "MOVE_CUT") {
        if shut {
            return true;
        }
        // B leaves a line, a list, a pocket and the menu in turn.
        keys.press(KeyCode::Escape);
        sm.teach.wait = 14;
        return false;
    }
    if team.open {
        // The chooser and the lines after it. A card the party screen marks ABLE (D-1029: the lead cannot always learn the move; the chooser's
        // own word, `pokemon_screen::verdict`): the cursor goes to the first one and A is pressed there. Lines after the pick (no chooser) take A.
        let rules = session.state.rules();
        let verdicts: Vec<Option<&'static str>> = session.state.party.iter().map(|p| super::pokemon_screen::verdict(team, &session.data, p, rules)).collect();
        if verdicts.iter().all(Option::is_none) {
            keys.press(KeyCode::Space);
        } else if let Some(able) = able_card(&verdicts) {
            match team.cursor.cmp(&able) {
                std::cmp::Ordering::Less => keys.press(KeyCode::ArrowDown),
                std::cmp::Ordering::Greater => keys.press(KeyCode::ArrowUp),
                std::cmp::Ordering::Equal => keys.press(KeyCode::Space),
            }
        } else {
            if !sm.teach.no_able {
                sm.teach.no_able = true;
                sm.note("teaching CUT: no party card is marked ABLE".to_string());
            }
            keys.press(KeyCode::Escape);
        }
        sm.teach.wait = 14;
    } else if bag.open {
        if shown.shown.pocket == "TM CASE" {
            // The HM is the first row: A, then USE.
            keys.press(KeyCode::Space);
            sm.teach.wait = 14;
        } else if bag.pocket != 1 {
            keys.press(KeyCode::KeyE);
            sm.teach.wait = 8;
        } else {
            let case = session.data.ids.get("ITEM_TM_CASE").copied();
            let want = super::bag_screen::items(session, 1).iter().position(|(id, _)| Some(*id) == case);
            match want {
                None => {
                    if !sm.teach.no_case {
                        sm.teach.no_case = true;
                        sm.note("teaching CUT: no TM CASE in the KEY ITEMS pocket".to_string());
                    }
                    keys.press(KeyCode::Escape);
                    sm.teach.wait = 14;
                }
                Some(w) if bag.cursors[1] < w => {
                    keys.press(KeyCode::ArrowDown);
                    sm.teach.wait = 6;
                }
                Some(w) if bag.cursors[1] > w => {
                    keys.press(KeyCode::ArrowUp);
                    sm.teach.wait = 6;
                }
                Some(_) => {
                    // A on the TM CASE opens its choices, A on USE opens its list.
                    keys.press(KeyCode::Space);
                    sm.teach.wait = 14;
                }
            }
        }
    } else if menu.open {
        let has_dex = session.state.events.flag_get(super::pokedex_screen::POKEDEX_FLAG);
        if menu.current(!session.state.party.is_empty(), has_dex) == Some(super::start_menu::Entry::Bag) {
            keys.press(KeyCode::Space);
            sm.teach.wait = 20;
        } else {
            keys.press(KeyCode::ArrowDown);
            sm.teach.wait = 8;
        }
    } else {
        keys.press(KeyCode::Enter);
        sm.teach.wait = 20;
    }
    false
}

/// The Center a run that played the chain from its start holds when it reaches act `act` of the chain's beat `at`: the Center of the
/// last Heal or Train act before that act (the beat's own earlier acts, then the beats before it). A resumed run starts with none, so a
/// weak player never went to heal (K11.2, BUG-7395570d: resumed in "Into Fuchsia's Gym" past its Heal acts, MEWTWO spent its PP on the
/// gym's six trainers and met KOGA with STRUGGLE). By the beat's place, not its name: "Healed at Fuchsia's Center" is two beats.
fn last_center(at: usize, act: usize) -> Option<&'static str> {
    let all = chain();
    if at >= all.len() {
        return None;
    }
    let center = |a: &Act| match a {
        Act::Heal(c) | Act::Train(_, _, c) => Some(*c),
        _ => None,
    };
    let acts = all[at].acts;
    acts[..act.min(acts.len())].iter().rev().find_map(center).or_else(|| all[..at].iter().rev().find_map(|b| b.acts.iter().rev().find_map(center)))
}

/// The last training place the chain names before the beat of this name: the map and the Center of the last Train act of the beats before it.
fn last_training(beat: &str) -> Option<(&'static str, &'static str)> {
    let all = chain();
    let before = all.iter().position(|b| b.name == beat).unwrap_or(all.len());
    all[..before].iter().rev().find_map(|b| b.acts.iter().rev().find_map(|a| if let Act::Train(map, _, center) = a { Some((*map, *center)) } else { None }))
}

/// The training a resumed run plays on with (FR3D_STORY_TRAIN_TO, the `train_to` of the cut run's story-progress.json): the level the Train act
/// the clock cut trained to, which after a lost battle is two levels past the lead that lost. The rule's own level (the trainer's top) is not
/// that: a run resumed without it fought again at the level that had lost (K02.2, 12-14: BULBASAUR lost to the Route 22 rival at Lv10 in K02.1,
/// the cut came while it trained to 12, and K02.2 began by fighting him at Lv10 again). The level goes to the Train act the run resumes at
/// (`goal_level`, read as given); a run resumed at an act that is no Train act was cut while it trained after a loss in a beat with no training
/// of its own, and trains first at the last place the chain trained before that beat (`retrain`), as the loss had it. No value: no training given.
fn resume_training(beat: Option<&Beat>, act: usize, raw: &str) -> Result<(Option<u8>, Option<Act>), String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok((None, None));
    }
    let Ok(level) = raw.parse::<u8>() else {
        return Err(format!("FR3D_STORY_TRAIN_TO is no level ({raw:?}): the run could not be read"));
    };
    let Some(beat) = beat else { return Ok((None, None)) };
    // A beat that trains (a loss in it goes back to its own Train act): the level is that act's alone, given when the run resumes at it.
    if beat.acts.iter().any(|a| matches!(a, Act::Train(..))) {
        return Ok((matches!(beat.acts.get(act), Some(Act::Train(..))).then_some(level), None));
    }
    Ok((None, last_training(beat.name).map(|(map, center)| Act::Train(map, Goal::Level(level), center))))
}

/// The act a resumed run starts at: the saved `act` (0 is the beat's first act, which is also what no value means). A number past the beat's last act
/// (the beat's acts were edited since the save: P03 round 99, "act 2 of 2") restarts the beat at its first act and says so; a value that is no number
/// ends the run with the words that say so, not a run from the wrong place.
fn resume_act(raw: &str, acts: usize) -> Result<usize, String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(0);
    }
    match raw.parse::<usize>() {
        Ok(a) if a < acts => Ok(a),
        Ok(a) => {
            eprintln!("[story-smoke] resume: the saved act {a} is past the beat's {acts} acts (its acts changed since the save): the beat restarts at its first act");
            Ok(0)
        }
        _ => Err(format!("FR3D_STORY_ACT names no act of the beat the run starts at ({raw:?}, the beat has {acts}): the run could not be read")),
    }
}

/// Whether a screen the player opened is still up: the start menu, the BAG, the party card, or the town map (open, or closed this
/// frame). A beat is not reached while one is (K02, BUG-c2b79893: "The TOWN MAP opened from the BAG" counted as reached with the map
/// still open, the walk to Route 22 began, and its Down presses moved the map's cursor instead of the player).
fn a_menu_is_up(menu: bool, bag: bool, team: bool, town_map: bool) -> bool {
    menu || bag || team || town_map
}

/// The ways between two maps a leg goes through, waiting for their picture. A way is a map change, whatever its kind (a door, stairs, a ladder,
/// a hole, a warp pad): the look sheet is where a reader sees whether it reads as that.
#[derive(Default)]
pub(super) struct WayPictures {
    /// (map left, map arrived at) of each change not pictured yet.
    waiting: Vec<(String, String)>,
    /// Pictures taken so far (numbers the files).
    taken: usize,
}

/// One picture asked for: the file (way-NNN-<first map left>-<last map arrived at>.png) and what it is of, every map change since the last one.
pub(super) struct WayPicture {
    pub file: String,
    pub what: String,
}

impl WayPictures {
    fn changed(&mut self, from: &str, to: &str) {
        self.waiting.push((from.to_string(), to.to_string()));
    }

    /// The picture for the changes waiting (the caller says the screen is lit). Several changes before one lit frame (a way through straight to
    /// another way) are one picture of where the player came out, and its text says each of them.
    fn take(&mut self) -> Option<WayPicture> {
        let (first, last) = (self.waiting.first()?.0.clone(), self.waiting.last()?.1.clone());
        let what = self.waiting.iter().map(|(a, b)| format!("{a} to {b}")).collect::<Vec<_>>().join(", then ");
        self.waiting.clear();
        self.taken += 1;
        Some(WayPicture { file: format!("way-{:03}-{first}-{last}.png", self.taken), what })
    }
}

/// What a story picture was asked for on: the beat, the map the game had loaded and the screen that was up (written to the result, so a picture
/// is read against what the game said it showed).
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub(super) struct StillState {
    pub beat: String,
    pub map: String,
    pub screen: &'static str,
}

impl StillState {
    fn of(beat: &str, map: &str, screen: &'static str) -> Self {
        StillState { beat: beat.to_string(), map: map.to_string(), screen }
    }
}

/// The screen that is up over the field, by the game's own flags.
fn picture_screen(battle: bool, dialogue: bool, menu: bool, bag: bool, team: bool, town_map: bool) -> &'static str {
    if battle {
        "battle"
    } else if town_map {
        "town map"
    } else if bag {
        "bag"
    } else if team {
        "team"
    } else if menu {
        "start menu"
    } else if dialogue {
        "dialogue"
    } else {
        "field"
    }
}

/// The leg's A press while a line or a script is up: one in 14 frames, once the town map allows it, and never on the frame a still is asked for
/// (the picture is taken at the end of that frame; a press then turns the printed page first and the still shows the next one).
fn space_press_due(frame: u32, talking: bool, town_map_allows: bool, still_now: bool) -> bool {
    frame % 14 == 0 && talking && town_map_allows && !still_now
}

/// A still is due only for the frame whose beat check said so: this runs before `drive` every frame, so a frame `drive` leaves early (files
/// loading, the naming screen, the lab picture) asks for no picture, and `take_still` finds nothing due on it.
pub(super) fn forget_due_still(mut sm: ResMut<StorySmoke>) {
    sm.still_due = None;
}

/// The still of the beat `drive` said is due, on the frame the box shows a whole line (this runs after the box's update, so the printer is the
/// one the picture shows). A line or page still printing waits for a later frame; a page printed and waiting for its key is whole.
pub(super) fn take_still(
    mut c: Commands,
    mut sm: ResMut<StorySmoke>,
    s: Res<Simulation>,
    printer: Res<super::field_hud::BoxPrinter>,
    evo: Res<super::evolution_screen::Evolution>,
    battle: Res<super::battle_screen::Screen>,
    (menu, bag, team, town): (Res<super::start_menu::StartMenu>, Res<super::bag_screen::BagScreen>, Res<super::team_screen::Team>, Res<super::town_map_screen::TownMapScreen>),
) {
    let sm = &mut *sm;
    let Some(due) = sm.still_due else { return };
    let Some(path) = sm.result.clone() else { return };
    if sm.still_beat == Some(due) || evolution_up(&evo) || !the_line_is_whole(s.game.dialogue.is_some(), &printer) {
        return;
    }
    let shot = format!("story-{:02}.png", due + 1);
    crate::flat_check::shoot(&mut c, path.with_file_name(&shot));
    sm.still_states.push(StillState::of(sm.beats[due].name, &s.game.map, picture_screen(battle.active, s.game.dialogue.is_some(), menu.open, bag.open, team.open, town.blocks_field())));
    sm.shots.push(shot);
    sm.still_beat = Some(due);
    sm.still_due = None;
}

/// Whether the after-battle evolution scene is up or still to come (a team slot waits in the queue).
fn evolution_up(evo: &super::evolution_screen::Evolution) -> bool {
    evo.blocks_field() || !evo.queue.is_empty()
}

/// Whether a beat counts as reached: the screen is free of a line, a script, a battle and a menu, the beat's own condition holds, and its still
/// has been asked for (a still that waits for the evolution scene or the line holds the beat back).
fn beat_is_reached(busy: bool, menus: bool, holds: bool, still_beat: Option<usize>, beat: usize) -> bool {
    !busy && !menus && holds && still_beat == Some(beat)
}

/// Whether the box shows a whole line: no line is on it, or the printer has printed the page on it (a page waiting for its key is whole; the
/// printer's own `active` flag stays up until the whole message is done, text_printer.c 140, so it is not what is read).
fn the_line_is_whole(dialogue: bool, printer: &super::field_hud::BoxPrinter) -> bool {
    !dialogue || !printer.printing()
}

/// The run holds still while a picture it asked for waits to be taken, and then until the render side has handed each picture back and its file
/// is written (`recorded`): the run is never ended with a picture in flight.
fn hold_for_stills(pending: bool, shots: &[String], dir: &std::path::Path, recorded: impl Fn(&std::path::Path) -> bool) -> bool {
    pending || shots.iter().any(|f| !recorded(&dir.join(f)))
}

/// The TOWN MAP used from the BAG by the keys (Act::TownMap): the way `teach` finds the TM CASE, to the TOWN MAP and USE; true when the map
/// has been open and pictured and every menu is shut again.
fn town_map(
    sm: &mut StorySmoke,
    session: &persistence::Session,
    menu: &super::start_menu::StartMenu,
    bag: &super::bag_screen::BagScreen,
    _shown: &super::bag_draw::BagDraw,
    town: &super::town_map_screen::TownMapScreen,
    keys: &mut ButtonInput<KeyCode>,
) -> bool {
    if sm.teach.wait > 0 {
        sm.teach.wait -= 1;
        return false;
    }
    if town.open || town.just_closed {
        if sm.tm_shot {
            keys.press(KeyCode::Escape);
            sm.teach.wait = 14;
        }
        return false;
    }
    if sm.tm_shot {
        if !menu.open && !bag.open {
            return true;
        }
        keys.press(KeyCode::Escape);
        sm.teach.wait = 14;
        return false;
    }
    if bag.open {
        if bag.pocket != 1 {
            keys.press(KeyCode::KeyE);
            sm.teach.wait = 8;
        } else {
            let id = session.data.ids.get("ITEM_TOWN_MAP").copied();
            match super::bag_screen::items(session, 1).iter().position(|(i, _)| Some(*i) == id) {
                None => {
                    if !sm.teach.no_case {
                        sm.teach.no_case = true;
                        sm.note("the TOWN MAP: none in the KEY ITEMS pocket".to_string());
                    }
                    keys.press(KeyCode::Escape);
                    sm.teach.wait = 14;
                }
                Some(w) if bag.cursors[1] < w => {
                    keys.press(KeyCode::ArrowDown);
                    sm.teach.wait = 6;
                }
                Some(w) if bag.cursors[1] > w => {
                    keys.press(KeyCode::ArrowUp);
                    sm.teach.wait = 6;
                }
                Some(_) => {
                    keys.press(KeyCode::Space);
                    sm.teach.wait = 14;
                }
            }
        }
    } else if menu.open {
        let has_dex = session.state.events.flag_get(super::pokedex_screen::POKEDEX_FLAG);
        if menu.current(!session.state.party.is_empty(), has_dex) == Some(super::start_menu::Entry::Bag) {
            keys.press(KeyCode::Space);
            sm.teach.wait = 20;
        } else {
            keys.press(KeyCode::ArrowDown);
            sm.teach.wait = 8;
        }
    } else {
        keys.press(KeyCode::Enter);
        sm.teach.wait = 20;
    }
    false
}

/// FLY by the keys (Act::Fly): START, the TOWN MAP entry, the cursor to the town's section, A; true once the player stands on the map the fly spot is on and every
/// menu is shut. Where the game refuses (the town not visited, the technique off, a cave) a note says so every 600 frames and the beat stalls, named.
fn can_fly(session: &persistence::Session, s: &Simulation, to: &str) -> bool {
    use firered_native_prototype::{field_move, town_map};
    if field_move::menu_fly(&session.data, &session.state, &s.world, &s.game.map).is_none() {
        return false;
    }
    let (Some(section), Ok((standing, _))) = (town_map::section_of(&s.world, to), town_map::player_icon(&s.world, &s.game.map, (s.game.position.0, s.game.position.1), s.game.escape_warp.as_ref(), s.game.dynamic_warp.as_ref())) else { return false };
    town_map::fly_destination(&s.world, &standing, section, |f| session.state.events.flag_get(f)).is_ok()
}

fn fly_by_map(sm: &mut StorySmoke, session: &persistence::Session, s: &Simulation, menu: &super::start_menu::StartMenu, town: &super::town_map_screen::TownMapScreen, keys: &mut ButtonInput<KeyCode>, to: &str) -> bool {
    use firered_native_prototype::town_map;
    let flag = |f: u16| session.state.events.flag_get(f);
    let Some(section) = town_map::section_of(&s.world, to).map(str::to_string) else {
        sm.note(format!("FLY: {to} has no map section"));
        return false;
    };
    let standing = town_map::player_icon(&s.world, &s.game.map, (s.game.position.0, s.game.position.1), s.game.escape_warp.as_ref(), s.game.dynamic_warp.as_ref()).map(|p| p.0);
    let dest = standing.as_ref().ok().and_then(|st| town_map::fly_destination(&s.world, st, &section, flag).ok());
    if let Some(d) = &dest {
        if s.game.map == d.map && !menu.open && !town.open && sm.teach.wait == 0 {
            sm.note(format!("flew to {to} (FLY: {} {:?})", d.map, d.cell));
            return true;
        }
    }
    if sm.teach.wait > 0 {
        sm.teach.wait -= 1;
        return false;
    }
    if town.open {
        let Some(t) = s.world.town_map.as_ref() else { return false };
        if dest.is_none() {
            // The game would refuse: leave the map (B) and say why, so the beat stalls named and not silent.
            if sm.act_t % 600 == 1 {
                sm.note(format!("FLY to {to} ({section}): the FLY map refuses ({:?}, standing in {:?}); fly_destination says no", town.nav.ty, standing));
            }
            keys.press(KeyCode::Escape);
            sm.teach.wait = 30;
            return false;
        }
        if town.nav.section(t, flag) == section {
            keys.press(KeyCode::Space);
            sm.teach.wait = 90;
            return false;
        }
        // The nearest cell of the shown page that is the town's section.
        let (cx, cy) = town.nav.cursor;
        let target = t.pages[town.nav.page].grid.iter().enumerate().flat_map(|(y, row)| row.iter().enumerate().filter(|(_, sec)| **sec == section).map(move |(x, _)| (x as i32, y as i32))).min_by_key(|(x, y)| (x - cx).abs() + (y - cy).abs());
        let Some((tx, ty)) = target else {
            sm.note(format!("FLY to {to}: {section} is not on the map page shown"));
            return false;
        };
        keys.press(if tx < cx { KeyCode::ArrowLeft } else if tx > cx { KeyCode::ArrowRight } else if ty < cy { KeyCode::ArrowUp } else { KeyCode::ArrowDown });
        sm.teach.wait = 3;
        return false;
    }
    if menu.open {
        let has_dex = session.state.events.flag_get(super::pokedex_screen::POKEDEX_FLAG);
        // BUG-ba10f72c (P12, round 136): the cursor stayed on POKEDEX for 3546 frames after a ferry landing. Say where it is every 120 frames (the proof run's key trace).
        if sm.act_t % 120 == 1 {
            sm.note(format!("FLY menu open: the walker reads the cursor on {:?} (has_dex {has_dex}), wait {}, script_locked {}, pending script {:?}", menu.current(!session.state.party.is_empty(), has_dex), sm.teach.wait, s.game.script_locked, s.game.pending_script));
        }
        if menu.current(!session.state.party.is_empty(), has_dex) == Some(super::start_menu::Entry::TownMap) {
            keys.press(KeyCode::Space);
            sm.teach.wait = 30;
        } else {
            keys.press(KeyCode::ArrowDown);
            sm.teach.wait = 8;
        }
        return false;
    }
    // On the field with the controls free: START. (A scene or a fly already under way: wait.)
    if !s.game.script_locked {
        keys.press(KeyCode::Enter);
        sm.teach.wait = 20;
    }
    false
}

fn finish(sm: &mut StorySmoke, path: &std::path::Path, session: &persistence::Session, exit: &mut MessageWriter<AppExit>) {
    sm.done = true;
    // A picture run passes when it took the pictures it was asked for; it proves nothing about the story's beats, and
    // its result says which it was ("picture_run"), so it is never read as a story run.
    let passed = (sm.reached.len() == sm.beats.len() || sm.pictured || (sm.leg && !sm.reached.is_empty())) && !sm.faulted;
    let json = serde_json::json!({
        "passed": passed,
        "picture_run": sm.pictured,
        "leg": sm.leg,
        "beats": sm.beats.iter().map(|b| b.name).collect::<Vec<_>>(),
        "reached": sm.reached,
        "stopped_at": sm.stopped_at,
        "pictures": sm.shots,
        "picture_states": sm.still_states,
        "frames": sm.frames,
        "names": [session.state.player_name.clone(), session.state.rival_name.clone()],
        "error": (!session.error.is_empty()).then(|| session.error.clone()),
        "log": sm.log,
    });
    let _ = crate::smoke_report::write(&path.to_path_buf(), serde_json::to_string_pretty(&json).unwrap_or_default());
    let _ = std::fs::remove_dir_all(&sm.saves);
    exit.write(if passed { AppExit::Success } else { AppExit::from_code(1) });
}

/// The screen is shown: no darkness over it, neither a way through's fade (fade.rs) nor a battle's return (battle_director.rs, Beat::Return: black
/// over the field while the battle fades out and the field fades in).
fn lit(c: Covers) -> bool {
    c.fade == 0. && c.battle_black == 0. && c.script_fade == 0. && c.legendary_black == 0. && c.opening_white == 0.
}

/// The white a battle's opening lays over the field now: the white of the effect being drawn (`Player::fx_params`, what battle_start.rs draws),
/// 0 when none is. Not `Player::white`: that copy is set only while an effect beat plays, so after a staged trainer's opening, whose last effect is
/// the wipe (white 1), it stays 1 for the rest of the battle and after it (the player is no longer stepped once the field has faded in), until
/// the next battle's first effect. On 0.20.2 that kept every screen after a trainer battle "dark" for the smoke: no beat met after one was reached
/// (K02.3 Route 22's rival, K05.4 the Nugget Bridge rival, K06.1 the S.S. ANNE rival, 12-14, each with its scene variable set) and a way's
/// picture waited for the next wild battle's rings.
fn opening_white(player: &super::battle_director::Player) -> f32 {
    player.fx_params().map_or(0., |p| p.white)
}

/// Everything that can lie over the field, each 0 (none) to 1: a way through's fade (fade.rs), a battle's return (Beat::Return), a script's
/// fadescreen (script_music.rs `overlay`, black or white), a legendary battle's opening black (battle_blur.rs `Blur::alpha`) and a battle
/// opening's white (`opening_white`).
#[derive(Clone, Copy, Default)]
struct Covers {
    fade: f32,
    battle_black: f32,
    script_fade: f32,
    legendary_black: f32,
    opening_white: f32,
}

/// The index of a beat's Buy act, where it has one (a loss with the bag empty goes back to it).
/// A lost fight goes back to the beat's Buy when no shop was made yet, or when the bag holds fewer healing items than the Buy's want.
fn loss_shops_again(shopped: bool, held: u32, want: u32) -> bool {
    !shopped || held < want
}

fn first_buy(acts: &[Act]) -> Option<usize> {
    acts.iter().position(|a| matches!(a, Act::Buy(_)))
}

/// True where no walk leads from `at` to `map` but a way by sea does (the replacement of a Fly the player has no HM02 for).
fn fly_walk_needs_sea(world: &firered_native_prototype::World, at: &At, map: &str) -> bool {
    route(world, at, map, None).is_none() && route_surfing(world, at, map, None).is_some()
}

/// True where the walker stands in another map and no way leads to `map` (a Buy there is passed, not waited for).
fn no_way_to(world: &firered_native_prototype::World, at: &At, map: &str) -> bool {
    at.map != map && route(world, at, map, None).is_none()
}

/// The way by sea of `Act::Sail(map, who)`: to the map (no one named), or to a cell beside the named person. The world's copy of a map holds only
/// the people who are always there (`World::load` drops every object with a hide flag, ARTICUNO's FLAG_HIDE_ARTICUNO among them; one is in the
/// world only while the player stands on its map): from another map a person not in the copy is no stop, the sail goes to the MAP (BUG-d61710df: P12
/// from Fuchsia said "no way by sea" without a search); on the map itself a missing person is a stop, said in its own words.
fn sail_route(world: &firered_native_prototype::World, at: &At, map: &str, who: Option<&str>) -> Result<Option<Vec<Cell>>, String> {
    let Some(w) = who else { return Ok(route_surfing(world, at, map, None)) };
    match world.map(map).npcs.iter().find(|n| n.script.ends_with(w)) {
        Some(n) => Ok([Cell(0, 1), Cell(0, -1), Cell(-1, 0), Cell(1, 0)].iter().filter_map(|d| route_surfing(world, at, map, Some(n.at.offset(*d)))).min_by_key(|r| r.len())),
        None if at.map != map => Ok(route_surfing(world, at, map, None)),
        None => Err(format!("no person ..{w} on {map}")),
    }
}

#[cfg(test)]
mod tests {
    /// P11 round 121 (BUG-95fd1974): from the Plateau's Center no walk leads to Vermilion City (Route 23's water), a way by sea does; from Viridian City to its own Center a walk does.
    #[test]
    fn a_fly_replaced_by_a_walk_is_a_sail_where_only_the_sea_leads() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let town = At { map: "viridian".into(), cell: Cell(26, 26), elevation: 3 };
        assert!(!fly_walk_needs_sea(&world, &town, "viridian_center"), "a walk leads there");
    }

    /// P10 round 117: a lost League fight goes back to the beat's Buy (act 0 of the second League's rooms), and a beat with none has no such act.
    #[test]
    fn a_lost_league_fight_finds_the_beats_buy() {
        assert_eq!(first_buy(&[Act::Buy("indigo_center"), Act::Heal("x")]), Some(0));
        assert_eq!(first_buy(&[Act::Heal("x")]), None);
    }

    /// P10 second League: FULL RESTORE (cures all and heals: `kind` says CureAllStatus) and MAX POTION heal a living Pokemon; REVIVE (heal and revive bits), FULL HEAL and an ELIXIR do not.
    #[test]
    fn a_full_restore_heals_and_a_revive_does_not() {
        assert!(heals_living(&[0, 0, 0, 63, 4, 0, 255]), "FULL RESTORE");
        assert!(heals_living(&[0, 0, 0, 0, 4, 0, 255]), "MAX POTION");
        assert!(heals_living(&[0, 0, 0, 0, 4, 0, 20]), "a POTION");
        assert!(!heals_living(&[0, 0, 0, 0, 68, 0, 255]), "REVIVE (0x44: revive and heal bits)");
        assert!(!heals_living(&[0, 0, 0, 63, 0, 0, 0]), "FULL HEAL");
        assert!(!heals_living(&[0, 0, 0, 0, 8, 0, 0]), "an ELIXIR (PP)");
    }

    /// P10 second League (P10_11: three losses, one shop): a lost fight shops again when the bag holds fewer than the Buy's want, and not when it is full.
    #[test]
    fn a_later_loss_shops_again_with_an_empty_bag() {
        let want = story_buy::want_at("indigo_center");
        assert_eq!(want, story_buy::LEAGUE_WANT);
        assert_eq!(story_buy::want_at("viridian_center"), story_buy::WANT);
        assert!(loss_shops_again(true, 0, want), "shopped once already, the bag is empty");
        assert!(loss_shops_again(false, want, want), "never shopped");
        assert!(!loss_shops_again(true, want, want), "shopped and the bag is full");
    }

    /// P10 round 116 (BUG-1983d6ac): a Buy in the map of its mart is never passed for want of a way, and one from a map with no way to the mart is.
    #[test]
    fn a_buy_is_passed_only_where_no_way_leads_to_the_mart() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let there = At { map: "indigo_center".into(), cell: Cell(7, 8), elevation: 3 };
        assert!(!no_way_to(&world, &there, "indigo_center"), "in the mart's own map there is always a way");
        let town = At { map: "viridian".into(), cell: Cell(26, 26), elevation: 3 };
        assert!(!no_way_to(&world, &town, "viridian_center"), "a way from Viridian City to its Center");
    }

    /// K20.7 (BUG-710295de): a resume after the leg's last beat had no beat in hand and the walker read one past the end of the list.
    #[test]
    fn a_resume_after_the_leg_s_last_beat_has_no_beat_left() {
        assert!(super::no_beat_left(0, 0), "K20.7: resumed after its last beat, the leg's list is empty");
        assert!(super::no_beat_left(5, 5));
        assert!(!super::no_beat_left(4, 5));
    }

    /// Audit 12-16: a beat with no progress stops the run after 240 s of wall time at any frame rate (the frames' four minutes at 240 a second
    /// outlasted the leg's clock at 2 to 16), and "no way and no sign to read" stops it the second time it is said in an act.
    #[test]
    fn a_beat_with_no_progress_stops_after_240_seconds_of_wall_time() {
        assert!(super::beat_timed_out(240 * 10, 240.0), "10 frames a second for 240 s");
        assert!(!super::beat_timed_out(239 * 16, 239.0), "16 frames a second, 239 s: not yet");
        assert!(super::beat_timed_out(super::BEAT_FRAMES + 1, 100.0), "the frames' watch still holds at full speed");
        assert!(!super::beat_timed_out(1, 300.0), "the first frame of a beat");
        assert_eq!(super::NO_SIGN_REPEATS, 2);
    }

    /// P04 (Ruin Valley): the keys that use CUT on the door from the party card, one press at a time from a closed field to the move: START, down to
    /// POKEMON, A, the cursor to the first card that lists CUT, A, the row of buttons to HM, A, the HM list to CUT, A; B out of everything once the
    /// door is open, and out of the card when no card lists CUT.
    #[test]
    fn the_door_is_cut_by_the_party_card_s_keys() {
        use bevy::prelude::KeyCode::*;
        let shut = DoorScreen { menu: false, on_pokemon: false, bag: false, team: false, card: DoorCard::List, cursor: 0, cutter: Some(2), hm_button: Some(1), cut_row: Some(1), opened: false };
        let key = |d: DoorScreen| door_key(&d);
        assert_eq!(key(shut), Some(Enter), "START");
        assert_eq!(key(DoorScreen { menu: true, ..shut }), Some(ArrowDown), "down to POKEMON");
        assert_eq!(key(DoorScreen { menu: true, on_pokemon: true, ..shut }), Some(Space));
        let card = |card, cursor, cut_row| DoorScreen { menu: true, on_pokemon: true, team: true, card, cursor, cut_row, ..shut };
        assert_eq!(key(card(DoorCard::List, 0, None)), Some(ArrowDown), "to the cutter's card");
        assert_eq!(key(card(DoorCard::List, 3, None)), Some(ArrowUp));
        assert_eq!(key(card(DoorCard::List, 2, None)), Some(Space), "A on it");
        assert_eq!(key(card(DoorCard::Actions(0), 2, None)), Some(ArrowRight), "SUMMARY to HM");
        assert_eq!(key(card(DoorCard::Actions(1), 2, None)), Some(Space), "A on HM");
        assert_eq!(key(card(DoorCard::Hm(0), 2, Some(1))), Some(ArrowDown), "to CUT");
        assert_eq!(key(card(DoorCard::Hm(1), 2, Some(1))), Some(Space), "A on CUT");
        assert_eq!(key(card(DoorCard::Other, 2, None)), Some(Escape), "a screen the act does not use is left");
        assert_eq!(key(DoorScreen { cutter: None, ..card(DoorCard::List, 0, None) }), Some(Escape), "no card lists CUT: out");
        assert_eq!(key(DoorScreen { opened: true, ..card(DoorCard::List, 0, None) }), Some(Escape), "the door is open: menus shut");
    }

    /// K20.1 (BUG-b76a5f90): LANCE's DRAGONAIR fainted MEWTWO, and the chooser opened behind "MEWTWO fainted!", which waits for its
    /// button. The walker pressed only rows, which the chooser does not take until the line is over, and stood for 7200 frames.
    #[test]
    fn a_send_in_after_a_faint_presses_the_line_s_button_before_a_row() {
        use bevy::prelude::KeyCode;
        assert_eq!(super::chooser_key(true, false, false, 0, 40), Some(KeyCode::Space), "the faint's line waits for A");
        assert_eq!(super::chooser_key(false, false, false, 0, 40), None, "a line still printing: nothing");
        assert_eq!(super::chooser_key(false, true, false, 0, 20), Some(KeyCode::Digit2), "then the rows in turn");
        assert_eq!(super::chooser_key(false, true, false, 0, 40), Some(KeyCode::Digit3));
        assert_eq!(super::chooser_key(false, true, true, 3, 40), Some(KeyCode::Digit4), "a BAG item's chooser: the Pokemon on the field");
    }

    /// Every key the story smoke can press is released each frame (`PRESSED`) or is the one it holds on purpose (`HELD`): the keys are read from the
    /// smoke's own code, the files that drive it (story_smoke*.rs, story_buy.rs, story_heal.rs, and `smoke_key` of welcome_screen.rs), so a key added
    /// to the bot and left out of the release list fails here by name (Digit7 was: a key still held is never a new press, BUG-683c34d0).
    #[test]
    fn every_key_the_smoke_presses_is_released_each_frame() {
        let src = std::path::Path::new(firered_native_prototype::PROJECT_ROOT).join("src");      // the game's program is the crate in app/: its own folder has no src
        let mut texts: Vec<(String, String)> = Vec::new();
        for e in std::fs::read_dir(&src).unwrap() {
            let name = e.unwrap().file_name().to_string_lossy().to_string();
            if name.starts_with("story_smoke") || name == "story_buy.rs" || name == "story_heal.rs" {
                let whole = std::fs::read_to_string(src.join(&name)).unwrap().replace("\r\n", "\n");
                let code = whole.split("\n#[cfg(test)]\nmod tests").next().unwrap().to_string();
                texts.push((name, code));
            }
        }
        let welcome = std::fs::read_to_string(src.join("welcome_screen.rs")).unwrap().replace("\r\n", "\n");
        let from = welcome.find("fn smoke_key(").expect("welcome_screen.rs has no smoke_key");
        let body = &welcome[from..];
        texts.push(("welcome_screen.rs smoke_key".to_string(), body[..body.find("\n}\n").expect("smoke_key has no end")].to_string()));
        assert!(texts.len() >= 3, "the smoke's files were not found in {}", src.display());
        let allowed: Vec<String> = PRESSED.iter().chain(HELD.iter()).map(|k| format!("{k:?}")).collect();
        let mut seen = std::collections::BTreeSet::new();
        for (name, code) in &texts {
            for part in code.split("KeyCode::").skip(1) {
                let key: String = part.chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
                if !key.is_empty() {
                    seen.insert((key.clone(), name.clone()));
                    assert!(allowed.contains(&key), "{name} presses KeyCode::{key}, which is not in PRESSED (released every frame) or HELD: a key still held is never a new press");
                }
            }
        }
        // The files read are the bot's: its BAG key of a battle is among the keys found.
        assert!(seen.iter().any(|(k, n)| k == "Digit7" && n == "story_smoke.rs"), "the smoke's code no longer presses Digit7: the test reads the wrong files");
        assert!(PRESSED.contains(&KeyCode::Digit7) && PRESSED.contains(&KeyCode::KeyE));
    }

    /// D-1029: the training goal is met AT its level and above it (a given MEWTWO at 100 trains no more), not only on equality; below it the smoke trains.
    #[test]
    fn the_training_goal_is_met_at_or_above_its_level() {
        use super::goal_met;
        assert!(goal_met(21, 21) && goal_met(100, 21) && !goal_met(20, 21));
    }

    /// D-1029: the move is taught to the first card the party screen marks ABLE, never to the lead because it is first: the verdicts are the real
    /// `pokemon_screen::verdict` of a TM chooser over a real party on the game's data (a PIKACHU cannot learn CUT, a SQUIRTLE cannot (the game's own table), a BULBASAUR can,
    /// a BULBASAUR that knows it is LEARNED); no ABLE card is None (the smoke then notes it once and closes the chooser, it does not press A on a card that cannot learn).
    #[test]
    fn the_teaching_goes_to_the_first_card_marked_able() {
        use super::able_card;
        use firered_native_prototype::core::{self, Pokemon};
        let d = core::Data::source();
        let mut rng = core::Rng { state: 3, calls: 0 };
        let mut mon = |name: &str| Pokemon::create(&d, &mut rng, d.ids[name], 20, 31, Some(0), core::OtId::Player, 1).unwrap();
        let (pikachu, bulbasaur, squirtle) = (mon("SPECIES_PIKACHU"), mon("SPECIES_BULBASAUR"), mon("SPECIES_SQUIRTLE"));
        let mut knows = bulbasaur.clone();
        knows.moves = [d.ids["MOVE_CUT"], 0, 0, 0];
        let mut team = crate::team_screen::Team::default();
        team.open_for_item(d.ids["ITEM_HM01"]);
        let rules = core::Rules::firered();
        let verdicts = |party: &[Pokemon]| -> Vec<Option<&'static str>> { party.iter().map(|p| crate::pokemon_screen::verdict(&team, &d, p, rules)).collect() };
        let party = [pikachu.clone(), knows.clone(), squirtle.clone(), bulbasaur.clone()];
        assert_eq!(verdicts(&party), [Some("NOT ABLE"), Some("LEARNED"), Some("NOT ABLE"), Some("ABLE")]);
        assert_eq!(able_card(&verdicts(&party)), Some(3));
        assert_eq!(able_card(&verdicts(&[pikachu, knows])), None);
    }

    /// stills7-brock-badge-dark: a beat met while the field fades in from a battle (Brock's BOULDERBADGE, set by the gym's script as the
    /// battle returns) is pictured only once the screen is lit. The battle's own return (Beat::Return) is played: black over the field while
    /// it fades out, the LeaveBattle cue, then the field fading in: the screen is not lit until its black is gone.
    #[test]
    fn a_beat_met_as_a_battle_returns_is_pictured_once_its_black_has_lifted() {
        use super::super::battle_director::{Beat, Cue, Player};
        let mut p = Player::default();
        p.begin(vec![Beat::Return]);
        let (mut left, mut dark_after_leaving, mut frames) = (false, 0, 0);
        while !(left && p.black == 0.) {
            frames += 1;
            assert!(frames < 600, "the return ends: black {}", p.black);
            if p.step(1. / 60., false, false) == Some(Cue::LeaveBattle) {
                left = true;
            }
            if left && p.black > 0. {
                dark_after_leaving += 1;
                assert!(!super::lit(super::Covers { battle_black: p.black, ..Default::default() }), "the field fading in from the battle (black {}) is not a lit screen", p.black);
            }
        }
        assert!(dark_after_leaving > 0, "the field fades in after the battle is left (the frames a badge can be set in)");
        assert!(super::lit(super::Covers { battle_black: p.black, ..Default::default() }), "the return over: lit");
        assert!(!super::lit(super::Covers { fade: 0.5, ..Default::default() }), "a way through's fade is not lit either");
        // story-still-other-darkness: every other cover that can lie over the field is dark too, and nothing over it is lit.
        for (name, c) in [
            ("a script's fadescreen", super::Covers { script_fade: 0.5, ..Default::default() }),
            ("a legendary battle's opening black", super::Covers { legendary_black: 0.5, ..Default::default() }),
            ("a battle opening's white", super::Covers { opening_white: 0.5, ..Default::default() }),
        ] {
            assert!(!super::lit(c), "{name} is not a lit screen");
        }
        assert!(super::lit(super::Covers::default()), "no cover: lit");
    }

    /// BUG-0dbb2f2e, BUG-683c34d0, BUG-c5faf231 (0.20.2, 12-14): after a staged trainer's battle (its opening ends with the wipe, whose white is 1)
    /// the field is lit once the battle's return is over: the opening's white is the effect being drawn, and none is. Read from `Player::white` it
    /// was 1 until the next battle began, and no beat met after a trainer battle was ever reached.
    #[test]
    fn a_trainer_battle_leaves_no_white_over_the_field() {
        use super::super::battle_director::{Beat, Cue, Fx, Player, opening_lines, start_beats_from};
        let mut p = Player::default();
        p.begin(start_beats_from(&opening_lines(Some("BUG CATCHER RICK"), "Weedle"), "Charmander", &[]));
        p.release = [1.27, 1., 1.];
        p.inside = [1.; 4];
        let (mut secs, mut wiped, mut white_in_opening) = (0., false, false);
        while !p.choosing() {
            p.step(1. / 60., p.waiting_for_button(), false);
            secs += 1. / 60.;
            assert!(secs < 20., "the opening reaches its buttons");
            wiped |= matches!(p.fx, Some((Fx::Wipe, _)));
            white_in_opening |= super::opening_white(&p) > 0.99;
        }
        assert!(wiped && white_in_opening, "a staged trainer's opening: its white covers the field, then the wipe");
        assert_eq!(super::opening_white(&p), 0., "at the buttons no effect is drawn: no white over anything");
        // The battle ends: its return played out (black, the LeaveBattle cue, the field fading in).
        p.chosen(vec![Beat::Return]);
        let (mut left, mut frames) = (false, 0);
        while !(left && p.black == 0.) {
            frames += 1;
            assert!(frames < 600, "the return ends: black {}", p.black);
            left |= p.step(1. / 60., false, false) == Some(Cue::LeaveBattle);
        }
        let covers = super::Covers { battle_black: p.black, opening_white: super::opening_white(&p), ..Default::default() };
        assert!(super::lit(covers), "the field after a trainer battle is lit (opening white {}, the stale copy Player::white {})", covers.opening_white, p.white);
    }

    /// BUG-d61710df (P12 round 129): from Fuchsia (47, 21) the sail to ARTICUNO on B4F said "no way by sea" and searched nothing, because the world's
    /// copy of B4F lacks him (he has FLAG_HIDE_ARTICUNO). From another map the sail goes to the map; on the map a person who is not there is a stop.
    #[test]
    fn the_walker_never_reaches_for_the_bag_in_a_masters_duel() {
        assert!(!super::bag_open_to_the_walker(true), "a duel has no bag: pressing it for ever is BUG-cb685be1");
        assert!(super::bag_open_to_the_walker(false));
    }

    #[test]
    fn a_sail_to_a_person_the_world_hides_goes_to_the_map_and_only_on_the_map_is_he_missing() {
        let w = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        assert!(w.map("seafoam_islands_b4f").npcs.iter().all(|n| !n.script.ends_with("Articuno")), "the world's copy hides ARTICUNO");
        let at = At { map: "fuchsia".into(), cell: Cell(47, 21), elevation: w.map("fuchsia").elevation(Cell(47, 21)) };
        let way = sail_route(&w, &at, "seafoam_islands_b4f", Some("Articuno")).expect("from another map the person is no stop");
        assert!(way.is_some_and(|p| !p.is_empty()), "a way by sea to the map exists from Fuchsia (47, 21)");
        let there = At { map: "seafoam_islands_b4f".into(), cell: Cell(15, 10), elevation: w.map("seafoam_islands_b4f").elevation(Cell(15, 10)) };
        let why = sail_route(&w, &there, "seafoam_islands_b4f", Some("Articuno")).expect_err("on the map a missing person is a stop");
        assert!(why.contains("no person ..Articuno on seafoam_islands_b4f"), "{why}");
    }

    /// A leg cut mid-beat plays on at its saved act (BUG: a resume redid the Heal trip); an act the beat lacks ends the run, no value is the first act.
    #[test]
    fn a_resumed_run_starts_at_its_saved_act() {
        assert_eq!(resume_act("1", 4), Ok(1));
        assert_eq!(resume_act("", 4), Ok(0));
        assert_eq!(resume_act("4", 4), Ok(0), "an act past the beat's end restarts the beat");
        assert_eq!(resume_act("2", 2), Ok(0));
        assert!(resume_act("x", 4).is_err());
    }

    /// P02.3 on fa47bb9 (BUG-a5646a91): from Mt. Ember's arrival (28, 48) JOCELYN (22, 35) is the nearest trainer but her side of the
    /// boulders is shut; the two Rockets (41, 40) and (42, 40) are in reach. The pick is a Rocket, not JOCELYN.
    #[test]
    fn spar_walks_to_the_trainer_it_can_reach_not_the_nearest_one_behind_the_boulders() {
        let w = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let at = At { map: "mt_ember_exterior".into(), cell: Cell(28, 48), elevation: w.map("mt_ember_exterior").elevation(Cell(28, 48)) };
        let people = vec![
            (Cell(22, 35), "MtEmber_Exterior_EventScript_Jocelyn".to_string()),
            (Cell(41, 40), "MtEmber_Exterior_EventScript_Grunt1".to_string()),
            (Cell(42, 40), "MtEmber_Exterior_EventScript_Grunt2".to_string()),
        ];
        let pick = spar_pick(&w, "mt_ember_exterior", &at, &people).expect("a pick");
        assert!(pick.ends_with("Grunt1") || pick.ends_with("Grunt2"), "picked {pick}");
        // With none reached, the first of them, as before.
        let lone = vec![(Cell(22, 35), "MtEmber_Exterior_EventScript_Jocelyn".to_string())];
        assert_eq!(spar_pick(&w, "mt_ember_exterior", &at, &lone).as_deref(), Some("MtEmber_Exterior_EventScript_Jocelyn"));
    }

    /// P02.5 (BUG-919c222c): the Rockets gone, Mt. Ember's cave is open (MtEmber_Exterior_OnLoad, var 4: setmetatile (42, 39)) and the way from
    /// (42, 41) to the Ruby Path is the step north, through the cave's warp; the shipped map has no way in.
    #[test]
    fn mt_ember_s_cave_is_a_way_in_once_the_map_is_loaded_with_celio_s_scene_done() {
        use firered_native_prototype::route::route;
        let core = firered_native_prototype::core::Data::source();
        let mut w = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut state = firered_native_prototype::core::State::new(&core, 1, 2);
        state.events.var_set(0x4076, 4).unwrap();
        let at = At { map: "mt_ember_exterior".into(), cell: Cell(42, 41), elevation: w.map("mt_ember_exterior").elevation(Cell(42, 41)) };
        let shut = route(&w, &at, "mt_ember_ruby_path_1f", None);
        let i = w.maps.iter().position(|m| m.id == "mt_ember_exterior").unwrap();
        let mut ext = w.maps[i].clone();
        as_entered(&mut ext, &state, &core);
        assert!(ext.warp_taken_at(Cell(42, 39)).is_some(), "the cave's warp fires once the map is loaded with the scene done");
        w.maps[i] = ext;
        let open = route(&w, &at, "mt_ember_ruby_path_1f", None);
        assert!(open.is_some(), "a way to the cave once it is open (shipped: {shut:?})");
        // The Ruby Path's B2F: the way from its arrival to the stairs down is shut by two Strength boulders ((9, 3) and (12, 5); the way by the 1F's
        // NE stairs is only a way out: its ledges jump west), so B3F is reached only after `Clear` (P02.6, BUG-919c222c: the beat's first act, a walk
        // to B3F, found no way and pressed nothing).
        let floors: Vec<(&str, bool)> = ["mt_ember_ruby_path_b1f", "mt_ember_ruby_path_b2f", "mt_ember_ruby_path_b3f"].iter().map(|m| (*m, route(&w, &at, m, None).is_some())).collect();
        assert_eq!(floors.iter().map(|f| f.1).collect::<Vec<_>>(), [true, true, false], "{floors:?}");
        let beat = super::story_smoke_rainbow::BEATS.iter().find(|b| b.name == "The Ruby Path's RUBY").expect("the beat");
        let clears: Vec<&str> = beat.acts.iter().filter_map(|a| if let Act::Clear(m, _) = a { Some(*m) } else { None }).collect();
        assert_eq!(clears, ["mt_ember_ruby_path_b2f", "mt_ember_ruby_path_b3f"], "B2F's boulders are cleared before B3F's");
    }

    /// K02.2 (12-14): a leg the clock cut while its lead trained after a lost battle plays on training to that level, not to the rule's own level
    /// (the Route 22 rival's top, 9, which the Lv10 that had lost already met: it fought him again at Lv10). A cut in a beat with no training of
    /// its own trains first where the chain last trained; no value gives no training; a word that is no level ends the run.
    /// A shut way is opened one thing at a time (way_opener): the Cut tree on the map the player stands on first, the ball after it is cut.
    /// A spot kept for one person is not taken as another's (spot_faces): K09's spot for Celadon's east tree does not face the south one.
    #[test]
    fn a_talk_spot_kept_for_another_person_is_found_again() {
        let east_tree_spot = (Cell(51, 22), Cell(1, 0));
        assert!(spot_faces(east_tree_spot, Cell(52, 22)), "beside the east tree, facing it");
        assert!(!spot_faces(east_tree_spot, Cell(40, 35)), "not a spot for the south tree");
        assert!(spot_faces((Cell(40, 34), Cell(0, 1)), Cell(40, 35)), "above the south tree, facing down");
        assert!(spot_faces((Cell(7, 5), Cell(0, -1)), Cell(7, 3)), "across a counter: two cells off");
        assert!(!spot_faces((Cell(7, 5), Cell(0, 1)), Cell(7, 3)), "facing away");
    }

    /// The no-way wait (no_way_wait) with K08's numbers: at B3F (9, 11), 10 frames after a search that picked B2F's MOON STONE, the walk goes
    /// to the ball; with no pick it stands; at another cell, or 240 frames on, the search is made again.
    #[test]
    fn the_way_opener_s_pick_is_walked_to_on_every_frame_of_the_wait() {
        let searched = ("rocket_hideout_b3f".to_string(), Cell(9, 11), 1000, 1000);
        let ball = ("rocket_hideout_b2f".to_string(), "RocketHideout_B2F_EventScript_ItemMoonStone".to_string());
        assert_eq!(no_way_wait(Some(&searched), Some(&ball), "rocket_hideout_b3f", Cell(9, 11), 1010), Some(Some(&ball)), "the ball is walked to");
        assert_eq!(no_way_wait(Some(&searched), None, "rocket_hideout_b3f", Cell(9, 11), 1010), Some(None), "nothing picked: the player stands");
        assert_eq!(no_way_wait(Some(&searched), Some(&ball), "rocket_hideout_b3f", Cell(9, 12), 1010), None, "a step on: searched again");
        assert_eq!(no_way_wait(Some(&searched), Some(&ball), "rocket_hideout_b3f", Cell(9, 11), 1240), None, "240 frames on: searched again");
        assert_eq!(no_way_wait(None, Some(&ball), "rocket_hideout_b3f", Cell(9, 11), 1010), None, "no search yet");
    }

    /// meet_step with K09's numbers: A pressed at act frame 100 at the gym's first tree; the frames after it, before the cut's script begins,
    /// wait (they pressed A again at the same tree, and the three acts were spent on one tree); the free frame after the script ends the act; a
    /// press the game did not take is pressed again after MEET_WAIT frames.
    #[test]
    fn a_meet_act_ends_when_the_script_its_press_started_has_run() {
        assert_eq!(meet_step(None, false, 0), MeetStep::Walk, "nothing pressed yet");
        assert_eq!(meet_step(Some(100), false, 101), MeetStep::Wait, "pressed, the script not begun");
        assert_eq!(meet_step(Some(100), true, 101), MeetStep::Done, "the cut has run");
        assert_eq!(meet_step(Some(100), true, 900), MeetStep::Done, "a long script");
        assert_eq!(meet_step(Some(100), false, 100 + MEET_WAIT), MeetStep::Walk, "the press was not taken: again");
    }

    #[test]
    fn a_shut_way_is_opened_one_thing_at_a_time() {
        let balls = vec![("rocket_hideout_b2f".to_string(), "RocketHideout_B2F_EventScript_ItemTM12".to_string())];
        assert_eq!(way_opener("celadon", true, &balls), Some(("celadon".to_string(), "CutTree".to_string())), "the tree, not both");
        assert_eq!(way_opener("celadon", false, &balls), Some(balls[0].clone()), "the ball once the tree is cut");
        assert_eq!(way_opener("celadon", false, &[]), None, "nothing to open");
    }

    /// first_reached: of several people, the one a spot of which the walk reaches in the fewest steps; a person no spot of which is reached
    /// is never the pick, whatever its place in the list.
    #[test]
    fn of_several_people_the_walk_goes_to_the_one_it_reaches_first() {
        let spots = |c: Cell| vec![c.offset(Cell(0, 1)), c.offset(Cell(0, -1))];
        let steps = |c: Cell| match c {
            Cell(40, 36) => Some(30),
            Cell(5, 6) => Some(3),
            Cell(5, 4) => Some(8),
            _ => None,
        };
        assert_eq!(first_reached([Cell(52, 22), Cell(40, 35)], spots, steps), Some(Cell(40, 35)), "the first listed is reached by no spot");
        assert_eq!(first_reached([Cell(40, 35), Cell(5, 5)], spots, steps), Some(Cell(5, 5)), "the fewest steps");
        assert_eq!(first_reached([Cell(52, 22)], spots, steps), None, "no spot reached");
    }

    /// K10 on a79354b19b (12-14, BUG-8967bb0f again) through the game's own map: out of ERIKA's gym into its yard at (11, 31), with
    /// Celadon's two Cut trees standing again (CeladonCity/map.json 158-184: (52, 22) listed first, FLAG_TEMP_14; (40, 35), FLAG_TEMP_13;
    /// temporary flags are cleared at every map load, event_data.c 49-51 from overworld.c 762). No spot of the first listed is reached
    /// from the yard; the way-opener's pick is the yard's own tree, and with it cut a way leads on to Lavender Town.
    #[test]
    fn the_way_opener_walks_to_the_cut_tree_the_walk_reaches() {
        use firered_native_prototype::{Npc, World, game_data};
        let mut w = World::load(&game_data("world.json")).unwrap();
        let raw: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(game_data("world.json")).unwrap()).unwrap();
        let celadon = raw["maps"].as_array().unwrap().iter().find(|m| m["id"] == "celadon").unwrap();
        let trees: Vec<Npc> = celadon["npcs"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|n| n["script"].as_str().is_some_and(|s| s.ends_with("CutTree")))
            .map(|n| serde_json::from_value(n.clone()).unwrap())
            .collect();
        assert_eq!(trees.iter().map(|n| n.at).collect::<Vec<_>>(), vec![Cell(52, 22), Cell(40, 35)], "FireRed lists the east tree first");
        w.maps.iter_mut().find(|m| m.id == "celadon").unwrap().npcs.extend(trees);
        let mut cut = w.clone();
        cut.maps.iter_mut().find(|m| m.id == "celadon").unwrap().npcs.retain(|n| n.at != Cell(40, 35));
        let m = w.map("celadon");
        let yard = At { map: "celadon".into(), cell: Cell(11, 31), elevation: m.elevation(Cell(11, 31)) };
        let spots = |c: Cell| talk_spots(m, c, None).into_iter().map(|(spot, _)| spot).collect::<Vec<_>>();
        let steps = |c: Cell| route(&w, &yard, "celadon", Some(c)).map(|way| way.len());
        assert!(route(&w, &yard, "lavender", None).is_none(), "the yard is shut");
        assert!(spots(Cell(52, 22)).into_iter().all(|c| steps(c).is_none()), "no spot of the east tree is reached from the yard");
        let listed = m.npcs.iter().filter(|n| n.script.ends_with("CutTree")).map(|n| n.at);
        assert_eq!(first_reached(listed, spots, steps), Some(Cell(40, 35)), "the yard's own tree");
        assert!(route(&cut, &yard, "lavender", None).is_some(), "with it cut a way leads on");
    }

    #[test]
    fn a_resumed_run_plays_on_training_to_the_level_its_cut_run_trained_to() {
        let all = chain();
        let beat = |name: &str| all.iter().copied().find(|b| b.name == name).unwrap_or_else(|| panic!("no beat {name}"));
        let rival = beat("Route 22's rival");
        let train = rival.acts.iter().position(|a| matches!(a, Act::Train(..))).expect("the Route 22 rival's beat trains");
        let (goal, retrain) = resume_training(Some(rival), train, "12").unwrap();
        assert_eq!(goal, Some(12), "resumed in the Train act: the lead trains to 12, the level the cut run trained to");
        assert!(retrain.is_none());
        // A level at another act of a beat that trains (the walk to the fight): the level is its Train act's alone, nothing is given.
        let walk = rival.acts.iter().position(|a| matches!(a, Act::Go(..))).expect("the beat walks to the rival");
        assert!(matches!(resume_training(Some(rival), walk, "12"), Ok((None, None))));
        // A beat with no Train act of its own: the last training place before it (the Route 22 rival's, Route 1 from Viridian's Center).
        let old_man = beat("The old man lets you pass");
        assert!(!old_man.acts.iter().any(|a| matches!(a, Act::Train(..))));
        let (goal, retrain) = resume_training(Some(old_man), 0, "14").unwrap();
        assert!(goal.is_none());
        assert!(matches!(retrain, Some(Act::Train("route1", Goal::Level(14), "viridian_center"))), "{retrain:?}");
        assert!(matches!(resume_training(Some(rival), train, ""), Ok((None, None))), "no value: no training given");
        assert!(matches!(resume_training(None, 0, "12"), Ok((None, None))), "no beat left: nothing to train for");
        assert!(resume_training(Some(rival), train, "twelve").is_err() && resume_training(Some(rival), train, "300").is_err());
    }

    /// A beat waits for every screen the player opened, the town map included (BUG-c2b79893).
    #[test]
    fn a_beat_waits_for_the_town_map_to_close() {
        assert!(a_menu_is_up(false, false, false, true), "the town map open or just closed is a screen up");
        assert!(!a_menu_is_up(false, false, false, false), "nothing up: the beat may be reached");
        for (m, b, t) in [(true, false, false), (false, true, false), (false, false, true)] {
            assert!(a_menu_is_up(m, b, t, false));
        }
    }

    /// The rule that answers a named row of a list: from every cursor row of the Rocket Hideout's list (B1F, B2F, B4F, Exit) the keys reach
    /// each row in at most three steps and then A; a name no row has is left to the default.
    #[test]
    fn a_named_row_is_walked_to_and_answered() {
        let rows = ["B1F", "B2F", "B4F", "Exit"];
        for want in rows {
            for start in 0..rows.len() {
                let (mut cursor, mut steps) = (start, 0);
                loop {
                    match key_to_row(&rows, cursor, &want.to_lowercase()).unwrap() {
                        KeyCode::ArrowDown => cursor += 1,
                        KeyCode::ArrowUp => cursor -= 1,
                        KeyCode::Space => break,
                        k => panic!("{k:?}"),
                    }
                    steps += 1;
                    assert!(steps <= 3, "{want} from {start}");
                }
                assert_eq!(rows[cursor], want);
            }
        }
        assert_eq!(key_to_row(&rows, 0, "B3F"), None);
    }

    /// The ferry's lists as FireRed shows them (seagallop.rs destination_rows; a ticket holder's first list, script_menu.c
    /// sMultichoiceList_SeviiNavelBirth): from every harbour of the RAINBOW PASS, every place is found by the keys (SEVII ISLANDS, then
    /// OTHER where the place is on the other page), within MORE_TURNS; a place no list offers ends at EXIT, never at another place.
    #[test]
    fn a_ferry_s_place_is_found_on_its_page_or_left_by_exit() {
        use firered_native_prototype::seagallop::{SEVEN_ISLAND, VERMILION_CITY, destination_rows};
        const NAMES: [&str; 8] = ["VERMILION", "ONE ISLAND", "TWO ISLAND", "THREE ISLAND", "FOUR ISLAND", "FIVE ISLAND", "SIX ISLAND", "SEVEN ISLAND"];
        // The tickets' list is written here as FireRed has it with both tickets (script_menu.c 441-446 sMultichoiceList_SeviiNavelBirth); the
        // islands' pages are the game's own (destination_rows). own_scenes.rs's Seagallop test reads the one-ticket lists from the script.
        let tickets: Vec<String> = ["SEVII ISLANDS", "NAVEL ROCK", "BIRTH ISLAND", "EXIT"].map(String::from).to_vec();
        // The keys pressed on the lists one after another, as the game turns them: the row chosen and the turns taken.
        let sail = |origin: u16, want: &str| -> (String, u8) {
            // The page of the islands' list on screen; None for the tickets' list, which Vermilion's sailor shows first.
            let mut page: Option<u16> = if origin == VERMILION_CITY { None } else { Some(0) };
            let (mut list, mut cursor, mut turns) = (if origin == VERMILION_CITY { tickets.clone() } else { destination_rows(origin, 0).0 }, 0, 0);
            for _ in 0..64 {
                let key = {
                    let rows: Vec<&str> = list.iter().map(String::as_str).collect();
                    key_for_row(&rows, cursor, want, turns).expect("a list of places is answered")
                };
                match key {
                    (KeyCode::ArrowDown, _) => cursor += 1,
                    (KeyCode::ArrowUp, _) => cursor -= 1,
                    (KeyCode::Space, Toward::More) => {
                        turns += 1;
                        let next = page.map_or(0, |p| 1 - p);
                        (list, page, cursor) = (destination_rows(origin, next).0, Some(next), 0);
                    }
                    (KeyCode::Space, _) => return (list[cursor].clone(), turns),
                    k => panic!("{k:?}"),
                }
            }
            panic!("{want} from {origin}: no answer in 64 keys");
        };
        for origin in VERMILION_CITY..=SEVEN_ISLAND {
            for (place, name) in NAMES.iter().enumerate() {
                if place as u16 == origin {
                    continue;
                }
                let (row, turns) = sail(origin, &name.to_lowercase());
                assert_eq!(row, *name, "from {origin}");
                assert!(turns <= MORE_TURNS, "{name} from {origin}: {turns} turns");
            }
            assert_eq!(sail(origin, "Navel Rock").0, if origin == VERMILION_CITY { "NAVEL ROCK" } else { "EXIT" }, "from {origin}");
        }
        assert_eq!(sail(VERMILION_CITY, "Cinnabar").0, "EXIT", "a place no list offers");
    }

    use super::*;

    /// G-2 through the real path: the rule reads the game's own trainer data and its own map data, with no number per beat. FireRed's
    /// trainer_parties.h gives BROCK's best Pokémon ONIX at 14 and MISTY's STARMIE at 21; the way from the Center under Mt. Moon to
    /// Cerulean City passes the Rockets (13) and not CRISSY's level-31 team at Route 4's far end (decided for the owner: a trainer the
    /// way does not pass does not count).
    #[test]
    fn the_training_rule_reads_the_game_s_own_trainers_and_ways() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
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

    /// A repel used by an earlier act of a beat lasts into its Train act (it keeps the wild battles away for 250 steps): over every beat of the
    /// story's own chain, the Repel act is allowed at an act exactly when the act is not a Teach and no Train act is at it or after it.
    #[test]
    fn the_repel_act_never_runs_in_a_beat_with_a_train_act_still_to_play() {
        let mut trains = 0;
        for beat in chain() {
            let last_train = beat.acts.iter().rposition(|a| matches!(a, Act::Train(..)));
            for (i, act) in beat.acts.iter().enumerate() {
                let want = !matches!(act, Act::Teach) && last_train.is_none_or(|t| i > t);
                assert_eq!(repel_allowed(beat.acts, i), want, "{} act {i} ({act:?})", beat.name);
            }
            if let Some(t) = last_train {
                trains += 1;
                assert!((0..=t).all(|i| !repel_allowed(beat.acts, i)), "{}: no act up to and including its last Train act", beat.name);
            }
        }
        assert!(trains > 0, "the story's chain has beats that train");
    }

    /// The system itself: a due still is not taken while the box prints the line on it, and is taken, once, the frame the printer has printed
    /// the page (the printer the system reads is the one the frame's box update left).
    #[test]
    fn take_still_asks_for_the_picture_only_when_the_box_shows_the_whole_line() {
        use firered_native_prototype::talk::{FRAME_SECS, MID_SETTING};
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "pallet");
        let pages = vec!["A line that prints a letter at a time.".to_string()];
        game.dialogue = Some(("TEST".to_string(), pages.clone(), 0));
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-take-still-{}", firered_native_prototype::test_run_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut sm = StorySmoke::new(true, dir.join("story-smoke-result.json"), dir.join("saves"));
        sm.still_due = Some(0);
        let mut printer = crate::field_hud::BoxPrinter::default();
        printer.print(&pages, 0, &pages[0], FRAME_SECS, MID_SETTING, false, false);
        let mut app = App::new();
        app.insert_resource(Simulation {
            went_through: false,
            free: firered_native_prototype::free::Controller::new(&game),
            free_vector: [0.; 2],
            free_active: false,
            free_prev: None,
            world,
            game,
            displayed: Vec3::ZERO,
            blend: true,
            ticks: 0,
            accumulator: 0.,
            controls: firered_native_prototype::Input::default(),
            moving: false,
            dirty: false,
        })
        .insert_resource(sm)
        .insert_resource(printer)
        .insert_resource(crate::battle_screen::Screen::new(false))
        .init_resource::<crate::start_menu::StartMenu>()
        .init_resource::<crate::bag_screen::BagScreen>()
        .init_resource::<crate::team_screen::Team>()
        .init_resource::<crate::town_map_screen::TownMapScreen>()
        .init_resource::<crate::evolution_screen::Evolution>()
        .add_systems(Update, take_still);
        app.update();
        assert!(app.world().resource::<StorySmoke>().shots.is_empty(), "the first letter is on the box: no picture asked for");
        assert_eq!(app.world().resource::<StorySmoke>().still_due, Some(0));
        while app.world().resource::<crate::field_hud::BoxPrinter>().printing() {
            app.world_mut().resource_mut::<crate::field_hud::BoxPrinter>().print(&pages, 0, &pages[0], FRAME_SECS, MID_SETTING, false, false);
        }
        // The after-battle evolution scene is still to come (a slot waits): the whole line on the box does not take the picture.
        app.world_mut().resource_mut::<crate::evolution_screen::Evolution>().queue.push_back(0);
        app.update();
        assert!(app.world().resource::<StorySmoke>().shots.is_empty(), "the evolution scene is up: no picture");
        app.world_mut().resource_mut::<crate::evolution_screen::Evolution>().queue.clear();
        app.update();
        let sm = app.world().resource::<StorySmoke>();
        assert_eq!(sm.shots, vec!["story-01.png".to_string()], "the page is printed: the picture of beat 1 is asked for");
        assert_eq!((sm.still_beat, sm.still_due, sm.still_states.len()), (Some(0), None, 1));
        let mut pending = app.world_mut().query::<&crate::flat_check::PendingShot>();
        assert_eq!(pending.iter(app.world()).count(), 1, "one picture is queued");
        app.update();
        assert_eq!(app.world().resource::<StorySmoke>().shots.len(), 1, "and not again");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The ways between maps are pictured one file each, named in the order gone through, with the maps left and arrived at, so the look sheet
    /// (playtest.ps1 New-LookSheet: story-* and way-* png, sorted by name) lists them in order; nothing waiting asks for no picture.
    #[test]
    fn a_way_between_two_maps_is_pictured_once_by_name() {
        let mut ways = WayPictures::default();
        assert!(ways.take().is_none(), "no way gone through: no picture");
        ways.changed("mt_moon_1f", "mt_moon_b1f");
        let one = ways.take().unwrap();
        assert_eq!((one.file.as_str(), one.what.as_str()), ("way-001-mt_moon_1f-mt_moon_b1f.png", "mt_moon_1f to mt_moon_b1f"));
        assert!(ways.take().is_none(), "and not again");
        ways.changed("pallet", "home");
        ways.changed("home", "pallet");
        let two = ways.take().unwrap();
        assert_eq!((two.file.as_str(), two.what.as_str()), ("way-002-pallet-pallet.png", "pallet to home, then home to pallet"));
        assert!(ways.take().is_none());
    }

    /// A frame the walker leaves early (`drive` returns before it asks) asks for no picture: the due still of the frame before is forgotten
    /// by `forget_due_still`, which main.rs runs before `drive`, so `take_still` has nothing due on it.
    #[test]
    fn a_frame_drive_leaves_early_has_no_due_still() {
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-forget-still-{}", firered_native_prototype::test_run_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut sm = StorySmoke::new(true, dir.join("story-smoke-result.json"), dir.join("saves"));
        sm.still_due = Some(3);
        let mut app = App::new();
        app.insert_resource(sm).add_systems(Update, forget_due_still);
        app.update();
        assert_eq!(app.world().resource::<StorySmoke>().still_due, None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// story-stills-taken-mid-print: a beat's picture waits while the box is still printing the line (K02.1 story-01 showed "A"), and is taken
    /// once the real printer has printed the whole page, or when no line is on the box.
    #[test]
    fn a_beats_picture_waits_for_the_box_to_print_its_whole_line() {
        use firered_native_prototype::talk::{FRAME_SECS, MID_SETTING};
        let pages = vec!["A line that prints a letter at a time.".to_string()];
        let mut printer = crate::field_hud::BoxPrinter::default();
        assert!(super::the_line_is_whole(false, &printer), "no line on the box: nothing to wait for");
        assert_eq!(printer.print(&pages, 0, &pages[0], FRAME_SECS, MID_SETTING, false, false), "A");
        assert!(!super::the_line_is_whole(true, &printer), "the first letter is on the box: the line is not whole");
        while printer.printing() {
            assert!(!super::the_line_is_whole(true, &printer));
            printer.print(&pages, 0, &pages[0], FRAME_SECS, MID_SETTING, false, false);
        }
        assert_eq!(printer.progress(), (38, 38), "every letter of the page is on the box");
        assert!(super::the_line_is_whole(true, &printer), "printed: the picture is taken");
        // The frame the still is asked for takes no press, whichever frame of the 14 it is; the next press is the frame it was due.
        for frame in 0..28u32 {
            assert_eq!(super::space_press_due(frame, true, true, false), frame % 14 == 0, "frame {frame}: a press every 14th");
            assert!(!super::space_press_due(frame, true, true, true), "frame {frame}: no press on the frame of a still");
            assert!(!super::space_press_due(frame, false, true, false) && !super::space_press_due(frame, true, false, false), "frame {frame}");
        }
    }

    /// story-still-badge-beat-shows-evolution: a beat is reached only once its still is asked for, whatever else holds.
    #[test]
    fn a_beat_is_reached_only_once_its_still_is_asked_for() {
        // (busy, menus, holds, still_beat, beat) -> reached
        assert!(super::beat_is_reached(false, false, true, Some(3), 3), "free, holding, pictured: reached");
        assert!(!super::beat_is_reached(false, false, true, None, 3), "its still is not asked for (the evolution scene is up): not reached");
        assert!(!super::beat_is_reached(false, false, true, Some(2), 3), "the last beat's still is not this one's: not reached");
        assert!(!super::beat_is_reached(true, false, true, Some(3), 3), "a line, script or battle is up: not reached");
        assert!(!super::beat_is_reached(false, true, true, Some(3), 3), "a menu is up: not reached");
        assert!(!super::beat_is_reached(false, false, false, Some(3), 3), "the beat's own condition does not hold: not reached");
    }

    /// The evolution scene is read from the real `Evolution` resource: a team slot waiting in its queue counts.
    #[test]
    fn the_evolution_scene_is_up_while_a_slot_waits_in_its_queue() {
        let mut evo = crate::evolution_screen::Evolution::default();
        assert!(!super::evolution_up(&evo), "nothing waits");
        evo.queue.push_back(0);
        assert!(super::evolution_up(&evo), "a slot waits");
        evo.queue.clear();
        evo.just_closed = true;
        assert!(super::evolution_up(&evo), "the scene has just closed: the field is not free yet");
    }

    /// stills14-k02-story-wrong-scene: the screen a picture is recorded on is what the game's flags say; and the run holds while a picture is
    /// pending AND until each picture asked for has been handed back by the render side and written (`recorded`), so no run ends with a picture in flight.
    #[test]
    fn a_picture_is_recorded_on_the_screen_up_and_the_run_holds_until_every_picture_is_written() {
        use std::path::Path;
        assert_eq!(super::picture_screen(false, false, false, false, false, false), "field");
        assert_eq!(super::picture_screen(false, true, false, false, false, false), "dialogue");
        assert_eq!(super::picture_screen(true, true, false, false, false, false), "battle");
        assert_eq!(super::picture_screen(false, false, false, true, false, true), "town map", "the town map over the bag is the town map");
        assert_eq!(super::picture_screen(false, false, true, false, false, false), "start menu");
        let dir = Path::new("run");
        let shots = vec!["story-01.png".to_string(), "story-02.png".to_string()];
        let written: std::cell::RefCell<Vec<&str>> = std::cell::RefCell::new(vec!["story-01.png"]);
        let recorded = |f: &Path| written.borrow().iter().any(|w| f == dir.join(w));
        assert!(super::hold_for_stills(true, &[], dir, recorded), "a picture still to be taken holds the run");
        assert!(super::hold_for_stills(false, &shots, dir, recorded), "story-02 is taken but not yet handed back: the run holds, and cannot finish");
        written.borrow_mut().push("story-02.png");
        assert!(!super::hold_for_stills(false, &shots, dir, recorded), "every picture is written: the run goes on");
        assert!(!super::hold_for_stills(false, &[], dir, recorded), "no picture asked for: the run goes on");
    }

    /// P09, BUG-95540380: an EGG has no HP (P06's EGG rides in the party), and a team with one was weak for ever: the walker went back to the nurse after every
    /// heal and never left the Center. An egg is no fainted Pokemon.
    #[test]
    fn an_egg_in_the_party_does_not_make_the_team_weak() {
        use firered_native_prototype::core::{self, OtId, Pokemon};
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "cerulean_center");
        let mut session = persistence::Session::open(Default::default(), false, &mut game, &world);
        let mut rng = core::Rng { state: 3, calls: 0 };
        let mewtwo = Pokemon::create(&session.data, &mut rng, session.data.ids["SPECIES_MEWTWO"], 100, 31, Some(0), OtId::Player, 1).unwrap();
        let mut egg = Pokemon::create(&session.data, &mut rng, session.data.ids["SPECIES_TOGEPI"], 5, 31, Some(0), OtId::Player, 1).unwrap();
        egg.is_egg = true;
        egg.hp = 0;
        session.state.party = vec![mewtwo, egg];
        session.state.heal_party(&session.data).unwrap();
        session.state.party[1].hp = 0;
        assert!(!needs_heal(&session), "a healed team with an EGG (0 HP) is not weak");
        session.state.party[1].is_egg = false;
        assert!(needs_heal(&session), "a fainted Pokemon is");
    }

    /// BUG-7395570d (K11): the team is whole as the nurse leaves it (script_pokemon_util.c 17 HealPlayerParty: HP, every move's PP with
    /// its PP UPs, no status), not by HP alone. One PP spent or a status keeps a Center's beat unreached and its Heal act asking the nurse.
    #[test]
    fn the_team_is_whole_only_with_full_pp_and_no_status() {
        use firered_native_prototype::core::{self, OtId, Pokemon};
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "fuchsia_center");
        let mut session = persistence::Session::open(Default::default(), false, &mut game, &world);
        let mut rng = core::Rng { state: 3, calls: 0 };
        let mewtwo = Pokemon::create(&session.data, &mut rng, session.data.ids["SPECIES_MEWTWO"], 100, 31, Some(0), OtId::Player, 1).unwrap();
        session.state.party = vec![mewtwo];
        session.state.heal_party(&session.data).unwrap();
        assert!(healthy(&session), "as the nurse leaves it: whole");
        let slot = session.state.party[0].moves.iter().position(|m| *m != 0).unwrap();
        session.state.party[0].pp[slot] -= 1;
        assert_eq!(session.state.party[0].hp, session.state.party[0].stats[0], "the HP is full");
        assert!(!healthy(&session), "HP full but one PP spent: not whole (K11's CONFUSION at 4 of 25)");
        session.state.heal_party(&session.data).unwrap();
        session.state.party[0].status = 0x40; // STATUS1_PARALYSIS (include/constants/battle.h)
        assert!(!healthy(&session), "paralyzed: not whole");
        session.state.heal_party(&session.data).unwrap();
        session.state.party[0].hp -= 1;
        assert!(!healthy(&session), "one HP down: not whole");
    }

    /// BUG-7500a0e8 (K14.4): a floor chosen at a lift's panel is left by the lift's door (Act::LiftDoor). The door's warp goes where the
    /// floor chosen set it (the dynamic warp), which no way-finder's search knows: a Go to the floor stood at the panel, with the dynamic
    /// warp set to Silph Co. 7F.
    #[test]
    fn a_lift_floor_chosen_is_left_by_the_lift_door() {
        let mut lifts = 0;
        for beat in chain() {
            for (a, act) in beat.acts.iter().enumerate() {
                if matches!(act, Act::Lift(_) | Act::Floor(_)) {
                    lifts += 1;
                    assert!(matches!(beat.acts.get(a + 1), Some(Act::LiftDoor)), "{} act {a}: the act after the floor chosen is LiftDoor", beat.name);
                }
            }
        }
        assert!(lifts >= 2, "Silph Co.'s lift ride to 7F and the Rocket Hideout's are in the chain ({lifts})");
    }

    /// BUG-be766524 (K14.5): the rival's room at Silph Co. 7F's west end is reached by 3F's warp pad (13, 14), in the room between 3F's
    /// CARD KEY doors. Out of the lift on 7F, with 3F's Door1 shut (silphco_doors.inc 27-34) and Door2 open as the beat reads it, the
    /// way-finder walks the stairs down to 3F and the pad to his trigger cell (2, 4). With Door2 shut too there is no way: 7F's own doors
    /// do not lead there.
    #[test]
    fn the_rival_on_silph_7f_is_reached_by_the_3f_pad() {
        use firered_native_prototype::{World, game_data};
        let mut w = World::load(&game_data("world.json")).unwrap();
        let shut = |w: &mut World, x: i32| {
            let f3 = w.maps.iter_mut().find(|m| m.id == "silph_co_3f").unwrap();
            for y in 11..=13 {
                for dx in 0..2 {
                    f3.set_metatile(Cell(x + dx, y), 0x2ce, true);
                }
            }
        };
        shut(&mut w, 9);
        let out = At { map: "silph_co_7f".into(), cell: Cell(23, 4), elevation: w.map("silph_co_7f").elevation(Cell(23, 4)) };
        assert!(route(&w, &out, "silph_co_7f", Some(Cell(2, 4))).is_some(), "Door2 open: by 3F's pad");
        let beat = chain().into_iter().find(|b| b.name == "The rival on 7F").unwrap();
        assert!(matches!(beat.acts.first(), Some(Act::Read("silph_co_3f", "Door2"))), "the beat opens 3F's Door2 first");
        shut(&mut w, 20);
        assert!(route(&w, &out, "silph_co_7f", Some(Cell(2, 4))).is_none(), "both 3F doors shut: no way");
        // 11F: GIOVANNI's door (5, 16) is read from the west strip, which 7F's pad (5, 8) lands on; the lift's side of 11F has no way to it.
        let rival = At { map: "silph_co_7f".into(), cell: Cell(2, 4), elevation: w.map("silph_co_7f").elevation(Cell(2, 4)) };
        assert!(route(&w, &rival, "silph_co_11f", Some(Cell(2, 6))).is_some(), "from his room by 7F's pad");
        let strip = At { map: "silph_co_11f".into(), cell: Cell(2, 6), elevation: w.map("silph_co_11f").elevation(Cell(2, 6)) };
        let lift_side = At { map: "silph_co_11f".into(), cell: Cell(13, 4), elevation: w.map("silph_co_11f").elevation(Cell(13, 4)) };
        assert!(route(&w, &strip, "silph_co_11f", Some(Cell(5, 18))).is_some(), "the strip reaches the door's south side");
        assert!(route(&w, &lift_side, "silph_co_11f", Some(Cell(5, 18))).is_none(), "the lift's side does not (3F's doors shut: no pad way round)");
    }

    /// K14.6 on 29c507e698: 11F's CARD KEY door is four signs, (5, 16) listed first. Shut, it is read from the west strip at (5, 17) (from
    /// (5, 18)) and from inside the boardroom at (5, 16); a spot kept keeps its own cell.
    #[test]
    fn a_door_of_several_signs_is_read_at_the_cell_the_walk_reaches() {
        use firered_native_prototype::{World, game_data};
        let mut w = World::load(&game_data("world.json")).unwrap();
        let f11 = w.maps.iter_mut().find(|m| m.id == "silph_co_11f").unwrap();
        for (x, y) in [(5, 16), (6, 16), (5, 17), (6, 17)] {
            f11.set_metatile(Cell(x, y), 0x2ce, true);
        }
        let m = w.map("silph_co_11f");
        let from = |c: Cell| At { map: "silph_co_11f".into(), cell: c, elevation: m.elevation(c) };
        let read = |c: Cell, kept: Option<(Cell, Cell)>| read_at(m, "Door", kept, |spot| route(&w, &from(c), "silph_co_11f", Some(spot)).map(|way| way.len())).map(|g| g.at);
        assert_eq!(m.signs.iter().find(|g| g.script.ends_with("Door")).map(|g| g.at), Some(Cell(5, 16)), "FireRed lists (5, 16) first");
        assert_eq!(read(Cell(2, 6), None), Some(Cell(5, 17)), "from the west strip");
        assert_eq!(read(Cell(5, 14), None), Some(Cell(5, 16)), "from the boardroom");
        assert_eq!(read(Cell(2, 6), Some((Cell(6, 18), firered_native_prototype::NORTH))), Some(Cell(6, 17)), "the kept spot's own cell");
    }

    /// BUG-7395570d (K11.2): a run resumed past a beat's Heal acts knows the Center a run from the chain's start would hold, so a weak
    /// player goes to heal. KOGA's beats name none of their own: the Center is Fuchsia's, the last the chain named before them.
    #[test]
    fn a_resumed_run_knows_the_center_of_the_last_heal_or_train_act() {
        let all = chain();
        let at = |name: &str| all.iter().position(|b| b.name == name).unwrap();
        let gym = at("Into Fuchsia's Gym");
        assert_eq!(last_center(gym, 4), Some("fuchsia_center"), "resumed at its Go into the gym, after its own Heal acts");
        assert_eq!(last_center(at("The Fuchsia Gym's six trainers beaten"), 0), Some("fuchsia_center"));
        assert_eq!(last_center(at("KOGA's SOULBADGE and TM06"), 0), Some("fuchsia_center"));
        assert_eq!(last_center(0, 0), None, "before the chain's first Heal or Train act there is no Center");
        assert_eq!(last_center(all.len(), 0), None);
        // The beat's own acts come first: at every act after a Heal or Train act of its own beat, that act's Center.
        for (i, beat) in all.iter().enumerate() {
            for (a, act) in beat.acts.iter().enumerate() {
                if let Act::Heal(c) | Act::Train(_, _, c) = act {
                    assert_eq!(last_center(i, a + 1), Some(*c), "{} act {a}", beat.name);
                }
            }
        }
    }

    /// BUG-7395570d (K11.2): after a lost battle the lead trains two levels past his own, but never past MAX_LEVEL: a level-100 lead's goal
    /// is met at once and the fight is played again (102 was a goal no training meets).
    #[test]
    fn the_training_after_a_loss_stops_at_level_100() {
        assert_eq!(retrain_level(10), 12);
        assert_eq!(retrain_level(99), 100);
        assert_eq!(retrain_level(100), 100);
        assert!(goal_met(100, retrain_level(100)));
    }
    /// BUG-661f99be: a beat whose battle keeps moving (turns, HP, text) is not stuck; a still one is; the ceiling stops an endless one.
    #[test]
    fn a_battle_that_moves_does_not_time_out_a_still_one_does_and_the_ceiling_fires() {
        let pulse = |turn: u32| Some(super::BattlePulse { turn, hp: [100, 50], foe: "GENGAR".into(), down: 0, lines: 3, last: Some("x".into()) });
        // frames until the stop, and its reason, for a battle whose pulse changes every `every` frames (0: never)
        let run = |every: u32, limit: u32| -> Option<(u32, &'static str)> {
            let (mut still, mut total, mut prev) = (0u32, 0u32, None);
            for f in 1..=limit {
                still += 1;
                total += 1;
                if super::pulse_moved(&mut prev, pulse(if every == 0 { 0 } else { f / every })) {
                    still = 0;
                }
                if let Some(why) = super::beat_stop(still, 0.0, total) {
                    return Some((f, why));
                }
            }
            None
        };
        assert_eq!(run(1800, super::BEAT_CEILING_FRAMES - 1), None, "56,000 frames of a battle with turns moving: no stop");
        let (f, why) = run(0, super::BEAT_CEILING_FRAMES + 5).expect("a still battle stops");
        assert!(f <= super::BEAT_FRAMES + 2 && why.contains("no change"), "{f} {why}");
        let (f, why) = run(1800, super::BEAT_CEILING_FRAMES + 5).expect("an endless moving battle stops");
        assert_eq!(f, super::BEAT_CEILING_FRAMES + 1);
        assert!(why.contains("ceiling"), "{why}");
        assert!(super::BEAT_CEILING_FRAMES == 4 * super::BEAT_FRAMES);
    }

    /// BUG-661f99be: GYARADOS's EARTHQUAKE did nothing to a LEVITATE Gengar for twenty turns: with another damaging move it is not chosen.
    #[test]
    fn earthquake_is_not_chosen_against_a_levitate_target() {
        use bevy::prelude::KeyCode;
        let mut screen = crate::battle_screen::Screen::new(true);
        let t = |n: &str| firered_native_prototype::battle::type_value(n).unwrap();
        screen.battle.is_wild = false;
        let me = &mut screen.battle.mons[0];
        me.moves = ["MOVE_EARTHQUAKE", "MOVE_WATERFALL", "MOVE_HYPNOSIS", "MOVE_SPLASH"].iter().map(|m| m.to_string()).collect();
        me.pp = vec![10, 10, 10, 10];
        me.types = [t("TYPE_WATER"), t("TYPE_FLYING")];
        screen.battle.mons[1].types = [t("TYPE_GHOST"), t("TYPE_POISON")];
        screen.battle.mons[1].ability = 0;
        assert_eq!(super::best_move(&screen), KeyCode::Digit1, "no LEVITATE: EARTHQUAKE hits a POISON type hard");
        screen.battle.mons[1].ability = 26;
        assert_eq!(super::best_move(&screen), KeyCode::Digit2, "LEVITATE: WATERFALL, not EARTHQUAKE");
    }

    /// S03.2 (BUG-d33f268d): MEWTWO with PSYCHIC at 8 PP, PSYCH UP, FUTURE SIGHT and CONFUSION spent, against the wild MOLTRES (FIRE and
    /// FLYING): PSYCHIC is chosen (it is in the engine's data, not in the screen's 52 moves), never RUN. With PSYCHIC spent too, FUTURE
    /// SIGHT; with every damaging move spent, RUN.
    #[test]
    fn mewtwo_fights_the_wild_moltres_with_psychic() {
        use bevy::prelude::KeyCode;
        let mut screen = crate::battle_screen::Screen::new(true);
        let (fire, flying, psychic) = (firered_native_prototype::battle::type_value("TYPE_FIRE").unwrap(), firered_native_prototype::battle::type_value("TYPE_FLYING").unwrap(), firered_native_prototype::battle::type_value("TYPE_PSYCHIC").unwrap());
        assert!(screen.battle.mons.len() >= 2);
        screen.battle.is_wild = true;
        let me = &mut screen.battle.mons[0];
        me.moves = ["MOVE_PSYCHIC", "MOVE_PSYCH_UP", "MOVE_FUTURE_SIGHT", "MOVE_CONFUSION"].iter().map(|m| m.to_string()).collect();
        me.pp = vec![8, 10, 10, 0];
        me.types = [psychic, psychic];
        screen.battle.mons[1].types = [fire, flying];
        assert!(!screen.data.moves.contains_key("MOVE_PSYCHIC"), "the screen's own table has no PSYCHIC (the test's ground)");
        assert_eq!(super::best_move(&screen), KeyCode::Digit1, "PSYCHIC");
        screen.battle.mons[0].pp = vec![0, 10, 10, 0];
        assert_eq!(super::best_move(&screen), KeyCode::Digit3, "FUTURE SIGHT");
        screen.battle.mons[0].pp = vec![0, 10, 0, 0];
        assert_eq!(super::best_move(&screen), KeyCode::Digit5, "RUN");
    }

    /// K17.3 (BUG-b06c852e): BLAINE's CHARIZARD Mega Evolved in a turn whose log was shorter than the turn's before. The rules clear the
    /// log at every turn and count it (`log_starts`), so each new log is read from its first line: the Mega line is said once, and a log
    /// read again adds nothing.
    #[test]
    fn a_battle_line_in_a_turn_shorter_than_the_turn_before_is_said() {
        let (mut said, mut read, mut starts) = (Vec::new(), 0, 0);
        let turn3: Vec<String> = (0..6).map(|i| format!("Foe RAPIDASH used STOMP! {i}")).collect();
        said_battle_lines(&mut said, &mut read, &mut starts, &turn3, 3);
        said_battle_lines(&mut said, &mut read, &mut starts, &turn3, 3);
        assert_eq!(said.len(), 6, "a log read again adds nothing");
        let turn4 = vec!["Foe CHARIZARD's CHARIZARDITE Y is reacting to BLAINE's KEY STONE!".to_string(), "Foe CHARIZARD has Mega Evolved into MEGA CHARIZARD Y!".to_string()];
        said_battle_lines(&mut said, &mut read, &mut starts, &turn4, 4);
        said_battle_lines(&mut said, &mut read, &mut starts, &turn4, 4);
        assert_eq!(said.len(), 8, "{said:?}");
        assert!(said.iter().any(|l| l.contains("mega evolved into")), "{said:?}");
    }

    /// K16.10: a leg cut by the clock while the player stood in Cinnabar's Center door (the door shutting behind him, no step under way,
    /// no fade yet) saved a state the load refuses ("Invalid saved location"). Walking in by the game's own door sequence, every frame
    /// he stands on the door's cell is one the cut does not save on, and the frames before (in front of the door) and after (inside the
    /// Center) are; each frame the cut saves on is one `persistence` loads (a walkable cell).
    #[test]
    fn a_leg_is_not_cut_while_the_player_stands_in_a_door() {
        use super::a_save_here_loads;
        use firered_native_prototype::{Game, Input, NORTH, World, door_anim::DoorSound};
        let w = World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let door = Cell(14, 11);
        assert!(!w.map("cinnabar_island").terrain_walkable(door), "the Center's door is collision 1, as FireRed's");
        let mut g = Game::new(&w, "cinnabar_island");
        g.position = Cell(14, 12);
        g.elevation = w.map("cinnabar_island").elevation(g.position);
        g.facing = NORTH;
        g.door_cells.entry("cinnabar_island".to_string()).or_default().push((door, DoorSound::Sliding));
        assert!(a_save_here_loads(&g, &w), "in front of the door a save loads");
        g.tick(&w, Input { direction: Some(NORTH), ..Default::default() });
        assert!(g.door_warp.is_some(), "the door's sequence begins");
        let (mut in_door, mut ticks) = (0, 0);
        while g.map == "cinnabar_island" && ticks < 600 {
            if g.position == door && !g.busy() {
                in_door += 1;
                assert!(!a_save_here_loads(&g, &w), "standing in the door, frame {ticks}");
            }
            if a_save_here_loads(&g, &w) {
                assert!(w.map(&g.map).terrain_walkable(g.position));
            }
            g.tick(&w, Input::default());
            ticks += 1;
        }
        assert!(in_door > 0, "the sequence stands him on the door's cell with no step under way (the frames the cut used to save on)");
        assert_eq!((g.map.as_str(), g.position), ("cinnabar_center", Cell(7, 8)));
        while g.door_exit.is_some() && ticks < 1200 {
            g.tick(&w, Input::default());
            ticks += 1;
        }
        assert!(a_save_here_loads(&g, &w), "inside the Center, the door behind him, a save loads");
    }

    const MANSION_FLOORS: &[&str] = &["pokemon_mansion_1f", "pokemon_mansion_2f", "pokemon_mansion_3f", "pokemon_mansion_b1f"];
    const FLAG_POKEMON_MANSION_SWITCH_STATE: u16 = 0x26C;

    /// K16.10: a Mansion floor the player left is planned on as the game would load it with the switch's flag as it is now
    /// (PokemonMansion_<floor>_OnLoad: `call_if_set FLAG_POKEMON_MANSION_SWITCH_STATE, PokemonMansion_EventScript_PressSwitch_<floor>`),
    /// not as it was left. The 2F statue pressed on 2F sets the flag and changes the 2F's own cells; the 1F, left unpressed, loads pressed;
    /// the 1F statue then clears the flag, and the 2F, left pressed, loads as shipped.
    #[test]
    fn a_mansion_floor_left_is_planned_as_it_loads_with_the_switch_as_it_is() {
        use super::{as_entered, run_for_plan, unlock_scripts};
        use firered_native_prototype::field::Vm;
        let core = firered_native_prototype::core::Data::source();
        let w = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut state = firered_native_prototype::core::State::new(&core, 1, 2);
        let scripts = &unlock_scripts().0;
        let mut f2 = w.map("pokemon_mansion_2f").clone();
        run_for_plan(Vm::start(scripts, "PokemonMansion_2F_EventScript_Statue").unwrap(), &core, &mut state, |c, t, i| f2.set_metatile(c, t, i));
        assert!(state.events.flag_get(FLAG_POKEMON_MANSION_SWITCH_STATE), "YES to \"Press it?\" sets the switch");
        assert_ne!(f2.cells, w.map("pokemon_mansion_2f").cells, "the 2F's own cells are pressed");
        let mut f1 = w.map("pokemon_mansion_1f").clone();
        as_entered(&mut f1, &state, &core);
        assert_ne!(f1.cells, w.map("pokemon_mansion_1f").cells, "the 1F, left unpressed, loads pressed");
        let mut f1_read = f1.clone();
        run_for_plan(Vm::start(scripts, "PokemonMansion_1F_EventScript_Statue").unwrap(), &core, &mut state, |c, t, i| f1_read.set_metatile(c, t, i));
        assert!(!state.events.flag_get(FLAG_POKEMON_MANSION_SWITCH_STATE), "the 1F statue turns the switch back");
        let look = |m: &firered_native_prototype::Map| m.cells.iter().map(|c| (c & 0x3FF, (c >> 10) & 3 == 0)).collect::<Vec<_>>();
        assert_eq!(look(&f1_read), look(w.map("pokemon_mansion_1f")), "and its own cells are the shipped ones again (metatile, and walkable or not)");
        as_entered(&mut f2, &state, &core);
        assert_eq!(look(&f2), look(w.map("pokemon_mansion_2f")), "the 2F, left pressed, loads as shipped");
    }

    /// K16.10 and K16.12: the walk reads the Mansion's statues to the SECRET KEY, and then out to Cinnabar Island. As the game holds them
    /// (the floor he stands on as his reads left it, every other as he left it), from the way in and from where K16.10 stood (1F at (5, 6),
    /// the 2F pressed and the 1F turned back, the flag clear), each plan names a statue reached on the floors as they would load, its read
    /// is made (its script on the state, its `setmetatile`s on its floor) and he stands beside it; within six reads a spot beside the SECRET
    /// KEY's ball on B1F is reached, and from there, within six more, the island.
    #[test]
    fn the_mansion_s_statues_are_read_to_the_secret_key_and_out() {
        use super::{UnlockWorld, as_entered, run_for_plan, unlock_goal, unlock_plan, unlock_reach, unlock_scripts};
        use firered_native_prototype::field::Vm;
        let core = firered_native_prototype::core::Data::source();
        let live = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let scripts = &unlock_scripts().0;
        let spots = [Cell(0, 1), Cell(0, -1), Cell(-1, 0), Cell(1, 0)];
        fn floor<'a>(w: &'a mut firered_native_prototype::World, id: &str) -> &'a mut firered_native_prototype::Map {
            w.maps.iter_mut().find(|m| m.id == id).unwrap()
        }
        for k16_10 in [false, true] {
            let mut game = live.clone();
            let mut state = firered_native_prototype::core::State::new(&core, 1, 2);
            let mut at = At { map: "pokemon_mansion_1f".into(), cell: Cell(8, 32), elevation: live.map("pokemon_mansion_1f").elevation(Cell(8, 32)) };
            if k16_10 {
                // The 2F statue pressed (the 2F's cells pressed), then the 1F's (the flag clear, the 1F as shipped): he stands at (5, 6).
                let f2 = floor(&mut game, "pokemon_mansion_2f");
                run_for_plan(Vm::start(scripts, "PokemonMansion_2F_EventScript_Statue").unwrap(), &core, &mut state, |c, t, i| f2.set_metatile(c, t, i));
                let f1 = floor(&mut game, "pokemon_mansion_1f");
                as_entered(&mut *f1, &state, &core);
                run_for_plan(Vm::start(scripts, "PokemonMansion_1F_EventScript_Statue").unwrap(), &core, &mut state, |c, t, i| f1.set_metatile(c, t, i));
                at.cell = Cell(5, 6);
                at.elevation = live.map("pokemon_mansion_1f").elevation(at.cell);
            }
            let mut plan = UnlockWorld { world: live.clone(), key: None };
            // The SECRET KEY (K16's "The Mansion's SECRET KEY"), then the way out to the island ("Out to Cinnabar Island with the SECRET KEY").
            for (target, who) in [("pokemon_mansion_b1f", Some("ItemSecretKey")), ("cinnabar_island", None)] {
                let mut reads = Vec::new();
                let reached = loop {
                    plan.refresh(&game, &at.map, MANSION_FLOORS, &state, &core);
                    let reach = unlock_reach(&plan.world, &at, MANSION_FLOORS, target);
                    if unlock_goal(&plan.world, &reach, target, who) {
                        // He walks to the goal: beside the SECRET KEY's ball (5, 7), the nearest such cell.
                        if let Some(w) = who {
                            let ball = super::goal_people(&plan.world, target, w)[0];
                            let (next, _) = reach.iter().filter(|(a, _)| a.map == target && spots.iter().any(|d| a.cell == ball.offset(*d))).min_by_key(|(_, n)| **n).unwrap();
                            at = next.clone();
                        }
                        break true;
                    }
                    if reads.len() >= 6 {
                        break false;
                    }
                    let (mp, c) = unlock_plan(&mut plan, &game, &state, &core, &at, MANSION_FLOORS, "Statue", target, who)
                        .unwrap_or_else(|| panic!("k16_10 {k16_10}, to {target}: no plan after the reads {reads:?}"));
                    let reach = unlock_reach(&plan.world, &at, MANSION_FLOORS, target);
                    let spot = reach.iter().filter(|(a, _)| a.map == mp && spots.iter().any(|d| a.cell == c.offset(*d))).min_by_key(|(_, n)| **n).map(|(a, _)| a.clone());
                    let spot = spot.unwrap_or_else(|| panic!("k16_10 {k16_10}, to {target}: the planned statue {mp} {c:?} is not reached"));
                    // He walks there: each floor he enters loads as the flag says; on the statue's floor the read is made.
                    if mp != at.map {
                        as_entered(floor(&mut game, &mp), &state, &core);
                    }
                    let script = game.map(&mp).signs.iter().find(|g| g.at == c).unwrap().script.clone();
                    let f = floor(&mut game, &mp);
                    run_for_plan(Vm::start(scripts, &script).unwrap(), &core, &mut state, |cell, t, i| f.set_metatile(cell, t, i));
                    reads.push((mp, c));
                    at = spot;
                };
                assert!(reached, "k16_10 {k16_10}: {target} is not reached after the reads {reads:?}");
                if target == "pokemon_mansion_b1f" {
                    assert!(!reads.is_empty(), "the way in alone does not reach B1F's SECRET KEY: the statues are read");
                } else {
                    assert!(!reads.is_empty(), "from the SECRET KEY no way leads out with the switch as it is: a statue is read first (K16.12)");
                }
            }
        }
    }

    /// K17 (BUG-283ac703): in BLAINE's Gym the first quiz answered opens its door (CinnabarIsland_Gym_EventScript_OpenDoor1, setmetatile
    /// 26-28,8-10), and its second machine opens nothing (CinnabarIsland_Gym_EventScript_DoorAlreadyOpen). Leaving out only the machine
    /// read last, the walk went back and forth between the two machines of quiz 1; with both left out as spent, the next sign is quiz 2's,
    /// through the open door. The maps' cells tell a read that opened something from one that did not.
    #[test]
    fn blaine_s_quiz_machines_already_answered_are_spent_and_the_next_quiz_is_read() {
        let mut world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let gym: &[&str] = &["cinnabar_gym"];
        let at = At { map: "cinnabar_gym".into(), cell: Cell(23, 11), elevation: world.map("cinnabar_gym").elevation(Cell(23, 11)) };
        let quiz1: Vec<(String, Cell)> = vec![("cinnabar_gym".into(), Cell(22, 10)), ("cinnabar_gym".into(), Cell(23, 10))];
        assert!(unlock_sign(&world, &at, gym, "Quiz", &quiz1).is_none(), "behind the shut door no other machine is reached");
        let shut = cells_hash(&world, gym);
        let open_door1 = |world: &mut firered_native_prototype::World| {
            let m = world.maps.iter_mut().find(|m| m.id == "cinnabar_gym").unwrap();
            for (x, y, t) in [(26, 8, 0x2C7), (27, 8, 0x2C6), (26, 9, 0x2CF), (27, 9, 0x2CE), (26, 10, 0x289), (27, 10, 0x281), (28, 10, 0x282)] {
                m.set_metatile(Cell(x, y), t, false);
            }
        };
        open_door1(&mut world);
        let open = cells_hash(&world, gym);
        assert_ne!(shut, open, "the right answer changed the gym's cells");
        open_door1(&mut world);
        assert_eq!(open, cells_hash(&world, gym), "the second machine (the door already open) changes nothing");
        let first = unlock_sign(&world, &at, gym, "Quiz", &[]).expect("a machine of quiz 1");
        assert!(quiz1.contains(&first), "the nearest is a machine of quiz 1: {first:?}");
        let next = unlock_sign(&world, &at, gym, "Quiz", &quiz1).expect("a machine of quiz 2 through the open door");
        assert!(next == ("cinnabar_gym".to_string(), Cell(15, 2)) || next == ("cinnabar_gym".to_string(), Cell(16, 2)), "quiz 2's machine: {next:?}");
    }
}
