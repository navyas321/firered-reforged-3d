//! The state-maker (0.18.0, the play test, piece 4): `--make-state <route file>#<leg or seed> --out <path> [--from <state>]`, no window.
//!
//! The play test plays the story in legs, each from a saved state. When a leg is blocked by a bug, or a leg's start has no real state (the
//! Sevii Islands, the National POKeDEX, MEWTWO), the next leg starts from a state MADE here: the game's own load of the state in (a saved game
//! of the game's own format, or `new`: a new Story game), then the recipe's steps applied with the game's own functions, then the game's own
//! save written to the path given. Nothing here writes a number the game would not: a flag, a variable, a trainer beaten, an item in the bag
//! (the bag's own `add`), a Pokemon given (`State::give_mon`, the Pokedex marked caught as a gift marks it), the team healed.
//!
//! The route file (playtest-route.json, read by story_route.rs) is the one source: a seed is its legs' `makes` in order over a new game, a
//! skipped leg is that leg's `makes` over the state in (`--skipped-leg <leg> --bug <id>` marks it). Every flag and variable is FireRed's: its name and its number from
//! include/constants/flags.h and vars.h (a test checks every row against the pinned decomp), applied by number.
//!
//! The made state is marked: `<state out>.made.json` beside it (made_by, the recipe, what it was made from, the leg skipped and the bug that
//! blocked it, and every change made). The save format is not touched. The state in is only read; the state out is never one of the game's
//! own saves (`native-state*`), and never a file that is not itself a made state.
use super::persistence::Session;
use super::story_route::{Makes, Route, Team};
use firered_native_prototype::{
    Cell, Game, World,
    actors,
    core::{OtId, Play, Pokemon},
    field,
    intro::Intro,
    starter,
};
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recipe {
    #[serde(default)]
    pub about: String,
    /// The girl's game (Oak's GIRL): none says the boy's.
    #[serde(default)]
    pub girl: bool,
    /// The leg this state is the start of.
    #[serde(default)]
    pub leg: String,
    /// A new game's seed (the state in is `new`): the same state every time it is made.
    #[serde(default)]
    pub seed: u32,
    /// The starter chosen: BULBASAUR, SQUIRTLE or CHARMANDER (VAR_STARTER_MON and the lab's balls, as FireRed's script leaves them).
    #[serde(default)]
    pub starter: Option<String>,
    #[serde(default)]
    pub money: Option<u32>,
    /// The rival's name, where a scene says it (none keeps the default).
    #[serde(default)]
    pub rival_name: Option<String>,
    /// A story-proof scene's ask: the party's first two are at the Day Care with an egg waiting (scene_proof.rs sets it).
    #[serde(default)]
    pub egg_waiting: bool,
    #[serde(default)]
    pub coins: Option<u16>,
    /// A Safari game under way: the balls and steps left.
    #[serde(default)]
    pub safari: Option<Safari>,
    /// The game's clock at this hour, 0 to 23 (`State::day_time` is seconds into the day).
    #[serde(default)]
    pub hour: Option<u8>,
    #[serde(default)]
    pub steps: Vec<Step>,
    /// The team, replacing the one the state in held.
    #[serde(default)]
    pub party: Option<Vec<Give>>,
    /// Where the player stands; none keeps the place of the state in.
    #[serde(default)]
    pub place: Option<Place>,
    /// The lead's level, raised to it (the leg's `team`, the smoke's G-2 rule): for a leg made over a state in, which has a team already.
    #[serde(default)]
    pub lead_level: Option<u8>,
    /// The Pokemon Center the player last healed at (the whiteout's place), by its map.
    #[serde(default)]
    pub healed_at: Option<String>,
    /// The rules preset the state is made under, "firered" (FireRed original); none keeps the state's (a new game starts on Modern).
    #[serde(default)]
    pub rules: Option<String>,
    /// A scene start's wild battle, begun at once (`--scene` only: a test run has no wild encounters of its own).
    #[serde(default)]
    pub wild: Option<Wild>,
}

/// The wild Pokemon of a scene start; `surfing`: met on the water, RED riding.
#[derive(Deserialize, Default, Clone)]
#[serde(deny_unknown_fields)]
pub struct Wild {
    pub species: String,
    pub level: u8,
    #[serde(default)]
    pub surfing: bool,
}

/// The wild battle the scene `spec` begins with, if its recipe names one.
pub fn wild_of(spec: &str) -> Option<Wild> {
    let (file, id) = spec.rsplit_once('#')?;
    let list = std::fs::read_to_string(file).ok().and_then(|text| serde_json::from_str::<Scenes>(&text).ok())?;
    list.scenes.get(id)?.wild.clone()
}

/// What is left of a Safari game.
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Safari {
    pub balls: u8,
    pub steps: u16,
}

/// One beat's effects, FireRed's own: what its scripts set, give and hide.
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub beat: String,
    /// Flags set: (FireRed's name, its number).
    #[serde(default)]
    pub flags: Vec<(String, String)>,
    #[serde(default)]
    pub clear: Vec<(String, String)>,
    /// Variables set: (name, number, value).
    #[serde(default)]
    pub vars: Vec<(String, String, u16)>,
    /// Items the bag holds at least this many of: (ITEM_ name, count), given by the bag's own `add`.
    #[serde(default)]
    pub items: Vec<(String, u16)>,
    /// Items taken out of the bag, all of each (a start with no revives).
    #[serde(default)]
    pub items_none: Vec<String>,
    /// Trainers beaten, by TRAINER_ name (FLAG_TRAINER_*: FireRed's 0x500 + the trainer's number).
    #[serde(default)]
    pub trainers: Vec<String>,
    /// Every trainer of these maps beaten (the trainer a person's script battles, found the way the field finds him).
    #[serde(default)]
    pub trainers_on: Vec<String>,
    /// Item balls picked up: (map, the ball's script, `Item...` after `_EventScript_`): the object's own flag set, as `removeobject` sets it.
    #[serde(default)]
    pub taken: Vec<(String, String)>,
    /// People taken off a map by a script: (map, local id): the object's own flag set.
    #[serde(default)]
    pub removed: Vec<(String, u16)>,
    /// Outdoor maps the player has stood on (the sky opens over them).
    #[serde(default)]
    pub stood_on: Vec<String>,
    /// The POKeDEX holds at least this many kinds caught (the lowest National numbers first).
    #[serde(default)]
    pub dex_owned: Option<u16>,
    /// The National POKeDEX turned on, as FireRed's EnableNationalPokedex does it (event_data.c 99-105: the dex's magic, VAR_NATIONAL_DEX
    /// 0x6258 and FLAG_SYS_NATIONAL_DEX; core.rs enable_national_pokedex). The flag alone is not "enabled" (IsNationalPokedexEnabled).
    #[serde(default)]
    pub national_dex: bool,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Give {
    pub species: String,
    pub level: u8,
    /// Moves taught after the level's own: each takes the last slot a move it does not know and is not itself leaves (a machine's move).
    #[serde(default)]
    pub teach: Vec<String>,
    /// Its friendship, 0 to 255; none keeps the kind's own base (`Pokemon::create`).
    #[serde(default)]
    pub friendship: Option<u8>,
    /// All six IVs at this value; none keeps the draw of `Pokemon::create`.
    #[serde(default)]
    pub ivs: Option<u8>,
    #[serde(default)]
    pub evs: Option<[u8; 6]>,
    #[serde(default)]
    pub held_item: Option<String>,
    /// Exactly these four moves, in this order, instead of the level's own and `teach`.
    #[serde(default)]
    pub moves: Option<Vec<String>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Place {
    pub map: String,
    pub cell: [i32; 2],
    pub facing: [i32; 2],
    /// The made cell the player stands on, where the recipe names one (the generator takes it from the layers' own list of free cells,
    /// `layers/starts.py`): FireRed's `cell` is then not laid by rule.
    #[serde(default)]
    pub made: Option<[i32; 2]>,
    /// The way he faces on the made world, where no side of the thing is floor on both maps (a hidden item's): FireRed's `cell` and
    /// `facing` are then its own, `made` and this the made world's.
    #[serde(default)]
    pub made_facing: Option<[i32; 2]>,
}

/// Which way a recipe's player faces: on a made world `made_facing` where it names one, else `facing`.
fn start_facing(place: &Place, on_made: bool) -> Cell {
    let [x, y] = place.made_facing.filter(|_| on_made).unwrap_or(place.facing);
    Cell(x, y)
}

/// Where a recipe's player stands: on a made world (`laid` is FireRed's cell as the world lays it) the made cell it names, else that.
fn start_cell(place: &Place, laid: Option<Cell>) -> Cell {
    match laid {
        Some(by_rule) => place.made.map_or(by_rule, |m| Cell(m[0], m[1])),
        None => Cell(place.cell[0], place.cell[1]),
    }
}

/// The request in the command line: `--make-state <route file>#<id> --out <path> [--from <state>]`: with `--from`, leg `<id>`'s `makes` over
/// that state (a leg a bug blocked); without, the seed `<id>` over a new game.
struct Request {
    from: String,
    spec: String,
    out: PathBuf,
}
fn request(args: &[String]) -> Option<Request> {
    let i = args.iter().position(|a| a == "--make-state")?;
    let spec = args.get(i + 1).filter(|a| !a.starts_with("--"))?.clone();
    let out = option(args, "--out")?;
    Some(Request { from: option(args, "--from").unwrap_or("new").to_string(), spec, out: PathBuf::from(out) })
}

fn option<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).map(String::as_str)
}

/// `--make-state` in the arguments: makes the state and says so; the exit code (0 made, 1 refused with the reason on stderr). None when the
/// arguments do not ask for it.
pub fn run(args: &[String], world: &World, intro: &Intro) -> Option<i32> {
    let Request { from, spec: recipe, out } = match request(args) {
        Some(r) => r,
        None if args.iter().any(|a| a == "--make-state") => {
            eprintln!("--make-state needs <route file>#<id> --out <path> [--from <state>]");
            return Some(1);
        }
        None => return None,
    };
    let (skipped, bug, team) = (option(args, "--skipped-leg"), option(args, "--bug"), option(args, "--team"));
    Some(match make(&from, &recipe, &out, skipped, bug, team, world, intro) {
        Ok(line) => {
            println!("[make-state] {line}");
            0
        }
        Err(e) => {
            eprintln!("[make-state] refused: {e}");
            1
        }
    })
}

/// One leg's `makes` as a step of this module (the route reader's own type, story_route.rs, so the two never disagree).
fn step_of(makes: &Makes, beat: &str) -> Step {
    {
        Step {
            beat: beat.to_string(),
            flags: makes.flags.iter().filter(|f| f.state.as_deref() != Some("clear")).map(|f| (f.name.clone(), f.number.clone())).collect(),
            clear: makes.flags.iter().filter(|f| f.state.as_deref() == Some("clear")).map(|f| (f.name.clone(), f.number.clone())).collect(),
            vars: makes.vars.iter().map(|v| (v.name.clone(), v.number.clone(), v.value)).collect(),
            items: makes.items.iter().map(|i| (i.item.clone(), i.quantity)).collect(),
            items_none: makes.items_none.clone(),
            trainers: makes.trainers.clone(),
            trainers_on: makes.trainers_on.clone(),
            taken: makes.taken.clone(),
            removed: makes.removed.clone(),
            stood_on: makes.stood_on.clone(),
            national_dex: makes.national_dex,
            ..Step::default()
        }
    }
}

/// The lead's level a leg's `team` names: the level, or the highest level of the leader's team (the smoke's G-2 rule: the lead trains to
/// the level of what it meets).
fn team_level(team: &Team) -> Result<u8, String> {
    if let Some(level) = team.level {
        return Ok(level);
    }
    let leader = team.leader.as_deref().ok_or("a team names a leader or a level")?;
    let data = firered_native_prototype::core::Data::source();
    let trainer = data.trainers.values().find(|t| t.key == leader).ok_or_else(|| format!("{leader} is no trainer of the game"))?;
    trainer.party.iter().map(|p| p.1).max().ok_or_else(|| format!("{leader} has no team"))
}

/// Reads `route file#id`: with a state in, the leg `id`'s `makes`; without, the seed `id`'s legs' `makes` in order over a new game.
fn route_recipe(spec: &str, has_state_in: bool, world: &World) -> Result<Recipe, String> {
    let (file, id) = spec.rsplit_once('#').ok_or("the route form is <route file>#<leg or seed id>")?;
    let text = std::fs::read_to_string(file).map_err(|e| format!("the route {file} could not be read: {e}"))?;
    let route: Route = serde_json::from_str(&text).map_err(|e| format!("{file} is not a route file: {e}"))?;
    let leg = |l: &str| route.legs.iter().find(|x| x.id == l).ok_or_else(|| format!("{file} has no leg {l}"));
    let (legs, seed) = if has_state_in {
        (vec![id.to_string()], None)
    } else {
        let seed = route.seeds.iter().find(|s| s.id == id).ok_or_else(|| format!("{file} has no seed {id}"))?;
        (seed.apply.clone(), Some(seed))
    };
    let mut recipe = Recipe {
        girl: false,
        about: format!("{} of {file}", if seed.is_some() { "seed" } else { "leg" }),
        leg: id.to_string(),
        seed: 1,
        starter: None,
        money: None,
        hour: None,
        steps: Vec::new(),
        party: None,
        lead_level: None,
        place: None,
        healed_at: None,
        rival_name: None,
        egg_waiting: false,
        coins: None,
        safari: None,
        rules: None,
        wild: None,
    };
    let (mut level, mut place, mut party): (Option<u8>, Option<String>, Option<Vec<Give>>) = (None, None, None);
    for l in &legs {
        let makes = &leg(l)?.makes;
        recipe.steps.push(step_of(makes, &format!("leg {l}")));
        level = makes.team.as_ref().map(team_level).transpose()?.or(level);
        place = makes.place.as_ref().map(|p| p.map.clone()).or(place);
        party = makes.party.as_ref().map(|p| p.iter().map(|g| Give { species: g.species.clone(), level: g.level, teach: g.teach.clone(), friendship: g.friendship, ivs: g.ivs, evs: g.evs, held_item: g.held_item.clone(), moves: g.moves.clone() }).collect()).or(party);
        recipe.money = makes.money.or(recipe.money);
        recipe.hour = makes.hour.or(recipe.hour);
        recipe.healed_at = makes.healed_at.clone().or(recipe.healed_at.take());
    }
    if let Some(seed) = seed {
        let kind = seed.lead.trim_start_matches("SPECIES_");
        recipe.starter = starter::var_of(kind).map(|_| kind.to_string());
        // The team a leg's `makes` names (the last leg that names one), else the seed's lead alone at the leg's level.
        recipe.party = Some(party.unwrap_or_else(|| vec![Give { species: seed.lead.clone(), level: level.unwrap_or(5), teach: Vec::new(), friendship: None , ..Default::default() }]));
        if let Some(n) = seed.dex_owned {
            recipe.steps.push(Step { beat: "the POKeDEX of the seed".into(), dex_owned: Some(n), ..Step::default() });
        }
        // The lead is at the level the legs before the seed left it, whichever team the legs named (a seed after K17 is not a K12 team).
        recipe.lead_level = level;
    } else if let Some(party) = party {
        recipe.party = Some(party);
    } else {
        recipe.lead_level = level;
    }
    // The leg ends where its play would have left the player: the map's own spawn (the cell the game puts him on arriving).
    if let Some(map) = place {
        let m = world.maps.iter().find(|m| m.id == map).ok_or_else(|| format!("{map} is no map"))?;
        recipe.place = Some(Place { map, cell: [m.spawn.0, m.spawn.1], facing: [0, 1], made: None, made_facing: None });
    }
    Ok(recipe)
}

/// The options menu's own words (main.rs: TEXT SPEED SLOW, MID, FAST, INSTANT; BATTLE SCENES FULL, PLAIN, OFF): the fast team's options are written
/// as the menu writes them, and a word the menu cannot produce stops the state maker.
const TEXT_SPEEDS: [&str; 4] = ["SLOW", "MID", "FAST", "INSTANT"];
const BATTLE_SCENES: [&str; 3] = ["FULL", "PLAIN", "OFF"];

/// The route's fast team (D-1029) ready for the maker: the lead, the species that may join it, the bag's extras and the two options as the menu
/// writes them.
pub struct FastPlan {
    lead: Give,
    members: Vec<Give>,
    bag: Vec<(String, u16)>,
    text_speed: u8,
    battle_scenes: u8,
    /// The HMs the leg that starts from the made state gets in its own play (its `makes` items): a seed's `for_leg`, or after a skipped leg
    /// the legs that start where it ends. Each has a member able to learn it, its move not taught: the leg teaches it itself (K06's "CUT
    /// taught", by the keys, to the first card the party screen marks ABLE).
    coming: Vec<String>,
}

fn fast_plan(spec: &str, has_state_in: bool) -> Result<FastPlan, String> {
    let (file, id) = spec.rsplit_once('#').ok_or("the route form is <route file>#<leg or seed id>")?;
    let text = std::fs::read_to_string(file).map_err(|e| format!("the route {file} could not be read: {e}"))?;
    let route: Route = serde_json::from_str(&text).map_err(|e| format!("{file} is not a route file: {e}"))?;
    let fast = route.fast.as_ref().ok_or_else(|| format!("{file} has no `fast` team"))?;
    let word = |names: &[&str], what: &str, value: &str| names.iter().position(|n| *n == value).map(|i| i as u8).ok_or_else(|| format!("{what} {value}: the options menu has {}", names.join(", ")));
    let members = fast.members.iter().map(|m| Give { species: m.species.clone(), level: m.level, teach: Vec::new(), friendship: None , ..Default::default() }).collect();
    // The legs that start from the made state (route_recipe's two forms): with a state in, the legs whose start is the leg made; without, the
    // seed's own leg.
    let for_leg = if has_state_in {
        None
    } else {
        Some(route.seeds.iter().find(|s| s.id == id).ok_or_else(|| format!("{file} has no seed {id}"))?.for_leg.as_str())
    };
    let coming = route
        .legs
        .iter()
        .filter(|l| match for_leg {
            Some(leg) => l.id == leg,
            None => l.start == id,
        })
        .flat_map(|l| l.makes.items.iter())
        .filter(|row| row.item.starts_with("ITEM_HM"))
        .map(|row| row.item.clone())
        .collect();
    Ok(FastPlan {
        lead: Give { species: fast.lead.clone(), level: fast.level, teach: fast.teach.clone(), friendship: fast.friendship , ..Default::default() },
        members,
        bag: fast.bag.clone(),
        text_speed: word(&TEXT_SPEEDS, "TEXT SPEED", &fast.text_speed)?,
        battle_scenes: word(&BATTLE_SCENES, "BATTLE SCENES", &fast.battle_scenes)?,
        coming,
    })
}

