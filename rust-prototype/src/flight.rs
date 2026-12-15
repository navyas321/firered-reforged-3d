//! Flying on a ridden Pokemon, low and high (0.18.0; design RIDING-pokemon-you-can-ride.md FL-1 to FL-17), Modern only.
//!
//! What stands under this, read at the pinned decomp and in the design:
//! - FireRed has no flight of its own. Its FLY (field_effect.c FldEff_UseFly, Task_FlyOut and _FlyIn) is the Town Map's trip and stays
//!   as it is (FL-16); the player never flies about the land in FireRed (FL-17: under FireRed original there is neither height).
//! - LOW flight (FL-1 to FL-5) is riding with wings: a flyer you ride is drawn a metre above the ground and moves by the walking
//!   rules at the bicycle's speed. Every rule of the land (collision, trainers' sight, tall grass, coord events, ledges, doors) is the
//!   ground's, because the game's own step runs unchanged. The one thing that differs is water: with SURF on the flyer goes out over
//!   it with no press and skims it (FL-4); without SURF the shore stops it, as it stops a walker. The area's own song plays (FL-5).
//! - HIGH flight (FL-6 to FL-15): FLY on (the technique, FH-15) and a flyer under him, the ride button rises ("X RISE") and lands
//!   ("X LAND"). Up there nothing collides and nothing on the ground happens (FL-7, FL-11): the field's step events, trainers' sight,
//!   coord events, doors and wild Pokemon's touch are all off; the only edges are the sky's. The sky of an outdoor map is open when the
//!   player has stood on it and holds the map's badge from the sky table (FL-8); a closed one is cloud, and the flyer is turned round
//!   with one line (FL-9). Coming down is allowed only on a tile he could have walked to from the one he rose from, the world as it
//!   now stands (FL-10); the tile he rose from is always a landing tile (FL-13).
use crate::core::{Data, State};
use crate::field_move::{self, FLY, SURF};
use crate::{collision, Cell, Collision, Game, Motion, World, EAST, NORTH, SOUTH, WEST};
use std::collections::{HashSet, VecDeque};

/// The kinds that fly when ridden (RD-1, section 2b): Let's Go's three, by species number. The kinds from 152 on that are like them
/// (section 5a: Salamence, Flygon, Altaria, Skarmory, Ho-Oh) join here with their models.
pub const FLYERS: [u16; 3] = [6, 142, 149];
pub fn is_flyer(species: u16) -> bool {
    FLYERS.contains(&species)
}
/// FL-1: a flyer ridden low flies about a metre above the ground.
pub const LOW_M: f32 = 1.0;
/// FL-7: high is one height above the treetops and roofs of any map.
pub const HIGH_M: f32 = 16.0;
/// Ticks the rise or the landing takes (a second and a half).
pub const RISE_TICKS: u8 = 90;
/// RD-4: nothing is faster than the bicycle (six ticks a tile), high up too.
pub const SKY_TICKS_PER_TILE: u8 = 6;
/// How much further the camera stands off, and how much more it tilts down, at the full height (FL-7).
pub const BOOM_EXTRA: f32 = 7.0;
pub const PITCH_EXTRA: f32 = 0.30;
/// FLAG_BADGE01_GET (flags.h): the badge numbered `n` (1 to 8) is this plus `n - 1`, as field_move::badge_missing reads it.
const FLAG_BADGE01_GET: u16 = 0x820;
/// FLAG_SYS_GAME_CLEAR (flags.h, SYS_FLAGS 0x800 + 0x2C): the League is beaten, the player is the Champion.
const FLAG_SYS_GAME_CLEAR: u16 = 0x82C;

/// What opens a map's sky (the table of section 2b).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Needs {
    /// The badge of this number (1 to 8).
    Badge(u8),
    /// The Champion: the Indigo Plateau and the Sevii Islands (the latter also each once reached by ship, which `stood` says).
    Champion,
    /// A named place with no sky for good (FL-15, and every place under a canopy or a roof): the Safari Zone, the forests and caves.
    Never,
}

