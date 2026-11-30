//! Whether a trainer sees the player, and at what distance: FireRed's rule tile for tile (design
//! TRAINERS-who-see-you.md, rule TS-1, step T-a; D-249). Nothing else lives here: no scene, no music, no walk.
//! The authority is the original's `src/trainer_see.c` (CheckForTrainersWantingBattle 88-103, CheckTrainer
//! 105-121, GetTrainerApproachDistance 123-147, the four direction functions 149-196,
//! CheckPathBetweenTrainerAndPlayer 198-244) and, for the run quirk, `src/event_object_movement.c`
//! (ObjectEventIsTrainerAndCloseToPlayer 2772-2798, TryGetTrainerEncounterDirection 2992-3015,
//! GetVectorDirection 2801-2821).
//!
//! What blocks a tile is asked of the caller as the original's collision flags (GetCollisionFlagsAtCoords,
//! event_object_movement.c 4846-4859): [`OUTSIDE_RANGE`], [`IMPASSABLE`] (the map's collision, off the map, a
//! tile closed from that direction), [`ELEVATION_MISMATCH`] (against the trainer's height) and [`OBJECT`] (any
//! other object standing on, or just leaving, the tile: the player counts, at the tile they step onto and at
//! the tile they leave).
//!
//! Owed with T-b (when movement types are wired): the run quirk here is RUNFOLLOW_ANY only (look-around and
//! rotating trainers). A trainer whose movement type limits its facings uses one of the limited forms of
//! gGetVectorDirectionFuncs (src/data/object_events/movement_type_func_tables.h 185-197: south-north, west-east,
//! west-north, ..., south-west-east), chosen by its movement type in event_object_movement.c (3274, 3326, ...).
//! Kept as the original, and tested: the tile the player is leaving still counts as an object, so a player
//! stepping away along a trainer's line is not seen on that step. TRAINER_TYPE_SEE_ALL_DIRECTIONS and BURIED
//! are on no FireRed map; their branches are kept for fidelity.

/// A facing, in the original's numbering (DIR_SOUTH 1 to DIR_EAST 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    South = 1,
    North = 2,
    West = 3,
    East = 4,
}

impl Dir {
    /// The order a trainer that sees every way tries them (sDirectionalApproachDistanceFuncs).
    pub const ALL: [Dir; 4] = [Dir::South, Dir::North, Dir::West, Dir::East];
    /// MoveCoords: one tile that way.
    pub fn step(self, (x, y): (i16, i16)) -> (i16, i16) {
        match self {
            Dir::South => (x, y + 1),
            Dir::North => (x, y - 1),
            Dir::West => (x - 1, y),
            Dir::East => (x + 1, y),
        }
    }
}

/// TRAINER_TYPE_* (include/constants/trainer_types.h).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrainerType {
    None = 0,
    Normal = 1,
    SeeAllDirections = 2,
    Buried = 3,
}

impl TrainerType {
    pub fn from_value(v: u8) -> Self {
        match v {
            1 => TrainerType::Normal,
            2 => TrainerType::SeeAllDirections,
            3 => TrainerType::Buried,
            _ => TrainerType::None,
        }
    }
}

/// GetCollisionFlagsAtCoords' bits.
pub const OUTSIDE_RANGE: u8 = 1;
pub const IMPASSABLE: u8 = 2;
pub const ELEVATION_MISMATCH: u8 = 4;
pub const OBJECT: u8 = 8;
/// COLLISION_MASK (trainer_see.c 196): a tile outside the trainer's own walking range does not stop its look.
const COLLISION_MASK: u8 = !OUTSIDE_RANGE;

/// A trainer as the seeing rule reads it: where it stands now, which way it faces now, how far it sees.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trainer {
    pub at: (i16, i16),
    pub facing: Dir,
    /// trainerRange_berryTreeId: 0 never sees.
    pub sight: u8,
    pub kind: TrainerType,
}