/// A Pokemon knows four moves and the fast team lets each keep one of its own: at most this many field moves to a member.
const FIELD_MOVES_PER_MEMBER: usize = 3;
/// The party's size (PARTY_SIZE).
const PARTY_SLOTS: usize = 6;

/// Where the marker of a made state is: `<state>.made.json`.
pub fn marker_of(state: &Path) -> PathBuf {
    state.with_extension("made.json")
}

/// The state out is a path the made state may be written to: never a save the game writes, never the state in, never a file that is not
/// itself a made state (a real state of a chain must not be written over).
fn check_out(from: &str, out: &Path) -> Result<(), String> {
    let name = out.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    if name.starts_with("native-state") || name.ends_with(".bak") || name.ends_with(".pending") {
        return Err(format!("{name} is a name the game saves under"));
    }
    if from != "new" && same_file(Path::new(from), out) {
        return Err("the state out is the state in".into());
    }
    if out.exists() && !marker_of(out).exists() {
        return Err(format!("{} exists and is not a made state (no {})", out.display(), marker_of(out).display()));
    }
    Ok(())
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

fn hex(text: &str) -> Result<u16, String> {
    u16::from_str_radix(text.trim_start_matches("0x").trim_start_matches("0X"), 16).map_err(|_| format!("{text} is not a hex number"))
}

/// FireRed's FLAG_HIDE_CELADON_ROCKETS (flags.h 0x05F): GIOVANNI's defeat in the Hideout sets it (RocketHideout_B4F/scripts.inc 33).
const FLAG_HIDE_CELADON_ROCKETS: u16 = 0x05F;
/// The game's VAR_GAME_MEGA_GIFT_STEP (own_scenes::TAKEN_VARIABLES): how many of the Hideout's five gifts are in the bag.
const VAR_GAME_MEGA_GIFT_STEP: u16 = 0x40BD;
/// The Hideout's five gifts in the order GIOVANNI gives them (own-scenes.json OwnScene_Hideout_Stone0 to Stone4).
const MEGA_GIFTS: [&str; 5] = ["ITEM_KEY_STONE", "ITEM_VENUSAURITE", "ITEM_CHARIZARDITE_X", "ITEM_CHARIZARDITE_Y", "ITEM_BLASTOISINITE"];

/// FireRed's FLAG_BADGE08_GET (FLAG_BADGE01_GET 0x820 + 7, flags.h): the EARTHBADGE, the last before the League.
const FLAG_BADGE08_GET: u16 = 0x827;
/// The machines a fast lead learns for the League, first ICE BEAM (TM13: LANCE's dragons and AERODACTYL), then THUNDERBOLT (TM24: GYARADOS).
/// Both are the Game Corner's prizes (CeladonCity_GameCorner_PrizeRoom/scripts.inc 264-282, 4000 coins each), and MEWTWO learns both
/// (tmhm_learnsets.h). Each goes over one of LEAGUE_MACHINES_OVER still known (an HM the lead carries keeps its slot).
const LEAGUE_MACHINES: [(&str, &str); 2] = [("ITEM_TM13", "MOVE_ICE_BEAM"), ("ITEM_TM24", "MOVE_THUNDERBOLT")];
/// MEWTWO's level moves that make way for them: PSYCH UP (no damage) and FUTURE SIGHT (a hit two turns later); PSYCHIC and CONFUSION stay
/// (the League's PP, the_fast_lead_keeps_psychic_and_confusion_with_every_hm_it_can_carry).
const LEAGUE_MACHINES_OVER: [&str; 2] = ["MOVE_PSYCH_UP", "MOVE_FUTURE_SIGHT"];

/// The one rule of the recipe's steps: every row of every step goes through `apply`.
struct Maker<'a> {
    session: &'a mut Session,
    world: &'a World,
    actors: actors::Data,
    scripts: field::Data,
    /// What changed, a line each (the marker's `set`).
    changes: Vec<String>,
}

impl Maker<'_> {
    fn flag(&mut self, (name, number): &(String, String), on: bool) -> Result<(), String> {
        let id = hex(number)?;
        // The temporary flags (0x00 to 0x1F) are cleared at every map load, and a number past the saved flags is never saved.
        if !(0x20..0x900).contains(&id) {
            return Err(format!("{name} {number}: not a saved flag (0x020 to 0x8FF)"));
        }
        let events = &mut self.session.state.events;
        let was = events.flag_get(id);
        if on {
            events.flag_set(id);
        } else {
            events.flag_clear(id);
        }
        if was != on {
            self.changes.push(format!("{} {name} {number}", if on { "set" } else { "clear" }));
        }
        Ok(())
    }

    fn var(&mut self, (name, number, value): &(String, String, u16)) -> Result<(), String> {
        let id = hex(number)?;
        // 0x4000 to 0x400F are the temporary variables (cleared at every map load); 0x4100 and up are not saved.
        if !(0x4010..0x4100).contains(&id) {
            return Err(format!("{name} {number}: not a saved variable (0x4010 to 0x40FF)"));
        }
        let events = &mut self.session.state.events;
        if events.var_get(id)? != *value {
            events.var_set(id, *value)?;
            self.changes.push(format!("var {name} {number} = {value}"));
        }
        Ok(())
    }

    /// Every one of the item taken out of the bag by the bag's own `remove`; none in the bag is no error.
    fn item_none(&mut self, name: &str) -> Result<(), String> {
        let Session { data, state, .. } = &mut *self.session;
        let id = data.id(name)?;
        let mut taken = 0u32;
        for pocket in &state.bag.pockets {
            taken += pocket.iter().filter(|slot| slot.item == id).map(|slot| u32::from(slot.quantity)).sum::<u32>();
        }
        while taken > 0 {
            let n = taken.min(u32::from(u16::MAX)) as u16;
            if !state.bag.remove(data, id, n) {
                return Err(format!("the bag cannot give up {n} {name}"));
            }
            taken -= u32::from(n);
        }
        if taken == 0 {
            self.changes.push(format!("item {name} none"));
        }
        Ok(())
    }

    fn item(&mut self, (name, count): &(String, u16)) -> Result<(), String> {
        let id = self.session.data.id(name)?;
        if self.session.state.bag.has(&self.session.data, id, *count) {
            return Ok(());
        }
        let Session { data, state, .. } = &mut *self.session;
        if !state.bag.add(data, &mut state.events, id, *count) {
            return Err(format!("the bag cannot take {count} {name}"));
        }
        self.changes.push(format!("item {name} x{count}"));
        Ok(())
    }

    /// The Hideout's gifts (12-15, K17's BLAINE with no Mega): under the mega rule (the MegaRuleOn special) GIOVANNI's talk after his
    /// Hideout battle gives the KEY STONE, VENUSAURITE, CHARIZARDITE X, CHARIZARDITE Y and BLASTOISINITE and sets VAR_GAME_MEGA_GIFT_STEP
    /// to 5 (OwnScene_Hideout_Stones). A recipe that skips the Hideout sets its flags without that talk, and every state made from it after
    /// lacked them; so a state past the Hideout (FLAG_HIDE_CELADON_ROCKETS set) under the rule, with the count under 5, is given the ones
    /// not in the bag by the bag's own `add`, and the count is set at 5, as the talk leaves it.
    fn mega_gifts(&mut self) -> Result<(), String> {
        let state = &self.session.state;
        if !state.rules().mega_evolution() || !state.events.flag_get(FLAG_HIDE_CELADON_ROCKETS) || state.events.var_get(VAR_GAME_MEGA_GIFT_STEP)? >= 5 {
            return Ok(());
        }
        for item in MEGA_GIFTS {
            self.item(&(item.to_string(), 1))?;
        }
        self.var(&("VAR_GAME_MEGA_GIFT_STEP".to_string(), format!("{VAR_GAME_MEGA_GIFT_STEP:#X}"), 5))
    }

    /// K20.2 on f7d0450 (12-16): the fast MEWTWO came to the League knowing PSYCHIC, PSYCH UP, FUTURE SIGHT and CONFUSION, two attacks
    /// and both Psychic. LANCE's Mega GYARADOS (Water/Dark) takes nothing from them and his dragons little, and the run lost. A player with
    /// the eighth badge has passed Celadon's Game Corner many times: a state with the EARTHBADGE whose lead is MEWTWO has learned ICE BEAM and
    /// THUNDERBOLT from their machines (LEAGUE_MACHINES), over PSYCH UP and FUTURE SIGHT while it knows them; the machine stays in the bag only under TMS KEPT
    /// (a FireRed TM is spent by its use). A move already known, or a lead without the move it goes over, is left as it is.
    fn league_machines(&mut self) -> Result<(), String> {
        if !self.session.state.events.flag_get(FLAG_BADGE08_GET) {
            return Ok(());
        }
        let mut kept = Vec::new();
        {
            let Session { data, state, .. } = &mut *self.session;
            let tms_kept = state.rules().tms_kept();
            let first_machine = data.id("ITEM_TM01")?;
            let Some(lead) = state.party.first_mut() else { return Ok(()) };
            if data.species_id_name(lead.species) != "MEWTWO" {
                return Ok(());
            }
            let over_ids = LEAGUE_MACHINES_OVER.iter().map(|m| data.id(m)).collect::<Result<Vec<_>, _>>()?;
            for (machine, learn) in LEAGUE_MACHINES {
                let (item, learn_id) = (data.id(machine)?, data.id(learn)?);
                let Some(slot) = lead.moves.iter().position(|m| over_ids.contains(m)).filter(|_| !lead.moves.contains(&learn_id)) else { continue };
                let over = data.ids.iter().filter(|(n, v)| **v == lead.moves[slot] && n.starts_with("MOVE_")).map(|(n, _)| n.clone()).min().unwrap_or_default();
                if !data.can_learn_tmhm(lead.species, usize::from(item - first_machine)) {
                    return Err(format!("MEWTWO cannot learn {learn} from {machine}: the game's TM/HM table refuses it"));
                }
                let mut moves = lead.moves;
                moves[slot] = learn_id;
                lead.set_moves(data, moves);
                self.changes.push(format!("MEWTWO learns {learn} from {machine}, over {over}"));
                if tms_kept {
                    kept.push(machine);
                }
            }
        }
        for machine in kept {
            self.item(&(machine.to_string(), 1))?;
        }
        Ok(())
    }

    /// FireRed's trainer flag of trainer number `n`: FLAG_TRAINER_FLAGS_START (0x500) + n, the one the game reads for "beaten".
    fn trainer_flag(&mut self, number: u16, label: &str) -> Result<(), String> {
        if number >= 768 {
            return Err(format!("{label}: trainer {number} is past MAX_TRAINERS_COUNT"));
        }
        let id = 0x500 + number;
        if !self.session.state.events.flag_get(id) {
            self.session.state.events.flag_set(id);
            self.changes.push(format!("trainer {label} beaten ({id:#x})"));
        }
        Ok(())
    }

    fn trainer(&mut self, key: &str) -> Result<(), String> {
        let number = self
            .session
            .data
            .trainers
            .iter()
            .find(|(_, t)| t.key == key)
            .and_then(|(n, _)| n.parse::<u16>().ok())
            .ok_or_else(|| format!("{key} is no trainer of the game"))?;
        self.trainer_flag(number, key)
    }

    /// Every person of the map whose script battles a trainer (`Vm::peek_trainer`, as the field finds the trainers who see the player).
    fn trainers_on(&mut self, map: &str) -> Result<(), String> {
        let found: Vec<u16> = self
            .actors
            .maps
            .get(map)
            .ok_or_else(|| format!("{map} has no people"))?
            .objects
            .iter()
            .filter_map(|o| field::Vm::start(&self.scripts, &o.script).ok()?.peek_trainer(&self.scripts))
            .collect();
        if found.is_empty() {
            return Err(format!("{map} has no trainer to beat"));
        }
        for number in found {
            self.trainer_flag(number, &format!("{map} #{number}"))?;
        }
        Ok(())
    }

    /// The object's own flag, set (a ball taken, a person removed: `removeobject` sets the flag the object's template names).
    fn object(&mut self, map: &str, which: impl Fn(&actors::Object) -> bool, label: &str) -> Result<(), String> {
        let flag = self
            .actors
            .maps
            .get(map)
            .and_then(|m| m.objects.iter().find(|o| which(o)))
            .map(|o| o.flag)
            .ok_or_else(|| format!("{map}: no {label}"))?;
        if flag == 0 {
            return Err(format!("{map}: {label} has no flag to set"));
        }
        if !self.session.state.events.flag_get(flag) {
            self.session.state.events.flag_set(flag);
            self.changes.push(format!("{label} on {map} gone ({flag:#x})"));
        }
        Ok(())
    }

    fn stood_on(&mut self, map: &str) -> Result<(), String> {
        if !self.world.maps.iter().any(|m| m.id == map) {
            return Err(format!("{map} is no map"));
        }
        if self.session.state.stood_on.insert(map.to_string()) {
            self.changes.push(format!("stood on {map}"));
        }
        Ok(())
    }

    /// The POKeDEX holds `n` kinds caught: the lowest National numbers not yet caught, seen and caught as a catch marks them.
    fn dex_owned(&mut self, n: u16) -> Result<(), String> {
        let mut by_number: Vec<(u16, u16)> = self
            .session
            .data
            .species
            .keys()
            .filter_map(|&s| firered_native_prototype::core::species_to_national_dex(s).map(|d| (d, s)))
            .collect();
        by_number.sort();
        by_number.dedup_by_key(|(d, _)| *d);
        let state = &mut self.session.state;
        let mut owned = state.pokedex.count(true, true);
        for (_, species) in by_number {
            if owned >= n {
                break;
            }
            if !state.pokedex.caught(species) {
                state.pokedex.set_caught(species, 0)?;
                owned += 1;
            }
        }
        if owned < n {
            return Err(format!("the POKeDEX has no {n} kinds to own"));
        }
        self.changes.push(format!("POKeDEX owns {owned}"));
        Ok(())
    }

    fn step(&mut self, step: &Step) -> Result<(), String> {
        let at = |e: String| format!("{}: {e}", step.beat);
        for row in &step.flags {
            self.flag(row, true).map_err(at)?;
        }
        for row in &step.clear {
            self.flag(row, false).map_err(at)?;
        }
        for row in &step.vars {
            self.var(row).map_err(at)?;
        }
        for row in &step.items {
            self.item(row).map_err(at)?;
        }
        for name in &step.items_none {
            self.item_none(name).map_err(at)?;
        }
        for key in &step.trainers {
            self.trainer(key).map_err(at)?;
        }
        for map in &step.trainers_on {
            self.trainers_on(map).map_err(at)?;
        }
        for (map, ball) in &step.taken {
            let script = format!("_EventScript_{ball}");
            self.object(map, |o| o.script.ends_with(&script), ball).map_err(at)?;
        }
        for (map, local) in &step.removed {
            self.object(map, |o| o.local_id == *local, &format!("person {local}")).map_err(at)?;
        }
        for map in &step.stood_on {
            self.stood_on(map).map_err(at)?;
        }
        if let Some(n) = step.dex_owned {
            self.dex_owned(n).map_err(at)?;
        }
        if step.national_dex && !self.session.state.national_pokedex_enabled() {
            self.session.state.enable_national_pokedex().map_err(at)?;
            self.changes.push("the National POKeDEX turned on".to_string());
        }
        Ok(())
    }

    /// The lead raised to `level` as the game's experience table says (`Pokemon::recalculate` works the level and the stats out of it).
    fn lead_to(&mut self, level: u8) -> Result<(), String> {
        let Session { data, state, .. } = &mut *self.session;
        let lead = state.party.first_mut().ok_or("the state in has no team to train")?;
        if lead.level >= level {
            return Ok(());
        }
        let growth = data.kind_row(lead.species, lead.form).ok_or("Unsupported species")?.growth;
        lead.experience = data.experience[growth][usize::from(level.min(100))];
        lead.recalculate(data)?;
        lead.hp = lead.stats[0];
        self.changes.push(format!("lead Lv{level}"));
        Ok(())
    }

    /// The fast team (D-1029): the lead, and for every HM the made bag holds (in the game's own order, HM01 on) the member that carries its move,
    /// read from the game's own TM/HM compatibility table: a member already in the party that can learn it, the one with the fewest field moves so
    /// far (the lead first on a tie), else the first species of the route's `members` that can, joining the party. A move no species of the lead and
    /// the members can learn, or a seventh party member, stops the maker by name. The bag's extras (MAX REPEL) by the bag's own add; the two options
    /// as the options menu writes them. A move the lead is taught (the route's `teach`) is taught first and counts as one of its field moves, so the
    /// four slots never lose the lead's own damaging moves to the HMs. An HM the next leg gets in its own play (`coming`) is chosen for the same
    /// way and keeps the carrier's slot, but its move is not taught: the leg teaches it. On 5ed8c182a7 (12-14, BUG-d20ed2b5) K06's fast seed was
    /// MEWTWO alone (the bag has no HM before the captain gives HM01), and MEWTWO cannot learn CUT (tmhm_learnsets.h sMewtwoTMHMLearnset has no
    /// HM01): at "CUT taught" no party card was marked ABLE and the leg stood in Vermilion until the watcher gave up.
    fn fast(&mut self, plan: &FastPlan) -> Result<(), String> {
        let gives = {
            let data = &self.session.data;
            let first_machine = *data.ids.get("ITEM_TM01").ok_or("the data has no ITEM_TM01")?;
            let mut party: Vec<(Give, usize)> = vec![(Give { species: plan.lead.species.clone(), level: plan.lead.level, teach: plan.lead.teach.clone(), friendship: plan.lead.friendship , ..Default::default() }, plan.lead.teach.len())];
            let coming = plan.coming.iter().map(|name| data.ids.get(name).copied().ok_or_else(|| format!("{name} is no item of the game"))).collect::<Result<Vec<_>, _>>()?;
            let mut item = *data.ids.get("ITEM_HM01").ok_or("the data has no ITEM_HM01")?;
            while let Some(mv) = data.tm_hm_move(item) {
                let held = self.session.state.bag.has(data, item, 1);
                let gets = !held && coming.contains(&item);
                let machine = usize::from(item - first_machine);
                item += 1;
                if !held && !gets {
                    continue;
                }
                let move_name = data.ids.iter().filter(|(name, id)| **id == mv && name.starts_with("MOVE_")).map(|(name, _)| name.clone()).min().ok_or_else(|| format!("move {mv} has no name"))?;
                let able = |give: &Give| -> Result<bool, String> { Ok(data.can_learn_tmhm(data.id(&give.species)?, machine)) };
                let mut pick: Option<usize> = None;
                for (i, (give, carried)) in party.iter().enumerate() {
                    let fewer = match pick {
                        Some(p) => *carried < party[p].1,
                        None => true,
                    };
                    if *carried < FIELD_MOVES_PER_MEMBER && fewer && able(give)? {
                        pick = Some(i);
                    }
                }
                let at = match pick {
                    Some(i) => i,
                    None => {
                        let mut joiner = None;
                        for m in &plan.members {
                            if !party.iter().any(|(g, _)| g.species == m.species) && able(m)? {
                                joiner = Some(m);
                                break;
                            }
                        }
                        let m = joiner.ok_or_else(|| format!("no species of the fast team can learn {move_name}: the game's TM/HM table refuses the lead and every member"))?;
                        if party.len() == PARTY_SLOTS {
                            return Err(format!("{move_name} needs {} in a party that already holds {PARTY_SLOTS}", m.species));
                        }
                        party.push((Give { species: m.species.clone(), level: m.level, teach: Vec::new(), friendship: None , ..Default::default() }, 0));
                        party.len() - 1
                    }
                };
                party[at].1 += 1;
                if gets {
                    self.changes.push(format!("{} can learn {move_name}, the HM the next leg gets", party[at].0.species));
                } else {
                    party[at].0.teach.push(move_name.clone());
                    self.changes.push(format!("{} carries {move_name}", party[at].0.species));
                }
            }
            party.into_iter().map(|(g, _)| g).collect::<Vec<_>>()
        };
        self.party(&gives)?;
        for row in &plan.bag {
            self.item(row)?;
        }
        let mut rules = self.session.state.rules();
        rules.text_speed = Some(plan.text_speed);
        rules.battle_scenes = Some(plan.battle_scenes);
        self.session.state.rules = Some(rules);
        self.changes.push(format!("options: TEXT SPEED {}, BATTLE SCENES {}", TEXT_SPEEDS[usize::from(plan.text_speed)], BATTLE_SCENES[usize::from(plan.battle_scenes)]));
        Ok(())
    }

    /// The team the recipe names, made as the game makes a Pokemon at a level (`Pokemon::create`: random IVs, the level's own moves) and
    /// given as a script gives one (`State::give_mon`), with the machines' moves taught.
    fn party(&mut self, gives: &[Give]) -> Result<(), String> {
        let Session { data, state, .. } = &mut *self.session;
        state.party.clear();
        for give in gives {
            let species = data.id(&give.species)?;
            let mut mon = Pokemon::create(data, &mut state.rng, species, give.level, 32, None, OtId::Player, state.trainer_id)?;
            // The slots a move taught here has taken: none is taught over again.
            let mut taught = [false; 4];
            for name in &give.teach {
                let id = data.id(name)?;
                if mon.moves.contains(&id) {
                    continue;
                }
                let mut moves = mon.moves;
                // A free slot first, else the last slot no move taught here has taken goes; with every slot taken, a move cannot be taught.
                let slot = match moves.iter().position(|&m| m == 0) {
                    Some(free) => free,
                    None => (0..4).rev().find(|&s| !taught[s]).ok_or_else(|| format!("{} Lv{}: {name} cannot be taught, the four slots already hold moves taught here", give.species, give.level))?,
                };
                taught[slot] = true;
                moves[slot] = id;
                mon.set_moves(data, moves);
            }
            if let Some(moves) = &give.moves {
                let ids = moves.iter().map(|n| data.id(n)).collect::<Result<Vec<u16>, String>>()?;
                let four: [u16; 4] = ids.try_into().map_err(|_| format!("{} Lv{}: `moves` names exactly four moves", give.species, give.level))?;
                mon.set_moves(data, four);
            }
            if let Some(friendship) = give.friendship {
                mon.set_friendship(friendship);
            }
            if let Some(iv) = give.ivs {
                mon.ivs = [iv; 6];
            }
            if let Some(evs) = give.evs {
                mon.evs = evs;
            }
            if let Some(item) = &give.held_item {
                mon.held_item = data.id(item)?;
            }
            if give.ivs.is_some() || give.evs.is_some() {
                mon.recalculate(data)?;
                mon.hp = mon.stats[0];
            }
            let personality = mon.personality;
            state.give_mon(data, mon)?;
            state.pokedex.set_caught(species, personality)?;
            self.changes.push(format!("team {} Lv{}", give.species, give.level));
        }
        Ok(())
    }
}