/// The sky table: a map's `region_map_section` and what opens its sky. A section not here has no sky; the test of the whole table
/// (every outdoor map of the world has a row here) is `the_sky_table_is_whole`.
pub const TABLE: &[(&str, Needs)] = &[
    // The Thunder Badge, with FLY itself.
    ("MAPSEC_PALLET_TOWN", Needs::Badge(3)),
    ("MAPSEC_ROUTE_1", Needs::Badge(3)),
    ("MAPSEC_VIRIDIAN_CITY", Needs::Badge(3)),
    ("MAPSEC_ROUTE_22", Needs::Badge(3)),
    ("MAPSEC_ROUTE_2", Needs::Badge(3)),
    ("MAPSEC_PEWTER_CITY", Needs::Badge(3)),
    ("MAPSEC_ROUTE_3", Needs::Badge(3)),
    ("MAPSEC_ROUTE_4", Needs::Badge(3)),
    ("MAPSEC_CERULEAN_CITY", Needs::Badge(3)),
    ("MAPSEC_ROUTE_24", Needs::Badge(3)),
    ("MAPSEC_ROUTE_25", Needs::Badge(3)),
    ("MAPSEC_ROUTE_5", Needs::Badge(3)),
    ("MAPSEC_ROUTE_6", Needs::Badge(3)),
    ("MAPSEC_VERMILION_CITY", Needs::Badge(3)),
    ("MAPSEC_ROUTE_11", Needs::Badge(3)),
    ("MAPSEC_ROUTE_9", Needs::Badge(3)),
    ("MAPSEC_ROUTE_10", Needs::Badge(3)),
    // The Rainbow Badge. (Route 16 is one map: its east end is the part this badge opens, so the map opens with it.)
    ("MAPSEC_LAVENDER_TOWN", Needs::Badge(4)),
    ("MAPSEC_ROUTE_8", Needs::Badge(4)),
    ("MAPSEC_ROUTE_7", Needs::Badge(4)),
    ("MAPSEC_CELADON_CITY", Needs::Badge(4)),
    ("MAPSEC_ROUTE_16", Needs::Badge(4)),
    // The Soul Badge. (Route 17 is the Cycling Road: FL-15 asks the Bicycle of him besides.)
    ("MAPSEC_ROUTE_12", Needs::Badge(5)),
    ("MAPSEC_ROUTE_13", Needs::Badge(5)),
    ("MAPSEC_ROUTE_14", Needs::Badge(5)),
    ("MAPSEC_ROUTE_15", Needs::Badge(5)),
    ("MAPSEC_FUCHSIA_CITY", Needs::Badge(5)),
    ("MAPSEC_ROUTE_17", Needs::Badge(5)),
    ("MAPSEC_ROUTE_18", Needs::Badge(5)),
    // The Marsh Badge.
    ("MAPSEC_SAFFRON_CITY", Needs::Badge(6)),
    // The Volcano Badge: the sea routes and Cinnabar, after SURF.
    ("MAPSEC_ROUTE_19", Needs::Badge(7)),
    ("MAPSEC_ROUTE_20", Needs::Badge(7)),
    ("MAPSEC_ROUTE_21", Needs::Badge(7)),
    ("MAPSEC_CINNABAR_ISLAND", Needs::Badge(7)),
    // The Earth Badge.
    ("MAPSEC_ROUTE_23", Needs::Badge(8)),
    // The Champion.
    ("MAPSEC_INDIGO_PLATEAU", Needs::Champion),
    ("MAPSEC_ONE_ISLAND", Needs::Champion),
    ("MAPSEC_TWO_ISLAND", Needs::Champion),
    ("MAPSEC_THREE_ISLAND", Needs::Champion),
    ("MAPSEC_FOUR_ISLAND", Needs::Champion),
    ("MAPSEC_FIVE_ISLAND", Needs::Champion),
    ("MAPSEC_SIX_ISLAND", Needs::Champion),
    ("MAPSEC_SEVEN_ISLAND", Needs::Champion),
    ("MAPSEC_KINDLE_ROAD", Needs::Champion),
    ("MAPSEC_TREASURE_BEACH", Needs::Champion),
    ("MAPSEC_CAPE_BRINK", Needs::Champion),
    ("MAPSEC_BOND_BRIDGE", Needs::Champion),
    ("MAPSEC_THREE_ISLE_PORT", Needs::Champion),
    ("MAPSEC_RESORT_GORGEOUS", Needs::Champion),
    ("MAPSEC_WATER_LABYRINTH", Needs::Champion),
    ("MAPSEC_FIVE_ISLE_MEADOW", Needs::Champion),
    ("MAPSEC_MEMORIAL_PILLAR", Needs::Champion),
    ("MAPSEC_OUTCAST_ISLAND", Needs::Champion),
    ("MAPSEC_GREEN_PATH", Needs::Champion),
    ("MAPSEC_WATER_PATH", Needs::Champion),
    ("MAPSEC_RUIN_VALLEY", Needs::Champion),
    ("MAPSEC_TRAINER_TOWER", Needs::Champion),
    ("MAPSEC_CANYON_ENTRANCE", Needs::Champion),
    ("MAPSEC_SEVAULT_CANYON", Needs::Champion),
    ("MAPSEC_TANOBY_RUINS", Needs::Champion),
    // Named as having no sky for good (FL-15; forests and caves are also shut by their map type).
    ("MAPSEC_KANTO_SAFARI_ZONE", Needs::Never),
    ("MAPSEC_BERRY_FOREST", Needs::Never),
    ("MAPSEC_PATTERN_BUSH", Needs::Never),
    ("MAPSEC_MT_EMBER", Needs::Never),
    ("MAPSEC_BIRTH_ISLAND", Needs::Never),
    ("MAPSEC_NAVEL_ROCK", Needs::Never),
    ("MAPSEC_VIRIDIAN_FOREST", Needs::Never),
    ("MAPSEC_MT_MOON", Needs::Never),
    ("MAPSEC_DIGLETTS_CAVE", Needs::Never),
    ("MAPSEC_ROCK_TUNNEL", Needs::Never),
    ("MAPSEC_POKEMON_TOWER", Needs::Never),
    ("MAPSEC_POWER_PLANT", Needs::Never),
    ("MAPSEC_SEAFOAM_ISLANDS", Needs::Never),
    ("MAPSEC_KANTO_VICTORY_ROAD", Needs::Never),
    ("MAPSEC_CERULEAN_CAVE", Needs::Never),
    ("MAPSEC_POKEMON_MANSION", Needs::Never),
    ("MAPSEC_ROCKET_HIDEOUT", Needs::Never),
];

/// What the table says of a map section: None where it has no row.
pub fn needs(section: &str) -> Option<Needs> {
    TABLE.iter().find(|(s, _)| *s == section).map(|(_, n)| *n)
}

/// A map type that has a sky at all (an outdoor kind); an import from before map types has none to say and passes on `indoor`.
fn outdoors(map: &crate::Map) -> bool {
    !map.indoor && (map.map_type.is_empty() || ["MAP_TYPE_TOWN", "MAP_TYPE_CITY", "MAP_TYPE_ROUTE", "MAP_TYPE_OCEAN_ROUTE"].contains(&map.map_type.as_str()))
}