/// GetTrainerApproachDistance{South,North,West,East}: how far the player's tile lies that way, within sight;
/// 0 if not on that line. `no_free_object` is GetFirstInactiveObjectEventId() == OBJECT_EVENTS_COUNT: a trainer
/// looking SOUTH with a sight above 3 sees nobody when no object slot is free for the camera (153-154).
pub fn distance_in(t: &Trainer, dir: Dir, player: (i16, i16), no_free_object: bool) -> u8 {
    let ((tx, ty), (x, y), range) = (t.at, player, i16::from(t.sight));
    let d = match dir {
        Dir::South if tx == x && y > ty && y <= ty + range => {
            if range > 3 && no_free_object {
                return 0;
            }
            y - ty
        }
        Dir::North if tx == x && y < ty && y >= ty - range => ty - y,
        Dir::West if ty == y && x < tx && x >= tx - range => tx - x,
        Dir::East if ty == y && x > tx && x <= tx + range => x - tx,
        _ => 0,
    };
    d as u8
}

/// CheckPathBetweenTrainerAndPlayer: every tile from the trainer's own to the one before the player is asked
/// with the mask; the player's tile is asked on its own, with the trainer's walking range cleared, and must hold
/// an object (the player) and nothing that comes first (GetCollisionAtCoords' order: impassable, then height,
/// then an object). Returns the distance, or 0.
pub fn path_clear(t: &Trainer, distance: u8, dir: Dir, flags: &impl Fn((i16, i16), Dir) -> u8) -> u8 {
    if distance == 0 {
        return 0;
    }
    let mut tile = t.at;
    for _ in 0..distance {
        let collision = flags(tile, dir);
        if collision != 0 && collision & COLLISION_MASK != 0 {
            return 0;
        }
        tile = dir.step(tile);
    }
    let at_player = flags(tile, dir) & !OUTSIDE_RANGE;
    let first = if at_player & IMPASSABLE != 0 {
        IMPASSABLE
    } else if at_player & ELEVATION_MISMATCH != 0 {
        ELEVATION_MISMATCH
    } else {
        at_player & OBJECT
    };
    if first == OBJECT { distance } else { 0 }
}

/// GetTrainerApproachDistance: a TRAINER_TYPE_NORMAL trainer looks only the way it faces; any other tries south,
/// north, west, east and takes the first clear one. `player` is the tile the player is stepping onto
/// (PlayerGetDestCoords). 0 means not seen.
pub fn approach_distance(t: &Trainer, player: (i16, i16), no_free_object: bool, flags: &impl Fn((i16, i16), Dir) -> u8) -> u8 {
    if t.kind == TrainerType::Normal {
        return path_clear(t, distance_in(t, t.facing, player, no_free_object), t.facing, flags);
    }
    for dir in Dir::ALL {
        let d = distance_in(t, dir, player, no_free_object);
        if path_clear(t, d, dir, flags) != 0 {
            return d;
        }
    }
    0
}

/// One object of a map as CheckForTrainersWantingBattle meets it.
#[derive(Clone, Copy, Debug)]
pub struct Candidate {
    pub trainer: Trainer,
    /// Its own beaten mark (GetTrainerFlagFromScriptPointer).
    pub beaten: bool,
    /// A pair (TRAINER_BATTLE_DOUBLE): it does not look when the player cannot battle two against two.
    pub double: bool,
}

/// CheckForTrainersWantingBattle with CheckTrainer: in the map's order, the first trainer of type NORMAL or
/// BURIED (a SEE_ALL_DIRECTIONS trainer is never asked here), not beaten, and not a pair the player cannot
/// battle, that sees the player. Returns its index and the distance; it walks `distance - 1` tiles
/// (TrainerApproachPlayer).
pub fn first_to_see(
    objects: &[Candidate],
    player: (i16, i16),
    player_can_battle_double: bool,
    no_free_object: bool,
    flags: &impl Fn(usize, (i16, i16), Dir) -> u8,
) -> Option<(usize, u8)> {
    for (i, c) in objects.iter().enumerate() {
        if !matches!(c.trainer.kind, TrainerType::Normal | TrainerType::Buried) || c.beaten {
            continue;
        }
        let d = approach_distance(&c.trainer, player, no_free_object, &|tile, dir| flags(i, tile, dir));
        if d != 0 {
            if c.double && !player_can_battle_double {
                continue;
            }
            return Some((i, d));
        }
    }
    None
}