/// Makes the state and returns the line that says what was made.
#[allow(clippy::too_many_arguments)]
/// The recipe applied to the game and its session with the game's own functions: what changed, a line each.
fn apply(recipe: &Recipe, fast: Option<&FastPlan>, session: &mut Session, game: &mut Game, world: &World) -> Result<Vec<String>, String> {
    let mut maker = Maker { session: &mut *session, world, actors: actors::Data::source(), scripts: field::Data::source(), changes: Vec::new() };
    // Before any step: what a load does after them (the shoes, the numbers) goes by these rules.
    if let Some(preset) = &recipe.rules {
        if preset != "firered" {
            return Err(format!("{preset} is not a rules preset a recipe can name (firered)"));
        }
        maker.session.state.rules = Some(firered_native_prototype::core::Rules::firered());
        maker.changes.push("rules firered".into());
    }
    if let Some(kind) = &recipe.starter {
        let var = starter::var_of(kind).ok_or_else(|| format!("{kind} is not a starter"))?;
        let actors = actors::Data::source();
        starter::record(&actors, &mut maker.session.state, var)?;
        maker.changes.push(format!("starter {kind}"));
    }
    for step in &recipe.steps {
        maker.step(step)?;
    }
    if let Some(plan) = fast {
        maker.fast(plan)?;
    } else if let Some(gives) = &recipe.party {
        maker.party(gives)?;
    }
    if let Some(level) = recipe.lead_level {
        maker.lead_to(level)?;
    }
    if recipe.girl {
        maker.session.state.girl = true;
        maker.changes.push("the girl".into());
    }
    if let Some(money) = recipe.money {
        maker.session.state.money = money;
        maker.changes.push(format!("money {money}"));
    }
    if let Some(name) = &recipe.rival_name {
        maker.session.state.rival_name = Some(name.clone());
        maker.changes.push(format!("the rival is {name}"));
    }
    if let Some(coins) = recipe.coins {
        maker.session.state.coins = coins;
        maker.changes.push(format!("{coins} coins"));
    }
    if let Some(game) = &recipe.safari {
        let state = &mut maker.session.state;
        state.events.flag_set(firered_native_prototype::safari::SAFARI_MODE_FLAG);
        (state.safari_balls, state.safari_steps) = (game.balls, game.steps);
        maker.changes.push(format!("a Safari game with {} balls and {} steps left", game.balls, game.steps));
    }
    if let Some(hour) = recipe.hour {
        if hour > 23 {
            return Err(format!("hour {hour}: the game's clock has hours 0 to 23"));
        }
        maker.session.state.day_time = u32::from(hour) * 3600;
        maker.changes.push(format!("clock at hour {hour}"));
    }
    if let Some(center) = &recipe.healed_at {
        let index = world.respawns.iter().position(|r| r.map.as_deref() == Some(center.as_str())).ok_or_else(|| format!("{center} is no healing place"))?;
        maker.session.state.respawn = index as u16 + 1;
        maker.changes.push(format!("healed last at {center}"));
    }
    // A state past the Hideout holds its gifts under the mega rule, as GIOVANNI's talk leaves it.
    // (a recipe that names the count means it: the Hideout's waiting GIOVANNI is there only while it is short)
    if !recipe.steps.iter().any(|s| s.vars.iter().any(|v| v.0 == "VAR_GAME_MEGA_GIFT_STEP")) {
        maker.mega_gifts()?;
    }
    // A state with the eighth badge: the lead has learned the League's machines.
    maker.league_machines()?;
    let changes = std::mem::take(&mut maker.changes);
    session.state.play = Some(Play::Story);
    // Where the player stands: a cell the game's own terrain lets him stand on (the load asks the same).
    if let Some(place) = &recipe.place {
        let map = world.maps.iter().find(|m| m.id == place.map).ok_or_else(|| format!("{} is no map", place.map))?;
        // On a made world FireRed's cell is the made world's own.
        let cell = Cell(place.cell[0], place.cell[1]);
        let cell = start_cell(place, world.laid.as_ref().map(|laid| laid.cell_before(map, cell, Cell(place.facing[0], place.facing[1]))));
        // (a talk's recipe may name the thing talked to: `beside` stands the player next to it)
        // (and an arrival stands in its doorway)
        if !map.terrain_walkable(cell) && !recipe.about.contains(" (press A)") && !map.warps.iter().any(|w| w.at == cell) {
            return Err(format!("{} {cell:?} is not a cell to stand on", place.map));
        }
        game.map = place.map.clone();
        game.position = cell;
        game.facing = start_facing(place, world.laid.is_some());
        game.elevation = world.map(&game.map).elevation(cell);
        game.mount = None;
        game.sky = None;
    }
    // What a load does after it, so the state is the one the game would hold: the shoes by the rules, the team healed.
    session.follow_shoes(game);
    // And the numbers by the rules (the game does it every frame, Session::follow_rules): a fresh session holds FireRed's numbers whatever the
    // save's rules say, so the heal below would write FireRed's full PP (Growth 40, not Modern's 20) into a Modern state.
    session.follow_rules();
    let data = &session.data;
    session.state.heal_party(data)?;
    Ok(changes)
}

fn make(from: &str, recipe_spec: &str, out: &Path, skipped: Option<&str>, bug: Option<&str>, team: Option<&str>, world: &World, intro: &Intro) -> Result<String, String> {
    check_out(from, out)?;
    let recipe = route_recipe(recipe_spec, from != "new", world)?;
    let fast = match team {
        Some("fast") => Some(fast_plan(recipe_spec, from != "new")?),
        Some(other) => return Err(format!("--team {other}: the route knows the team `fast` only")),
        None => None,
    };
    // The game's own load, or a new Story game as NEW GAME starts one.
    let mut game = Game::new(world, "pallet");
    let mut session = if from == "new" {
        game = Game::new_game(world, intro);
        Session::new_game_made(&mut game, world, recipe.seed)?
    } else {
        let session = Session::open_with_seed(PathBuf::from(from), true, &mut game, world, recipe.seed);
        if !session.error.is_empty() || !Path::new(from).is_file() {
            return Err(format!("the state in {from} could not be read ({})", session.error));
        }
        session
    };
    let changes = apply(&recipe, fast.as_ref(), &mut session, &mut game, world)?;
    session.write_made(out, &game)?;
    let marker = serde_json::json!({
        "made_by": "state-maker",
        "recipe": recipe.leg,
        "about": recipe.about,
        "from": from,
        "skipped_leg": skipped,
        "bug": bug,
        "build": env!("CARGO_PKG_VERSION"),
        "set": changes,
        "team": team,
    });
    std::fs::write(marker_of(out), serde_json::to_vec_pretty(&marker).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    Ok(format!("{} made from {from} -> {} ({} changes; {})", recipe.leg, out.display(), changes.len(), marker_of(out).display()))
}

/// A list of scene starts: `{"scenes": {"<id>": <recipe>}}`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Scenes {
    scenes: std::collections::BTreeMap<String, Recipe>,
}

/// Whether the scene's recipe says it begins by walking into a trigger line (its `about`).
pub fn walks_into_line(spec: &str) -> bool {
    let Some((file, id)) = spec.rsplit_once('#') else { return false };
    let list = std::fs::read_to_string(file).ok().and_then(|text| serde_json::from_str::<Scenes>(&text).ok());
    list.and_then(|l| l.scenes.get(id).map(|r| r.about.contains("walk into the line"))).unwrap_or(false)
}

/// A talk scene (`<map>: <script's name> (press A)`) starts beside its person, facing them across a counter where there is one, and
/// they are there: their hide flag is cleared where FireRed's script would not have shown them yet. Without a free cell beside them (a
/// fault of the made world) the recipe's own start stands.
fn beside(about: &str, session: &mut Session, game: &mut Game, world: &World) {
    let Some(name) = about.split_once(" (press A)").and_then(|(head, _)| head.split_once(": ")).map(|(_, name)| name) else { return };
    let mut data = actors::Data::source();
    if let Some(laid) = &world.laid {
        laid.lay_actors(&mut data);
    }
    let Some(people) = data.maps.get(&game.map) else { return };
    let named = || people.objects.iter().filter(|o| o.script.ends_with(name));
    let Some(person) = named().find(|o| o.here(&session.state)).or_else(|| named().next()) else { return };
    if person.flag != 0 {
        session.state.events.flag_clear(person.flag);
    }
    let map = world.map(&game.map);
    // (on land: a start in the water beside him is no talk a player without a surfer can make: Articuno's was set two cells off, in the sea)
    let free = |c: Cell| map.terrain_walkable(c) && !firered_native_prototype::surfable_behavior(map.behavior(c)) && !people.objects.iter().any(|o| o.at == c && o.here(&session.state));
    // The ways in: the doors, and the rim where another map joins.
    let mut ins: Vec<Cell> = map.warps.iter().map(|w| w.at).collect();
    if !map.connections.is_empty() {
        let (w, h) = (map.width() as i32, map.height() as i32);
        ins.extend((0..w).flat_map(|x| [Cell(x, 0), Cell(x, h - 1)]).chain((0..h).flat_map(|y| [Cell(0, y), Cell(w - 1, y)])).filter(|&c| free(c)));
    }
    let found = start_beside(person.at, game.facing, |c| map.behavior(c) == firered_native_prototype::MB_COUNTER, |c| map.terrain_walkable(c), free, &watched(people, &session.state, person.at), &ins);
    if let Some((at, facing)) = found {
        (game.position, game.facing, game.elevation) = (at, facing, map.elevation(at));
    }
}

/// `clear_start` on the cells one can walk to from `ins`: a free cell in a closed pocket (behind the thing talked to) is no
/// start. Where the walk reaches no side of the spot (a ledge, the water), the rule over every free cell stands.
fn start_beside(spot: Cell, facing: Cell, counter: impl Fn(Cell) -> bool, walkable: impl Fn(Cell) -> bool, free: impl Fn(Cell) -> bool, watched: &[Cell], ins: &[Cell]) -> Option<(Cell, Cell)> {
    let mut reached: std::collections::HashSet<(i32, i32)> = ins.iter().map(|c| (c.0, c.1)).collect();
    let mut todo = ins.to_vec();
    while let Some(c) = todo.pop() {
        for n in [Cell(c.0 + 1, c.1), Cell(c.0 - 1, c.1), Cell(c.0, c.1 + 1), Cell(c.0, c.1 - 1)] {
            if free(n) && reached.insert((n.0, n.1)) {
                todo.push(n);
            }
        }
    }
    clear_start(spot, facing, &counter, &walkable, |c| free(c) && reached.contains(&(c.0, c.1)), watched).or_else(|| clear_start(spot, facing, &counter, &walkable, &free, watched))
}

/// The cells a scene does not start on where it can help it: those a trainer looks along, from where he stands as far as he sees
/// (not the script's own person at `spot`), and the step boxes, whose script would run in the scene's place.
fn watched(people: &actors::Map, state: &firered_native_prototype::core::State, spot: Cell) -> Vec<Cell> {
    let looks = people.objects.iter().filter(|o| o.trainer_type != 0 && o.at != spot && o.here(state));
    let sight = looks.flat_map(|o| {
        let way = actors::facing(o.movement);
        (1..=i32::from(o.trainer_sight)).map(move |k| Cell(o.at.0 + way.0 * k, o.at.1 + way.1 * k))
    });
    sight.chain(people.coords.iter().map(|c| c.at)).collect()
}