/// What the player has, for the sky: the game's technique rules and story, copied each frame by the field (flight_field.rs) so the
/// game's own step can ask them with no save in hand.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pass {
    /// Modern rules (FL-17: under FireRed original there is neither height).
    pub modern: bool,
    /// The FLY technique is on (FH-15): high flight.
    pub fly: bool,
    /// The SURF technique is on: a low flyer skims water (FL-4).
    pub surf: bool,
    /// Bit `n - 1` set: badge `n` is held.
    pub badges: u8,
    pub champion: bool,
    /// The BICYCLE is in the bag (FL-15's Cycling Road).
    pub bicycle: bool,
    /// The ids of the maps he has stood on (FL-8), sorted.
    pub stood: Vec<String>,
}

impl Pass {
    pub fn of(data: &Data, state: &State, world: &World) -> Self {
        let mut badges = 0u8;
        for n in 1..=8u16 {
            if state.events.flag_get(FLAG_BADGE01_GET + n - 1) {
                badges |= 1 << (n - 1);
            }
        }
        // A map he has stood on: one the game has recorded, or in a town whose visited mark FireRed's own FLY map keeps.
        let visited = |section: &str| {
            world.town_map.as_ref().and_then(|t| t.visited_flag.get(section)).is_some_and(|f| state.events.flag_get(*f))
        };
        let mut stood: Vec<String> = world
            .maps
            .iter()
            .filter(|m| state.stood_on.contains(&m.id) || (outdoors(m) && visited(&m.region_section)))
            .map(|m| m.id.clone())
            .collect();
        stood.sort();
        Self {
            modern: state.rules().no_hms(),
            fly: field_move::is_on(data, state, FLY),
            surf: field_move::is_on(data, state, SURF),
            badges,
            champion: state.events.flag_get(FLAG_SYS_GAME_CLEAR),
            bicycle: data.ids.get("ITEM_BICYCLE").is_some_and(|id| state.bag.has(data, *id, 1)),
            stood,
        }
    }
    pub fn has_badge(&self, n: u8) -> bool {
        (1..=8).contains(&n) && self.badges & (1 << (n - 1)) != 0
    }
    pub fn has_stood(&self, map: &str) -> bool {
        self.stood.binary_search_by(|m| m.as_str().cmp(map)).is_ok()
    }
}

/// Why a sky is closed (FL-9): the line the flyer turns round with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Closed {
    Badge(u8),
    Champion,
    Bicycle,
    /// He has not stood on that map.
    Walked,
    /// No sky there at all, ever (a roof, a canopy, the Safari Zone).
    Never,
}

const BADGE_NAMES: [&str; 8] = ["BOULDER", "CASCADE", "THUNDER", "RAINBOW", "SOUL", "MARSH", "VOLCANO", "EARTH"];

impl Closed {
    pub fn line(self) -> String {
        match self {
            Closed::Badge(n) => format!("The sky ahead opens with the {} BADGE.", BADGE_NAMES[usize::from(n.clamp(1, 8)) - 1]),
            Closed::Champion => "The sky ahead opens for the CHAMPION.".to_string(),
            Closed::Bicycle => "The sky over the CYCLING ROAD opens with a BICYCLE.".to_string(),
            Closed::Walked => "You have not been there on foot yet.".to_string(),
            Closed::Never => "There is no sky to fly in there.".to_string(),
        }
    }
}

/// FL-8: whether the sky over `map` is open to him.
pub fn open(map: &crate::Map, pass: &Pass) -> Result<(), Closed> {
    if !outdoors(map) || !map.allow_cycling {
        return Err(Closed::Never);
    }
    match needs(&map.region_section) {
        None | Some(Needs::Never) => return Err(Closed::Never),
        Some(Needs::Champion) if !pass.champion => return Err(Closed::Champion),
        Some(Needs::Badge(n)) if !pass.has_badge(n) => return Err(Closed::Badge(n)),
        _ => {}
    }
    // FL-15: the Cycling Road keeps a closed sky while he has no BICYCLE.
    if map.region_section == "MAPSEC_ROUTE_17" && !pass.bicycle {
        return Err(Closed::Bicycle);
    }
    if !pass.has_stood(&map.id) {
        return Err(Closed::Walked);
    }
    Ok(())
}

/// The sky state of the avatar: where he rose from (FL-13), and how far up he is. While `rising` the height grows to its full
/// value; once it is false it falls to nothing, and the sky is over (he is a low flyer again, FL-1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sky {
    pub home_map: String,
    pub home: Cell,
    pub t: u8,
    pub rising: bool,
}

impl Sky {
    /// The rise or the landing is under way: nothing else is read of him.
    pub fn moving(&self) -> bool {
        if self.rising { self.t < RISE_TICKS } else { self.t > 0 }
    }
    /// The share of the way up, eased (0 to 1).
    pub fn ease(&self) -> f32 {
        let u = f32::from(self.t) / f32::from(RISE_TICKS);
        u * u * (3. - 2. * u)
    }
}

/// How high the avatar's flyer is above the ground, in metres: nothing without a flyer under him (or under FireRed original, FL-17),
/// the low height while he flies low, the eased way up to the full height in the sky.
pub fn lift_m(game: &Game) -> f32 {
    if !game.sky_pass.modern {
        return 0.;
    }
    match (&game.sky, game.mount) {
        (Some(s), Some(_)) => LOW_M + (HIGH_M - LOW_M) * s.ease(),
        (None, Some(m)) if is_flyer(m.species) => LOW_M,
        _ => 0.,
    }
}

/// What the camera adds in the sky (FL-7): the boom and the tilt, the share of the way up.
pub fn camera_extra(game: &Game) -> (f32, f32) {
    let u = game.sky.as_ref().map_or(0., Sky::ease);
    (BOOM_EXTRA * u, PITCH_EXTRA * u)
}