/// The run quirk (TryGetTrainerEncounterDirection with RUNFOLLOW_ANY, as a look-around or turning trainer uses
/// it): a NORMAL or BURIED trainer turns at once toward a RUNNING player whose destination is inside the square of
/// its sight; the larger of the two distances decides, a tie going north or south. None otherwise.
pub fn turn_to_runner(t: &Trainer, player: (i16, i16), running: bool) -> Option<Dir> {
    turn_to_runner_limited(t, player, running, RunFollow::Any)
}

/// RUNFOLLOW_* (event_object_movement.h 28-38): the facings a moving trainer may turn to, by its movement type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunFollow {
    Any,
    NorthSouth,
    EastWest,
    NorthWest,
    NorthEast,
    SouthWest,
    SouthEast,
    NorthSouthWest,
    NorthSouthEast,
    NorthEastWest,
    SouthEastWest,
}

/// gGetVectorDirectionFuncs (movement_type_func_tables.h 185-197; event_object_movement.c 2801-2990): the plain
/// direction (GetVectorDirection), with the facings a form leaves out folded onto the ones it keeps.
pub fn vector_direction(follow: RunFollow, dx: i16, dy: i16) -> Dir {
    let any = if dx.abs() > dy.abs() { if dx < 0 { Dir::West } else { Dir::East } } else if dy < 0 { Dir::North } else { Dir::South };
    let south_north = if dy < 0 { Dir::North } else { Dir::South };
    let west_east = if dx < 0 { Dir::West } else { Dir::East };
    use Dir::*;
    match follow {
        RunFollow::Any => any,
        RunFollow::NorthSouth => south_north,
        RunFollow::EastWest => west_east,
        RunFollow::NorthWest => match any { South => if west_east == East { North } else { West }, East => North, d => d },
        RunFollow::NorthEast => match any { South => if west_east == West { North } else { East }, West => North, d => d },
        RunFollow::SouthWest => match any { North => if west_east == East { South } else { West }, East => South, d => d },
        RunFollow::SouthEast => match any { North => if west_east == West { South } else { East }, West => South, d => d },
        RunFollow::NorthSouthWest => if any == East { south_north } else { any },
        RunFollow::NorthSouthEast => if any == West { south_north } else { any },
        RunFollow::NorthEastWest => if any == South { west_east } else { any },
        RunFollow::SouthEastWest => if any == North { west_east } else { any },
    }
}

/// TryGetTrainerEncounterDirection with a movement type's limited form (event_object_movement.c 2992-3015).
pub fn turn_to_runner_limited(t: &Trainer, player: (i16, i16), running: bool, follow: RunFollow) -> Option<Dir> {
    if !running || !matches!(t.kind, TrainerType::Normal | TrainerType::Buried) {
        return None;
    }
    let ((tx, ty), (x, y), r) = (t.at, player, i16::from(t.sight));
    if tx - r > x || tx + r < x || ty - r > y || ty + r < y {
        return None;
    }
    Some(vector_direction(follow, x - tx, y - ty))
}

impl Dir {
    /// The game's facing cell (lib.rs): south is +z.
    pub fn cell(self) -> crate::Cell {
        match self {
            Dir::South => crate::Cell(0, 1),
            Dir::North => crate::Cell(0, -1),
            Dir::West => crate::Cell(-1, 0),
            Dir::East => crate::Cell(1, 0),
        }
    }
    pub fn from_cell(c: crate::Cell) -> Option<Dir> {
        Dir::ALL.into_iter().find(|d| d.cell() == c)
    }
}