/// Where a scene starts, by one rule: beside the script's own spot and facing it (across a counter where one is; two cells off, a
/// wall between, where no side of it is free), on a cell free to stand on and out of every trainer's sight, the recipe's own way
/// first. Only where every such cell is watched, a watched one.
pub(super) fn clear_start(spot: Cell, facing: Cell, counter: impl Fn(Cell) -> bool, walkable: impl Fn(Cell) -> bool, free: impl Fn(Cell) -> bool, watched: &[Cell]) -> Option<(Cell, Cell)> {
    let ways = [facing, Cell(0, -1), Cell(0, 1), Cell(-1, 0), Cell(1, 0)];
    let beside = ways.iter().filter_map(|&d| {
        let near = Cell(spot.0 - d.0, spot.1 - d.1);
        let at = if counter(near) { Cell(near.0 - d.0, near.1 - d.1) } else { near };
        free(at).then_some((at, d))
    });
    let across = ways.iter().filter_map(|&d| {
        let at = Cell(spot.0 - 2 * d.0, spot.1 - 2 * d.1);
        (free(at) && !walkable(Cell(spot.0 - d.0, spot.1 - d.1))).then_some((at, d))
    });
    let all: Vec<(Cell, Cell)> = beside.chain(across).collect();
    all.iter().find(|s| !watched.contains(&s.0)).or_else(|| all.first()).copied()
}

/// Where a scene that walks into a trigger line starts when `at`, facing `facing`, is not before it: a free cell beside one of the
/// line's cells and the way to step onto it; None where the start stands before it already, or no cell beside it is free.
fn before_trigger(line: &[Cell], at: Cell, facing: Cell, free: impl Fn(Cell) -> bool) -> Option<(Cell, Cell)> {
    if line.contains(&at.offset(facing)) && free(at) {
        return None;
    }
    [facing, Cell(0, 1), Cell(0, -1), Cell(1, 0), Cell(-1, 0)].into_iter().find_map(|d| {
        let mut sides: Vec<Cell> = line.iter().map(|c| Cell(c.0 - d.0, c.1 - d.1)).filter(|c| !line.contains(c) && free(*c)).collect();
        sides.sort_by_key(|c| (c.0 - at.0).abs() + (c.1 - at.1).abs());
        sides.first().map(|&c| (c, d))
    })
}

thread_local! {
    /// The made line's cell a walk-into-line scene is entered at, in place of its first: the story proof tries each in turn.
    pub(super) static ENTER_AT: std::cell::Cell<Option<(i32, i32)>> = const { std::cell::Cell::new(None) };
}

/// The trigger a scene walks into, by its `about` (`<map>: <trigger's name> (walk into the line)`).
fn line_name(about: &str) -> Option<&str> {
    about.split_once(" (walk into the line)").and_then(|(head, _)| head.split_once(": ")).map(|(_, name)| name)
}

/// The cells walked to from `at`, over `open` ones only.
fn walked_from(at: Cell, open: impl Fn(Cell) -> bool) -> HashSet<Cell> {
    let (mut reached, mut next) = (HashSet::from([at]), vec![at]);
    while let Some(c) = next.pop() {
        for side in [Cell(c.0, c.1 + 1), Cell(c.0, c.1 - 1), Cell(c.0 + 1, c.1), Cell(c.0 - 1, c.1)] {
            if open(side) && reached.insert(side) {
                next.push(side);
            }
        }
    }
    reached
}

/// The cells of a trigger line a player can step onto from off it, each once: free, with a free side that is not the line's and
/// that he comes to (`comes`).
fn enterable(line: &[Cell], free: impl Fn(Cell) -> bool, comes: impl Fn(Cell) -> bool) -> Vec<Cell> {
    let mut cells: Vec<Cell> = Vec::new();
    for &c in line {
        let entered = [Cell(0, 1), Cell(0, -1), Cell(1, 0), Cell(-1, 0)].into_iter().any(|d| {
            let side = Cell(c.0 - d.0, c.1 - d.1);
            !line.contains(&side) && free(side) && comes(side)
        });
        if entered && free(c) && !cells.contains(&c) {
            cells.push(c);
        }
    }
    cells
}

/// The made line's cells the start of `spec` does not enter, those a player can step onto: each is another way into the same scene.
pub(super) fn other_line_cells(spec: &str, about: &str, world: &World, intro: &Intro) -> Vec<(i32, i32)> {
    let (Some(name), Some(laid)) = (line_name(about), &world.laid) else { return Vec::new() };
    let mut game = Game::new_game(world, intro);
    let Ok(session) = scene(spec, &mut game, world, intro) else { return Vec::new() };
    let mut data = actors::Data::source();
    laid.lay_actors(&mut data);
    let Some(people) = data.maps.get(&game.map) else { return Vec::new() };
    let map = world.map(&game.map);
    let line: Vec<Cell> = people.coords.iter().filter(|c| c.script.ends_with(name)).map(|c| c.at).collect();
    // (no line cell in the water for one who does not surf: a player cannot be there that early, cerulean-1)
    let free = |c: Cell| map.terrain_walkable(c) && (game.surf.is_some() || !firered_native_prototype::surfable_behavior(map.behavior(c))) && !people.objects.iter().any(|o| o.at == c && o.here(&session.state));
    let ahead = game.position.offset(game.facing);
    // (only from the side the start walks to without crossing the line: the other side is past it, vermilion-2)
    let reached = walked_from(game.position, |c| !line.contains(&c) && free(c));
    let mut cells = enterable(&line, free, |c| reached.contains(&c));
    if cells.is_empty() {
        cells = enterable(&line, free, |_| true);
    }
    cells.into_iter().filter(|&c| c != ahead).map(|c| (c.0, c.1)).collect()
}

/// A scene that walks into a trigger line (`<map>: <trigger's name> (walk into the line)`) starts before the line where this world has
/// it: a zone's trigger lies where the layer laid it, not beside FireRed's cell.
fn walked_into(about: &str, session: &Session, game: &mut Game, world: &World) {
    let Some(name) = line_name(about) else { return };
    let Some(laid) = &world.laid else { return };
    let mut data = actors::Data::source();
    laid.lay_actors(&mut data);
    let Some(people) = data.maps.get(&game.map) else { return };
    // (the event's own cell, the first it is laid on: a line wider than FireRed's walks the player on from where he stepped, pewter_museum-1)
    // (a line that shuts the water beside the way has cells there too: one walks into it on land, cerulean-2)
    let map = world.map(&game.map);
    let event: Vec<Cell> = people.coords.iter().filter(|c| c.script.ends_with(name)).map(|c| c.at).collect();
    let near = |c: &Cell| (c.0 - game.position.0).abs() + (c.1 - game.position.1).abs();
    let asked = ENTER_AT.get().map(|(x, y)| Cell(x, y)).filter(|c| event.contains(c));
    // (a cell stepped onto from the side the start walks to, without crossing the line, goes first: the other side is past it; no
    // way round by water for one who does not surf, vermilion-2)
    let walks = walked_from(game.position, |c| !event.contains(&c) && map.terrain_walkable(c) && (game.surf.is_some() || !firered_native_prototype::surfable_behavior(map.behavior(c))) && !people.objects.iter().any(|o| o.at == c && o.here(&session.state)));
    let past = |c: &Cell| ![game.facing, Cell(0, 1), Cell(0, -1), Cell(1, 0), Cell(-1, 0)].iter().any(|d| walks.contains(&Cell(c.0 - d.0, c.1 - d.1)));
    let cells: Vec<Cell> = asked.or_else(|| event.iter().copied().min_by_key(|c| (map.elevation(*c) == 1, past(c), event.first() != Some(c), near(c)))).into_iter().collect();
    // (nor on a trigger of another name: a step along its own line fires nothing, ssanne_2f_corridor-3)
    let free = |c: Cell| map.terrain_walkable(c) && !people.coords.iter().any(|t| t.at == c) && !people.objects.iter().any(|o| o.at == c && o.here(&session.state));
    // (before the line on a cell no trainer watches, where there is one; a start that stands there already stays)
    let seen = watched(people, &session.state, game.position);
    let unseen = |c: Cell| free(c) && !seen.contains(&c);
    // (where no side of that cell is off every line, one steps in from another line's cell, as from FireRed's own road, vermilion-2)
    let from_line = |c: Cell| map.terrain_walkable(c) && !event.contains(&c) && !people.objects.iter().any(|o| o.at == c && o.here(&session.state));
    let comes = |c: Cell| unseen(c) && walks.contains(&c);
    if let Some((at, facing)) = before_trigger(&cells, game.position, game.facing, comes).or_else(|| {
        let stays = cells.contains(&game.position.offset(game.facing)) && unseen(game.position);
        (!stays).then(|| before_trigger(&cells, game.position, game.facing, free).or_else(|| before_trigger(&cells, game.position, game.facing, from_line))).flatten()
    }) {
        (game.position, game.facing, game.elevation) = (at, facing, map.elevation(at));
    }
}

/// A scene that plays on arrival stands at the recipe's place; where that is a trainer's sight, a step box or somebody's cell, on the
/// nearest free cell that is none of them.
fn clear_arrival(about: &str, session: &Session, game: &mut Game, world: &World) {
    if !about.contains("(plays on arrival)") {
        return;
    }
    let mut data = actors::Data::source();
    if let Some(laid) = &world.laid {
        laid.lay_actors(&mut data);
    }
    let Some(people) = data.maps.get(&game.map) else { return };
    let map = world.map(&game.map);
    let seen = watched(people, &session.state, Cell(i32::MIN, i32::MIN));
    let clear = |c: Cell| !seen.contains(&c) && !people.objects.iter().any(|o| o.at == c && o.here(&session.state));
    if clear(game.position) {
        return;
    }
    let from = game.position;
    let near = (1..=6).flat_map(|r: i32| (-r..=r).flat_map(move |x| [Cell(from.0 + x, from.1 + r - x.abs()), Cell(from.0 + x, from.1 - r + x.abs())]))
        .find(|&c| map.terrain_walkable(c) && !firered_native_prototype::surfable_behavior(map.behavior(c)) && clear(c));
    if let Some(at) = near {
        (game.position, game.elevation) = (at, map.elevation(at));
    }
}

/// A trainer's scene (`<map>: #<local id> (walk into sight)`) starts one step outside his line of sight, facing into it: at the far
/// end of the line walking at him, else beside one of its cells walking across it. The step is the scene's first; None where no cell
/// of the made place lets a player walk into what he sees.
fn into_sight(at: Cell, way: Cell, sight: u8, walkable: impl Fn(Cell) -> bool, free: impl Fn(Cell) -> bool) -> Option<(Cell, Cell)> {
    let cell = |k: i32| Cell(at.0 + way.0 * k, at.1 + way.1 * k);
    // (as far as he sees: a cell that is no floor ends his sight)
    let seen: Vec<Cell> = (1..=i32::from(sight)).map(cell).take_while(|&c| walkable(c)).collect();
    let end = seen.len() as i32;
    let head_on = (end == i32::from(sight) && end > 0).then(|| (cell(end + 1), Cell(-way.0, -way.1)));
    let sides = [Cell(way.1, way.0), Cell(-way.1, -way.0)];
    head_on.into_iter()
        .chain(seen.iter().rev().flat_map(|&c| sides.map(|s| (Cell(c.0 - s.0, c.1 - s.1), s))))
        .find(|s| free(s.0))
}

/// The player stands where `into_sight` says, for a recipe that asks it; false where it asks and no cell serves.
fn sighted(about: &str, session: &mut Session, game: &mut Game, world: &World) -> bool {
    let Some(id) = about.split_once(" (walk into sight)").and_then(|(head, _)| head.split_once(": #")).and_then(|(_, id)| id.parse::<u16>().ok()) else { return true };
    let mut data = actors::Data::source();
    if let Some(laid) = &world.laid {
        laid.lay_actors(&mut data);
    }
    let Some(people) = data.maps.get(&game.map) else { return false };
    let Some(him) = people.objects.iter().find(|o| o.local_id == id) else { return false };
    if him.flag != 0 {
        session.state.events.flag_clear(him.flag);
    }
    let map = world.map(&game.map);
    let seen = watched(people, &session.state, him.at);
    let free = |c: Cell| map.terrain_walkable(c) && !seen.contains(&c) && !people.objects.iter().any(|o| o.at == c && o.here(&session.state));
    let wet = |c: Cell| firered_native_prototype::surfable_behavior(map.behavior(c));
    let Some((at, facing, surfing)) = dry_else_surfing(free, wet, |free| into_sight(him.at, actors::facing(him.movement), him.trainer_sight, |c| map.terrain_walkable(c), free)) else { return false };
    (game.position, game.facing, game.elevation) = (at, facing, map.elevation(at));
    if surfing {
        surf_on_the_lead(session, game);
    }
    true
}

/// A start on land where one serves; else one on the water, the player surfing (a swimmer is walked into from the sea).
pub(super) fn dry_else_surfing(free: impl Fn(Cell) -> bool, wet: impl Fn(Cell) -> bool, find: impl Fn(&dyn Fn(Cell) -> bool) -> Option<(Cell, Cell)>) -> Option<(Cell, Cell, bool)> {
    let dry = |c: Cell| free(c) && !wet(c);
    find(&dry).map(|(at, way)| (at, way, false)).or_else(|| find(&free).map(|(at, way)| (at, way, wet(at))))
}

fn surf_on_the_lead(session: &Session, game: &mut Game) {
    if let Some(lead) = session.state.party.first() {
        game.surf = Some(firered_native_prototype::surf::Surfer { species: lead.species, slot: 0, pid: lead.personality });
    }
}

/// The recipe's place is the thing talked to (a notebook on its table): the player stands on a free cell beside it, facing it.
fn beside_the_thing(game: &mut Game, world: &World) -> bool {
    let map = world.map(&game.map);
    let thing = game.position;
    let found = [game.facing, Cell(0, -1), Cell(0, 1), Cell(-1, 0), Cell(1, 0)].into_iter().map(|d| (Cell(thing.0 - d.0, thing.1 - d.1), d)).find(|(c, _)| map.terrain_walkable(*c));
    found.is_some_and(|(at, facing)| {
        (game.position, game.facing, game.elevation) = (at, facing, map.elevation(at));
        true
    })
}