/// The word the ride button's prompt shows in place of GET OFF: RISE where a flyer under him may rise here, LAND while he is up.
pub fn prompt(game: &Game, world: &World) -> Option<&'static str> {
    if game.sky.is_some() {
        Some("LAND")
    } else if game.can_rise(world).is_ok() {
        Some("RISE")
    } else {
        None
    }
}

impl Game {
    /// FL-6: whether a flyer under him may rise here: FLY on (and Modern), nothing under way, and the sky over this map open to him.
    /// `Err(Closed::Never)` also stands for "he is not on a flyer, or has no FLY": the ride button then does what it did.
    pub fn can_rise(&self, world: &World) -> Result<(), Closed> {
        let flyer = self.mount.is_some_and(|m| is_flyer(m.species));
        if !flyer || self.sky.is_some() || self.surf.is_some() || self.motion.is_some() || !self.sky_pass.modern || !self.sky_pass.fly {
            return Err(Closed::Never);
        }
        open(world.map(&self.map), &self.sky_pass)
    }

    /// X RISE: he goes up from where he stands, which is the tile he can always come down to (FL-13).
    pub fn rise(&mut self, world: &World) -> Result<(), Closed> {
        self.can_rise(world)?;
        self.sky = Some(Sky { home_map: self.map.clone(), home: self.position, t: 0, rising: true });
        self.continuous = false;
        Ok(())
    }

    /// X LAND, allowed (the field asked the landing question, FL-10): he comes down where he is.
    pub fn begin_landing(&mut self) {
        if let Some(s) = &mut self.sky {
            s.rising = false;
        }
        self.continuous = false;
    }

    /// One tick of the rise or the landing (every tick the game or the free controller runs). The landing ends the sky.
    pub fn sky_tick(&mut self) {
        let Some(s) = &mut self.sky else { return };
        if s.rising {
            if s.t < RISE_TICKS {
                s.t += 1;
            }
        } else if s.t > 0 {
            s.t -= 1;
            if s.t == 0 {
                self.sky = None;
                self.continuous = false;
            }
        }
    }

    /// He has no flyer under him any more (fainted, released, deposited), or no sky to be in: he is where he rose from, on the ground
    /// and on foot (FL-13: nothing strands him). Returns where he was put, for the field to move the free body there.
    pub fn sky_fallen(&mut self) -> Option<(String, Cell)> {
        let s = self.sky.take()?;
        self.map = s.home_map.clone();
        self.position = s.home;
        self.motion = None;
        self.continuous = false;
        Some((s.home_map, s.home))
    }

    /// The sky over a map he is about to cross into.
    pub fn sky_door(&self, world: &World, id: &str) -> Result<(), Closed> {
        open(world.map(id), &self.sky_pass)
    }

    /// FL-9: a closed sky ahead turns him round with the line (the field says it).
    pub fn sky_refuse(&mut self, closed: Closed, d: Cell) {
        self.sky_said = Some(closed.line());
        self.facing = Cell(-d.0, -d.1);
        self.continuous = false;
    }

    /// One step in the air (FL-7): nothing collides; the only edges are the world's and a closed sky's.
    pub(crate) fn sky_step(&mut self, world: &World, d: Cell) {
        // The edge of the world: nothing to fly to (COLLISION_OUTSIDE_RANGE), and the refusal the smoke reads.
        let Some((target_map, to)) = world.destination(&self.map, self.position.offset(d)) else {
            self.last_collision = Collision::Boundary;
            return;
        };
        if target_map != self.map {
            if let Err(closed) = self.sky_door(world, &target_map) {
                self.sky_refuse(closed, d);
                return;
            }
        }
        self.motion = Some(Motion { from: self.position, to, target_map, ticks: 0, duration: SKY_TICKS_PER_TILE, jump: false });
        self.continuous = true;
    }

    /// FL-4: a low flyer may go out over water, and come in from it, once SURF is on (the shore otherwise stops it as it stops a walker).
    pub(crate) fn skims(&self) -> bool {
        self.sky.is_none() && self.sky_pass.modern && self.sky_pass.surf && self.mount.is_some_and(|m| is_flyer(m.species))
    }
}

/// The directions of a walk.
const WAYS: [Cell; 4] = [NORTH, SOUTH, WEST, EAST];