/// The game's own collision answer (lib.rs `collision`) as GetCollisionFlagsAtCoords' bits, for the look of a trainer
/// at `trainer` with height `elevation`: the trainer itself is not an object to itself (the original skips the
/// looking object, event_object_movement.c 4907), and the player is an object both on the tile it steps onto and on
/// the tile it leaves (4909). A ledge has no collision bit in the original, so it does not stop a look.
pub fn world_flags(world: &crate::World, map: &str, tile: (i16, i16), dir: Dir, elevation: u8, trainer: (i16, i16), player: [(i16, i16); 2]) -> u8 {
    use crate::Collision as C;
    // GetCollisionFlagsAtCoords(obj, x, y, dir) asks about entering (x, y) itself (trainer_see.c 212-214, starting
    // on the trainer's own tile); lib's `collision(p, d)` asks about entering p + d, so it is asked from one tile back.
    // The one-way tile check then reads that tile's behaviour, where the original reads the trainer's own
    // (IsMetatileDirectionallyImpassable, event_object_movement.c): the same on the first tile, unlike only along
    // a line of one-way tiles.
    let d = dir.cell();
    let p = crate::Cell(tile.0 as i32 - d.0, tile.1 as i32 - d.1);
    let mut f = match crate::collision(world, map, p, elevation, d) {
        C::None | C::Ledge => 0,
        C::Boundary | C::Impassable => IMPASSABLE,
        C::Elevation => ELEVATION_MISMATCH,
        C::Npc => if tile == trainer { 0 } else { OBJECT },
    };
    if player.contains(&tile) {
        f |= OBJECT;
    }
    f
}

/// TRAINER_FLAGS_START (flags.h 1319): a trainer's own beaten mark is this plus its number (battle_setup.c 688, 845,
/// 883), set only on a win (TS-6). MAX_TRAINERS_COUNT is 768 (opponents.h 755), so the marks run 0x500 to 0x7FF.
pub const TRAINER_FLAGS_START: u16 = 0x500;
pub fn beaten_flag(trainer_number: u16) -> Option<u16> {
    (trainer_number < 768).then_some(TRAINER_FLAGS_START + trainer_number)
}

/// One step of the scene after a trainer sees the player (sTrainerSeeFuncList, trainer_see.c 263-370; TS-2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SceneStep {
    /// TrainerSeeFunc_StartExclMark (290-293): a trainer facing south more than 3 tiles away is shown first (the
    /// camera goes up to it and back, funcs 12 to 14), then the "!".
    ShowTrainerFirst,
    /// The "!" over the trainer while it faces its way (FLDEFF_EXCLAMATION_MARK_ICON; WaitExclMark waits for it).
    Exclamation,
    /// One walking step along its facing (TrainerSeeFunc_TrainerApproach 324-340).
    Step(Dir),
    /// MOVEMENT_ACTION_FACE_PLAYER; then PrepareToEngage keeps the place it stopped as its own (OverrideTemplateCoords).
    FacePlayer,
    /// The battle's first line. The player is never turned (the turn is commented out in PrepareToEngage).
    Engage,
}