/// A start at a story scene: `--scene <list>#<id>`, the list a file `{"scenes": {"<id>": <recipe>}}`. The game starts on a new game's
/// state with the recipe applied (the state-maker's own steps) at the recipe's place; nothing is read from or written to a save.
pub fn scene(spec: &str, game: &mut Game, world: &World, intro: &Intro) -> Result<Session, String> {
    let (file, id) = spec.rsplit_once('#').ok_or("the form is --scene <list file>#<scene id>")?;
    let text = std::fs::read_to_string(file).map_err(|e| format!("the scene list {file} could not be read: {e}"))?;
    let list: Scenes = serde_json::from_str(&text).map_err(|e| format!("{file} is not a scene list: {e}"))?;
    let recipe = list.scenes.get(id).ok_or_else(|| format!("{file} has no scene {id}"))?;
    let mut made = Game::new_game(world, intro);
    made.door_cells = std::mem::take(&mut game.door_cells);
    let mut session = Session::new_game_made(&mut made, world, recipe.seed)?;
    apply(recipe, None, &mut session, &mut made, world)?;
    beside(&recipe.about, &mut session, &mut made, world);
    walked_into(&recipe.about, &session, &mut made, world);
    clear_arrival(&recipe.about, &session, &mut made, world);
    if !sighted(&recipe.about, &mut session, &mut made, world) {
        return Err(format!("no cell of {} lets the player walk into what that trainer sees", made.map));
    }
    // A Trainer Tower floor is stood on by a run that has cleared the floors under it, of the box's own kind.
    if let Some(floor) = made.map.strip_prefix("trainer_tower_").and_then(|f| f.strip_suffix('f')).and_then(|n| n.parse::<u8>().ok()) {
        session.state.tower.stand_on(floor, recipe.about.contains("DoubleBattleTrigger"));
    }
    let doorway = world.map(&made.map).warps.iter().any(|w| w.at == made.position);
    if recipe.place.is_some() && !doorway && !world.map(&made.map).terrain_walkable(made.position) && !beside_the_thing(&mut made, world) {
        return Err(format!("{} {:?} is not a cell to stand on", made.map, made.position));
    }
    if recipe.wild.as_ref().is_some_and(|w| w.surfing) {
        let lead = session.state.party.first().ok_or("a wild battle on the water needs a party")?;
        made.surf = Some(firered_native_prototype::surf::Surfer { species: lead.species, slot: 0, pid: lead.personality });
    }
    session.active = false;
    *game = made;
    Ok(session)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `playtest-route.json#id` with the file read from the project folder: the tests run with the app package's folder as the working folder.
    fn route_spec(id: &str) -> String {
        format!("{}/playtest-route.json#{id}", firered_native_prototype::PROJECT_ROOT)
    }
    use std::collections::HashMap;

    fn world() -> World {
        World::load(&firered_native_prototype::game_data("world.json")).unwrap()
    }
    fn intro() -> Intro {
        Intro::load(&firered_native_prototype::game_data("intro.json")).unwrap()
    }
    /// The Pewter Aide's scene is FireRed original's (Modern gives the RUNNING SHOES at the start and settles it): a scene that says
    /// `rules` is made under them, so the trigger is there to walk into.
    #[test]
    fn a_recipe_that_names_its_made_cell_starts_there() {
        let mut place: Place = serde_json::from_value(serde_json::json!({"map": "pallet", "cell": [1, 2], "facing": [0, -1]})).unwrap();
        assert_eq!(start_cell(&place, Some(Cell(5, 6))), Cell(5, 6));
        assert_eq!(start_cell(&place, None), Cell(1, 2));
        place.made = Some([7, 8]);
        assert_eq!(start_cell(&place, Some(Cell(5, 6))), Cell(7, 8));
        assert_eq!(start_cell(&place, None), Cell(1, 2), "no made world: FireRed's");
        let sided: Place = serde_json::from_str(r#"{"map": "a", "cell": [1, 2], "facing": [0, -1], "made": [7, 8], "made_facing": [1, 0]}"#).unwrap();
        assert_eq!(start_facing(&sided, true), Cell(1, 0), "the made world's own side of the thing");
        assert_eq!(start_facing(&sided, false), Cell(0, -1), "FireRed's map keeps FireRed's");
        assert_eq!(start_facing(&place, true), Cell(0, -1), "none named: the one facing");
    }

    #[test]
    fn a_scene_s_start_can_be_under_firered_original_s_rules() {
        let (world, intro) = (world(), intro());
        let list = std::env::temp_dir().join(format!("fr3d-scene-rules-{}.json", std::process::id()));
        let steps = r#""steps": [{"beat": "K02", "vars": [["VAR_MAP_SCENE_PEWTER_CITY", "0x406C", 1]]}]"#;
        std::fs::write(&list, format!(r#"{{"scenes": {{"own": {{"rules": "firered", {steps}}}, "modern": {{{steps}}}}}}}"#)).unwrap();
        let aide = |id: &str| {
            let session = scene(&format!("{}#{id}", list.display()), &mut Game::new_game(&world, &intro), &world, &intro).unwrap();
            let data = actors::Data::source();
            let fired = data.maps["pewter"].coord_at(firered_native_prototype::Cell(46, 22), 3, &session.state).unwrap().map(|c| c.script.clone());
            (fired, session.state.has_running_shoes())
        };
        let (own, modern) = (aide("own"), aide("modern"));
        std::fs::remove_file(&list).unwrap();
        assert_eq!(own, (Some("PewterCity_EventScript_RunningShoesAideTriggerMid".into()), false));
        assert_eq!(modern, (None, true));
    }

    /// A scene's start can be the girl's game: her model, and the scripts' answer to the gender question.
    #[test]
    fn a_scene_s_start_can_be_the_girl_s_game() {
        let (world, intro) = (world(), intro());
        let list = std::env::temp_dir().join(format!("fr3d-scene-girl-{}.json", std::process::id()));
        std::fs::write(&list, r#"{"scenes": {"s": {"girl": true}, "t": {}}}"#).unwrap();
        let start = |id: &str| scene(&format!("{}#{id}", list.display()), &mut Game::new_game(&world, &intro), &world, &intro).map(|s| s.state.gender_answer());
        let (girl, boy) = (start("s"), start("t"));
        std::fs::remove_file(&list).unwrap();
        assert_eq!((girl.unwrap(), boy.unwrap()), (1, 0));
    }

    /// A talk scene starts beside its person, facing them, and they are there: the recipe's own cell may stand diagonal to him, and
    /// FireRed hides him until a script of its own shows him.
    #[test]
    fn a_talk_scene_starts_beside_its_person_who_is_shown() {
        let (world, intro) = (world(), intro());
        let data = actors::Data::source();
        let person = |map: &str, name: &str| data.maps[map].objects.iter().find(|o| o.script.ends_with(name)).unwrap().clone();
        let (aide, selphy) = (person("pewter", "RunningShoesAide"), person("resort_gorgeous_house", "Selphy"));
        // (a cell diagonal to him)
        let diagonal = [Cell(1, 1), Cell(-1, 1), Cell(1, -1), Cell(-1, -1)].map(|d| aide.at.offset(d)).into_iter().find(|c| world.map("pewter").terrain_walkable(*c)).unwrap();
        let house = world.map("resort_gorgeous_house").spawn;
        let list = std::env::temp_dir().join(format!("fr3d-scene-beside-{}.json", std::process::id()));
        let recipe = |map: &str, name: &str, at: Cell| format!(r#"{{"about": "{map}: {name} (press A), at a test", "place": {{"map": "{map}", "cell": [{}, {}], "facing": [0, -1]}}}}"#, at.0, at.1);
        std::fs::write(&list, format!(r#"{{"scenes": {{"a": {}, "s": {}}}}}"#, recipe("pewter", "RunningShoesAide", diagonal), recipe("resort_gorgeous_house", "Selphy", Cell(house.0, house.1)))).unwrap();
        let start = |id: &str| {
            let mut game = Game::new_game(&world, &intro);
            let session = scene(&format!("{}#{id}", list.display()), &mut game, &world, &intro).unwrap();
            (game, session)
        };
        let (a, s) = (start("a"), start("s"));
        std::fs::remove_file(&list).unwrap();
        for ((game, session), person) in [(&a, &aide), (&s, &selphy)] {
            assert!(person.here(&session.state), "{} is shown", person.script);
            assert_eq!(game.position.offset(game.facing), person.at, "beside {} and facing", person.script);
            assert!(world.map(&game.map).terrain_walkable(game.position));
        }
    }

    /// By hand: each start of a scene list stands where its `about` says, facing its person (press A) or the trigger line it walks into.
    /// FR3D_SCENES names the list, FR3D_WORLD_ZONES the made world; without a list there is nothing to check.
    #[test]
    fn one_talks_from_the_first_free_side_over_a_counter_where_one_is() {
        let person = Cell(15, 15);
        let nobody = |_: Cell| false;
        let floor = |_: Cell| true;
        assert_eq!(clear_start(person, Cell(0, -1), nobody, floor, |c| c == Cell(16, 15), &[]), Some((Cell(16, 15), Cell(-1, 0))));
        assert_eq!(clear_start(person, Cell(0, -1), |c| c == Cell(15, 16), floor, |c| c == Cell(15, 17), &[]), Some((Cell(15, 17), Cell(0, -1))), "over the counter");
        assert_eq!(clear_start(person, Cell(0, -1), nobody, floor, |_| false, &[]), None);
    }

    /// A trainer is walked into from the far end of what he sees, else across it; a man against a wall sees nothing to walk into.
    #[test]
    fn a_swimmer_is_walked_into_from_the_water_where_no_land_serves() {
        let (him, down) = (Cell(5, 2), Cell(0, 1));
        let floor = |_: Cell| true;
        let start = |free: &dyn Fn(Cell) -> bool| into_sight(him, down, 1, floor, free);
        assert_eq!(dry_else_surfing(floor, |_| false, start), Some((Cell(5, 4), Cell(0, -1), false)), "on land");
        assert_eq!(dry_else_surfing(floor, |_| true, start), Some((Cell(5, 4), Cell(0, -1), true)), "all sea: surfing");
        assert_eq!(dry_else_surfing(floor, |c| c == Cell(5, 4), start), Some((Cell(4, 3), Cell(1, 0), false)), "a dry side goes first");
        assert_eq!(dry_else_surfing(|_| false, |_| true, start), None);
    }

    /// Each cell of a trigger line a player can step onto from off it is a way into its scene; one walled in by the line's own is not.
    #[test]
    fn a_trigger_line_is_entered_at_every_cell_a_player_can_step_onto() {
        let row = [Cell(3, 5), Cell(4, 5), Cell(5, 5), Cell(4, 5)];
        assert_eq!(enterable(&row, |_| true, |_| true), vec![Cell(3, 5), Cell(4, 5), Cell(5, 5)], "each once");
        assert_eq!(enterable(&row, |c| c != Cell(5, 5), |_| true), vec![Cell(3, 5), Cell(4, 5)], "not a wall's cell");
        assert_eq!(enterable(&row, |c| row.contains(&c), |_| true), vec![], "only the line's own cells are free: nothing to step from");
        let block: Vec<Cell> = (0..3).flat_map(|x| (0..3).map(move |y| Cell(x, y))).collect();
        assert_eq!(enterable(&block, |_| true, |_| true).len(), 8, "the middle is reached only across the line");
        assert_eq!(line_name("vermilion: CheckTicketRight (walk into the line), at the start of leg K03"), Some("CheckTicketRight"));
    }

    #[test]
    fn a_line_is_entered_from_the_side_the_start_walks_to() {
        // (a pier: the line is row 1, somebody stands north of its east end, and south of the line lies what the line shuts off)
        let line = [Cell(0, 1), Cell(1, 1), Cell(2, 1)];
        let free = |c: Cell| (0..3).contains(&c.0) && (0..3).contains(&c.1) && c != Cell(2, 0);
        let walks = walked_from(Cell(0, 0), |c| !line.contains(&c) && free(c));
        assert_eq!(walks, [Cell(0, 0), Cell(1, 0)].into_iter().collect(), "not across the line");
        assert_eq!(enterable(&line, free, |c| walks.contains(&c)), vec![Cell(0, 1), Cell(1, 1)], "not the end reached only from past it");
    }

    #[test]
    fn a_trainer_s_scene_starts_a_step_outside_his_sight() {
        let (him, down, floor) = (Cell(5, 2), Cell(0, 1), |_: Cell| true);
        assert_eq!(into_sight(him, down, 3, floor, floor), Some((Cell(5, 6), Cell(0, -1))), "walking at him");
        let shut = |c: Cell| c != Cell(5, 6);
        assert_eq!(into_sight(him, down, 3, floor, shut), Some((Cell(4, 5), Cell(1, 0))), "across his line");
        assert_eq!(into_sight(him, down, 3, |c| c != Cell(5, 3), floor), None, "no floor before him");
    }

    /// One rule for every scene's start: a cell in a trainer's sight gives way to another side of the same spot; watched is taken
    /// only where every side is.
    #[test]
    fn a_scene_starts_out_of_every_trainer_s_sight() {
        let (spot, none, floor) = (Cell(5, 5), |_: Cell| false, |_: Cell| true);
        assert_eq!(clear_start(spot, Cell(0, -1), none, floor, floor, &[]), Some((Cell(5, 6), Cell(0, -1))), "the recipe's own way");
        assert_eq!(clear_start(spot, Cell(0, -1), none, floor, floor, &[Cell(5, 6)]), Some((Cell(5, 4), Cell(0, 1))), "not where a trainer looks");
        let every = [Cell(5, 6), Cell(5, 4), Cell(6, 5), Cell(4, 5)];
        assert_eq!(clear_start(spot, Cell(0, -1), none, floor, floor, &every), Some((Cell(5, 6), Cell(0, -1))), "watched all round: still beside it");
        let wall = |c: Cell| c != Cell(5, 6);
        assert_eq!(clear_start(spot, Cell(0, -1), none, wall, |c| c == Cell(5, 7), &[]), Some((Cell(5, 7), Cell(0, -1))), "two cells off, the wall between");
    }

    /// The Fighting Dojo's ball: the side behind it is free and out of every step box, and no way leads there.
    #[test]
    fn a_scene_is_not_started_in_a_closed_pocket() {
        let (spot, none, floor) = (Cell(6, 3), |_: Cell| false, |_: Cell| true);
        let walls = [Cell(5, 2), Cell(5, 3), Cell(9, 2), Cell(9, 3), Cell(6, 1), Cell(7, 1), Cell(8, 1), Cell(6, 3), Cell(8, 3), Cell(7, 4)];
        let free = |c: Cell| (3..12).contains(&c.0) && (1..10).contains(&c.1) && !walls.contains(&c);
        let boxed = [Cell(6, 4)];
        assert_eq!(start_beside(spot, Cell(0, -1), none, floor, free, &boxed, &[Cell(7, 9)]), Some((Cell(6, 4), Cell(0, -1))), "south of it, where the way leads");
        assert_eq!(start_beside(spot, Cell(0, -1), none, floor, free, &boxed, &[]), Some((Cell(6, 2), Cell(0, 1))), "no way known: every free cell");
    }

    #[test]
    fn a_start_not_before_its_trigger_line_is_set_before_it() {
        // A line across x = 3 to 5 at z = 4; the recipe stands elsewhere, facing south.
        let line = [Cell(3, 4), Cell(4, 4), Cell(5, 4)];
        let free = |_: Cell| true;
        assert_eq!(before_trigger(&line, Cell(9, 9), Cell(0, 1), free), Some((Cell(5, 3), Cell(0, 1))), "the nearest of the line's cells, walked into the recipe's way");
        assert_eq!(before_trigger(&line, Cell(4, 3), Cell(0, 1), free), None, "before it already");
        let north_shut = |c: Cell| c.1 != 3;
        assert_eq!(before_trigger(&line, Cell(9, 9), Cell(0, 1), north_shut), Some((Cell(5, 5), Cell(0, -1))), "another side where that one is shut");
        assert_eq!(before_trigger(&[], Cell(0, 0), Cell(0, 1), free), None);
    }

    /// By hand: see below.
    #[test]
    fn a_scene_list_s_starts_stand_where_their_about_says() {
        use firered_native_prototype::{world_zone, MB_COUNTER};
        let Ok(file) = std::env::var("FR3D_SCENES") else { return };
        let world = match world_zone::setting(std::env::var_os(world_zone::SETTING)) {
            Some(folder) => world_zone::places(Some(&folder), &firered_native_prototype::game_data("world.json"), &|_, n| n.always_there()).unwrap(),
            None => world(),
        };
        let intro = intro();
        let mut people = actors::Data::source();
        if let Some(laid) = &world.laid {
            laid.lay_actors(&mut people);
        }
        let list: Scenes = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        let mut faults = Vec::new();
        for (id, recipe) in &list.scenes {
            let mut game = Game::new_game(&world, &intro);
            let session = match scene(&format!("{file}#{id}"), &mut game, &world, &intro) {
                Ok(session) => session,
                Err(e) => {
                    faults.push(format!("{id}: {e}"));
                    continue;
                }
            };
            let map = world.map(&game.map);
            let mut ahead = game.position.offset(game.facing);
            if let Some(name) = recipe.about.split_once(" (press A)").and_then(|(head, _)| head.split_once(": ")).map(|(_, name)| name) {
                if map.behavior(ahead) == MB_COUNTER {
                    ahead = ahead.offset(game.facing);
                }
                let there = people.maps.get(&game.map).is_some_and(|m| m.objects.iter().any(|o| o.script.ends_with(name) && o.at == ahead && o.here(&session.state)));
                if !there {
                    faults.push(format!("{id}: {name} is not ahead of {:?} {:?}", game.position, game.facing));
                }
            } else if recipe.about.contains("walk into the line") && !people.maps.get(&game.map).is_some_and(|m| m.coord_at(ahead, game.elevation, &session.state).unwrap().is_some()) {
                faults.push(format!("{id}: no trigger line ahead of {:?} {:?}", game.position, game.facing));
            }
        }
        eprintln!("{} starts of {file}, {} faults", list.scenes.len(), faults.len());
        assert!(faults.is_empty(), "{}", faults.join("\n"));
    }

    /// A wild battle by recipe: the start says which Pokemon, and one met on the water starts with RED riding.
    #[test]
    fn a_scene_s_start_can_be_a_wild_battle() {
        let (world, intro) = (world(), intro());
        let list = std::env::temp_dir().join(format!("fr3d-scene-wild-{}.json", std::process::id()));
        std::fs::write(&list, r#"{"scenes": {
            "grass": {"party": [{"species": "SPECIES_IVYSAUR", "level": 30}], "wild": {"species": "PIDGEY", "level": 5}},
            "water": {"party": [{"species": "SPECIES_LAPRAS", "level": 30}], "wild": {"species": "TENTACOOL", "level": 10, "surfing": true}},
            "none": {}}}"#).unwrap();
        let spec = |id: &str| format!("{}#{id}", list.display());
        let start = |id: &str| {
            let mut game = Game::new_game(&world, &intro);
            scene(&spec(id), &mut game, &world, &intro).unwrap();
            (wild_of(&spec(id)).map(|w| (w.species, w.level)), game.surf.is_some())
        };
        let (grass, water, none) = (start("grass"), start("water"), start("none"));
        std::fs::remove_file(&list).unwrap();
        assert_eq!(grass, (Some(("PIDGEY".into(), 5)), false));
        assert_eq!(water, (Some(("TENTACOOL".into(), 10)), true));
        assert_eq!(none, (None, false));
    }

    /// What a scene's script can read that flags, vars and items do not hold: the rival's name, the coins, the Safari game.
    #[test]
    fn a_scene_s_start_holds_the_rival_s_name_the_coins_and_the_safari_game() {
        let (world, intro) = (world(), intro());
        let list = std::env::temp_dir().join(format!("fr3d-scene-fields-{}.json", std::process::id()));
        std::fs::write(&list, r#"{"scenes": {"s": {"rival_name": "GARY", "coins": 500, "safari": {"balls": 12, "steps": 340}}}}"#).unwrap();
        let mut game = Game::new_game(&world, &intro);
        let session = scene(&format!("{}#s", list.display()), &mut game, &world, &intro);
        std::fs::remove_file(&list).unwrap();
        let state = session.unwrap().state;
        assert_eq!((state.rival_name(), state.coins, state.safari_balls, state.safari_steps), ("GARY", 500, 12, 340));
        assert!(state.events.flag_get(firered_native_prototype::safari::SAFARI_MODE_FLAG), "in the game: FireRed's own mode flag");
    }

    /// A start at a scene is the state a played game has there, in what the scene's script reads: here the lab's own script gives the
    /// starter to one new game, and the scene's recipe names it for another.
    #[test]
    fn a_start_at_a_scene_holds_what_a_played_game_holds_there() {
        use firered_native_prototype::field;
        let (world, intro) = (world(), intro());
        let mut game = Game::new_game(&world, &intro);
        let mut played = Session::new_game_made(&mut game, &world, 7).unwrap();
        let squirtle = played.data.id("SPECIES_SQUIRTLE").unwrap();
        let bulbasaur = played.data.id("SPECIES_BULBASAUR").unwrap();
        // What the ball's script leaves for the chosen one (PalletTown_ProfessorOaksLab_EventScript_SquirtleBall).
        for (var, value) in [(0x4001, 1), (0x4002, squirtle), (0x4003, bulbasaur), (0x4004, 7)] {
            played.state.events.var_set(var, value).unwrap();
        }
        let scripts = field::Data::source();
        let mut vm = field::Vm::start(&scripts, "PalletTown_ProfessorOaksLab_EventScript_ChoseStarter").unwrap();
        for _ in 0..128 {
            if vm.run(&scripts, &played.data, &mut played.state, 32).unwrap() == field::Step::End {
                break;
            }
        }
        assert_eq!(played.state.party.len(), 1, "the played game has its starter");

        let dir = firered_native_prototype::TestPath::new(format!("scene-start-{}", firered_native_prototype::test_run_id()));
        std::fs::create_dir_all(&*dir).unwrap();
        let list = dir.join("scenes.json");
        std::fs::write(&list, r#"{"scenes": {"rival": {"starter": "SQUIRTLE", "party": [{"species": "SPECIES_SQUIRTLE", "level": 5}],
            "steps": [{"beat": "the starter is chosen", "flags": [["FLAG_SYS_POKEMON_GET", "0x828"]], "items": [["ITEM_POTION", 2]]}],
            "place": {"map": "route1", "cell": [12, 36], "facing": [0, -1]}}}}"#).unwrap();
        let mut start = Game::new(&world, "pallet");
        let made = scene(&format!("{}#rival", list.display()), &mut start, &world, &intro).unwrap();
        assert!(!made.active, "a scene start writes no save");
        assert_eq!((start.map.as_str(), start.position, start.facing), ("route1", Cell(12, 36), Cell(0, -1)));
        assert_eq!(made.state.party.len(), 1);
        assert_eq!((made.state.party[0].species, made.state.party[0].level), (played.state.party[0].species, played.state.party[0].level));
        assert_eq!(made.state.events.flag_get(0x828), played.state.events.flag_get(0x828));
        assert_eq!(made.state.pokedex.caught(squirtle), played.state.pokedex.caught(squirtle));
        assert!(made.state.bag.has(&made.data, made.data.id("ITEM_POTION").unwrap(), 2));
        assert!(scene(&format!("{}#nobody", list.display()), &mut start, &world, &intro).is_err(), "a scene the list has not is named");
    }

    /// The K17 fault of 12-15 (BUG-b06c852e: BLAINE led with ARCANINE, no Mega, from a state made over K08.made): a state past the Hideout
    /// (FLAG_HIDE_CELADON_ROCKETS set) under the mega rule is given GIOVANNI's five gifts and the count at 5, the KEY STONE in KEY ITEMS;
    /// a state before the Hideout, one under FireRed original's rules, and one whose count is at 5 already are left as they are.
    #[test]
    fn a_state_past_the_hideout_holds_giovanni_s_mega_gifts_under_the_mega_rule() {
        assert!(firered_native_prototype::own_scenes::TAKEN_VARIABLES.contains(&("VAR_GAME_MEGA_GIFT_STEP", VAR_GAME_MEGA_GIFT_STEP)));
        let (world, intro) = (world(), intro());
        let made = |rules: firered_native_prototype::core::Rules, flag: bool, step: u16| {
            let mut game = Game::new_game(&world, &intro);
            let mut session = Session::open(Default::default(), false, &mut game, &world);
            session.state.rules = Some(rules);
            if flag {
                session.state.events.flag_set(FLAG_HIDE_CELADON_ROCKETS);
            }
            session.state.events.var_set(VAR_GAME_MEGA_GIFT_STEP, step).unwrap();
            let mut maker = Maker { session: &mut session, world: &world, actors: actors::Data::source(), scripts: field::Data::source(), changes: Vec::new() };
            maker.mega_gifts().unwrap();
            let changes = std::mem::take(&mut maker.changes);
            let held: Vec<bool> = MEGA_GIFTS.iter().map(|i| session.state.bag.has(&session.data, session.data.ids[*i], 1)).collect();
            (held, session.state.events.var_get(VAR_GAME_MEGA_GIFT_STEP).unwrap(), changes, session.data.pocket(session.data.ids["ITEM_KEY_STONE"]))
        };
        use firered_native_prototype::core::Rules;
        let (held, step, changes, pocket) = made(Rules::modern(), true, 0);
        assert_eq!((held, step), (vec![true; 5], 5), "past the Hideout under the mega rule: the five gifts and the count at 5");
        assert_eq!(pocket, Some(1), "the KEY STONE is a KEY ITEM");
        assert!(changes.contains(&"item ITEM_KEY_STONE x1".to_string()) && changes.contains(&"var VAR_GAME_MEGA_GIFT_STEP 0x40BD = 5".to_string()), "{changes:?}");
        assert_eq!(made(Rules::modern(), false, 0).0, vec![false; 5], "before the Hideout: nothing");
        assert_eq!(made(Rules::firered(), true, 0).0, vec![false; 5], "FireRed original: GIOVANNI gives no stone");
        assert_eq!(made(Rules::modern(), true, 5).0, vec![false; 5], "the count at 5: the talk gave them already, nothing more");
    }

    /// A machine's move is taught to a free slot first, else the last slot no move taught here has taken: three machines on a PIKACHU (two level moves)
    /// leave its first move and all three machine moves; a fourth machine on a full set of taught slots stops by name, it does not overwrite a move just taught.
    #[test]
    fn a_taught_move_never_overwrites_one_taught_just_before() {
        let (world, intro) = (world(), intro());
        let mut game = Game::new_game(&world, &intro);
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        let mut maker = Maker { session: &mut session, world: &world, actors: actors::Data::source(), scripts: field::Data::source(), changes: Vec::new() };
        let give = |teach: &[&str]| Give { species: "SPECIES_PIKACHU".into(), level: 5, teach: teach.iter().map(|m| m.to_string()).collect(), friendship: None , ..Default::default() };
        maker.party(&[give(&["MOVE_CUT", "MOVE_SURF", "MOVE_STRENGTH"])]).unwrap();
        let moves = maker.session.state.party[0].moves;
        let ids = |names: &[&str]| names.iter().map(|n| maker.session.data.ids[*n]).collect::<Vec<u16>>();
        for id in ids(&["MOVE_CUT", "MOVE_SURF", "MOVE_STRENGTH"]) {
            assert!(moves.contains(&id), "{id} is not among {moves:?}");
        }
        assert_ne!(moves[0], 0, "its first move is kept: {moves:?}");
        let e = maker.party(&[give(&["MOVE_CUT", "MOVE_SURF", "MOVE_STRENGTH", "MOVE_FLASH", "MOVE_ROCK_SMASH"])]).unwrap_err();
        assert!(e.contains("MOVE_ROCK_SMASH cannot be taught"), "{e}");
    }

    fn folder(name: &str) -> firered_native_prototype::TestPath {
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-state-maker-{name}-{}", firered_native_prototype::test_run_id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// FireRed's constants: every `#define NAME value` of the pinned decomp's headers, values worked out (names, `+`, `-`, parentheses).
    fn firered_constants() -> HashMap<String, i64> {
        let root = std::env::var("FR3D_REFERENCE").map(PathBuf::from).unwrap_or_else(|_| std::path::Path::new(firered_native_prototype::PROJECT_ROOT).join("reference/pokefirered"));
        let mut raw: HashMap<String, String> = HashMap::new();
        for file in ["opponents.h", "trainers.h", "flags.h", "vars.h"] {
            let path = root.join("include/constants").join(file);
            let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("FireRed's {file} is read from the pinned decomp ({}): {e} (tools/fetch-reference.ps1, or FR3D_REFERENCE)", path.display()));
            for line in text.lines() {
                if let Some(rest) = line.strip_prefix("#define ") {
                    let mut parts = rest.splitn(2, char::is_whitespace);
                    if let (Some(name), Some(value)) = (parts.next(), parts.next()) {
                        raw.insert(name.to_string(), value.split("//").next().unwrap().trim().to_string());
                    }
                }
            }
        }
        fn eval(name: &str, raw: &HashMap<String, String>, out: &mut HashMap<String, i64>) -> Option<i64> {
            if let Some(v) = out.get(name) {
                return Some(*v);
            }
            let expr = raw.get(name)?.replace(['(', ')'], " ");
            let (mut total, mut sign) = (0i64, 1i64);
            for token in expr.split_whitespace() {
                match token {
                    "+" => sign = 1,
                    "-" => sign = -1,
                    t => {
                        let v = match t.strip_prefix("0x") {
                            Some(h) => i64::from_str_radix(h, 16).ok()?,
                            None => t.parse::<i64>().ok().or_else(|| eval(t, raw, out))?,
                        };
                        total += sign * v;
                    }
                }
            }
            out.insert(name.to_string(), total);
            Some(total)
        }
        let mut out = HashMap::new();
        for name in raw.keys().cloned().collect::<Vec<_>>() {
            eval(&name, &raw, &mut out);
        }
        out
    }

    /// Every flag and variable row of every seed is FireRed's: its name in flags.h / vars.h has the number the row says (or the game's own name
    /// for one of FireRed's unused numbers: game-flags.json, own_scenes::TAKEN_VARIABLES).
    #[test]
    fn every_flag_and_variable_of_the_seeds_is_firereds_own() {
        let constants = firered_constants();
        let world = world();
        let seeds: HashMap<String, Recipe> = ["K13", "S01", "P01", "P09"].iter().map(|id| (id.to_string(), route_recipe(&route_spec(id), false, &world).unwrap())).collect();
        // The game's own flags (game-flags.json) are FireRed's unused numbers under FireRed's name for them.
        let own: Vec<_> = firered_native_prototype::game_flags::all().iter().map(|f| (f.firered.clone(), f.id())).collect();
        for (leg, recipe) in &seeds {
            for step in &recipe.steps {
                for (name, number) in step.flags.iter().chain(&step.clear) {
                    let id = i64::from(hex(number).unwrap());
                    let firered = constants.get(name).copied().or_else(|| own.iter().find(|(n, _)| n == name).map(|(_, i)| i64::from(*i)));
                    assert_eq!(firered, Some(id), "{leg}, {}: {name} {number}", step.beat);
                }
                // The game's own variables (own_scenes::TAKEN_VARIABLES: K08's VAR_GAME_MEGA_GIFT_STEP) are FireRed's unused numbers under the game's name.
                for (name, number, _) in &step.vars {
                    let own = firered_native_prototype::own_scenes::TAKEN_VARIABLES.iter().find(|(n, _)| *n == name.as_str()).map(|(_, v)| i64::from(*v));
                    assert_eq!(constants.get(name).copied().or(own), Some(i64::from(hex(number).unwrap())), "{leg}, {}: {name} {number}", step.beat);
                }
            }
        }
    }

    /// Every seed names the lead's level the legs before it left it, and the lead is brought to it after the team is given (S01, P01 and P09
    /// once got K12's team at its K12 level).
    #[test]
    fn every_seed_brings_the_lead_to_the_level_its_legs_left_it_at() {
        let world = world();
        for id in ["K13", "S01", "P01", "P09"] {
            let recipe = route_recipe(&route_spec(id), false, &world).unwrap();
            let level = recipe.lead_level.unwrap_or_else(|| panic!("seed {id} has no lead level"));
            assert!(level > 5, "seed {id}: the lead is Lv{level}, the legs before it train past Lv5");
            assert!(recipe.party.as_ref().is_some_and(|p| !p.is_empty()), "seed {id} names a team");
        }
        let (k13, p09) = (route_recipe(route_spec("K13").as_str(), false, &world).unwrap(), route_recipe(route_spec("P09").as_str(), false, &world).unwrap());
        assert!(p09.lead_level >= k13.lead_level, "a later seed's lead is not lower than an earlier one's");
    }

    /// D-1029: `--team fast` makes the same state with the route's fast team: MEWTWO leads at the route's level; for every HM the made bag holds the
    /// member the game's own TM/HM table lets learn it carries its move (K13's bag has CUT, SURF and STRENGTH: VENUSAUR and BLASTOISE join for CUT and
    /// SURF, MEWTWO takes STRENGTH); the bag holds the MAX REPELs; the options are the menu's FAST and OFF; the marker names the team.
    #[test]
    fn the_fast_team_leads_with_mewtwo_and_each_hm_the_bag_holds_has_an_able_carrier() {
        let (world, intro) = (world(), intro());
        let dir = folder("fast");
        let made = |seed: &str| {
            let out = dir.join(format!("{seed}.json"));
            let args: Vec<String> = ["--make-state", route_spec(seed).as_str(), "--out", out.to_str().unwrap(), "--team", "fast"].iter().map(|s| s.to_string()).collect();
            assert_eq!(run(&args, &world, &intro), Some(0), "{seed} is made with the fast team");
            let mut game = Game::new(&world, "pallet");
            let session = Session::open(out.clone(), true, &mut game, &world);
            assert!(session.error.is_empty(), "{}", session.error);
            (session, out)
        };
        let team = |s: &Session| s.state.party.iter().map(|m| (s.data.species_id_name(m.species), m.level)).collect::<Vec<_>>();
        let route: serde_json::Value = serde_json::from_slice(&std::fs::read(format!("{}/playtest-route.json", firered_native_prototype::PROJECT_ROOT)).unwrap()).unwrap();
        let level = route["fast"]["level"].as_u64().unwrap() as u8;

        let (k13, out) = made("K13");
        assert_eq!(team(&k13), [("MEWTWO".to_string(), level), ("VENUSAUR".to_string(), 50), ("BLASTOISE".to_string(), 50)]);
        let data = &k13.data;
        for (member, mv) in [(1, "MOVE_CUT"), (2, "MOVE_SURF"), (0, "MOVE_STRENGTH")] {
            assert!(k13.state.party[member].moves.contains(&data.ids[mv]), "{} carries {mv}", member);
        }
        assert!(!k13.state.party[0].moves.contains(&data.ids["MOVE_CUT"]), "the lead cannot learn CUT, the table says so");
        let repels = data.ids["ITEM_MAX_REPEL"];
        let held: u32 = k13.state.bag.pockets[data.pocket(repels).expect("MAX REPEL has a pocket")].iter().filter(|slot| slot.item == repels).map(|slot| u32::from(slot.quantity)).sum();
        assert_eq!(held, 99, "the bag holds exactly 99 MAX REPELs");
        let stored = k13.state.rules();
        assert_eq!((stored.text_speed, stored.battle_scenes), (Some(2), Some(2)), "TEXT SPEED FAST, BATTLE SCENES OFF as the menu writes them");
        let marker: serde_json::Value = serde_json::from_slice(&std::fs::read(marker_of(&out)).unwrap()).unwrap();
        assert_eq!(marker["team"].as_str(), Some("fast"));
    }

    /// D-1029: a move no species of the fast team can learn stops the state maker by the move's name; a word the options menu cannot produce stops it
    /// too.
    #[test]
    fn a_move_no_species_can_learn_and_an_option_the_menu_lacks_stop_the_maker() {
        let (world, intro) = (world(), intro());
        let dir = folder("fast-refuse");
        let text = std::fs::read_to_string(format!("{}/playtest-route.json", firered_native_prototype::PROJECT_ROOT)).unwrap();
        let try_route = |name: &str, edited: String| {
            let file = dir.join(format!("{name}.json"));
            std::fs::write(&file, edited).unwrap();
            let spec = format!("{}#K13", file.display());
            make("new", &spec, &dir.join(format!("{name}-out.json")), None, None, Some("fast"), &world, &intro)
        };
        let e = try_route("pidgeot", text.replace("\"SPECIES_BLASTOISE\"", "\"SPECIES_PIDGEOT\"")).unwrap_err();
        assert!(e.contains("no species of the fast team can learn MOVE_SURF"), "{e}");
        let e = try_route("speed", text.replace("\"text_speed\": \"FAST\"", "\"text_speed\": \"WARP\"")).unwrap_err();
        assert!(e.contains("TEXT SPEED WARP"), "{e}");
        let e = make("new", &route_spec("K13"), &dir.join("other.json"), None, None, Some("slow"), &world, &intro).unwrap_err();
        assert!(e.contains("`fast` only"), "{e}");
    }

    /// D-1029: the state maker is run with `--team fast` for each of the route's four seeds; each made state holds, for every HM its bag holds,
    /// a party member that carries that move, so no leg's made start stops for
    /// want of a carrier.
    #[test]
    fn every_seed_made_with_the_fast_team_has_a_carrier_for_each_hm_its_bag_holds() {
        let (world, intro) = (world(), intro());
        let dir = folder("fast-hms");
        for seed in ["K13", "S01", "P01", "P09"] {
            let out = dir.join(format!("{seed}.json"));
            make("new", &route_spec(seed), &out, None, None, Some("fast"), &world, &intro).unwrap_or_else(|e| panic!("{seed}: {e}"));
            let mut game = Game::new(&world, "pallet");
            let session = Session::open(out, true, &mut game, &world);
            assert!(session.error.is_empty(), "{seed}: {}", session.error);
            let data = &session.data;
            let mut held_hms = 0;
            let mut item = data.ids["ITEM_HM01"];
            while let Some(mv) = data.tm_hm_move(item) {
                if session.state.bag.has(data, item, 1) {
                    held_hms += 1;
                    assert!(session.state.party.iter().any(|m| m.moves.contains(&mv)), "{seed}: the bag holds the HM for move {mv} and no party member carries it");
                }
                item += 1;
            }
            assert!(held_hms > 0, "{seed}: the bag holds HMs");
            assert!(session.state.party.len() <= PARTY_SLOTS, "{seed}: {} members", session.state.party.len());
        }
    }

    /// D-1029, decided 12-14: the fast lead must not run out of PP over a leg's longest trainer stretch. MEWTWO at 100 knows its level's last
    /// four (level_up_learnsets.h sMewtwoLevelUpLearnset: PSYCHIC 66, PSYCH UP 77, FUTURE SIGHT 88, AMNESIA 99), 25 damaging PP; on 549df225
    /// K05.5 used all ten of PSYCHIC's on each stretch between Cerulean's Center and the trainers of Route 24 and 25, and fought on with PSYCH UP
    /// (ODDISH Lv13 took 15000 frames) until the clock cut the leg. The route's `teach` gives it CONFUSION, its own move at 1 in the same list
    /// (battle_moves.h: 50 power, 25 PP), over AMNESIA; the taught move counts as one of the lead's field moves, so carrying STRENGTH and FLASH
    /// it keeps PSYCHIC and CONFUSION. The longest stretch with no Center is the League: 26 Pokemon (trainer_parties.h sParty_EliteFourLorelei,
    /// _Bruno, _Agatha, _Lance five each, sParty_ChampionFirstSquirtle six, Lv51 to 63).
    /// K20.2 (12-16): the fast MEWTWO lost the League with two Psychic attacks. The K20 seed (eight badges) carries STRENGTH where FUTURE SIGHT
    /// was, so it is made with ICE BEAM over PSYCH UP (PSYCHIC, STRENGTH and CONFUSION kept, the PP of each move its own); a MEWTWO that still
    /// knows both level moves learns both machines; the K13 seed (five badges) keeps its level moves.
    #[test]
    fn a_fast_lead_with_the_eighth_badge_knows_the_league_s_machines() {
        let (world, intro) = (world(), intro());
        let dir = folder("league-machines");
        let lead_moves = |seed: &str| {
            let out = dir.join(format!("{seed}.json"));
            make("new", &route_spec(seed), &out, None, None, Some("fast"), &world, &intro).unwrap_or_else(|e| panic!("{seed}: {e}"));
            let mut game = Game::new(&world, "pallet");
            let session = Session::open(out, true, &mut game, &world);
            assert!(session.error.is_empty(), "{seed}: {}", session.error);
            let data = &session.data;
            let lead = session.state.party[0].clone();
            assert_eq!(data.species_id_name(lead.species), "MEWTWO", "{seed}");
            let names: Vec<String> = lead.moves.iter().map(|id| data.ids.iter().filter(|(n, v)| **v == *id && n.starts_with("MOVE_")).map(|(n, _)| n.clone()).min().unwrap_or_default()).collect();
            let pp: Vec<(String, u8)> = names.iter().cloned().zip(lead.pp).collect();
            (names, pp, (0..4).map(|s| data.max_pp(lead.moves[s], lead.pp_bonuses, s)).collect::<Vec<_>>())
        };
        let (k20, pp, max) = lead_moves("K20");
        for mv in ["MOVE_PSYCHIC", "MOVE_CONFUSION", "MOVE_ICE_BEAM", "MOVE_STRENGTH"] {
            assert!(k20.iter().any(|m| m == mv), "K20's lead knows {mv}: {k20:?}");
        }
        assert_eq!(pp.iter().map(|(_, p)| *p).collect::<Vec<_>>(), max, "each move's PP is its own: {pp:?}");
        let (k13, _, _) = lead_moves("K13");
        assert!(!k13.iter().any(|m| m == "MOVE_ICE_BEAM" || m == "MOVE_THUNDERBOLT"), "K13 has five badges: {k13:?}");
        // K19's real end (K20's start on 12-16): MEWTWO Lv100 with its level's moves and CONFUSION, no HM: both machines.
        let mut game = Game::new_game(&world, &intro);
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        let ids = |s: &Session, names: [&str; 4]| names.map(|n| s.data.ids[n]);
        let mewtwo = session.data.ids["SPECIES_MEWTWO"];
        let Session { data, state, .. } = &mut session;
        let mut mon = Pokemon::create(data, &mut state.rng, mewtwo, 100, 32, None, OtId::Player, state.trainer_id).unwrap();
        mon.set_moves(data, ["MOVE_PSYCHIC", "MOVE_PSYCH_UP", "MOVE_FUTURE_SIGHT", "MOVE_CONFUSION"].map(|n| data.ids[n]));
        state.give_mon(data, mon).unwrap();
        state.events.flag_set(FLAG_BADGE08_GET);
        let mut maker = Maker { session: &mut session, world: &world, actors: actors::Data::source(), scripts: field::Data::source(), changes: Vec::new() };
        maker.league_machines().unwrap();
        let want = ids(&session, ["MOVE_PSYCHIC", "MOVE_ICE_BEAM", "MOVE_THUNDERBOLT", "MOVE_CONFUSION"]);
        assert_eq!(session.state.party[0].moves, want, "both machines over PSYCH UP and FUTURE SIGHT");
    }

    #[test]
    fn the_fast_lead_keeps_psychic_and_confusion_with_every_hm_it_can_carry() {
        let (world, intro) = (world(), intro());
        let dir = folder("fast-pp");
        for seed in ["K03", "K13", "P09"] {
            let out = dir.join(format!("{seed}.json"));
            make("new", &route_spec(seed), &out, None, None, Some("fast"), &world, &intro).unwrap_or_else(|e| panic!("{seed}: {e}"));
            let mut game = Game::new(&world, "pallet");
            let session = Session::open(out, true, &mut game, &world);
            assert!(session.error.is_empty(), "{seed}: {}", session.error);
            let data = &session.data;
            let lead = &session.state.party[0];
            assert_eq!(data.species_id_name(lead.species), "MEWTWO", "{seed}");
            for mv in ["MOVE_PSYCHIC", "MOVE_CONFUSION"] {
                assert!(lead.moves.contains(&data.ids[mv]), "{seed}: the lead knows {mv}: {:?}", lead.moves);
            }
            let power = |id: u16| data.moves.get(&id).and_then(|mv| mv.fields.get("power")).and_then(|p| p.trim().parse::<u32>().ok()).unwrap_or(0);
            let damaging: u32 = lead.moves.iter().zip(lead.pp).filter(|(id, _)| power(**id) > 0).map(|(_, pp)| u32::from(pp)).sum();
            assert!(damaging >= 35, "{seed}: the lead's damaging moves hold {damaging} PP, PSYCHIC's 10 and CONFUSION's 25 at least");
        }
    }

    /// The HM the next leg gets in its own play has a member able to learn it, its move not taught (the leg teaches it). K06's seed (the bag has no
    /// HM yet; the captain gives HM01 in the leg, its `makes`) and the state after a skipped K05 (K06 starts from it) are MEWTWO and VENUSAUR,
    /// VENUSAUR not knowing CUT (BUG-d20ed2b5: MEWTWO alone, no card ABLE at "CUT taught"); K12's seed (HM03 and HM04 in its leg) can learn SURF
    /// and STRENGTH and knows neither.
    #[test]
    fn the_hm_the_next_leg_gets_has_an_able_member_that_does_not_know_it_yet() {
        let (world, intro) = (world(), intro());
        let dir = folder("fast-coming");
        let open = |out: &Path| {
            let mut game = Game::new(&world, "pallet");
            let session = Session::open(out.to_path_buf(), true, &mut game, &world);
            assert!(session.error.is_empty(), "{}", session.error);
            session
        };
        let able = |s: &Session, hm: &str, mv: &str| {
            let data = &s.data;
            let machine = usize::from(data.ids[hm] - data.ids["ITEM_TM01"]);
            assert!(!s.state.bag.has(data, data.ids[hm], 1), "the bag has no {hm} yet");
            assert!(s.state.party.iter().any(|m| data.can_learn_tmhm(m.species, machine)), "a member can learn {mv} from {hm}");
            assert!(!s.state.party.iter().any(|m| m.moves.contains(&data.ids[mv])), "no member knows {mv} yet: the leg teaches it");
        };
        let team = |s: &Session| s.state.party.iter().map(|m| s.data.species_id_name(m.species)).collect::<Vec<_>>();

        let k06 = dir.join("K06.json");
        make("new", &route_spec("K06"), &k06, None, None, Some("fast"), &world, &intro).unwrap();
        let k06 = open(&k06);
        assert_eq!(team(&k06), ["MEWTWO", "VENUSAUR"]);
        able(&k06, "ITEM_HM01", "MOVE_CUT");

        let k05 = dir.join("K05.json");
        make("new", &route_spec("K05"), &k05, None, None, Some("fast"), &world, &intro).unwrap();
        assert_eq!(team(&open(&k05)), ["MEWTWO"], "K05 gets no HM: the lead alone");
        let after = dir.join("after-K05.json");
        make(k05.to_str().unwrap(), &route_spec("K05"), &after, Some("K05"), None, Some("fast"), &world, &intro).unwrap();
        let after = open(&after);
        assert_eq!(team(&after), ["MEWTWO", "VENUSAUR"], "K06 starts from the state after K05");
        able(&after, "ITEM_HM01", "MOVE_CUT");

        let k12 = dir.join("K12.json");
        make("new", &route_spec("K12"), &k12, None, None, Some("fast"), &world, &intro).unwrap();
        let k12 = open(&k12);
        able(&k12, "ITEM_HM03", "MOVE_SURF");
        able(&k12, "ITEM_HM04", "MOVE_STRENGTH");
    }

    /// The fast lead's friendship is the route's (255): FiveIsland_WaterLabyrinth scripts.inc 12-13 give the EGG only when GetLeadMonFriendship
    /// is 6, which field_specials.c 163-167 returns for a lead at 255 (MAX_FRIENDSHIP). MEWTWO's own base is 0: on 98d44e0538 P06.2 (BUG-980871cb)
    /// the man said "I see, I see" and gave nothing, and the leg stood. The members keep their kinds' base.
    #[test]
    fn the_fast_lead_is_as_friendly_as_the_water_labyrinth_s_egg_asks() {
        let (world, intro) = (world(), intro());
        let dir = folder("fast-friendship");
        let out = dir.join("P06.json");
        make("new", &route_spec("P06"), &out, None, None, Some("fast"), &world, &intro).unwrap();
        let mut game = Game::new(&world, "pallet");
        let session = Session::open(out, true, &mut game, &world);
        assert!(session.error.is_empty(), "{}", session.error);
        assert_eq!(session.data.species_id_name(session.state.party[0].species), "MEWTWO");
        assert_eq!(session.state.party[0].friendship, 255, "the lead");
        assert!(session.state.party.iter().skip(1).all(|m| m.friendship < 255), "the members keep their base");
    }

    /// The K13 seed, made from a new game and loaded the way the game loads a save (`Session::open`, what LOAD GAME runs): FireRed's own
    /// flags say the game has been played to the warden's HM04 and no further, the team and the bag are what the story gives, the player
    /// stands where the recipe puts him, and the marker says it is made. The state in never being written, a made state is made again
    /// the same, and the game's own save names are refused.
    #[test]
    fn the_k13_seed_is_made_and_loads_as_a_played_game() {
        let (world, intro) = (world(), intro());
        let dir = folder("k13");
        let out = dir.join("k13.json");
        let args: Vec<String> = ["--make-state", route_spec("K13").as_str(), "--out", out.to_str().unwrap(), "--skipped-leg", "K08", "--bug", "BUG-00000000"].iter().map(|s| s.to_string()).collect();
        assert_eq!(run(&args, &world, &intro), Some(0));

        let mut game = Game::new(&world, "pallet");
        let session = Session::open(out.clone(), true, &mut game, &world);
        assert!(session.error.is_empty(), "{}", session.error);
        let events = &session.state.events;
        // The first field frame's own reset (EventScript_ResetAllMapFlags, field_screen.rs) is already done and saved: LOAD GAME skips it, so it
        // cannot set again what the recipe cleared. The reset does hide OAK in a new game (FLAG_HIDE_OAK_IN_HIS_LAB 0x02B), and K13's OAK is shown.
        assert!(session.actor_initialized, "a made state is saved as initialized");
        assert_eq!(serde_json::from_slice::<serde_json::Value>(&std::fs::read(&out).unwrap()).unwrap()["actor_initialized"], true);
        assert!(!events.flag_get(0x02b), "OAK is in his lab (FLAG_HIDE_OAK_IN_HIS_LAB clear), as the played game leaves him");
        {
            let mut fresh = Game::new_game(&world, &intro);
            let fresh = Session::new_game_made(&mut fresh, &world, 1).unwrap();
            assert!(fresh.state.events.flag_get(0x02b) && fresh.actor_initialized, "the reset script hides OAK in a new game, before any recipe");
        }
        // flags.h: FLAG_BADGE01_GET to FLAG_BADGE05_GET are SYS_FLAGS + 0x20 to + 0x24 (0x820 to 0x824); the sixth is MARSHBADGE's, the next leg's.
        for badge in 0x820..=0x824 {
            assert!(events.flag_get(badge), "badge {badge:#x}");
        }
        assert!(!events.flag_get(0x825), "SABRINA's badge is the next leg's");
        // FLAG_GOT_HM04 0x23A (the warden), FLAG_GOT_POKE_FLUTE 0x23D, FLAG_RESCUED_MR_FUJI 0x23C: set; FLAG_GOT_TEA is the leg's own first beat.
        for flag in [0x23a, 0x23d, 0x23c, 0x239] {
            assert!(events.flag_get(flag), "flag {flag:#x}");
        }
        assert!(!events.flag_get(firered_constant("FLAG_GOT_TEA")), "the TEA is still to be had");
        assert!(!events.flag_get(firered_constant("FLAG_SYS_GAME_CLEAR")));
        let data = &session.data;
        assert_eq!(session.state.party.iter().map(|m| (data.species_id_name(m.species), m.level)).collect::<Vec<_>>(), [("VENUSAUR".to_string(), 43), ("EEVEE".to_string(), 25)]);
        assert!(session.state.party.iter().all(|m| m.hp == m.stats[0] && m.hp > 0), "healed");
        assert!(session.state.party[0].moves.contains(&data.ids["MOVE_CUT"]), "the lead knows CUT");
        // A made state holds the PP of its own rules (the K05.3 fault: Growth showed 40 of 20): read back from the file, every move's PP is
        // the full PP under the numbers the state says its PP were counted under, and those are the rules'.
        {
            let saved: firered_native_prototype::core::State = serde_json::from_value(serde_json::from_slice::<serde_json::Value>(&std::fs::read(&out).unwrap()).unwrap()["state"].clone()).unwrap();
            assert_eq!(saved.pp_modern, saved.rules().split, "the PP were counted under the rules' numbers");
            let mut numbers = firered_native_prototype::core::Data::source();
            numbers.use_modern_numbers(saved.pp_modern);
            for (n, m) in saved.party.iter().enumerate() {
                for slot in (0..4).filter(|s| m.moves[*s] != 0) {
                    assert_eq!(m.pp[slot], numbers.max_pp(m.moves[slot], m.pp_bonuses, slot), "party {n} move {} PP", m.moves[slot]);
                }
            }
        }
        let has = |item: &str| session.state.bag.has(data, data.ids[item], 1);
        assert!(has("ITEM_HM04") && has("ITEM_POKE_FLUTE") && has("ITEM_SILPH_SCOPE") && has("ITEM_TM06"));
        assert!(!has("ITEM_GOLD_TEETH") && !has("ITEM_TEA"));
        let spawn = world.maps.iter().find(|m| m.id == "safari_wardens_house").unwrap().spawn;
        assert_eq!((game.map.as_str(), game.position), ("safari_wardens_house", Cell(spawn.0, spawn.1)));
        assert_eq!(session.state.respawn, world.respawns.iter().position(|r| r.map.as_deref() == Some("fuchsia_center")).unwrap() as u16 + 1);
        let marker: serde_json::Value = serde_json::from_slice(&std::fs::read(marker_of(&out)).unwrap()).unwrap();
        assert_eq!((marker["made_by"].as_str(), marker["skipped_leg"].as_str(), marker["bug"].as_str(), marker["recipe"].as_str()), (Some("state-maker"), Some("K08"), Some("BUG-00000000"), Some("K13")));
        assert!(marker["set"].as_array().unwrap().len() > 100);

        // Made again, it is the same state (the seed is the recipe's).
        let again = dir.join("again.json");
        let args: Vec<String> = ["--make-state", route_spec("K13").as_str(), "--out", again.to_str().unwrap()].iter().map(|s| s.to_string()).collect();
        assert_eq!(run(&args, &world, &intro), Some(0));
        let state_of = |p: &Path| serde_json::from_slice::<serde_json::Value>(&std::fs::read(p).unwrap()).unwrap()["state"].clone();
        assert_eq!(state_of(&out), state_of(&again));

        // A made state is the state in of the next make, and is only read: the recipe's steps are the same a second time (no item twice).
        let twice = dir.join("twice.json");
        let args: Vec<String> = ["--make-state", route_spec("K12").as_str(), "--out", twice.to_str().unwrap(), "--from", out.to_str().unwrap()].iter().map(|s| s.to_string()).collect();
        let before = std::fs::read(&out).unwrap();
        assert_eq!(run(&args, &world, &intro), Some(0));
        assert_eq!(std::fs::read(&out).unwrap(), before, "the state in is not written");
        assert_eq!(state_of(&out)["bag"], state_of(&twice)["bag"]);

        // Refused: the game's own save names, the state in itself, a file that is not a made state.
        for refused in [dir.join("native-state.json"), dir.join("native-state-2.json"), out.clone()] {
            let args: Vec<String> = ["--make-state", route_spec("K12").as_str(), "--out", refused.to_str().unwrap(), "--from", out.to_str().unwrap()].iter().map(|s| s.to_string()).collect();
            assert_eq!(run(&args, &world, &intro), Some(1), "{}", refused.display());
        }
        let real = dir.join("real.json");
        std::fs::write(&real, b"a real state").unwrap();
        let args: Vec<String> = ["--make-state", route_spec("K13").as_str(), "--out", real.to_str().unwrap()].iter().map(|s| s.to_string()).collect();
        assert_eq!(run(&args, &world, &intro), Some(1));
        assert_eq!(std::fs::read(&real).unwrap(), b"a real state");
        assert!(!dir.join("native-state.json").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The route file's own form (the runner's): a seed over a new game applies its legs' `makes` in order (a flag `state: clear` clears,
    /// the lead's level by the leader's highest Pokemon, the POKeDEX's kinds), and a leg a bug blocked is made over the state in.
    #[test]
    fn the_route_file_forms_make_a_seed_and_a_skipped_leg() {
        let (world, intro) = (world(), intro());
        let dir = folder("route");
        let route = dir.join("route.json");
        let leg = |id: &str, makes: serde_json::Value| serde_json::json!({"id": id, "title": id, "start": "NEW GAME", "after": null, "end": id, "written": false, "proofs": [], "makes": makes});
        let doc = serde_json::json!({
            "_about": "a test route",
            "legs": [
                leg("A", serde_json::json!({"flags": [{"name": "FLAG_BADGE01_GET", "number": "0x820"}], "vars": [], "items": [{"item": "ITEM_HM01", "quantity": 1}], "place": {"map": "pewter"}, "team": {"level": 9}})),
                leg("B", serde_json::json!({"flags": [{"name": "FLAG_BADGE01_GET", "number": "0x820", "state": "clear"}, {"name": "FLAG_BADGE02_GET", "number": "0x821"}], "vars": [], "items": [], "team": {"leader": "TRAINER_LEADER_BROCK"}})),
            ],
            "seeds": [{"id": "S", "for_leg": "B", "from": "NEW GAME", "lead": "SPECIES_BULBASAUR", "apply": ["A", "B"], "made": true, "dex_owned": 10}],
        });
        std::fs::write(&route, serde_json::to_vec(&doc).unwrap()).unwrap();
        let spec = format!("{}#S", route.display());
        let seed = dir.join("seed.json");
        let args: Vec<String> = ["--make-state", spec.as_str(), "--out", seed.to_str().unwrap()].iter().map(|s| s.to_string()).collect();
        assert_eq!(run(&args, &world, &intro), Some(0));
        let mut game = Game::new(&world, "pallet");
        let loaded = Session::open(seed.clone(), true, &mut game, &world);
        assert!(loaded.error.is_empty(), "{}", loaded.error);
        assert!(!loaded.state.events.flag_get(0x820) && loaded.state.events.flag_get(0x821), "B clears what A set, then sets its own");
        // Brock's highest Pokemon is ONIX at 14 (FireRed's TRAINER_BROCK party): the lead trains to it.
        assert_eq!(loaded.state.party.iter().map(|m| m.level).collect::<Vec<_>>(), [14]);
        assert!(loaded.state.pokedex.count(true, true) >= 10);
        assert_eq!(game.map, "pewter");
        assert!(loaded.state.bag.has(&loaded.data, loaded.data.ids["ITEM_HM01"], 1));

        // Leg A over that state (a leg a bug blocked): its flag is set again, the lead (already higher) is kept, and the marker says so.
        let spec = format!("{}#A", route.display());
        let skip = dir.join("skip.json");
        let args: Vec<String> = ["--make-state", spec.as_str(), "--out", skip.to_str().unwrap(), "--from", seed.to_str().unwrap(), "--skipped-leg", "A", "--bug", "BUG-12345678"].iter().map(|s| s.to_string()).collect();
        assert_eq!(run(&args, &world, &intro), Some(0));
        let mut game = Game::new(&world, "pallet");
        let loaded = Session::open(skip.clone(), true, &mut game, &world);
        assert!(loaded.error.is_empty() && loaded.state.events.flag_get(0x820) && loaded.state.party[0].level == 14);
        let marker: serde_json::Value = serde_json::from_slice(&std::fs::read(marker_of(&skip)).unwrap()).unwrap();
        assert_eq!((marker["skipped_leg"].as_str(), marker["bug"].as_str()), (Some("A"), Some("BUG-12345678")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// #1047's play proof needs a state with an EEVEE of friendship 220 and the game's clock at a chosen hour: the route's `makes` keys `party[].friendship`
    /// and `hour` make them (a Pokemon without `friendship` keeps its kind's base; an hour past 23 stops the maker by name), the made state loads as LOAD GAME
    /// loads it, and under MODERN with the National POKeDEX the evolution rule gives UMBREON at hour 0 and ESPEON at hour 12 from it.
    #[test]
    fn a_made_state_holds_the_friendship_and_the_hour_the_route_names() {
        let (world, intro) = (world(), intro());
        let dir = folder("clock");
        let make = |name: &str, makes: serde_json::Value, seed_id: &str| -> (i32, PathBuf) {
            let route = dir.join(format!("{name}-route.json"));
            let leg = serde_json::json!({"id": "A", "title": "A", "start": "NEW GAME", "after": null, "end": "A", "written": false, "proofs": [], "makes": makes});
            let doc = serde_json::json!({
                "_about": "a test route",
                "legs": [leg],
                "seeds": [{"id": seed_id, "for_leg": "A", "from": "NEW GAME", "lead": "SPECIES_BULBASAUR", "apply": ["A"], "made": true}],
            });
            std::fs::write(&route, serde_json::to_vec(&doc).unwrap()).unwrap();
            let spec = format!("{}#{seed_id}", route.display());
            let out = dir.join(format!("{name}.json"));
            let args: Vec<String> = ["--make-state", spec.as_str(), "--out", out.to_str().unwrap()].iter().map(|s| s.to_string()).collect();
            (run(&args, &world, &intro).unwrap(), out)
        };
        let makes = |hour: serde_json::Value| {
            serde_json::json!({"flags": [], "vars": [], "items": [], "hour": hour,
                "party": [{"species": "SPECIES_EEVEE", "level": 20, "friendship": 220}, {"species": "SPECIES_PIKACHU", "level": 5}]})
        };
        let load = |out: &PathBuf| {
            let mut game = Game::new(&world, "pallet");
            let loaded = Session::open(out.clone(), true, &mut game, &world);
            assert!(loaded.error.is_empty(), "{}", loaded.error);
            loaded
        };
        let ids = |loaded: &Session, n: &str| loaded.data.ids[n];
        // Hour 0: the clock stands at midnight, EEVEE holds 220, PIKACHU (no friendship named) keeps its own base.
        let (code, out) = make("night", makes(serde_json::json!(0)), "N");
        assert_eq!(code, 0);
        let mut night = load(&out);
        assert_eq!(night.state.day_time, 0);
        assert_eq!(night.state.party[0].friendship, 220);
        assert_ne!(night.state.party[1].friendship, 220, "a Pokemon with no friendship named keeps its kind's base");
        night.state.rules = Some(firered_native_prototype::core::Rules::modern());
        night.state.enable_national_pokedex().unwrap();
        let (eevee, umbreon) = (night.state.party[0].clone(), ids(&night, "SPECIES_UMBREON"));
        assert_eq!(night.state.evolves_into(&night.data, &eevee, 0), Some(umbreon), "friendship 220 at midnight");
        // Hour 12: noon, and the same EEVEE becomes ESPEON.
        let (code, out) = make("day", makes(serde_json::json!(12)), "D");
        assert_eq!(code, 0);
        let mut day = load(&out);
        assert_eq!(day.state.day_time, 12 * 3600);
        day.state.rules = Some(firered_native_prototype::core::Rules::modern());
        day.state.enable_national_pokedex().unwrap();
        let (eevee, espeon) = (day.state.party[0].clone(), ids(&day, "SPECIES_ESPEON"));
        assert_eq!(day.state.evolves_into(&day.data, &eevee, 0), Some(espeon), "friendship 220 at noon");
        // Hour 24 is no hour of the game's clock: the maker stops and writes no state.
        let (code, out) = make("late", makes(serde_json::json!(24)), "L");
        assert_eq!(code, 1);
        assert!(!out.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The islands' Center as the played game leaves it (BUG-48bc5fcc, BUG-0c4286c8): the P01 seed made from the real route file and loaded as
    /// LOAD GAME loads it holds BILL's "head back to KANTO" scene done (OneIsland_PokemonCenter_1F/scripts.inc 482-485: the scene at 3, BILL
    /// hidden there; CinnabarIsland/scripts.inc 72-75: BILL removed on Cinnabar, LOSTELLE home), so walking into the Center no longer plays his
    /// ferry to Cinnabar; P02 made over it holds CELIO's 5 (scripts.inc 321), from which the Seagallop offers Four to Seven Island (seagallop.inc
    /// 3); the P09 seed holds his 6 and LORELEI gone from her house (scripts.inc 278-279).
    #[test]
    fn the_island_seeds_hold_the_one_island_center_as_the_played_game_leaves_it() {
        let (world, intro) = (world(), intro());
        let dir = folder("islands");
        let make = |id: &str, out: &Path, from: Option<&Path>| {
            let spec = route_spec(id);
            let mut args: Vec<String> = ["--make-state", spec.as_str(), "--out", out.to_str().unwrap()].iter().map(|s| s.to_string()).collect();
            if let Some(f) = from {
                args.extend(["--from".to_string(), f.to_str().unwrap().to_string()]);
            }
            assert_eq!(run(&args, &world, &intro), Some(0), "make {id}");
        };
        let open = |p: &Path| {
            let mut game = Game::new(&world, "pallet");
            let session = Session::open(p.to_path_buf(), true, &mut game, &world);
            assert!(session.error.is_empty(), "{}", session.error);
            session
        };
        let scene = firered_constant("VAR_MAP_SCENE_ONE_ISLAND_POKEMON_CENTER_1F");
        let p01 = dir.join("p01.json");
        make("P01", &p01, None);
        let s = open(&p01);
        let ev = &s.state.events;
        assert_eq!(ev.var_get(scene), Ok(3));
        assert_eq!(ev.var_get(firered_constant("VAR_MAP_SCENE_CINNABAR_ISLAND")), Ok(4));
        assert!(ev.flag_get(firered_constant("FLAG_HIDE_ONE_ISLAND_POKECENTER_BILL")), "BILL has left One Island's Center");
        assert!(ev.flag_get(firered_constant("FLAG_HIDE_CINNABAR_BILL")), "removeobject LOCALID_CINNABAR_BILL sets his flag");
        assert!(ev.flag_get(firered_constant("FLAG_HIDE_TWO_ISLAND_GAME_CORNER_LOSTELLE")));
        assert!(!ev.flag_get(firered_constant("FLAG_HIDE_LOSTELLE_IN_HER_HOME")), "LOSTELLE is home");
        // P01 made over the seed: OAK's upgrade turns the National POKeDEX on as EnableNationalPokedex does (event_data.c 99-105), so
        // CELIO's gemstone request, which reads IsNationalPokedexEnabled (scripts.inc 207-208), comes next.
        let p01_end = dir.join("p01-end.json");
        make("P01", &p01_end, Some(&p01));
        assert!(open(&p01_end).state.national_pokedex_enabled(), "the made P01 end has the National POKeDEX on, not its flag alone");
        assert!(!open(&p01).state.national_pokedex_enabled(), "the seed before OAK's upgrade does not");
        let p02 = dir.join("p02.json");
        make("P02", &p02, Some(&p01_end));
        assert_eq!(open(&p02).state.events.var_get(scene), Ok(5));
        let p09 = dir.join("p09.json");
        make("P09", &p09, None);
        let s = open(&p09);
        assert_eq!(s.state.events.var_get(scene), Ok(6));
        assert!(s.state.events.flag_get(firered_constant("FLAG_HIDE_LORELEI_IN_HER_HOUSE")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn firered_constant(name: &str) -> u16 {
        firered_constants()[name] as u16
    }

    // ---- BUG-2df23db5: the makes of the after-credits starts are complete (no hand patch of a seed's team, bag or goal flag) ----

    /// The seeds of the legs after the Hall of Fame, made over a new game and read back the way the game loads them.
    fn made_seed(id: &str) -> Session {
        let (world, intro) = (world(), intro());
        // The folder is a guard that removes itself when dropped: it lives as long as the seed is read.
        let dir = folder(&format!("after-credits-{id}"));
        let out = dir.join(format!("{id}.json"));
        make("new", &route_spec(id), &out, None, None, None, &world, &intro).unwrap_or_else(|e| panic!("{id}: {e}"));
        let mut game = Game::new(&world, "pallet");
        let session = Session::open(out, true, &mut game, &world);
        assert!(session.error.is_empty(), "{id}: {}", session.error);
        session
    }
    fn party_names(s: &Session) -> Vec<(String, u8)> {
        s.state.party.iter().map(|m| (s.data.species_id_name(m.species), m.level)).collect()
    }

    /// P12's goal is ARTICUNO fought (FLAG_FOUGHT_ARTICUNO 0x2BE); K16's walk fights it already, so the seed for P12 readies the fight again (P11's makes
    /// clear the flag) and the seeds after P12 hold it (P12's makes set it).
    #[test]
    fn the_seed_of_p12_starts_with_articuno_not_yet_fought() {
        assert!(!made_seed("P12").state.events.flag_get(0x2BE), "P12 starts with its goal flag set: the leg tests nothing");
        assert!(made_seed("P13").state.events.flag_get(0x2BE), "the seed after P12 holds the fight");
        assert!(made_seed("K17").state.events.flag_get(0x2BE), "K16's walk fought it: the seeds after K16 hold it");
    }

    /// The League's second teams (P10) and the Trainer Tower (P11) need the six of the play test's team at Lv100, IVs 31 and LEFTOVERS, with FULL RESTOREs
    /// (P10) or HYPER and MAX POTIONs (P11, and the seeds after it) and no revives (Fixer 4's simulations: Lv85 wins, Lv70 does not).
    #[test]
    fn the_league_and_tower_seeds_hold_the_team_and_the_bag_their_legs_need() {
        // party_names gives the species as the data names it (species_id_name: no SPECIES_ prefix).
        let six = ["GYARADOS", "MEWTWO", "SNORLAX", "ZAPDOS", "DRAGONITE", "GENGAR"];
        for id in ["P10", "P11", "P12", "P13", "P14", "P15"] {
            let s = made_seed(id);
            let d = &s.data;
            // P14 and the seed after it: the same six with BULBASAUR Lv100 (the Master Trainer's leg) in GENGAR's place.
            let mut want: Vec<(String, u8)> = six.iter().map(|n| (n.to_string(), 100)).collect();
            if matches!(id, "P14" | "P15") {
                want[5] = ("BULBASAUR".to_string(), 100);
            }
            assert_eq!(party_names(&s), want, "{id}");
            for m in &s.state.party {
                assert_eq!((m.ivs, m.held_item), ([31; 6], d.ids["ITEM_LEFTOVERS"]), "{id}: a made team's IVs and held item");
            }
            assert_eq!(s.state.party[1].moves, ["MOVE_PSYCHIC", "MOVE_ICE_BEAM", "MOVE_THUNDERBOLT", "MOVE_SHADOW_BALL"].map(|n| d.ids[n]), "{id}: MEWTWO's four, in the walker's press order");
            for revive in ["ITEM_REVIVE", "ITEM_MAX_REVIVE"] {
                assert!(!s.state.bag.has(d, d.ids[revive], 1), "{id}: no revives");
            }
        }
        let p10 = made_seed("P10");
        assert!(p10.state.bag.has(&p10.data, p10.data.ids["ITEM_FULL_RESTORE"], 4), "P10: four FULL RESTOREs");
        for id in ["P11", "P12", "P13", "P14", "P15"] {
            let s = made_seed(id);
            for item in ["ITEM_HYPER_POTION", "ITEM_MAX_POTION"] {
                assert!(s.state.bag.has(&s.data, s.data.ids[item], 10), "{id}: ten {item}");
            }
        }
    }

    /// No seed of the legs after the credits holds a weak team: five members or more, the weakest Lv85 or higher (the tower and League legs win from 85).
    #[test]
    fn no_after_credits_seed_holds_a_weak_party() {
        for n in 1..=15 {
            let id = format!("P{n:02}");
            let s = made_seed(&id);
            let weakest = s.state.party.iter().map(|m| m.level).min().unwrap();
            if n >= 10 {
                assert!(s.state.party.len() >= 5 && weakest >= 85, "{id}: {:?}", party_names(&s));
            }
        }
    }

    /// A step can take items out of the bag, all of each; an item that is not there is no error.
    #[test]
    fn a_step_can_take_items_out_of_the_bag() {
        let (world, intro) = (world(), intro());
        let mut game = Game::new_game(&world, &intro);
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        let mut maker = Maker { session: &mut session, world: &world, actors: actors::Data::source(), scripts: field::Data::source(), changes: Vec::new() };
        maker.step(&Step { beat: "give".into(), items: vec![("ITEM_REVIVE".into(), 3), ("ITEM_MAX_REVIVE".into(), 2)], ..Step::default() }).unwrap();
        let (revive, max_revive) = (maker.session.data.ids["ITEM_REVIVE"], maker.session.data.ids["ITEM_MAX_REVIVE"]);
        assert!(maker.session.state.bag.has(&maker.session.data, revive, 3));
        maker.step(&Step { beat: "take".into(), items_none: vec!["ITEM_REVIVE".into(), "ITEM_MAX_REVIVE".into(), "ITEM_SUPER_REPEL".into()], ..Step::default() }).unwrap();
        for item in [revive, max_revive] {
            assert!(!maker.session.state.bag.has(&maker.session.data, item, 1), "{item} is gone");
        }
    }

    /// A given Pokemon can carry IVs, EVs, a held item and an exact set of four moves in an exact order.
    #[test]
    fn a_given_mon_carries_the_ivs_evs_item_and_moves_named() {
        let (world, intro) = (world(), intro());
        let mut game = Game::new_game(&world, &intro);
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        let mut maker = Maker { session: &mut session, world: &world, actors: actors::Data::source(), scripts: field::Data::source(), changes: Vec::new() };
        let moves: Vec<String> = ["MOVE_PSYCHIC", "MOVE_ICE_BEAM", "MOVE_THUNDERBOLT", "MOVE_SHADOW_BALL"].map(String::from).to_vec();
        maker.party(&[Give { species: "SPECIES_MEWTWO".into(), level: 100, ivs: Some(31), evs: Some([252, 0, 6, 0, 252, 0]), held_item: Some("ITEM_LEFTOVERS".into()), moves: Some(moves.clone()), ..Default::default() }]).unwrap();
        let (m, d) = (&maker.session.state.party[0], &maker.session.data);
        assert_eq!((m.ivs, m.evs, m.held_item), ([31; 6], [252, 0, 6, 0, 252, 0], d.ids["ITEM_LEFTOVERS"]));
        assert_eq!(m.moves, [0, 1, 2, 3].map(|i| d.ids[moves[i].as_str()]));
    }
}