/// FL-10: whether a walk exists from `home` (the tile he rose from, a tile he has stood on) to `to`, with the techniques he has now
/// (`surf`), the world as it is now, that is stopped by no person or object (collision says), crosses no water he cannot surf, and for
/// which `blocked` (a trainer who has not battled him and watches the way, a tile where a story moment still waits) is false for every
/// tile of it, the landing tile included. Doors and warps are tiles he walks onto. The tile he rose from is always a landing tile
/// (FL-13), so `to == home` answers true whatever `blocked` says.
pub fn can_land(world: &World, home: (&str, Cell), to: (&str, Cell), surf: bool, blocked: &dyn Fn(&str, Cell) -> bool) -> bool {
    if home.0 == to.0 && home.1 == to.1 {
        return true;
    }
    if blocked(to.0, to.1) {
        return false;
    }
    let start_e = world.map(home.0).elevation(home.1);
    let mut seen: HashSet<(String, Cell, u8)> = HashSet::new();
    let mut queue: VecDeque<(String, Cell, u8)> = VecDeque::new();
    seen.insert((home.0.to_string(), home.1, start_e));
    queue.push_back((home.0.to_string(), home.1, start_e));
    while let Some((id, at, elevation)) = queue.pop_front() {
        if seen.len() > 400_000 {
            return false;
        }
        let here = world.map(&id);
        // Each place a key takes him to, with the way it went (a directional stairs is taken only its own way, BUG-d65a974e).
        let mut next: Vec<(String, Cell, Cell)> = Vec::new();
        for d in WAYS {
            // TryArrowWarp: standing on a directional stairs, its own way takes its warp whatever lies beyond it.
            if here.stair_warp(at, d).is_some() {
                next.push((id.clone(), at, d));
                continue;
            }
            // FireRed's currentElevation, from the game's own rule (step_elevation, also Game::collision_elevation).
            let c = collision(world, &id, at, crate::step_elevation(world, &id, at, elevation), d);
            let ahead = world.destination(&id, at.offset(d));
            match c {
                Collision::None => next.extend(ahead.map(|(m, q)| (m, q, d))),
                Collision::Ledge => {
                    // A ledge is crossed only downward and only to a tile that can be stood on, as the game's own step jumps it.
                    if let Some((m, q)) = world.destination(&id, at.offset(Cell(d.0 * 2, d.1 * 2))) {
                        if world.map(&m).walkable(q) {
                            next.push((m, q, d));
                        }
                    }
                }
                // Water and land are at different heights: with SURF he goes from one to the other (the jump on and off), never onto
                // a person.
                Collision::Elevation if surf => {
                    if let Some((m, q)) = ahead {
                        let there = world.map(&m);
                        if (there.water(q) || here.water(at)) && !there.npcs.iter().any(|n| n.claims(q)) {
                            next.push((m, q, d));
                        }
                    }
                }
                _ => {}
            }
        }
        for (m, q, d) in next {
            if blocked(&m, q) {
                continue;
            }
            if m == to.0 && q == to.1 {
                return true;
            }
            // A step onto a door or warp tile is the warp (the field's own step takes it): he is not left standing on the tile to walk
            // on over it, he is where the warp puts him (and where a warp puts him he does not warp again until he steps). A warp event fires on
            // arrival only on a warp tile or on an exit mat's side cell (BL-3282, D-1106), a directional stairs only its own way
            // (`Map::warp_taken_by`: any other way it is a tile he stands on).
            let (m, q) = match world.map(&m).warp_taken_by(q, d) {
                Some(w) => {
                    let to_map = w.map.clone();
                    let arrive = crate::arrival_cell(world, &to_map, w.to).0;
                    if blocked(&to_map, arrive) {
                        continue;
                    }
                    if to_map == to.0 && arrive == to.1 {
                        return true;
                    }
                    (to_map, arrive)
                }
                None => (m, q),
            };
            let e = world.map(&m).elevation(q);
            let e = if e != 0 && e != 15 { e } else { elevation };
            if seen.insert((m.clone(), q, e)) {
                queue.push_back((m, q, e));
            }
        }
    }
    false
}

/// FL-19: the map sections whose sky is open to him now (at least one of the section's maps), for the Town Map's tint. Empty unless he
/// has the FLY technique under Modern rules, so only a player who can rise sees it.
pub fn open_sections(world: &World, pass: &Pass) -> HashSet<String> {
    if !pass.modern || !pass.fly {
        return HashSet::new();
    }
    world.maps.iter().filter(|m| open(m, pass).is_ok()).map(|m| m.region_section.clone()).collect()
}