/// The scene for a trainer that saw the player at `distance` (approach_distance): it walks distance - 1 tiles and
/// ends beside the player. Returns the steps and the tile it stops on.
pub fn approach_scene(t: &Trainer, distance: u8) -> (Vec<SceneStep>, (i16, i16)) {
    let walk = distance.saturating_sub(1);
    let mut steps = Vec::new();
    if t.facing == Dir::South && walk > 2 {
        steps.push(SceneStep::ShowTrainerFirst);
    }
    steps.push(SceneStep::Exclamation);
    let mut at = t.at;
    for _ in 0..walk {
        steps.push(SceneStep::Step(t.facing));
        at = t.facing.step(at);
    }
    steps.push(SceneStep::FacePlayer);
    steps.push(SceneStep::Engage);
    (steps, at)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn json(path: &str) -> serde_json::Value {
        serde_json::from_str(&std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"))).unwrap()
    }

    /// An open field: nothing blocks but the player, standing on `player` and leaving `from`.
    fn open(player: (i16, i16), from: (i16, i16)) -> impl Fn((i16, i16), Dir) -> u8 {
        move |tile, _| if tile == player || tile == from { OBJECT } else { 0 }
    }
    fn normal(at: (i16, i16), facing: Dir, sight: u8) -> Trainer {
        Trainer { at, facing, sight, kind: TrainerType::Normal }
    }

    /// Test 1: three real trainers of Route 3, from the original's map.json, on the imported map's own tiles.
    /// Every tile within 8 of each is asked; the answer equals a table made by hand from the rule and the map:
    /// Robin (40,11) walks up and down, sight 3: north 1-2 (40,8 is a wall), south 1-3 (tall grass, no
    /// collision); James (32,6) faces right, sight 4: 1-4; Greg (25,4) faces down, sight 2: 1-2.
    #[test]
    fn route3_trainers_see_the_tiles_the_rule_says() {
        let original = json("reference/pokefirered/data/maps/Route3/map.json");
        let world = json("data/world.json");
        let map = world["maps"].as_array().unwrap().iter().find(|m| m["id"] == "route3").unwrap();
        let width = map["tiles"][0].as_str().unwrap().len() as i16;
        let height = map["tiles"].as_array().unwrap().len() as i16;
        let cells: Vec<u16> = map["cells"].as_array().unwrap().iter().map(|c| c.as_u64().unwrap() as u16).collect();
        let objects: Vec<&serde_json::Value> = original["object_events"].as_array().unwrap().iter().filter(|o| o["type"] != "clone").collect();
        let find = |script: &str| *objects.iter().find(|o| o["script"] == script).unwrap();
        let num = |v: &serde_json::Value| v.as_i64().unwrap_or_else(|| v.as_str().unwrap().parse().unwrap()) as i16;
        let cases: [(&str, Dir, &[(i16, i16, u8)]); 4] = [
            ("Route3_EventScript_Robin", Dir::North, &[(40, 10, 1), (40, 9, 2)]),
            ("Route3_EventScript_Robin", Dir::South, &[(40, 12, 1), (40, 13, 2), (40, 14, 3)]),
            ("Route3_EventScript_James", Dir::East, &[(33, 6, 1), (34, 6, 2), (35, 6, 3), (36, 6, 4)]),
            ("Route3_EventScript_Greg", Dir::South, &[(25, 5, 1), (25, 6, 2)]),
        ];
        for (script, facing, seen) in cases {
            let o = find(script);
            assert_eq!(o["trainer_type"], "TRAINER_TYPE_NORMAL");
            let (at, elevation) = ((num(&o["x"]), num(&o["y"])), num(&o["elevation"]) as u16);
            let t = Trainer { at, facing, sight: num(&o["trainer_sight_or_berry_tree_id"]) as u8, kind: TrainerType::Normal };
            let expected: BTreeMap<(i16, i16), u8> = seen.iter().map(|&(x, y, d)| ((x, y), d)).collect();
            for x in at.0 - 8..=at.0 + 8 {
                for y in at.1 - 8..=at.1 + 8 {
                    if x < 0 || y < 0 || x >= width || y >= height || (x, y) == at {
                        continue;
                    }
                    let flags = |tile: (i16, i16), _| {
                        if tile.0 < 0 || tile.1 < 0 || tile.0 >= width || tile.1 >= height {
                            return IMPASSABLE;
                        }
                        let cell = cells[(tile.1 * width + tile.0) as usize];
                        let mut f = 0;
                        if (cell >> 10) & 3 != 0 {
                            f |= IMPASSABLE;
                        }
                        // IsElevationMismatchAt (event_object_movement.c 8346-8362).
                        let e = cell >> 12;
                        if elevation != 0 && e != 0 && e != 15 && e != elevation {
                            f |= ELEVATION_MISMATCH;
                        }
                        let other = objects.iter().any(|p| p["script"] != script && (num(&p["x"]), num(&p["y"])) == tile);
                        if other || tile == (x, y) {
                            f |= OBJECT;
                        }
                        f
                    };
                    let got = approach_distance(&t, (x, y), false, &flags);
                    assert_eq!(got, expected.get(&(x, y)).copied().unwrap_or(0), "{script} facing {facing:?}, player at ({x},{y})");
                }
            }
        }
    }

    /// Test 2: sight 0 never sees, not even the next tile.
    #[test]
    fn sight_zero_never_sees() {
        let t = normal((5, 5), Dir::South, 0);
        assert_eq!(approach_distance(&t, (5, 6), false, &open((5, 6), (5, 7))), 0);
        let mut seeing = t;
        seeing.sight = 1;
        assert_eq!(approach_distance(&seeing, (5, 6), false, &open((5, 6), (5, 7))), 1);
    }

    /// Range: exactly `sight` tiles, on the facing line only, never behind or beside.
    #[test]
    fn range_is_exact_and_one_line() {
        let t = normal((10, 10), Dir::West, 3);
        for (x, want) in [(9, 1), (8, 2), (7, 3), (6, 0), (11, 0)] {
            assert_eq!(approach_distance(&t, (x, 10), false, &open((x, 10), (x, 11))), want, "x {x}");
        }
        assert_eq!(approach_distance(&t, (9, 11), false, &open((9, 11), (9, 12))), 0, "beside the line");
        // The other three ways, each on its own axis.
        assert_eq!(approach_distance(&normal((10, 10), Dir::North, 2), (10, 8), false, &open((10, 8), (9, 8))), 2);
        assert_eq!(approach_distance(&normal((10, 10), Dir::North, 2), (8, 10), false, &open((8, 10), (7, 10))), 0);
        assert_eq!(approach_distance(&normal((10, 10), Dir::East, 2), (12, 10), false, &open((12, 10), (12, 11))), 2);
        assert_eq!(approach_distance(&normal((10, 10), Dir::South, 2), (10, 12), false, &open((10, 12), (11, 12))), 2);
    }

    /// Test 3: a person, a wall or a different height between stops the look; so does the player's own tile
    /// being a wall or at another height. A tile only outside the trainer's walking range does not (the mask).
    #[test]
    fn stopped_looks() {
        let t = normal((0, 0), Dir::South, 4);
        let player = (0, 3);
        let with = |blocked: (i16, i16), what: u8| move |tile: (i16, i16), _: Dir| {
            (if tile == blocked { what } else { 0 }) | if tile == player { OBJECT } else { 0 }
        };
        assert_eq!(approach_distance(&t, player, false, &open(player, (1, 3))), 3);
        assert_eq!(approach_distance(&t, player, false, &with((0, 2), OBJECT)), 0, "a person between");
        assert_eq!(approach_distance(&t, player, false, &with((0, 1), IMPASSABLE)), 0, "a wall between");
        assert_eq!(approach_distance(&t, player, false, &with((0, 2), ELEVATION_MISMATCH)), 0, "another height between");
        assert_eq!(approach_distance(&t, player, false, &with((0, 3), ELEVATION_MISMATCH)), 0, "the player higher up");
        assert_eq!(approach_distance(&t, player, false, &with((0, 3), IMPASSABLE)), 0, "the player's tile a wall");
        assert_eq!(approach_distance(&t, player, false, &with((0, 0), IMPASSABLE)), 0, "the trainer's own tile is asked");
        assert_eq!(approach_distance(&t, player, false, &with((0, 2), OUTSIDE_RANGE)), 3, "outside its range only");
        assert_eq!(approach_distance(&t, player, false, &with((0, 3), OUTSIDE_RANGE)), 3, "range cleared at the player");
        // Nothing on the player's tile (no object): not seen.
        assert_eq!(approach_distance(&t, player, false, &|_, _| 0), 0);
    }

    /// Test 4: the tile that counts is the one the player steps onto. Stepping into the line is seen as the
    /// step begins; stepping out of it is not. A quirk that follows: walking AWAY along the line, the tile the
    /// player leaves is still an object (DoesObjectCollideWithObjectAt reads previousCoords, 4909), so it blocks.
    #[test]
    fn the_stepped_onto_tile_counts() {
        let t = normal((0, 0), Dir::East, 4);
        assert_eq!(approach_distance(&t, (3, 0), false, &open((3, 0), (3, 1))), 3, "stepping in");
        assert_eq!(approach_distance(&t, (3, 1), false, &open((3, 1), (3, 0))), 0, "stepping out");
        assert_eq!(approach_distance(&t, (2, 0), false, &open((2, 0), (3, 0))), 2, "stepping closer");
        assert_eq!(approach_distance(&t, (3, 0), false, &open((3, 0), (2, 0))), 0, "stepping away along the line");
    }

    /// The south quirk: sight above 3 looking down sees nobody when no object slot is free.
    #[test]
    fn south_needs_a_free_object_beyond_three() {
        let p = (0, 2);
        assert_eq!(approach_distance(&normal((0, 0), Dir::South, 4), p, true, &open(p, (1, 2))), 0);
        assert_eq!(approach_distance(&normal((0, 0), Dir::South, 4), p, false, &open(p, (1, 2))), 2);
        assert_eq!(approach_distance(&normal((0, 0), Dir::South, 3), p, true, &open(p, (1, 2))), 2);
        assert_eq!(approach_distance(&normal((0, 4), Dir::North, 4), p, true, &open(p, (1, 2))), 2, "north has no such test");
    }

    /// A BURIED (or any non-NORMAL) trainer tries south, north, west, east.
    #[test]
    fn a_buried_trainer_sees_every_way() {
        let t = Trainer { at: (5, 5), facing: Dir::South, sight: 2, kind: TrainerType::Buried };
        for p in [(5, 7), (5, 3), (3, 5), (7, 5)] {
            assert_eq!(approach_distance(&t, p, false, &open(p, (0, 0))), 2, "{p:?}");
        }
        assert_eq!(approach_distance(&t, (6, 6), false, &open((6, 6), (0, 0))), 0);
    }

    /// Test 5: of two trainers that both see the player, the earlier in the map's order battles; the other is
    /// asked again next time and sees. Beaten trainers, SEE_ALL_DIRECTIONS trainers and a pair the player cannot
    /// battle are passed over.
    #[test]
    fn the_first_in_the_maps_order_sees_first() {
        let player = (5, 5);
        let a = Candidate { trainer: normal((5, 2), Dir::South, 3), beaten: false, double: false };
        let b = Candidate { trainer: normal((8, 5), Dir::West, 3), beaten: false, double: false };
        let flags = |_: usize, tile: (i16, i16), _: Dir| if tile == player { OBJECT } else { 0 };
        assert_eq!(first_to_see(&[a, b], player, true, false, &flags), Some((0, 3)));
        assert_eq!(first_to_see(&[b, a], player, true, false, &flags), Some((0, 3)));
        let beaten = Candidate { beaten: true, ..a };
        assert_eq!(first_to_see(&[beaten, b], player, true, false, &flags), Some((1, 3)), "after the first battle");
        let all_ways = Candidate { trainer: Trainer { kind: TrainerType::SeeAllDirections, ..a.trainer }, ..a };
        assert_eq!(first_to_see(&[all_ways], player, true, false, &flags), None);
        let pair = Candidate { double: true, ..a };
        assert_eq!(first_to_see(&[pair, b], player, false, false, &flags), Some((1, 3)));
        assert_eq!(first_to_see(&[pair, b], player, true, false, &flags), Some((0, 3)));
    }

    /// T-b: the game's collision as the original's bits on a real map: Route 3's James sees down his row as before
    /// (the made-up flags of test 1 replaced by the game's own collision), and his own tile is not an object to him.
    #[test]
    fn the_games_collision_as_the_originals_bits() {
        let world = crate::World::load(std::path::Path::new("data/world.json")).unwrap();
        let james = normal((32, 6), Dir::East, 4);
        let look = |player: (i16, i16)| approach_distance(&james, player, false, &|tile, dir| world_flags(&world, "route3", tile, dir, 3, james.at, [player, (player.0, player.1 + 1)]));
        assert_eq!(look((34, 6)), 2);
        assert_eq!(look((36, 6)), 4);
        assert_eq!(look((37, 6)), 0, "beyond sight, and a wall");
        let west = normal((32, 6), Dir::West, 4);
        let flags = |tile, dir| world_flags(&world, "route3", tile, dir, 3, west.at, [(29, 6), (29, 6)]);
        assert_eq!(approach_distance(&west, (29, 6), false, &flags), 0, "the wall at (30, 6) and (31, 6) stops the look");
        assert_eq!(Dir::from_cell(crate::Cell(0, -1)), Some(Dir::North));
    }

    /// T-b: the scene's order (trainer_see.c 263-370): "!", distance - 1 steps, face the player, the line; a trainer
    /// facing south more than 3 tiles away is shown first. The beaten mark is 0x500 plus the trainer's number.
    #[test]
    fn the_scene_and_the_beaten_mark() {
        use SceneStep::*;
        let (steps, at) = approach_scene(&normal((0, 0), Dir::East, 4), 3);
        assert_eq!(steps, vec![Exclamation, Step(Dir::East), Step(Dir::East), FacePlayer, Engage]);
        assert_eq!(at, (2, 0), "beside the player at (3, 0)");
        let (steps, at) = approach_scene(&normal((0, 0), Dir::South, 5), 4);
        assert_eq!(steps[0], ShowTrainerFirst);
        assert_eq!(at, (0, 3));
        assert_ne!(approach_scene(&normal((0, 0), Dir::South, 5), 3).0[0], ShowTrainerFirst, "3 tiles: no camera");
        assert_ne!(approach_scene(&normal((0, 0), Dir::North, 5), 5).0[0], ShowTrainerFirst, "north: no camera");
        assert_eq!(approach_scene(&normal((0, 0), Dir::West, 1), 1).0, vec![Exclamation, FacePlayer, Engage]);
        assert_eq!((beaten_flag(0), beaten_flag(484), beaten_flag(767), beaten_flag(768)), (Some(0x500), Some(0x6e4), Some(0x7ff), None));
    }

    /// T-b: the limited forms (event_object_movement.c 2823-2990), worked by hand from the source: a player to the
    /// south-east (dx 1, dy 3: plain direction south), to the east (3, 1: east), to the north-west (-3, -1: west), to the north (1, -3: north).
    #[test]
    fn the_limited_forms_fold_left_out_facings() {
        use Dir::*;
        let cases: [(RunFollow, [Dir; 4]); 11] = [
            (RunFollow::Any, [South, East, West, North]),
            (RunFollow::NorthSouth, [South, South, North, North]),
            (RunFollow::EastWest, [East, East, West, East]),
            (RunFollow::NorthWest, [North, North, West, North]),
            (RunFollow::NorthEast, [East, East, North, North]),
            (RunFollow::SouthWest, [South, South, West, South]),
            (RunFollow::SouthEast, [South, East, South, East]),
            (RunFollow::NorthSouthWest, [South, South, West, North]),
            (RunFollow::NorthSouthEast, [South, East, North, North]),
            (RunFollow::NorthEastWest, [East, East, West, North]),
            (RunFollow::SouthEastWest, [South, East, West, East]),
        ];
        for (f, want) in cases {
            let got = [vector_direction(f, 1, 3), vector_direction(f, 3, 1), vector_direction(f, -3, -1), vector_direction(f, 1, -3)];
            assert_eq!(got, want, "{f:?}");
        }
        let t = normal((10, 10), Dir::South, 3);
        assert_eq!(turn_to_runner_limited(&t, (13, 11), true, RunFollow::NorthSouth), Some(Dir::South));
        assert_eq!(turn_to_runner_limited(&t, (13, 11), false, RunFollow::NorthSouth), None);
    }

    /// Test 7: a trainer turns to a RUNNING player inside the square of its sight, the larger distance deciding
    /// (a tie north or south); never to a walking one, nor outside the square.
    #[test]
    fn the_run_quirk() {
        let t = normal((10, 10), Dir::South, 3);
        assert_eq!(turn_to_runner(&t, (13, 12), true), Some(Dir::East));
        assert_eq!(turn_to_runner(&t, (7, 9), true), Some(Dir::West));
        assert_eq!(turn_to_runner(&t, (12, 7), true), Some(Dir::North));
        assert_eq!(turn_to_runner(&t, (8, 12), true), Some(Dir::South), "a tie: north or south");
        assert_eq!(turn_to_runner(&t, (13, 12), false), None, "walking");
        assert_eq!(turn_to_runner(&t, (14, 10), true), None, "outside the square");
        assert_eq!(turn_to_runner(&Trainer { kind: TrainerType::None, ..t }, (11, 10), true), None);
    }
}