/// What the ride button says in the air when the landing question answers no (FL-10).
pub const CANT_LAND: &str = "You can't land here yet.";
/// What it says in the air for a get-off the air does not allow.
pub const COME_DOWN_FIRST: &str = "Come down first.";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::Rules;
    use crate::riding::Mount;
    use crate::{Game, Input};

    fn world() -> World {
        World::load(&crate::game_data("world.json")).unwrap()
    }
    fn pass(w: &World, fly: bool, surf: bool, badges: &[u8], stood: &[&str]) -> Pass {
        let mut p = Pass { modern: true, fly, surf, ..Pass::default() };
        for b in badges {
            p.badges |= 1 << (b - 1);
        }
        p.stood = stood.iter().map(|s| s.to_string()).collect();
        p.stood.sort();
        let _ = w;
        p
    }
    fn on_charizard(w: &World, map: &str, at: Cell, p: Pass) -> Game {
        let mut g = Game::new(w, map);
        g.position = at;
        g.elevation = w.map(map).elevation(at);
        g.mount = Some(Mount::new(6, 8.0, 0, 1));
        g.sky_pass = p;
        g
    }
    fn settle(g: &mut Game, w: &World) {
        for _ in 0..(u32::from(RISE_TICKS) + 5) {
            g.tick(w, Input::default());
        }
    }

    /// FL-8, test 9: every outdoor map of the world has a row in the sky table, whether it opens or is named as having no sky.
    #[test]
    fn the_sky_table_is_whole() {
        let w = world();
        let mut missing: Vec<String> = Vec::new();
        for m in w.maps.iter().filter(|m| outdoors(m) && !m.region_section.is_empty()) {
            if needs(&m.region_section).is_none() {
                missing.push(format!("{} ({})", m.id, m.region_section));
            }
        }
        missing.sort();
        missing.dedup();
        assert!(missing.is_empty(), "outdoor maps with no row in the sky table: {missing:?}");
        // The table's own rows are unique and use FireRed's section names.
        for (i, (s, _)) in TABLE.iter().enumerate() {
            assert!(s.starts_with("MAPSEC_") && TABLE[..i].iter().all(|(o, _)| o != s), "{s}");
        }
    }

    /// FL-8 and FL-15: a sky opens with the map's badge once he has stood there; the Cycling Road needs the BICYCLE; a map under a roof,
    /// a closed sky and the Safari Zone never open.
    #[test]
    fn a_sky_opens_with_its_badge_and_a_walked_map() {
        let w = world();
        let pallet = w.map("pallet");
        assert_eq!(pallet.region_section, "MAPSEC_PALLET_TOWN");
        assert_eq!(open(pallet, &pass(&w, true, false, &[], &["pallet"])), Err(Closed::Badge(3)), "no Thunder Badge");
        assert_eq!(open(pallet, &pass(&w, true, false, &[3], &[])), Err(Closed::Walked), "he has not stood there");
        assert_eq!(open(pallet, &pass(&w, true, false, &[3], &["pallet"])), Ok(()));
        let lavender = w.map("lavender");
        assert_eq!(open(lavender, &pass(&w, true, false, &[3], &["lavender"])), Err(Closed::Badge(4)));
        assert_eq!(Closed::Badge(5).line(), "The sky ahead opens with the SOUL BADGE.");
        assert_eq!(Closed::Walked.line(), "You have not been there on foot yet.");
        let r17 = w.map("route17");
        let mut p = pass(&w, true, false, &[3, 4, 5], &["route17"]);
        assert_eq!(open(r17, &p), Err(Closed::Bicycle), "FL-15: the Cycling Road without a BICYCLE");
        p.bicycle = true;
        assert_eq!(open(r17, &p), Ok(()));
        assert_eq!(open(w.map("viridian_center"), &pass(&w, true, false, &[3], &["viridian_center"])), Err(Closed::Never), "a roof has no sky");
    }

    /// FL-1: a flyer ridden is a metre up; a land mount, or the same flyer under FireRed original, is on the ground. FL-7: the camera
    /// stands further off and tilts only in the sky.
    #[test]
    fn a_flyer_is_a_metre_up_and_the_sky_is_higher() {
        let w = world();
        let mut g = on_charizard(&w, "pallet", w.map("pallet").spawn, pass(&w, true, false, &[3], &["pallet"]));
        assert_eq!(lift_m(&g), LOW_M);
        assert_eq!(camera_extra(&g), (0., 0.));
        g.mount = Some(Mount::new(59, 8.0, 0, 1));
        assert_eq!(lift_m(&g), 0., "an ARCANINE does not fly");
        g.mount = Some(Mount::new(6, 8.0, 0, 1));
        g.sky_pass.modern = false;
        assert_eq!(lift_m(&g), 0., "FL-17: FireRed original has neither height");
        g.sky_pass.modern = true;
        g.rise(&w).unwrap();
        settle(&mut g, &w);
        assert!((lift_m(&g) - HIGH_M).abs() < 1e-3, "{}", lift_m(&g));
        let (boom, pitch) = camera_extra(&g);
        assert!((boom - BOOM_EXTRA).abs() < 1e-3 && (pitch - PITCH_EXTRA).abs() < 1e-3);
    }

    /// FL-6, FL-12: rising needs a flyer, the FLY technique and an open sky here; while he is up nothing in the ground's way stops him
    /// (FL-7), and a map whose sky is closed turns him round with the line instead (FL-9).
    #[test]
    fn rising_needs_fly_and_the_sky_ahead_may_be_closed() {
        let w = world();
        let at = w.map("pallet").spawn;
        let mut g = on_charizard(&w, "pallet", at, pass(&w, false, false, &[3], &["pallet"]));
        assert!(g.rise(&w).is_err(), "no FLY: he does not rise");
        g.sky_pass.fly = true;
        g.mount = Some(Mount::new(59, 8.0, 0, 1));
        assert!(g.rise(&w).is_err(), "not on a flyer");
        g.mount = Some(Mount::new(6, 8.0, 0, 1));
        g.rise(&w).unwrap();
        assert!(g.busy(), "the rise takes the keys");
        settle(&mut g, &w);
        assert!(!g.busy());
        // A wall or a tree is nothing to him: find a standing tile beside a tile that is solid on the ground.
        let m = w.map("pallet");
        let (from, d) = (0..m.height() as i32)
            .flat_map(|y| (0..m.width() as i32).map(move |x| Cell(x, y)))
            .filter(|c| m.walkable(*c))
            .find_map(|c| WAYS.into_iter().find(|d| m.in_bounds(c.offset(*d)) && !m.terrain_walkable(c.offset(*d))).map(|d| (c, d)))
            .expect("a solid tile beside open ground");
        g.position = from;
        g.map = "pallet".into();
        g.tick(&w, Input { direction: Some(d), ..Input::default() });
        g.tick(&w, Input { direction: Some(d), ..Input::default() });
        for _ in 0..SKY_TICKS_PER_TILE + 2 {
            g.tick(&w, Input { direction: Some(d), ..Input::default() });
            if g.position == from.offset(d) {
                break;
            }
        }
        assert_eq!(g.position, from.offset(d), "he flew into the solid tile");
        // Over the edge into Route 1, whose sky he has not walked: turned round, with the line.
        let north = (0..m.width() as i32).map(|x| Cell(x, 0)).find(|c| w.destination("pallet", c.offset(NORTH)).is_some()).expect("Route 1 above Pallet");
        let mut g = on_charizard(&w, "pallet", north, pass(&w, true, false, &[3], &["pallet"]));
        g.rise(&w).unwrap();
        settle(&mut g, &w);
        for _ in 0..40 {
            g.tick(&w, Input { direction: Some(NORTH), ..Input::default() });
        }
        assert_eq!((g.map.as_str(), g.position), ("pallet", north), "the cloud turned him round");
        assert_eq!(g.sky_said.as_deref(), Some("You have not been there on foot yet."));
        g.sky_pass.stood.push("route1".into());
        g.sky_pass.stood.sort();
        for _ in 0..40 {
            g.tick(&w, Input { direction: Some(NORTH), ..Input::default() });
        }
        assert_eq!(g.map, "route1", "once he has stood on Route 1 its sky is open");
    }

    /// FL-10, FL-13: the landing question. The tile he rose from always answers yes; a tile of the same ground he could walk to does;
    /// a tile with a person on it, and a tile the game says is blocked (a trainer's line, a story tile), do not; the water does only
    /// with SURF.
    #[test]
    fn he_comes_down_only_where_he_could_have_walked() {
        let w = world();
        let m = w.map("pallet");
        let none = |_: &str, _: Cell| false;
        // Pallet's shore: land at (8, 16), the pond to the south.
        let shore = Cell(8, 16);
        assert!(can_land(&w, ("pallet", shore), ("pallet", shore), false, &|_, _| true), "FL-13: the tile he rose from");
        assert!(!can_land(&w, ("pallet", shore), ("pallet", Cell(8, 17)), false, &none), "water without SURF");
        assert!(can_land(&w, ("pallet", shore), ("pallet", Cell(8, 17)), true, &none), "water with SURF, skimming (FL-12)");
        let near = WAYS.into_iter().map(|d| shore.offset(d)).find(|c| m.walkable(*c) && !m.water(*c)).expect("open ground beside the shore");
        assert!(can_land(&w, ("pallet", shore), ("pallet", near), false, &none));
        assert!(!can_land(&w, ("pallet", shore), ("pallet", near), false, &|id, c| id == "pallet" && c == near), "a story tile or a trainer's line");
        let person = m.npcs.first().expect("a person in Pallet Town").at;
        assert!(!can_land(&w, ("pallet", shore), ("pallet", person), false, &none), "never on a person");
        // A solid tile is no landing: the wall of a house.
        let solid = (0..m.height() as i32).flat_map(|y| (0..m.width() as i32).map(move |x| Cell(x, y))).find(|c| !m.terrain_walkable(*c)).expect("a solid tile");
        assert!(!can_land(&w, ("pallet", shore), ("pallet", solid), false, &none));
    }

    /// FL-4: a low flyer is stopped by the shore as a walker is, and with SURF on goes out over the water (and back) with no press.
    #[test]
    fn a_low_flyer_skims_the_water_only_with_surf() {
        let w = world();
        let mut g = on_charizard(&w, "pallet", Cell(8, 16), pass(&w, true, false, &[3, 5], &["pallet"]));
        g.facing = SOUTH;
        let press = |g: &mut Game, d: Cell, ticks: u32| {
            for _ in 0..ticks {
                g.tick(&w, Input { direction: Some(d), ..Input::default() });
            }
        };
        press(&mut g, SOUTH, 40);
        assert_eq!(g.position, Cell(8, 16), "no SURF: the shore stops it");
        g.sky_pass.surf = true;
        // Sixteen ticks are two tiles at six ticks a tile (the pond is at least two deep: the SURF test stands on (8, 18)).
        press(&mut g, SOUTH, 16);
        assert!(g.position.1 > 16 && w.map("pallet").water(g.position), "SURF: out over the pond, {:?}", g.position);
        assert!(g.surf.is_none() && g.mount.is_some(), "it is still the flyer, never the swimmer");
        // Back: the step under way ends first, then each tile is a step of its own; a press goes on until it stands on the land (three tiles of
        // water at most between the shore and where it was).
        for _ in 0..8 {
            if !w.map("pallet").water(g.position) {
                break;
            }
            press(&mut g, NORTH, 8);
        }
        assert!(!w.map("pallet").water(g.position) && g.position.1 <= 16, "and back to the land, {:?}", g.position);
    }

    /// FL-19: a section is tinted when one of its maps has an open sky; nothing is tinted without FLY.
    #[test]
    fn the_town_map_tints_the_open_sky() {
        let w = world();
        assert!(open_sections(&w, &pass(&w, false, false, &[3], &["pallet"])).is_empty(), "no FLY, no tint");
        let some = open_sections(&w, &pass(&w, true, false, &[3], &["pallet"]));
        assert!(some.contains("MAPSEC_PALLET_TOWN") && !some.contains("MAPSEC_ROUTE_1"), "{some:?}");
        let mut p = pass(&w, true, false, &[3], &["pallet", "route1"]);
        assert!(open_sections(&w, &p).contains("MAPSEC_ROUTE_1"));
        p.modern = false;
        assert!(open_sections(&w, &p).is_empty(), "FL-17");
    }

    /// Test 11 (FL-10): landing is walking, in general. For many seeded cases (home tile, SURF on or off, a seeded set of tiles that count as
    /// blocked: a story tile or a trainer's line) the tiles the landing question allows are exactly the tiles a walk played through the
    /// field's own step (`Game::tick`) reaches, door and ledge and water included; none it refuses has such a walk.
    #[test]

    fn landing_is_walking_in_general() {
        let w = world();
        let mut seed: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for map in ["pallet", "route1", "viridian", "pewter", "cerulean"] {
            for case in 0..4 {
                let surf = case % 2 == 1;
                let salt = next();
                let blocked = move |id: &str, c: Cell| -> bool {
                    let mut h = salt ^ (c.0 as u64).wrapping_mul(0x100_0000_01B3) ^ (c.1 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
                    for b in id.bytes() {
                        h = (h ^ u64::from(b)).wrapping_mul(0x100_0000_01B3);
                    }
                    h % 19 == 0
                };
                let m = w.map(map);
                let walkable: Vec<Cell> = (0..m.height() as i32).flat_map(|y| (0..m.width() as i32).map(move |x| Cell(x, y))).filter(|c| m.walkable(*c) && !m.water(*c) && !blocked(map, *c) && !m.warps.iter().any(|k| k.at == *c)).collect();
                let home = walkable[(next() % walkable.len() as u64) as usize];
                // The field's own step, from every tile reached: each way, one press, until the step is over.
                let mut start = Game::new(&w, map);
                start.mount = Some(Mount::new(6, 8.0, 0, 1));
                start.sky_pass = pass(&w, true, surf, &[3], &[]);
                let step = |from: &(String, Cell, u8), d: Cell| -> Option<(String, Cell, u8)> {
                    let mut g = start.clone();
                    g.map = from.0.clone();
                    g.position = from.1;
                    g.elevation = from.2;
                    g.facing = d;
                    g.continuous = false;
                    let ended = g.step_ended_at;
                    for _ in 0..80 {
                        g.tick(&w, Input { direction: Some(d), ..Input::default() });
                        // The step is over on the tick it ends (Game::step_ended_at): a held press starts the next step on that same tick.
                        if g.step_ended_at != ended && (g.map != from.0 || g.position != from.1) {
                            break;
                        }
                    }
                    (g.map != from.0 || g.position != from.1).then(|| (g.map.clone(), g.position, g.elevation))
                };
                let e0 = m.elevation(home);
                let mut seen: HashSet<(String, Cell)> = HashSet::new();
                let mut queue = VecDeque::new();
                seen.insert((map.to_string(), home));
                queue.push_back((map.to_string(), home, e0));
                // The walk spreads over the maps the warps lead to: it stops at 40,000 places, past every tile of the home map that a walk reaches
                // (an exit mat stood on and walked across, BUG-04b7f29b, adds places: at 20,000 it stopped short of Cerulean's east corridor).
                while let Some(node) = queue.pop_front() {
                    if seen.len() > 40_000 {
                        break;
                    }
                    for d in WAYS {
                        if let Some(n) = step(&node, d) {
                            if blocked(&n.0, n.1) || !seen.insert((n.0.clone(), n.1)) {
                                continue;
                            }
                            queue.push_back(n);
                        }
                    }
                }
                let mut checked = 0;
                for c in walkable.iter().step_by(11).chain(std::iter::once(&home)) {
                    let walked = seen.contains(&(map.to_string(), *c));
                    let lands = can_land(&w, (map, home), (map, *c), surf, &blocked);
                    assert_eq!(lands, walked, "{map} from {home:?} to {c:?} (SURF {surf}, case {case})");
                    checked += 1;
                }
                // Water tiles: only a SURF walk reaches them.
                for c in (0..m.height() as i32).flat_map(|y| (0..m.width() as i32).map(move |x| Cell(x, y))).filter(|c| m.water(*c) && !blocked(map, *c)).step_by(17) {
                    let walked = seen.contains(&(map.to_string(), c));
                    assert_eq!(can_land(&w, (map, home), (map, c), surf, &blocked), walked, "{map} water {c:?} from {home:?} (SURF {surf})");
                    checked += 1;
                }
                assert!(checked > 3, "{map}: {checked}");
            }
        }
    }

    /// BUG-bb1e2fee: the walk the landing question counts into the robbed Cerulean house's back yard (the house door, the hole in its back
    /// wall) is a walk the field's own step takes: from the street, north through the door and on to the hole, out into the yard.
    #[test]
    fn the_hole_in_the_robbed_house_is_walked_through() {
        let w = world();
        let mut g = Game::new(&w, "cerulean");
        g.position = Cell(30, 12);
        g.elevation = w.map("cerulean").elevation(g.position);
        let mut log = Vec::new();
        let walk = |g: &mut Game, d: Cell, steps: usize, log: &mut Vec<String>| {
            for _ in 0..steps {
                let before = (g.map.clone(), g.position);
                let ended = g.step_ended_at;
                for _ in 0..80 {
                    // Held until his step begins, then let go: a key still held on the tick the step ends starts the next one.
                    let held = g.motion.is_none();
                    g.tick(&w, Input { direction: held.then_some(d), ..Input::default() });
                    if g.step_ended_at != ended && (g.map != before.0 || g.position != before.1) {
                        break;
                    }
                }
                log.push(format!("{d:?}: {:?} {:?} -> {} {:?} (elevation {}, collision {:?})", before.0, before.1, g.map, g.position, g.elevation, g.last_collision));
            }
        };
        walk(&mut g, NORTH, 1, &mut log);
        let into = (g.map.clone(), g.position);
        // Inside: the way up the room to the hole, as the landing question's walk goes it (west 1, north 5, east 2, north 1).
        walk(&mut g, WEST, 1, &mut log);
        walk(&mut g, NORTH, 5, &mut log);
        walk(&mut g, EAST, 2, &mut log);
        walk(&mut g, NORTH, 1, &mut log);
        // Out on the yard's mat, a south arrow (BUG-04b7f29b: a warp leaves him on it).
        assert_eq!((g.map.as_str(), g.position), ("cerulean", Cell(31, 8)), "in {into:?}:
{}", log.join("
"));
    }

    /// FL-13: a flyer that is gone from under him puts him on the ground where he rose, never in the air or in a wall.
    #[test]
    fn he_is_never_stranded() {
        let w = world();
        let at = w.map("pallet").spawn;
        let mut g = on_charizard(&w, "pallet", at, pass(&w, true, false, &[3], &["pallet"]));
        g.rise(&w).unwrap();
        settle(&mut g, &w);
        g.position = Cell(1, 1);
        assert_eq!(g.sky_fallen(), Some(("pallet".to_string(), at)));
        assert_eq!((g.position, g.sky.is_none()), (at, true));
    }

    /// Rules: FireRed original never has the technique on, so no pass opens.
    #[test]
    fn firered_original_has_no_sky() {
        let (w, d) = (world(), Data::source());
        let mut state = State::new(&d, 1, 2);
        state.rules = Some(Rules::firered());
        state.events.flag_set(0x820 + 2);
        let p = Pass::of(&d, &state, &w);
        assert!(!p.modern && !p.fly && !p.surf);
    }
}
