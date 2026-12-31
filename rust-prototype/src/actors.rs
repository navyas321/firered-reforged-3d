//! Partial native script movement and map event tables from the pinned source, and each person's own
//! movement type (PA-5, 0.9.0 C-3): event_object_movement.c's look around, wander, walk back and forth and
//! walk sequences, within the template's movement range. Held-movement frame parity and effect sprites
//! are deferred.
use crate::{Cell, Collision, Game, Npc, World, core::State, field::Data as Scripts, EAST, NORTH, SOUTH, WEST};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Deserialize)]
pub struct Object {
    pub local_id: u16,
    pub at: Cell,
    pub elevation: u8,
    pub flag: u16,
    pub movement: u8,
    pub graphics: String,
    pub script: String,
    pub trainer_type: u8,
    pub trainer_sight: u8,
    /// movement_range_x / movement_range_y of the template; 0 is no limit on that axis.
    #[serde(default)]
    pub range: [u8; 2],
    /// What else a person needs to be there, besides its hide flag being clear: the conditions of a person of the game's
    /// own (own-scenes.json, own_scenes.rs). Empty for every one of FireRed's.
    #[serde(skip)]
    pub when: Vec<crate::own_scenes::Cond>,
}
impl Object {
    /// Whether the person is there: its hide flag is clear (FireRed's rule) and every condition of its own holds. The one
    /// rule every place that makes or brings a person back asks.
    pub fn here(&self, state: &State) -> bool {
        (self.flag == 0 || !state.events.flag_get(self.flag)) && self.when.iter().all(|c| c.holds(state))
    }
    /// The elevation the person has once it is made on its template's cell of map `m` (`Actor::current_elevation` before a step): the cell's,
    /// unless the cell is 15 (or off the map), when it is the template's.
    pub fn made_elevation(&self, m: &crate::Map) -> u8 {
        match m.elevation(self.at) {
            15 => self.elevation,
            e => e,
        }
    }
}
/// RemoveObjectEventByLocalIdAndMap's flag (event_object_movement.c 1525: FlagSet(GetObjectEventFlagIdByObjectEventId)): whatever takes
/// an object off the map (`removeobject`, a boulder down a hole) sets the object's own flag, so it is not made again until a script clears it.
fn removed(object: &Object, state: &mut State) {
    if object.flag != 0 {
        state.events.flag_set(object.flag);
    }
}
#[derive(Clone, Deserialize)]
pub struct Coord {
    pub at: Cell,
    pub elevation: u8,
    pub variable: u16,
    pub value: u16,
    pub script: String,
}
#[derive(Clone, Deserialize)]
pub struct Map {
    pub number: [u8; 2],
    pub script: String,
    pub objects: Vec<Object>,
    pub coords: Vec<Coord>,
    /// What the map's own entering script (MAP_SCRIPT_ON_TRANSITION) changes of its people: the flags it sets
    /// or clears and the local ids it places, retypes, adds or removes (tools/import_actors.py; RC-10).
    #[serde(default)]
    pub entry_flags: Vec<u16>,
    #[serde(default)]
    pub entry_objects: Vec<u16>,
    /// The map's hidden items (SO-8), each with its own flag.
    #[serde(default)]
    pub hidden: Vec<crate::HiddenItem>,
}
impl Map {
    /// The trigger FireRed fires for a player standing on `at` at `elevation` (the coord events of the map's header: the cell, the
    /// elevation 0 for any, and the variable at its value; field_control_avatar.c TryStartCoordEventScript): the one lookup the field asks.
    pub fn coord_at(&self, at: Cell, elevation: u8, state: &State) -> Result<Option<&Coord>, String> {
        for coord in &self.coords {
            if coord.at == at && (coord.elevation == 0 || coord.elevation == elevation) && (coord.variable == 0 || state.events.var_get(coord.variable)? == coord.value) {
                return Ok(Some(coord));
            }
        }
        Ok(None)
    }
    /// The first step into a trigger line (`--scene`'s own): where to stand and which way to walk.
    pub fn line_step(&self, from: Cell, facing: Cell, elevation: u8, state: &State, walked: &dyn Fn(Cell) -> bool) -> Result<Option<(Cell, Cell)>, String> {
        let ahead = from.offset(facing);
        let mut line = Vec::new();
        for c in &self.coords {
            if self.coord_at(c.at, elevation, state)?.is_some() {
                line.push(c.at);
            }
        }
        if line.contains(&ahead) && walked(ahead) && walked(from) {
            return Ok(Some((from, facing)));
        }
        // (a cell of the line laid in a wall is stepped into by nobody: the walked ones first)
        line.sort_by_key(|c| (!walked(*c), (c.0 - ahead.0).abs() + (c.1 - ahead.1).abs(), c.1, c.0));
        Ok(line.iter().find_map(|at| [facing, NORTH, SOUTH, WEST, EAST].into_iter().map(|d| (Cell(at.0 - d.0, at.1 - d.1), d)).find(|(stand, _)| walked(*stand) && !line.contains(stand) && !self.objects.iter().any(|o| o.at == *stand && o.here(state)))))
    }
    /// The object a drawn person is: by local id, else by cell and script (the exploration fixture).
    pub fn object_of(&self, n: &Npc) -> Option<&Object> {
        self.objects.iter().find(|o| if n.local_id != 0 { o.local_id == n.local_id } else { o.at == n.at && o.script == n.script })
    }
    /// A person the map's entering script may change (RC-10): not drawn from a neighbouring map.
    pub fn changed_on_entry(&self, o: &Object) -> bool {
        self.entry_objects.contains(&o.local_id) || (o.flag != 0 && self.entry_flags.contains(&o.flag))
    }
}
/// The object of `map` that stands on `cell` of the drawn place, `map` lying `off` from it: its local id, whether it is shown, and
/// how far it has been moved from that cell. `live` is the map's people as they stand, where it is the player's own; else its hide
/// flag says. None where no object of this map stands there.
pub fn thing_on(map: &Map, off: Cell, live: Option<&Actors>, cell: Cell, state: &State) -> Option<(u16, bool, [f32; 2])> {
    let object = map.objects.iter().find(|o| o.at.offset(off) == cell)?;
    let id = object.local_id;
    Some(match live {
        Some(actors) => match actors.displayed(id) {
            Some((at, _)) => (id, true, [at[0] - object.at.0 as f32, at[1] - object.at.1 as f32]),
            None => (id, false, [0.; 2]),
        },
        None => (id, object.here(state), [0.; 2]),
    })
}

#[derive(Deserialize)]
pub struct Data {
    pub revision: String,
    /// The graphics FireRed's graphics info marks `.inanimate` (object_event_graphics_info.h): things, not people.
    pub inanimate: Vec<String>,
    pub maps: HashMap<String, Map>,
}
impl Data {
    /// RC-10 (BL-3140): whether a person of `map` is drawn from a neighbouring map, standing. `flag`: the flags as
    /// they stand, with MAP SCENES on; None with it off, where the exploration fixture shows everyone on entering
    /// too. With the scenes on, a person whose hide flag is set is not drawn, nor one the map's entering script
    /// may change (it appears on entering, as before).
    pub fn seen_from_outside(&self, map: &str, n: &Npc, flag: Option<&dyn Fn(u16) -> bool>) -> bool {
        let Some(flag) = flag else { return true };
        let Some(m) = self.maps.get(map) else { return true };
        let Some(o) = m.object_of(n) else { return true };
        !m.changed_on_entry(o) && (o.flag == 0 || !flag(o.flag))
    }
    /// Whether `graphics` (an OBJ_EVENT_GFX name, a variable one already resolved) is an inanimate thing: an item ball, a boulder, a cut tree.
    pub fn is_inanimate(graphics: &str) -> bool {
        static SET: std::sync::OnceLock<std::collections::HashSet<String>> = std::sync::OnceLock::new();
        SET.get_or_init(|| Self::file_source().inanimate.into_iter().collect()).contains(graphics)
    }
    /// Whether a script sets this one on a walked cell: a person is; a thing is laid where the map's data lays it.
    pub fn is_walker(graphics: &str) -> bool {
        // FireRed calls no boat inanimate, and a boat lies on the water.
        !Self::is_inanimate(graphics) && !graphics.ends_with("SEAGALLOP") && !graphics.ends_with("SS_ANNE")
    }
    /// FireRed's own actor data as the file has it, before the game's own scenes' people are merged in.
    pub fn file_source() -> Self {
        serde_json::from_str(include_str!(concat!(env!("FR3D_DATA_DIR"), "/actors.json"))).expect("Original actor data")
    }
    pub fn source() -> Self {
        let mut data = Self::file_source();
        crate::own_scenes::merge_people(&mut data);
        data
    }
    /// The people a new game's story shows, as (map id, local id): every object whose hide flag is clear once FireRed's own
    /// new game script has set its flags. A shot run shows these (world_shots.rs): it plays no story, and the free play rule of
    /// `World::load` (no object FireRed ties to a flag) would leave the sleeping SNORLAX and the item balls out of its pictures.
    pub fn new_game_people(&self, core: &crate::core::Data, field: &crate::field::Data) -> Result<std::collections::HashSet<(String, u16)>, String> {
        let mut state = crate::core::State::new(core, 42, 1234);
        let mut reset = crate::field::Vm::start(field, "EventScript_ResetAllMapFlags")?;
        if reset.run(field, core, &mut state, 1024)? != crate::field::Step::End {
            return Err("Map initialization did not finish".into());
        }
        Ok(self.maps.iter().flat_map(|(map, m)| m.objects.iter().filter(|o| o.here(&state)).map(|o| (map.clone(), o.local_id))).collect())
    }
    pub fn map_id(&self, number: [u8; 2]) -> Result<&str, String> {
        self.maps
            .iter()
            // (a place of the game's own is a copy under its FireRed place's number: a script means FireRed's)
            .find(|(id, m)| m.number == number && !crate::world_layer::OWN_PLACES.iter().any(|own| own.0 == id.as_str()))
            .map(|(id, _)| id.as_str())
            .ok_or("Script targets a map outside the native slice".into())
    }
    /// Every scene a map's OnFrame table (tag 2) can start, whatever the variables say now: (the variable, its value,
    /// the script's address). The tests walk them all.
    pub fn frame_scenes(&self, scripts: &Scripts, map: &str) -> Result<Vec<(u16, u16, u32)>, String> {
        let script = &self.maps.get(map).ok_or("Unknown actor map")?.script;
        let mut out = Vec::new();
        if script.is_empty() {
            return Ok(out);
        }
        let mut p = scripts.label(script)?;
        while byte(scripts, p)? != 0 {
            if byte(scripts, p)? == 2 {
                let mut address = word(scripts, p + 1)?;
                while half(scripts, address)? != 0 {
                    out.push((half(scripts, address)?, half(scripts, address + 2)?, word(scripts, address + 4)?));
                    address += 8;
                }
            }
            p += 5;
        }
        Ok(out)
    }
    pub fn table(
        &self,
        scripts: &Scripts,
        map: &str,
        tag: u8,
        state: &State,
    ) -> Result<Option<u32>, String> {
        let script = &self.maps.get(map).ok_or("Unknown actor map")?.script;
        // A place of our own (world_layer.rs OWN_PLACES) has no script of FireRed's, so no table: an error here was asked for every
        // frame and never let the arrival hold end.
        if script.is_empty() {
            return Ok(None);
        }
        let mut p = scripts.label(script)?;
        loop {
            let kind = byte(scripts, p)?;
            if kind == 0 {
                return Ok(None);
            }
            if kind == tag {
                let mut address = word(scripts, p + 1)?;
                if tag != 2 && tag != 4 {
                    return Ok(Some(address));
                }
                loop {
                    let a = half(scripts, address)?;
                    if a == 0 {
                        return Ok(None);
                    }
                    let b = half(scripts, address + 2)?;
                    if state.events.var_get(a)? == state.events.var_get(b)? {
                        return Ok(Some(word(scripts, address + 4)?));
                    }
                    address += 8;
                }
            }
            p += 5;
        }
    }
}
fn byte(data: &Scripts, p: u32) -> Result<u8, String> {
    data.bytes
        .get(p as usize)
        .copied()
        .ok_or("Actor script outside archive".into())
}
fn half(data: &Scripts, p: u32) -> Result<u16, String> {
    Ok(u16::from_le_bytes([byte(data, p)?, byte(data, p + 1)?]))
}
fn word(data: &Scripts, p: u32) -> Result<u32, String> {
    Ok(u32::from_le_bytes([
        byte(data, p)?,
        byte(data, p + 1)?,
        byte(data, p + 2)?,
        byte(data, p + 3)?,
    ]))
}
pub fn direction(n: u8) -> Result<Cell, String> {
    match n {
        1 => Ok(Cell(0, 1)),
        2 => Ok(Cell(0, -1)),
        3 => Ok(Cell(-1, 0)),
        4 => Ok(Cell(1, 0)),
        _ => Err("Unsupported actor direction".into()),
    }
}
/// gInitialMovementTypeFacingDirections (event_object_movement.c), MOVEMENT_TYPE_NONE to
/// MOVEMENT_TYPE_WANDER_AROUND_SLOWER: 1 south, 2 north, 3 west, 4 east.
const INITIAL_FACING: [u8; 0x51] = [
    1, 1, 1, 2, 1, 3, 4, 2, 1, 3, 4, 1, 1, 1, 3, 2, 2, 1, 1, 1, 1, 2, 1, 1, 1, 2, 1, 3, 4, // 0x00..=0x1c
    2, 4, 1, 3, 2, 3, 1, 4, 3, 2, 4, 1, 4, 2, 3, 1, 2, 1, 3, 4, 2, 1, 3, 4, // walk sequences 0x1d..=0x34
    2, 1, 3, 4, 1, 1, 2, 1, 3, 4, 1, // copy player, disguises, buried 0x35..=0x3f
    1, 2, 3, 4, 1, 2, 3, 4, 1, 2, 3, 4, 1, 1, 1, 1, 1, // in place, invisible, raise hand, slower 0x40..=0x50
];
pub fn facing(movement: u8) -> Cell {
    direction(INITIAL_FACING.get(movement as usize).copied().unwrap_or(1)).unwrap_or(SOUTH)
}

/// FireRed's delays between a person's looks and steps (event_object_movement.c), in frames.
const DELAYS_MEDIUM: [u16; 4] = [32, 64, 96, 128];
const DELAYS_SHORT: [u16; 4] = [32, 48, 64, 80];
/// gStandardDirections, gUpAndDownDirections, gLeftAndRightDirections and the two-way facing sets.
const STANDARD: [Cell; 4] = [SOUTH, NORTH, WEST, EAST];
const UP_DOWN: [Cell; 2] = [SOUTH, NORTH];
const LEFT_RIGHT: [Cell; 2] = [WEST, EAST];
const UP_LEFT: [Cell; 2] = [NORTH, WEST];
const UP_RIGHT: [Cell; 2] = [NORTH, EAST];
const DOWN_LEFT: [Cell; 2] = [SOUTH, WEST];
const DOWN_RIGHT: [Cell; 2] = [SOUTH, EAST];
/// A step at walk normal speed (16 frames) and at walk slower (16 pixels every other frame).
const WALK_FRAMES: u16 = 16;
const WALK_SLOWER_FRAMES: u16 = 32;

/// How a person moves by itself: FireRed's movement type, as far as the maps use them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// Faces one way (MOVEMENT_TYPE_FACE_*, NONE, and the types no imported map uses).
    Stand,
    /// Turns to one of `dirs` after a delay from `delays` (LOOK_AROUND, FACE_DOWN_AND_UP and the like).
    Look { dirs: &'static [Cell], delays: &'static [u16; 4] },
    /// Waits a medium delay, picks one of `dirs` and steps there unless blocked (WANDER_*).
    Wander { dirs: &'static [Cell], frames: u16 },
    /// Walks its line out to the range and back (WALK_UP_AND_DOWN and the like); `first` is its first way.
    BackAndForth { first: Cell },
    /// Walks a rectangle in the order `route` (WALK_SEQUENCE_*); at index `skip` with the home row
    /// (`by_row`) or column reached, the third leg is skipped as in the type's own Step1.
    Sequence { route: [Cell; 4], skip: u8, by_row: bool },
}
pub fn kind(movement: u8) -> Kind {
    match movement {
        0x01 => Kind::Look { dirs: &STANDARD, delays: &DELAYS_MEDIUM },
        0x02 => Kind::Wander { dirs: &STANDARD, frames: WALK_FRAMES },
        0x50 => Kind::Wander { dirs: &STANDARD, frames: WALK_SLOWER_FRAMES },
        0x03 | 0x04 => Kind::Wander { dirs: &UP_DOWN, frames: WALK_FRAMES },
        0x05 | 0x06 => Kind::Wander { dirs: &LEFT_RIGHT, frames: WALK_FRAMES },
        0x0d => Kind::Look { dirs: &UP_DOWN, delays: &DELAYS_MEDIUM },
        0x0e => Kind::Look { dirs: &LEFT_RIGHT, delays: &DELAYS_MEDIUM },
        0x0f => Kind::Look { dirs: &UP_LEFT, delays: &DELAYS_SHORT },
        0x10 => Kind::Look { dirs: &UP_RIGHT, delays: &DELAYS_SHORT },
        0x11 => Kind::Look { dirs: &DOWN_LEFT, delays: &DELAYS_SHORT },
        0x12 => Kind::Look { dirs: &DOWN_RIGHT, delays: &DELAYS_SHORT },
        0x19..=0x1c => Kind::BackAndForth { first: facing(movement) },
        0x25 => Kind::Sequence { route: [WEST, NORTH, SOUTH, EAST], skip: 2, by_row: true },
        0x28 => Kind::Sequence { route: [SOUTH, EAST, WEST, NORTH], skip: 2, by_row: false },
        0x29 => Kind::Sequence { route: [EAST, NORTH, SOUTH, WEST], skip: 2, by_row: true },
        0x2e => Kind::Sequence { route: [SOUTH, EAST, NORTH, WEST], skip: 2, by_row: true },
        0x2f => Kind::Sequence { route: [WEST, SOUTH, EAST, NORTH], skip: 2, by_row: false },
        0x31 => Kind::Sequence { route: [NORTH, EAST, SOUTH, WEST], skip: 2, by_row: true },
        0x32 => Kind::Sequence { route: [SOUTH, WEST, NORTH, EAST], skip: 2, by_row: true },
        0x34 => Kind::Sequence { route: [EAST, SOUTH, WEST, NORTH], skip: 2, by_row: false },
        _ => Kind::Stand,
    }
}

/// Whether the game has a rule for a movement type: it moves by `kind`, or it stands by FireRed's own rule
/// (MOVEMENT_TYPE_NONE and FACE_UP / DOWN / LEFT / RIGHT face one way; INVISIBLE is not drawn).
pub fn has_rule(movement: u8) -> bool {
    kind(movement) != Kind::Stand || matches!(movement, 0x00 | 0x07..=0x0a | 0x4c)
}

/// What a person's next step would meet (GetCollisionInDirection, reduced to what the types read).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Meets {
    Nothing,
    OutsideRange,
    Blocked,
}

/// Where a person is in its movement type's loop.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Walk {
    waiting: bool,
    delay: u16,
    seq: u8,
    step: Option<Stride>,
}
#[derive(Clone, Debug, PartialEq)]
struct Stride {
    from: Cell,
    to: Cell,
    remaining: u16,
    duration: u16,
}
impl Actor {
    /// The step a standing person's own walk has under way: from, to, and the share of its time gone.
    pub(crate) fn own_step(&self) -> Option<(Cell, Cell, f32)> {
        let s = self.walk.step.as_ref().filter(|_| self.task.is_none())?;
        Some((s.from, s.to, 1. - f32::from(s.remaining) / f32::from(s.duration)))
    }
}
impl Walk {
    pub fn stepping(&self) -> bool {
        self.step.is_some()
    }
}

/// What a running script has done to the people so far (event_object_lock.c, scrcmd.c). `lock` freezes everyone but the
/// person spoken to, who ends the step it is taking first (FreezeObjects_WaitForPlayerAndSelected); `lockall` freezes
/// everyone at once, a person between two tiles stays between them (FreezeObjects_WaitForPlayer); `release` and
/// `releaseall` free them all again, at that command and not when the script's last command has run (UnfreezeObjectEvents).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hold {
    pub all: bool,
    pub released: bool,
}

impl Hold {
    /// What the people's movement sees while `held` (a script runs, words are on screen) and `selected` is spoken to.
    pub fn around<'a>(&self, world: &'a World, held: bool, selected: u16) -> Around<'a> {
        Around { world, frozen: held && !self.released, selected: if self.all { 0 } else { selected } }
    }
}

/// What the people's own movement sees of the map this frame.
pub struct Around<'a> {
    pub world: &'a World,
    /// A script runs or words are on screen: everyone stands still (lock / lockall), except that the
    /// person spoken to (`selected`) finishes the step it is taking first.
    pub frozen: bool,
    pub selected: u16,
}

/// What a person at `at` would meet stepping `d`: outside the range around `home`, blocked (FireRed's
/// collision, a ledge, another map, a cell `taken` by the player or another person), or nothing. `elevation` is the person's
/// elevation now (`Actor::current_elevation`: GetCollisionAtCoords reads the object's currentElevation).
pub fn meets(world: &World, map: &str, object: &Object, elevation: u8, home: Cell, at: Cell, d: Cell, taken: &dyn Fn(Cell) -> bool) -> Meets {
    let q = at.offset(d);
    let [rx, ry] = object.range;
    if (rx != 0 && (q.0 - home.0).abs() > i32::from(rx)) || (ry != 0 && (q.1 - home.1).abs() > i32::from(ry)) {
        return Meets::OutsideRange;
    }
    if world.destination(map, q) != Some((map.to_string(), q))
        || crate::collision(world, map, at, elevation, d) != Collision::None
        || taken(q)
    {
        return Meets::Blocked;
    }
    Meets::Nothing
}

fn stride(walk: &mut Walk, at: &mut Cell, d: Cell, frames: u16, moving: bool) {
    let from = *at;
    if moving {
        // ShiftObjectEventCoords: the person is on the new cell (and still on the old one) from the
        // step's first frame. Blocked, it walks in place for as long (GetWalkInPlaceNormalMovementAction).
        *at = at.offset(d);
    }
    walk.step = Some(Stride { from, to: *at, remaining: frames, duration: frames });
}

/// One frame of a person's own movement type. `rand` is called where FireRed calls Random().
pub fn advance(
    kind: Kind,
    walk: &mut Walk,
    at: &mut Cell,
    facing: &mut Cell,
    home: Cell,
    rand: &mut dyn FnMut() -> u16,
    meets: &dyn Fn(Cell, Cell) -> Meets,
) {
    if let Some(s) = &mut walk.step {
        s.remaining = s.remaining.saturating_sub(1);
        if s.remaining == 0 {
            walk.step = None;
        }
        return;
    }
    let opposite = |d: Cell| Cell(-d.0, -d.1);
    match kind {
        Kind::Stand => {}
        Kind::Look { dirs, delays } => {
            if !walk.waiting {
                walk.delay = delays[usize::from(rand() & 3)];
                walk.waiting = true;
            } else {
                walk.delay = walk.delay.saturating_sub(1);
                if walk.delay == 0 {
                    *facing = dirs[usize::from(rand()) % dirs.len()];
                    walk.waiting = false;
                }
            }
        }
        Kind::Wander { dirs, frames } => {
            if !walk.waiting {
                walk.delay = DELAYS_MEDIUM[usize::from(rand() & 3)];
                walk.waiting = true;
            } else {
                walk.delay = walk.delay.saturating_sub(1);
                if walk.delay == 0 {
                    let d = dirs[usize::from(rand()) % dirs.len()];
                    *facing = d;
                    walk.waiting = false;
                    if meets(*at, d) == Meets::Nothing {
                        stride(walk, at, d, frames, true);
                    }
                }
            }
        }
        Kind::BackAndForth { first } => {
            let mut d = if walk.seq != 0 { opposite(first) } else { first };
            if walk.seq != 0 && *at == home {
                walk.seq = 0;
                d = opposite(d);
            }
            let mut m = meets(*at, d);
            if m == Meets::OutsideRange {
                walk.seq = walk.seq.saturating_add(1);
                d = opposite(d);
                m = meets(*at, d);
            }
            *facing = d;
            stride(walk, at, d, WALK_FRAMES, m == Meets::Nothing);
        }
        Kind::Sequence { route, skip, by_row } => {
            let level = if by_row { home.1 == at.1 } else { home.0 == at.0 };
            if walk.seq == skip && level {
                walk.seq = skip + 1;
            }
            if walk.seq == 3 && *at == home {
                walk.seq = 0;
            }
            let mut d = route[usize::from(walk.seq % 4)];
            let mut m = meets(*at, d);
            if m == Meets::OutsideRange {
                // FireRed reads past the four-way route when the last leg is out of range; the walk
                // starts over instead (decided, for the planning session to confirm).
                walk.seq = (walk.seq + 1) % 4;
                d = route[usize::from(walk.seq)];
                m = meets(*at, d);
            }
            *facing = d;
            stride(walk, at, d, WALK_FRAMES, m == Meets::Nothing);
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Template {
    pub local_id: u16,
    pub at: Cell,
    pub movement: u8,
}
/// Where a person stood and faced when the game was saved (FireRed saves its object events whole: load_save.c SaveObjectEvents).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Standing {
    pub local_id: u16,
    pub at: Cell,
    pub facing: Cell,
    /// Where the movement type's range is counted from (FireRed's initialCoords).
    pub home: Cell,
}
#[derive(Clone)]
pub struct Actor {
    pub object: Object,
    pub at: Cell,
    pub facing: Cell,
    pub visible: bool,
    pub present: bool,
    pub original: Cell,
    pub emote: u16,
    /// Which mark `emote` shows (EMOTE_EXCLAMATION, EMOTE_DOUBLE_EXCLAMATION, EMOTE_X): the VS SEEKER's answers (vs_seeker.rs).
    pub emote_kind: u8,
    /// How this person waves while he wants a rematch (vs_seeker.rs); None when he does not. Set from the save's marks every frame.
    pub waving: Option<crate::vs_seeker::Wave>,
    /// How many times a script's movement has made this person bow (MOVEMENT_ACTION_NURSE_JOY_BOW_DOWN, 0x5b): the model plays
    /// its Bow clip once for each, for anyone whose movement FireRed's scripts end in that action.
    pub bows: u32,
    task: Option<Task>,
    /// A boulder that came to rest on a hole is sinking into it: the frames played (None when it is not), `BOULDER_FALL_FRAMES` in all.
    fall: Option<u16>,
    /// A boulder that has pressed a floor switch (MB_STRENGTH_BUTTON) and not left it: the switch's script ran for it already.
    pressed: bool,
    /// Where the movement type's range is counted from (the object's initialCoords).
    pub home: Cell,
    pub walk: Walk,
    /// FireRed's currentElevation as last kept (BUG-77067ad1): the template's when the person is made (InitObjectEventStateFromTemplate), then
    /// what `current_elevation` answers, each frame (`Actors::follow_ground`). Read it through `current_elevation`.
    elevation: u8,
}
impl Actor {
    fn new(object: Object, present: bool, visible: bool) -> Self {
        let face = facing(object.movement);
        let elevation = object.elevation;
        Actor { at: object.at, home: object.at, facing: face, original: face, present, visible, object, task: None, fall: None, pressed: false, emote: 0, emote_kind: 0, waving: None, bows: 0, walk: Walk::default(), elevation }
    }
    /// Back on its own cell, facing its own way, its movement type started over.
    pub fn reset(&mut self) {
        self.at = self.object.at;
        self.home = self.object.at;
        self.original = facing(self.object.movement);
        self.facing = self.original;
        self.walk = Walk::default();
        self.elevation = self.object.elevation;
    }
    /// The person's elevation now on map `m` (BUG-77067ad1), FireRed's ObjectEventUpdateElevation (event_object_movement.c 8400-8412), which runs
    /// when the person is made and as each step begins and ends: the elevation of the cell it stands on (the one it steps to), unless that cell or
    /// the one it steps from is 15 (a bridge's, both heights at once), when it keeps the one it had. A cell of 0 gives 0, which meets every
    /// elevation. The template's elevation is only where it starts: the Joyful Game Corner's DADDY and LOSTELLE are elevation 1 in their
    /// template and stand on the floor's 3, and at 3 they are what the player meets there. Collision, the people's own steps and a trainer's
    /// sight read it (`Npc::elevation` is this).
    pub fn current_elevation(&self, m: &crate::Map) -> u8 {
        let (from, to) = if let Some(t) = self.task.as_ref().filter(|t| t.remaining > 0) {
            (t.from, t.to)
        } else if let Some(s) = self.walk.step.as_ref() {
            (s.from, s.to)
        } else {
            (self.at, self.at)
        };
        // (A cell off the map reads 15 here, Map::cell's 0xffff: the person keeps what it had, as nothing on the map can meet it there.)
        let (now, before) = (m.elevation(to), m.elevation(from));
        if now == 15 || before == 15 { self.elevation } else { now }
    }
    /// While stepping, the other cell this person covers: the one its own movement leaves, or the one a script
    /// walks it to (`at` changes at the end of a script's step).
    pub fn also(&self) -> Option<Cell> {
        if let Some(t) = self.task.as_ref().filter(|t| t.remaining > 0) {
            return [t.from, t.to].into_iter().find(|c| *c != self.at);
        }
        self.walk.step.as_ref().map(|s| s.from).filter(|c| *c != self.at)
    }
    /// The cells this person stands on: its own, and while stepping the one it comes from.
    pub fn covers(&self, c: Cell) -> bool {
        self.at == c
            || self.task.as_ref().is_some_and(|t| t.from == c || t.to == c)
            || self.walk.step.as_ref().is_some_and(|s| s.from == c || s.to == c)
    }
}
/// MOVEMENT_ACTION_NURSE_JOY_BOW_DOWN: the one bowing action of FireRed's movement scripts (`nurse_joy_bow`, used by
/// Movement_Bow: the Pokemon Center's nurse and the white-out's).
pub const BOW_ACTION: u8 = 0x5b;
/// How long the bow lasts: sAnim_NurseBow is ANIMCMD_FRAME(0, 8), (9, 32), (0, 8) (object_event_anims.h): 48 frames, which the
/// script's `waitmovement` waits for (and its `delay_4` after).
pub const BOW_FRAMES: u16 = 48;
#[derive(Clone)]
struct Task {
    pc: u32,
    remaining: u16,
    duration: u16,
    from: Cell,
    to: Cell,
    /// A walk the game itself makes, not a script's movement: this many more steps the way the person faces, at
    /// walking pace (a trainer walking up to the player, trainer_see.c). None for a script's movement.
    native: Option<u8>,
    /// The game's own walk that turns (a laid zone's scripted walk, world_layer.rs): one step each of these, before `native`'s.
    way: std::collections::VecDeque<Cell>,
    /// MOVEMENT_ACTION_CUT_TREE is playing: the tree's cut (24 frames of its animation, then 32 of blinking, event_object_movement.c 7163-7189).
    cut: bool,
    /// The step is a jump (MOVEMENT_ACTION_JUMP_2_*): the person is lifted over it (`crate::jump_rise`).
    jump: bool,
    /// The step is a hop in place (MOVEMENT_ACTION_JUMP_IN_PLACE_*, JUMP_TYPE_HIGH): the person is lifted by FireRed's high jump table
    /// (`hop_lift`).
    hop: bool,
    /// MOVEMENT_ACTION_LOCK_FACING_DIRECTION is in force (facingDirectionLocked): a walk moves the person but leaves the way they face,
    /// until MOVEMENT_ACTION_UNLOCK_FACING_DIRECTION.
    locked: bool,
    /// Walks a way laid on a made room (`apply_way`), which may be far longer than the list FireRed timed its waits by.
    made: bool,
}
#[derive(Clone, Default)]
pub struct Actors {
    pub map: String,
    pub actors: Vec<Actor>,
    player: Option<Task>,
    /// The player's emote, frames left (a script's emote_exclamation_mark on LOCALID_PLAYER, as for anyone).
    pub player_emote: u16,
    /// Which mark the player's emote shows (EMOTE_EXCLAMATION for a script's movement; EMOTE_SMILEY for the slot machines' effect).
    pub player_emote_kind: u8,
    last_moving: u16,
    /// Those whose list in hand takes a step: they are leaving their cells, and no walk goes round them (`sets_off`).
    leaving: Vec<u16>,
    /// Loaded from the exploration fixture (MAP SCENES off): the people move by their types, but no
    /// script moves, adds or removes them.
    pub fixture: bool,
    /// The people's own random numbers (xorshift32), apart from the game's, so that wild encounters and
    /// battles draw what they drew before (decided, for the planning session to confirm).
    rng: u32,
    /// The map's hidden items (none with the exploration fixture); `sync` gives the world those that can be found.
    pub hidden: Vec<crate::HiddenItem>,
    /// The cells wild roaming Pokemon stand on or step from (the field sets them every frame, `roam::Roamer` cell and from): a person does not step onto one
    /// (BUG-c7b2fd22: Route 1's Boy walked onto a wild PIDGEY; the rule was one way, the Pokemon keep off people, roaming.rs `blocked`).
    pub wild: Vec<Cell>,
}
/// FireRed loads a map's object templates from its header each time the map is entered (LoadObjEventTemplatesFromHeader,
/// overworld.c 760 and 793), so what a script set on them (`setobjectxyperm`, `setobjectmovementtype`,
/// `copyobjectxytoperm`) lasts the visit: entering a map forgets what was kept for it, and the map's own entry script
/// places its people again (the field's `begin_map_load`).
pub fn forget_templates(saved: &mut HashMap<String, Vec<Template>>, entered: &str) {
    saved.remove(entered);
}

/// The trainer picture (`TRAINER_PIC_...`) of the class of the trainer a placed person battles, for each person of FireRed's maps whose script starts
/// with a trainer battle (`peek_trainer`, the field's own reading) and whose class has a model of its own in people-models.json (`own`): keyed
/// (map, local id). Read once from the game's own data.
fn own_class_pics() -> &'static HashMap<(String, u16), String> {
    static PICS: std::sync::OnceLock<HashMap<(String, u16), String>> = std::sync::OnceLock::new();
    PICS.get_or_init(|| {
        let (actors, scripts, core) = (Data::source(), Scripts::source(), crate::core::Data::source());
        let table = crate::people_models::table();
        let mut out = HashMap::new();
        for (map, m) in &actors.maps {
            for o in m.objects.iter().filter(|o| o.trainer_type != 0) {
                let Some(trainer) = crate::field::Vm::start(&scripts, &o.script).ok().and_then(|vm| vm.peek_trainer(&scripts)) else { continue };
                let Some(pic) = core.trainers.get(&trainer.to_string()).map(|t| t.pic.as_str()).filter(|p| table.is_own_class(p)) else { continue };
                out.insert((map.clone(), o.local_id), pic.to_string());
            }
        }
        out
    })
}
/// What a person is drawn as on the map: its picture, marked with its trainer's class when that class has a model of its own (a BIRD KEEPER is
/// not a ROCKER); `graphics` is the picture as a variable resolved it.
pub(crate) fn own_class_graphics(map: &str, local_id: u16, graphics: String) -> String {
    match own_class_pics().get(&(map.to_string(), local_id)) {
        Some(pic) => crate::people_models::table().own_class_graphics(&graphics, pic),
        None => graphics,
    }
}

/// A WORKER_M who serves across a counter (a prize, a ticket or a gate clerk) is drawn as the Mart's clerk, not as an engineer: decided by
/// where he stands, never by the map.
pub(crate) fn counter_dress(map: &crate::Map, at: Cell, graphics: String) -> String {
    if graphics == "OBJ_EVENT_GFX_WORKER_M" && map.served_across_a_counter(at) {
        return format!("{graphics}{}{}", crate::people_models::CLASS_MARK, crate::people_models::BEHIND_COUNTER);
    }
    graphics
}

impl Actors {
    pub fn load(
        &mut self,
        data: &Data,
        map: &str,
        state: &State,
        saved: &[Template],
    ) -> Result<(), String> {
        self.map = map.into();
        self.player = None;
        self.fixture = false;
        self.rng = seed(map);
        self.hidden = data.maps.get(map).map(|m| m.hidden.clone()).unwrap_or_default();
        self.actors = data
            .maps
            .get(map)
            .ok_or("Unknown actor map")?
            .objects
            .iter()
            .map(|object| {
                let mut object = object.clone();
                if let Some(t) = saved.iter().find(|t| t.local_id == object.local_id) {
                    object.at = t.at;
                    object.movement = t.movement;
                }
                let present = object.here(state);
                let visible = object.movement != 0x4c;
                Actor::new(object, present, visible)
            })
            .collect();
        Ok(())
    }
    /// The people of the exploration fixture (MAP SCENES off), each matched to its FireRed object by
    /// cell and script so that it moves by its own type. They keep the fixture's words; they get their
    /// local id and go back to their own cells.
    pub fn load_fixture(&mut self, data: &Data, map: &str, world: &mut World) {
        self.map = map.into();
        self.player = None;
        self.fixture = true;
        self.rng = seed(map);
        self.actors.clear();
        self.hidden.clear();
        let (Some(source), Some(m)) = (data.maps.get(map), world.maps.iter_mut().find(|m| m.id == map)) else {
            return;
        };
        for n in &mut m.npcs {
            let object = source
                .objects
                .iter()
                .find(|o| if n.local_id != 0 { o.local_id == n.local_id } else { o.at == n.at && o.script == n.script });
            if let Some(object) = object {
                n.local_id = object.local_id;
                n.at = object.at;
                self.actors.push(Actor::new(object.clone(), true, !n.invisible));
            }
        }
    }
    /// The game's own people of the fixture's map. The world data holds FireRed's people alone, and MAP SCENES off turns
    /// off FireRed's map scenes, not what this game adds: each one that is here by its own rule stands on the map.
    pub fn add_own(&mut self, data: &Data, state: &State, world: &mut World) {
        let Some(source) = data.maps.get(&self.map) else {
            return;
        };
        let own: Vec<u16> = crate::own_scenes::file().people.iter().filter(|p| p.built && p.map == self.map).map(|p| p.local_id).collect();
        let Some(i) = world.maps.iter().position(|m| m.id == self.map) else {
            return;
        };
        // (From the start each time: one that stands there from the last load may have gone since.)
        self.actors.retain(|a| !own.contains(&a.object.local_id));
        world.maps[i].npcs.retain(|n| !own.contains(&n.local_id));
        for object in source.objects.iter().filter(|o| own.contains(&o.local_id) && o.here(state)) {
            let actor = Actor::new(object.clone(), true, object.movement != 0x4c);
            let npc = self.npc_of(&actor, &world.maps[i], state);
            world.maps[i].npcs.push(npc);
            self.actors.push(actor);
        }
    }
    /// The fixture's people where they stand now (only their cells change).
    pub fn sync_fixture(&self, world: &mut World) {
        let Some(map) = world.maps.iter_mut().find(|m| m.id == self.map) else {
            return;
        };
        for n in &mut map.npcs {
            if let Some(a) = self.actors.iter().find(|a| n.local_id != 0 && a.object.local_id == n.local_id) {
                n.at = a.at;
                n.leaving = a.also();
            }
        }
    }
    /// Leaving the map: its people in the world data go back to their own cells, where a neighbouring map draws
    /// them standing (RC-10) and where FireRed brings them back on the way in.
    pub fn send_home(&self, world: &mut World) {
        let Some(map) = world.maps.iter_mut().find(|m| m.id == self.map) else {
            return;
        };
        for n in &mut map.npcs {
            if let Some(a) = self.actors.iter().find(|a| n.local_id != 0 && a.object.local_id == n.local_id) {
                n.at = a.object.at;
                n.leaving = None;
            }
        }
    }
    /// Scripts may move, add and remove these people (MAP SCENES on).
    pub fn scripted(&self) -> bool {
        !self.map.is_empty() && !self.fixture
    }
    /// Whether this person is between two cells of its own movement.
    pub fn stepping(&self, id: u16) -> bool {
        self.actors.iter().any(|a| a.object.local_id == id && a.walk.stepping())
    }
    /// The person spoken to turns to the player (faceplayer), the one in front or across a counter;
    /// for words no script speaks (story scripts off).
    pub fn face_talker(&mut self, game: &Game, counter: bool) {
        let ahead = game.position.offset(game.facing);
        let across = ahead.offset(game.facing);
        // Only a person turns to the player: a ball, a tree, a fossil or a Pokemon placed as an object stands as it is (the people
        // table's kind, BL-3184).
        let person = |a: &Actor| crate::people_models::table().is_person(&a.object.graphics);
        let found = self
            .actors
            .iter()
            .position(|a| a.present && a.at == ahead && person(a))
            .or_else(|| self.actors.iter().position(|a| counter && a.present && a.at == across && person(a)));
        if let Some(i) = found {
            self.actors[i].facing = Cell(-game.facing.0, -game.facing.1);
        }
    }
    /// A tile a person on this map stands on or is walking from or to (BL-2934: roaming Pokemon keep
    /// off them). Hidden objects (triggers, movement 0x4c) and people not present don't count.
    pub fn occupies(&self, c: Cell) -> bool {
        self.actors.iter().any(|a| a.present && a.visible && a.covers(c))
    }
    pub fn templates(&self) -> Vec<Template> {
        self.actors
            .iter()
            // The camera object (SpawnCameraObject) is no map object of any template: it is not kept.
            .filter(|a| a.object.local_id != crate::teleporter_scene::LOCALID_CAMERA)
            .map(|a| Template {
                local_id: a.object.local_id,
                at: a.object.at,
                movement: a.object.movement,
            })
            .collect()
    }
    /// The people on the map as they stand now, for a save.
    pub fn where_they_stand(&self) -> Vec<Standing> {
        self.actors
            .iter()
            .filter(|a| a.present && a.object.local_id != crate::teleporter_scene::LOCALID_CAMERA)
            .map(|a| Standing { local_id: a.object.local_id, at: a.at, facing: a.facing, home: a.home })
            .collect()
    }
    /// Lays a save's people over the map's, where the cell is still one to stand on (`walked`): else they stay at their places.
    pub fn stand(&mut self, saved: &[Standing], walked: impl Fn(Cell) -> bool) {
        for a in &mut self.actors {
            if let Some(s) = saved.iter().find(|s| s.local_id == a.object.local_id).filter(|s| walked(s.at)) {
                (a.at, a.facing, a.home) = (s.at, s.facing, s.home);
            }
        }
    }
    /// How many bows a script's movement has made this person take (0 for nobody).
    pub fn bows_of(&self, id: u16) -> u32 {
        self.actors.iter().find(|a| a.object.local_id == id).map_or(0, |a| a.bows)
    }
    /// A script applies the movement at `pc` to the person `id` (`applymovement`): each bow in its list is counted for them, here and
    /// nowhere else, whether or not the movement itself is carried out (MAP SCENES off leaves it out; the bow is still seen).
    pub fn count_bows(&mut self, data: &Scripts, id: u16, pc: u32) {
        let id = id as u8 as u16;
        let mut bows = 0;
        for at in pc..pc.saturating_add(256) {
            match byte(data, at) {
                Ok(0xfe) | Err(_) => break,
                Ok(BOW_ACTION) => bows += 1,
                Ok(_) => {}
            }
        }
        if let Some(a) = self.actors.iter_mut().find(|a| a.object.local_id == id) {
            a.bows += bows;
        }
    }
    pub fn object(&mut self, id: u16) -> Option<&mut Actor> {
        self.actors.iter_mut().find(|a| a.object.local_id == id)
    }
    pub fn apply(&mut self, id: u16, pc: u32, game: &Game) {
        let id = id as u8 as u16; // Original movement API narrows local IDs to u8.
        self.last_moving = id;
        let at = if id == 0xff {
            Some(game.position)
        } else {
            self.actors
                .iter()
                .find(|a| a.object.local_id == id && a.present)
                .map(|a| a.at)
        };
        if let Some(at) = at {
            let task = Some(Task {
                pc,
                remaining: 0,
                duration: 0,
                from: at,
                to: at,
                native: None,
                cut: false,
                jump: false,
                hop: false,
                locked: false,
                way: Default::default(),
                made: false,
            });
            if id == 0xff {
                if self.player.is_none() {
                    self.player = task;
                }
            } else if let Some(a) = self.object(id) {
                if a.task.is_none() {
                    a.task = task;
                }
            }
        }
    }
    /// The person `id` (255: the player) walks `way`, a step each, at walking pace: what stands in for a script's movement on a laid zone.
    pub fn apply_way(&mut self, id: u16, way: Vec<Cell>, game: &Game) {
        let id = id as u8 as u16;
        self.last_moving = id;
        let steps = way.iter().filter(|d| !is_mark(**d)).count();
        let task = |from: Cell| Task { pc: 0, remaining: 0, duration: 0, from, to: from, native: Some(0), way: way.into(), cut: false, jump: false, hop: false, locked: false, made: true };
        if id == 0xff {
            if self.player.is_none() {
                self.player = Some(task(game.position));
                // One who came out on his own cell (BLUE at the Plateau's door) and this way goes round, the made floor having one
                // way out where FireRed parts them at once: he waits the two steps it takes to leave it.
                if steps > 1 {
                    for a in self.actors.iter_mut().filter(|a| a.present && a.at == game.position) {
                        let at = a.at;
                        if let Some(t) = a.task.as_mut().filter(|t| t.native.is_none() && t.remaining == 0) {
                            (t.from, t.to, t.duration, t.remaining, t.made) = (at, at, 32, 32, true);
                        }
                    }
                }
            }
        } else if let Some(a) = self.actors.iter_mut().find(|a| a.object.local_id == id && a.present && a.task.is_none()) {
            a.task = Some(task(a.at));
        }
    }
    /// Where the person `id` (255: the player) stands, for a walk that begins there.
    pub fn stands(&self, id: u16, game: &Game) -> Option<Cell> {
        match id as u8 {
            0xff => Some(game.position),
            id => self.actors.iter().find(|a| a.object.local_id == u16::from(id) && a.present).map(|a| a.at),
        }
    }
    /// The list just given to `id` takes a step, or none: said with every list, ahead of the next one's way being laid.
    pub fn sets_off(&mut self, id: u16, steps: bool) {
        self.leaving.retain(|&l| l != id);
        if steps {
            self.leaving.push(id);
        }
    }
    /// The cells of the other people who stand still and are seen: whom a scripted walk of `id` goes round on a made room.
    pub fn others_standing(&self, id: u16) -> Vec<Cell> {
        self.actors.iter().filter(|a| a.object.local_id != id && a.present && a.visible && !(a.task.is_some() && self.leaving.contains(&a.object.local_id)) && a.task.as_ref().map_or(true, |t| t.remaining == 0) && a.walk.step.is_none()).map(|a| a.at).collect()
    }
    /// A trainer that has seen the player walks up to it (trainer_see.c TrainerMoveToPlayer): `steps` tiles the way
    /// it faces, at walking pace (16 frames a tile), the look having proved the way free.
    pub fn approach(&mut self, id: u16, steps: u8) {
        if let Some(a) = self.object(id) {
            a.task = Some(Task { pc: 0, remaining: 0, duration: 0, from: a.at, to: a.at, native: Some(steps), way: Default::default(), cut: false, jump: false, hop: false, locked: false, made: false });
        }
    }
    /// The "!" over a person, for trainer_see.c's 60 frames (a trainer that has seen the player).
    pub fn exclaim(&mut self, id: u16) {
        self.mark(id, EMOTE_EXCLAMATION);
    }
    /// A mark over the player for the same 60 frames (a field effect's icon, FLDEFF_SMILEY_FACE_ICON with LOCALID_PLAYER).
    pub fn player_mark(&mut self, kind: u8) {
        self.player_emote = EMOTE_FRAMES;
        self.player_emote_kind = kind;
    }
    /// A mark over a person for the same 60 frames: MOVEMENT_ACTION_EMOTE_EXCLAMATION_MARK, _DOUBLE_EXCL_MARK or _X (the VS SEEKER's
    /// three answers, vs_seeker.c 572-586).
    pub fn mark(&mut self, id: u16, kind: u8) {
        if let Some(a) = self.object(id) {
            a.emote = EMOTE_FRAMES;
            a.emote_kind = kind;
        }
    }
    /// Who waves now: each person whose object has a mark in `ready` (the save's trainerRematches), in his own kind of wave; the rest
    /// do not. (The answer turns him to face down: vs_seeker_scene.rs.)
    pub fn set_waving(&mut self, ready: &[(u16, u8)]) {
        for a in &mut self.actors {
            let waves = ready.iter().any(|(id, _)| *id == a.object.local_id);
            a.waving = waves.then(|| crate::vs_seeker::wave_of(&a.object.graphics));
        }
    }
    /// How far a waving person is lifted and rolled `seconds` into the game's clock (none when he does not wave).
    pub fn wave_pose(&self, id: u16, seconds: f32) -> crate::vs_seeker::Pose {
        self.actors.iter().find(|a| a.object.local_id == id && a.present).and_then(|a| a.waving.map(|w| crate::vs_seeker::pose(w, seconds + f32::from(id) * 0.37))).unwrap_or_default()
    }
    /// Frames the person's "!" still shows (0 when none).
    pub fn emote_of(&self, id: u16) -> u16 {
        self.actors.iter().find(|a| a.object.local_id == id && a.present).map_or(0, |a| a.emote)
    }
    /// A SEAGALLOP that is shown and walking: a script sails it.
    pub fn boat_walking(&self) -> Option<u16> {
        self.actors.iter().find(|a| a.present && a.visible && a.task.is_some() && a.object.graphics.ends_with("SEAGALLOP")).map(|a| a.object.local_id)
    }
    /// The person is walking a script's or the game's walk.
    pub fn moving(&self, id: u16) -> bool {
        self.actors.iter().any(|a| a.object.local_id == id && a.present && a.task.is_some())
    }
    pub fn finished(&mut self, id: u16) -> bool {
        if id != 0 {
            self.last_moving = id as u8 as u16;
        }
        // `waitmovement 0` waits for the last one moved, timed by FireRed's lists: a made way of anyone else still walked holds it too.
        if id == 0 && (self.player.as_ref().is_some_and(|t| t.made) || self.actors.iter().any(|a| a.present && a.task.as_ref().is_some_and(|t| t.made))) {
            return false;
        }
        if self.last_moving == 0xff {
            self.player.is_none()
        } else {
            self.actors
                .iter()
                .find(|a| a.object.local_id == self.last_moving && a.present)
                .is_none_or(|a| a.task.is_none())
        }
    }
    /// Whether a script is walking or turning the player now (`moving` answers for the people only).
    pub fn player_walking(&self) -> bool {
        self.player.is_some()
    }
    pub fn clear_tasks(&mut self) {
        self.player = None;
        for a in &mut self.actors {
            a.task = None;
        }
    }
    /// Who still holds a movement task, for a failure line: the player and each person by local id, with `-` after one taken off the map.
    pub fn task_holders(&self) -> String {
        let mut who: Vec<String> = Vec::new();
        if self.player.is_some() {
            who.push("player".into());
        }
        who.extend(self.actors.iter().filter(|a| a.task.is_some()).map(|a| format!("{}{}", a.object.local_id, if a.present { "" } else { "-" })));
        who.join(",")
    }
    pub fn busy(&self) -> bool {
        self.player.is_some() || self.actors.iter().any(|a| a.task.is_some())
    }
    /// The person as the map's own list holds it (what the field draws and the player talks to).
    fn npc_of(&self, a: &Actor, here: &crate::Map, state: &State) -> Npc {
        Npc {
            at: a.at,
            // A person drawn by a variable has no name of their own: no speaker's tag (as `World::load_keeping`).
            name: if a.object.graphics.starts_with("OBJ_EVENT_GFX_VAR_") { String::new() } else { crate::tag_of(&self.map, a.object.local_id, &a.object.graphics.replace("OBJ_EVENT_GFX_", "").replace('_', " "), &a.object.script) },
            lines: Vec::new(),
            script: a.object.script.clone(),
            // The elevation the person has on its cell now (BUG-77067ad1), not its template's.
            elevation: a.current_elevation(here),
            movement: format!("{}", a.object.movement),
            graphics: counter_dress(here, a.at, own_class_graphics(&self.map, a.object.local_id, {
                let table = crate::people_models::table();
                table.on_map(&self.map, &table.resolve(&a.object.graphics, |v| state.events.var_get(v).ok()))
            })),
            local_id: a.object.local_id,
            leaving: a.also(),
            invisible: !a.visible,
            // Its presence is already the flag rule's answer (filter above).
            flag: String::new(),
        }
    }
    /// The map's people as the field draws them. A picture a script sets through a variable (PM-8, BL-3109) is
    /// the one the variable holds now, looked up in the people table.
    pub fn sync(&self, world: &mut World, state: &State) {
        let Some(map) = world.maps.iter_mut().find(|m| m.id == self.map) else {
            return;
        };
        let here: &crate::Map = map;
        let npcs = self
            .actors
            .iter()
            .filter(|a| a.present)
            .map(|a| self.npc_of(a, here, state))
            .collect();
        map.npcs = npcs;
        // The hidden items by the same rule: there while their flag is clear (field_control_avatar.c 503); underfoot
        // ones are the ITEMFINDER's (504's caller returns before them, 498).
        map.hidden = self.hidden.iter().filter(|h| !h.underfoot && !state.events.flag_get(h.flag)).cloned().collect();
    }
    /// removeobject (RemoveObjectEventByLocalIdAndMap, event_object_movement.c 1520-1528): the object goes and its own
    /// flag is set (`removed`), so it stays gone after the map is loaded again (SO-4; an item ball taken is not back).
    pub fn remove(&mut self, id: u16, state: &mut State) {
        if let Some(a) = self.object(id) {
            a.present = false;
            // The object is gone and its movement with it (RemoveObjectEventByLocalIdAndMap frees it): a walk under way holds nothing after
            // this, so the script's end (`busy`) is not held by a person nobody can see.
            a.task = None;
            a.walk = Default::default();
            removed(&a.object, state);
        }
        // A tree the layer stood beside another shares its hide flag (world_layer.rs `more_trees`): CUT on one takes them all.
        let Some(flag) = self.actors.iter().find(|a| a.object.local_id == id && a.object.graphics == "OBJ_EVENT_GFX_CUT_TREE").map(|a| a.object.flag).filter(|f| *f != 0) else { return };
        for a in self.actors.iter_mut().filter(|a| a.object.flag == flag && a.object.graphics == "OBJ_EVENT_GFX_CUT_TREE") {
            (a.present, a.task, a.walk) = (false, None, Default::default());
        }
    }
    /// The object commands of a script on this map's people (scrcmd.c), as FireRed does each. `removeobject` takes the
    /// person away and sets its flag; `addobject` makes it again from its template (TrySpawnObjectEvent);
    /// `setobjectxy` moves the person on screen; `setobjectxyperm` and `setobjectmovementtype` change only its template
    /// (SetObjEventTemplateCoords, SetObjEventTemplateMovementType: scrcmd.c 1084-1092, 1162-1169), which decides where
    /// and how the person is made the next time it is made (`make_from_templates`, a map's entry, `addobject`);
    /// `copyobjectxytoperm` stores the place the person stands on. `Ok(false)` is a command this does not know.
    pub fn command(&mut self, state: &mut State, command: &str, id: u16, values: &[u16]) -> Result<bool, String> {
        let cell = |v: &[u16]| Cell(v[0] as i16 as i32, v[1] as i16 as i32);
        if command == "removeobject" || command == "removeobjectat" {
            self.remove(id as u8 as u16, state);
            return Ok(true);
        }
        let Some(a) = self.object(id as u8 as u16) else { return Ok(true) };
        match command {
            "addobject" | "addobjectat" => {
                a.present = true;
                a.reset();
            }
            "hideobjectat" => a.visible = false,
            "showobjectat" => a.visible = true,
            "setobjectxy" => {
                a.at = cell(values);
                a.walk = Default::default();
            }
            "setobjectxyperm" => a.object.at = cell(values),
            "copyobjectxytoperm" => a.object.at = a.at,
            "turnobject" => a.facing = direction(values[0] as u8)?,
            "setobjectmovementtype" => a.object.movement = values[0] as u8,
            _ => return Ok(false),
        }
        Ok(true)
    }
    /// FireRed runs a map's OnTransition script before it makes the map's people (overworld.c: RunOnTransitionMapScript,
    /// then InitObjectEventsLocal): what the script set on their templates and their flags decides where they stand,
    /// which way they face and whether they are there. This makes them so, once that script has ended.
    pub fn make_from_templates(&mut self, state: &State) {
        for a in &mut self.actors {
            a.present = a.object.here(state);
            a.visible = a.object.movement != 0x4c;
            a.reset();
        }
    }
    /// A person taken away whose hide flag a script clears comes back at its template (FireRed makes it again when the
    /// camera next moves: TrySpawnObjectEvents). True when one did.
    pub fn spawn_cleared(&mut self, state: &State) -> bool {
        let mut any = false;
        for a in &mut self.actors {
            if !a.present && (a.object.flag != 0 || !a.object.when.is_empty()) && a.object.here(state) {
                a.present = true;
                a.visible = a.object.movement != 0x4c;
                a.reset();
                any = true;
            }
        }
        any
    }
    /// STRENGTH (strength.rs): the boulder standing on `at` walks one cell the way `d` at the slower walk, 32 frames (TryPushBoulder,
    /// StartStrengthAnim): it is on the new cell and still on the old one from the first frame, as every step is. False (nothing changes)
    /// where no boulder stands still.
    pub fn push_boulder(&mut self, at: Cell, d: Cell) -> bool {
        let Some(a) = self.actors.iter_mut().find(|a| a.present && a.at == at && a.task.is_none() && a.walk.step.is_none() && crate::mew_truck::is_pushable_script(&a.object.script)) else {
            return false;
        };
        let frames = u16::from(crate::strength::push_frames(&a.object.script));
        let to = at.offset(d);
        a.at = to;
        a.walk.step = Some(Stride { from: at, to, remaining: frames, duration: frames });
        true
    }
    /// A thing of this script that was pushed and has come to rest off the cell of its template is taken off the map (the game's own people of
    /// that script stand again on their own cells when the flag they are tied to says so: mew_truck.rs). True when one was.
    pub fn take_pushed(&mut self, script: &str) -> bool {
        let mut any = false;
        for a in &mut self.actors {
            if a.present && a.object.script == script && a.task.is_none() && a.walk.step.is_none() && a.at != a.object.at {
                a.present = false;
                any = true;
            }
        }
        any
    }
    /// HandleBoulderFallThroughHole (field_control_avatar.c 1066-1074): a boulder that has come to rest on a hole (MB_FALL_WARP) falls
    /// through. The object is removed as `removeobject` removes one (RemoveObjectEventByLocalIdAndMap, event_object_movement.c 1525: its
    /// own flag is set, `removed`), so the field's remaking of people whose flag is clear (`spawn_cleared`) and the room's next making leave
    /// it gone until a script clears the flag (Route 20's OnTransition resets the Seafoam boulders); and the flag its template names in
    /// its trainer-type field (GetBoulderRevealFlagByLocalIdAndMap) is cleared, which shows the boulder of the room below. It sinks into
    /// its hole first (`advance_falls`: the game's own drawing of it). The reveal flags cleared, one for each boulder that fell.
    pub fn boulders_through_holes(&mut self, world: &World, state: &mut State) -> Vec<u16> {
        let Some(m) = world.maps.iter().find(|m| m.id == self.map) else { return Vec::new() };
        let mut reveal = Vec::new();
        for a in &mut self.actors {
            if a.present && a.fall.is_none() && a.task.is_none() && a.walk.step.is_none() && a.object.script == "EventScript_StrengthBoulder" && m.behavior(a.at) == crate::MB_FALL_WARP {
                a.fall = Some(0);
                removed(&a.object, state);
                if a.object.trainer_type != 0 {
                    state.events.flag_clear(u16::from(a.object.trainer_type));
                    reveal.push(u16::from(a.object.trainer_type));
                }
            }
        }
        reveal
    }
    /// HandleBoulderActivateVictoryRoadSwitch (field_control_avatar.c 1076-1092): a boulder that has come to rest on a floor switch
    /// (MB_STRENGTH_BUTTON) runs the coord event of its cell. Returns the scripts to run, one for each boulder that has just pressed a
    /// switch; a boulder presses once, and again when it has left and come back. `can_run` is false while another script holds the field:
    /// nothing is pressed then and the boulder is looked at again on the next frame.
    pub fn boulder_buttons(&mut self, world: &World, coords: &[Coord], can_run: bool) -> Vec<String> {
        let Some(m) = world.maps.iter().find(|m| m.id == self.map) else { return Vec::new() };
        let mut scripts = Vec::new();
        for a in &mut self.actors {
            if !a.present || a.fall.is_some() || a.task.is_some() || a.walk.step.is_some() || a.object.script != "EventScript_StrengthBoulder" {
                continue;
            }
            if m.behavior(a.at) != crate::MB_STRENGTH_BUTTON {
                a.pressed = false;
            } else if !a.pressed && can_run {
                for c in coords.iter().filter(|c| c.at == a.at) {
                    scripts.push(c.script.clone());
                    a.pressed = true;
                }
            }
        }
        scripts
    }
    /// A frame of the boulders sinking into their holes (the game's own: FireRed's boulder only vanishes, HandleBoulderFallThroughHole);
    /// one that has sunk for `BOULDER_FALL_FRAMES` is gone from the room, and from `world`'s people, which are the player's collision:
    /// with no script running nothing else makes them again, so the hole stayed shut to him (BUG-5e1a7b6d).
    pub fn advance_falls(&mut self, world: &mut World) {
        for a in &mut self.actors {
            if let Some(f) = a.fall {
                if f + 1 >= BOULDER_FALL_FRAMES {
                    a.present = false;
                    a.fall = None;
                    if let Some(map) = world.maps.iter_mut().find(|m| m.id == self.map) {
                        map.npcs.retain(|n| n.local_id == 0 || n.local_id != a.object.local_id);
                    }
                } else {
                    a.fall = Some(f + 1);
                }
            }
        }
    }
    /// How far the boulder is into its fall, 0 to 1 (None when it is not sinking).
    pub fn fall_progress(&self, id: u16) -> Option<f32> {
        let a = self.actors.iter().find(|a| a.object.local_id == id && a.present)?;
        a.fall.map(|f| f32::from(f) / f32::from(BOULDER_FALL_FRAMES))
    }
    /// How many frames of its cut (MOVEMENT_ACTION_CUT_TREE) the object has played, None when it is not being cut.
    pub fn cut_frames(&self, id: u16) -> Option<u16> {
        let a = self.actors.iter().find(|a| a.object.local_id == id && a.present)?;
        let t = a.task.as_ref().filter(|t| t.cut && t.remaining > 0)?;
        Some(t.duration - t.remaining)
    }
    /// An object made by a special, not by the map's table (the camera object): it stands, invisible, until it is removed.
    pub(crate) fn push_actor(&mut self, object: Object, present: bool, visible: bool) {
        self.actors.push(Actor::new(object, present, visible));
    }
    /// Where an object is on screen, drawn or not (the camera object is never drawn).
    pub(crate) fn displayed_even_hidden(&self, id: u16) -> Option<[f32; 2]> {
        self.actors.iter().find(|a| a.object.local_id == id && a.present).map(|a| match &a.walk.step {
            Some(s) if a.task.is_none() => between(s.from, s.to, s.remaining, s.duration),
            _ => display(a.at, a.task.as_ref()),
        })
    }
    pub fn displayed(&self, id: u16) -> Option<([f32; 2], Cell)> {
        self.actors
            .iter()
            .find(|a| a.object.local_id == id && a.present && a.visible)
            .map(|a| match &a.walk.step {
                Some(s) if a.task.is_none() => (between(s.from, s.to, s.remaining, s.duration), a.facing),
                _ => (display(a.at, a.task.as_ref()), a.facing),
            })
    }
    /// Everyone the field shows now: present (their hide flag is not set) and not invisible.
    pub fn shown(&self) -> impl Iterator<Item = &Actor> {
        self.actors.iter().filter(|a| a.present && a.visible)
    }
    /// Whether the person stands: present, no step under way and no movement left to play (a waiting wanderer stands).
    pub fn standing(&self, id: u16) -> bool {
        self.actors.iter().any(|a| a.object.local_id == id && a.present && a.task.as_ref().map_or(true, |t| t.remaining == 0) && a.walk.step.is_none())
    }
    /// Where a person is DRAWN (C35): `displayed`, eased a little away from a standing person it would overlap (people_spacing.rs).
    /// Only the models and the marks above them ask for this; collision, talk and scripts use the cells as FireRed has them.
    pub fn displayed_apart(&self, id: u16) -> Option<([f32; 2], Cell)> {
        let (at, mut facing) = self.displayed(id)?;
        let table = crate::people_models::table();
        // A thing keeps the side it was laid with: FireRed turns a rock or a tree (LOOK_AROUND) unseen, its one picture being the same
        // from every side; a model turned with it shows the turn.
        if let Some(a) = self.actors.iter().find(|a| a.object.local_id == id && table.keeps_side(&a.object.graphics)) {
            facing = crate::actors::facing(a.object.movement);
        }
        // Only people are bodies a cell wide: a thing (a ball, a tree) stands where it is put and pushes nobody (BUG-f3d4a4ba).
        let standing = |a: &Actor| table.is_person(&a.object.graphics) && a.present && a.visible && a.task.as_ref().map_or(true, |t| t.remaining == 0)
            && a.walk.step.is_none();
        if !self.actors.iter().any(|a| a.object.local_id == id && standing(a)) {
            return Some((at, facing));
        }
        let people: Vec<(u16, [f32; 2])> = self
            .actors
            .iter()
            .filter(|a| standing(a))
            .map(|a| (a.object.local_id, [a.at.0 as f32, a.at.1 as f32]))
            .collect();
        Some((crate::people_spacing::eased_apart(&people).get(&id).copied().unwrap_or(at), facing))
    }
    /// The pace (tiles a second) of the step this person is taking, from its own step's length and ticks (FireRed's
    /// movement: 16 ticks a tile walking, 32 slowly, 8 and 4 quickly, a far jump two tiles in 32), None when it takes no
    /// step between two cells (it stands, or walks in place).
    pub fn pace(&self, id: u16) -> Option<f32> {
        let a = self.actors.iter().find(|a| a.object.local_id == id && a.present && a.visible)?;
        match (&a.walk.step, &a.task) {
            (Some(s), None) => step_pace(s.from, s.to, s.duration),
            (_, Some(t)) if t.remaining > 0 => step_pace(t.from, t.to, t.duration),
            _ => None,
        }
    }
    /// The same for the player while a script walks him.
    pub fn player_pace(&self) -> Option<f32> {
        self.player.as_ref().filter(|t| t.remaining > 0).and_then(|t| step_pace(t.from, t.to, t.duration))
    }
    /// How high the script's own movement lifts the player now (a jump over a ledge, a hop in place), 0 on the ground.
    pub fn player_rise(&self) -> f32 {
        self.player.as_ref().filter(|t| t.duration > 0 && t.remaining > 0).map_or(0., |t| {
            if t.hop { hop_lift(t.duration - t.remaining) } else { crate::jump_rise(t.jump, 1. - f32::from(t.remaining) / f32::from(t.duration)) }
        })
    }
    /// How high a person's hop in place (MOVEMENT_ACTION_JUMP_IN_PLACE_*) lifts them now, in tiles; 0 when they are not hopping.
    pub fn hop_of(&self, id: u16) -> f32 {
        self.actors
            .iter()
            .find(|a| a.object.local_id == id && a.present)
            .and_then(|a| a.task.as_ref())
            .filter(|t| t.hop && t.remaining > 0)
            .map_or(0., |t| hop_lift(t.duration - t.remaining))
    }
    pub fn player_display(&self, game: &Game) -> Option<[f32; 2]> {
        self.player
            .as_ref()
            .map(|t| display(game.position, Some(t)))
    }
    /// Each person keeps the elevation it has now (`Actor::current_elevation`), so that one stepping onto a cell of 15 keeps the elevation it
    /// came with, as FireRed's currentElevation does.
    pub fn follow_ground(&mut self, world: &World) {
        let Some(m) = world.maps.iter().find(|m| m.id == self.map) else {
            return;
        };
        for a in &mut self.actors {
            a.elevation = a.current_elevation(m);
        }
    }
    pub fn tick(&mut self, data: &Scripts, game: &mut Game, around: &Around) -> Result<(), String> {
        self.follow_ground(around.world);
        self.walk(game, around);
        self.player_emote = self.player_emote.saturating_sub(1);
        if let Some(task) = &mut self.player {
            if emote_starts(task, data)? {
                self.player_emote = EMOTE_FRAMES;
                self.player_emote_kind = EMOTE_EXCLAMATION;
            }
            let facing = game.facing;
            let position = game.position;
            if step(
                task,
                data,
                &mut game.position,
                &mut game.facing,
                facing,
                position,
            )? {
                self.player = None;
            }
        }
        let player_walks = self.player.is_some();
        for a in &mut self.actors {
            a.emote = a.emote.saturating_sub(1);
            if let Some(t) = &mut a.task {
                if emote_starts(t, data)? {
                    a.emote = EMOTE_FRAMES;
                    a.emote_kind = EMOTE_EXCLAMATION;
                    continue;
                }
                if t.remaining == 0 {
                    let next = byte(data, t.pc)?;
                    if next == 0x60 {
                        a.visible = false;
                    } else if next == 0x61 {
                        a.visible = true;
                    }
                }
                match t.way.front().filter(|_| t.remaining == 0) {
                    Some(&HIDE) => a.visible = false,
                    Some(&SHOW) => a.visible = true,
                    _ => {}
                }
                if !player_walks {
                    stop_before_him(t, a.at, game.position);
                }
                if step(t, data, &mut a.at, &mut a.facing, a.original, game.position)? {
                    a.task = None;
                }
            }
        }
        Ok(())
    }
    /// One frame of everyone's own movement type (PA-5). A person a script is moving waits.
    fn walk(&mut self, game: &Game, around: &Around) {
        let body = game.body_pos();
        let player: Vec<Cell> = std::iter::once(game.position).chain(game.motion.iter().flat_map(|m| [m.from, m.to])).collect();
        for i in 0..self.actors.len() {
            let a = &self.actors[i];
            if !a.present || a.task.is_some() {
                continue;
            }
            // A pushed boulder's step always runs to its end: the lock does not hold a boulder half-moved (its "leaving" cell
            // would stay, and no later push would ever begin: Victory Road 3F's switch boulder).
            let pushed = a.walk.stepping() && crate::mew_truck::is_pushable_script(&a.object.script);
            if around.frozen && !pushed && !(a.object.local_id == around.selected && a.walk.stepping()) {
                continue;
            }
            let (mut walk, mut at, mut face) = (a.walk.clone(), a.at, a.facing);
            let (home, object, others) = (a.home, &a.object, &self.actors);
            let elevation = around.world.maps.iter().find(|m| m.id == self.map).map_or(a.elevation, |m| a.current_elevation(m));
            let wild = &self.wild;
            let taken = |c: Cell| player.contains(&c) || wild.contains(&c) || crate::free::body_claims(body, c) || others.iter().enumerate().any(|(j, b)| j != i && b.present && b.covers(c));
            let look = |at: Cell, d: Cell| meets(around.world, &self.map, object, elevation, home, at, d, &taken);
            let mut rng = self.rng;
            let mut rand = || {
                rng ^= rng << 13;
                rng ^= rng >> 17;
                rng ^= rng << 5;
                (rng >> 16) as u16
            };
            advance(kind(object.movement), &mut walk, &mut at, &mut face, home, &mut rand, &look);
            self.rng = rng;
            let a = &mut self.actors[i];
            (a.walk, a.at, a.facing) = (walk, at, face);
        }
    }
}
/// The kinds of mark over a head: "!", "!!" and "X".
pub const EMOTE_EXCLAMATION: u8 = 0;
pub const EMOTE_DOUBLE_EXCLAMATION: u8 = 1;
pub const EMOTE_X: u8 = 2;
/// The smiley face (FLDEFF_SMILEY_FACE_ICON, trainer_see.c: the Game Corner's slot machines show it over RED before they play).
pub const EMOTE_SMILEY: u8 = 3;
/// How long an emote shows: trainer_see.c's 4 + 4 + 52-frame animation.
const EMOTE_FRAMES: u16 = 60;

/// Whether FireRed's movement list at `pc` leaves its walker unseen: the last of its set_invisible (0x60) and set_visible
/// (0x61) is the first.
pub fn ends_hidden(bytes: &[u8], pc: u32) -> bool {
    bytes.get(pc as usize..).unwrap_or(&[]).iter().take_while(|&&a| a != 0xfe).filter(|&&a| a == 0x60 || a == 0x61).last() == Some(&0x60)
}

/// The task's next action is an emote (MOVEMENT_ACTION_EMOTE_EXCLAMATION_MARK 0x62, _QUESTION_MARK 0x63): the source
/// starts the effect and completes the held action at once, whoever the task moves (a person or the player). True
/// when it did; the task has moved past it.
fn emote_starts(t: &mut Task, data: &Scripts) -> Result<bool, String> {
    if t.remaining == 0 && matches!(byte(data, t.pc)?, 0x62 | 0x63) {
        t.pc += 1;
        return Ok(true);
    }
    Ok(false)
}

fn seed(map: &str) -> u32 {
    map.bytes().fold(0x9e37_79b9u32, |h, b| h.rotate_left(5) ^ u32::from(b)).max(1)
}
/// Not a step of a way: the walker is hidden, or shown again, where the way has it (FireRed's set_invisible and set_visible).
pub const HIDE: Cell = Cell(i32::MIN, 0);
pub const SHOW: Cell = Cell(i32::MIN, 1);
/// The list's last turn (a face or a walk in place) after its last step, kept at the way's end: `turned(action)`.
pub const fn turned(action: u8) -> Cell {
    Cell(i32::MIN, 2 + action as i32)
}

/// Not a step: a frame of a delay, of hiding or showing, or a turn.
fn is_mark(d: Cell) -> bool {
    d == Cell(0, 0) || d.0 == i32::MIN
}

/// Turns one who stands at `at` by the list's action: face and walk in place (down, up, left, right), face or face away from the
/// player, face the way he first faced.
fn turn(action: u8, face: &mut Cell, at: Cell, original: Cell, player: Cell) {
    match action {
        0x00..=0x07 => *face = direction(action % 4 + 1).unwrap_or(*face),
        0x21..=0x30 => *face = direction((action - 0x21) % 4 + 1).unwrap_or(*face),
        0x4a | 0x4b => {
            let (dx, dy) = (player.0 - at.0, player.1 - at.1);
            *face = if dx.abs() > dy.abs() { Cell(dx.signum(), 0) } else { Cell(0, if dy == 0 { 1 } else { dy.signum() }) };
            if action == 0x4b {
                *face = Cell(-face.0, -face.1);
            }
        }
        0x5a => *face = original,
        _ => {}
    }
}

/// Whether the movement list at `pc` takes a step: a walk, run, slide or jump to another cell (never a face, a delay, an emote or a
/// walk or jump in place).
pub fn takes_a_step(bytes: &[u8], pc: u32) -> bool {
    bytes.get(pc as usize..).unwrap_or(&[]).iter().take_while(|&&a| a != 0xfe).any(|a| matches!(a, 0x08..=0x17 | 0x1d..=0x20 | 0x35..=0x40 | 0x9b..=0x9e))
}

/// A zone's way with the delays of FireRed's own movement list (`bytes` from `pc`) kept in it: each of the list's delay actions
/// (MOVEMENT_ACTION_DELAY_1 to _16) holds the walker after as many of the way's cells as the list had stepped before it, one
/// entry of no direction a frame. Those who walk out one behind the other, as FireRed's delays set them, do not meet. Its
/// set_invisible and set_visible are kept the same way (`HIDE`, `SHOW`: cinnabar_center-1, BILL gone at the door), and what
/// stands after the list's last step stays after the way's last.

pub fn keep_delays(way: Vec<Cell>, bytes: &[u8], pc: u32) -> Vec<Cell> {
    let (mut held, mut stepped): (Vec<(usize, Cell, usize)>, usize) = (Vec::new(), 0);
    let mut last_turn = None;
    for &action in bytes.get(pc as usize..).unwrap_or(&[]).iter().take_while(|&&a| a != 0xfe) {
        match action {
            0x18..=0x1c => held.push((stepped, Cell(0, 0), 1 << (action - 0x18))),
            0x60 => held.push((stepped, HIDE, 1)),
            0x61 => held.push((stepped, SHOW, 1)),
            // (a far jump is two cells of the way)
            0x14..=0x17 => (stepped, last_turn) = (stepped + 2, None),
            0x08..=0x13 | 0x1d..=0x20 | 0x35..=0x40 | 0x9b..=0x9e => (stepped, last_turn) = (stepped + 1, None),
            0x00..=0x07 | 0x21..=0x30 | 0x4a | 0x4b | 0x5a => last_turn = Some(action),
            _ => {}
        }
    }
    let mut out = Vec::with_capacity(way.len());
    let mut held = held.into_iter().peekable();
    for (taken, cell) in way.into_iter().enumerate() {
        while let Some((_, what, frames)) = held.next_if(|h| h.0 <= taken && h.0 < stepped) {
            out.extend(std::iter::repeat_n(what, frames));
        }
        out.push(cell);
    }
    for (_, what, frames) in held {
        out.extend(std::iter::repeat_n(what, frames));
    }
    out.extend(last_turn.map(turned));
    out
}

/// The way the list leaves its walker looking: its last step or turn. None where it has neither, or turns him by the player's place.
pub fn list_faces(bytes: &[u8], pc: u32) -> Option<Cell> {
    let mut faces = None;
    for &a in bytes.get(pc as usize..).unwrap_or(&[]).iter().take_while(|&&a| a != 0xfe) {
        let code = match a {
            0x00..=0x07 => a % 4,
            0x08..=0x13 => (a - 0x08) % 4,
            0x14..=0x17 => a - 0x14,
            0x1d..=0x20 => a - 0x1d,
            0x21..=0x30 => (a - 0x21) % 4,
            0x35..=0x40 => (a - 0x35) % 4,
            0x9b..=0x9e => a - 0x9b,
            0x4a | 0x4b | 0x5a => {
                faces = None;
                continue;
            }
            _ => continue,
        };
        faces = direction(code + 1).ok();
    }
    faces
}

/// Where a made way from `from` ends: its steps, without its delays, turns and marks.
pub fn way_end(from: Cell, way: &[Cell]) -> Cell {
    way.iter().filter(|d| !is_mark(**d)).fold(from, |at, d| at.offset(*d))
}

/// One who comes to the player ends right beside him: the face action that turns him to the player and, where that is not the way
/// FireRed's list leaves him looking (`faces`: he ends on another side of him than there), the way the player turns to him.
pub fn meet(end: Cell, him: Cell, faces: Option<Cell>) -> Option<(u8, Option<Cell>)> {
    let toward = Cell(him.0 - end.0, him.1 - end.1);
    let faces = faces?;
    let action = (0..4).find(|&code| direction(code + 1).ok() == Some(toward))?;
    Some((action, (faces != toward).then(|| Cell(-toward.0, -toward.1))))
}

fn step_pace(from: Cell, to: Cell, duration: u16) -> Option<f32> {
    let tiles = ((to.0 - from.0) as f32).hypot((to.1 - from.1) as f32);
    (tiles > 0. && duration > 0).then(|| crate::gait::step_pace(tiles, duration))
}
fn between(from: Cell, to: Cell, remaining: u16, duration: u16) -> [f32; 2] {
    let p = 1. - f32::from(remaining) / f32::from(duration.max(1));
    [from.0 as f32 + (to.0 - from.0) as f32 * p, from.1 as f32 + (to.1 - from.1) as f32 * p]
}
fn display(at: Cell, task: Option<&Task>) -> [f32; 2] {
    if let Some(t) = task.filter(|t| t.duration > 0 && t.remaining > 0) {
        let p = 1. - f32::from(t.remaining) / f32::from(t.duration);
        [
            t.from.0 as f32 + (t.to.0 - t.from.0) as f32 * p,
            t.from.1 as f32 + (t.to.1 - t.from.1) as f32 * p,
        ]
    } else {
        [at.0 as f32, at.1 as f32]
    }
}
/// A way laid on a made room whose next step is onto the standing player ends there, keeping its hiding and showing (the story proof
/// of 12-25: Mt. Moon's fossils, Cinnabar's quiz, Icefall's back). Not while he walks too: an escort walks into the cell he leaves.
fn stop_before_him(t: &mut Task, at: Cell, him: Cell) {
    if t.remaining == 0 && t.way.front().is_some_and(|&d| !is_mark(d) && at.offset(d) == him) {
        t.way.retain(|d| is_mark(*d));
    }
}

fn step(
    t: &mut Task,
    data: &Scripts,
    at: &mut Cell,
    face: &mut Cell,
    original: Cell,
    player: Cell,
) -> Result<bool, String> {
    if t.remaining > 0 {
        t.remaining -= 1;
        if t.remaining == 0 {
            *at = t.to;
        }
        return Ok(false);
    }
    // The game's own walk (a trainer walking up): a step at walking pace (MOVEMENT_ACTION_WALK_NORMAL's 16 frames)
    // while steps are left, then done.
    if let Some(n) = t.native {
        if let Some(&mark) = t.way.front().filter(|d| is_mark(**d)) {
            // A frame of a delay the list holds, of its hiding or showing, or its last turn: he stands where he is.
            t.way.pop_front();
            if mark.0 == i32::MIN && mark.1 >= 2 {
                turn((mark.1 - 2) as u8, face, *at, original, player);
            }
            (t.from, t.to, t.duration, t.jump, t.hop) = (*at, *at, 0, false, false);
            return Ok(false);
        }
        if let Some(d) = t.way.pop_front() {
            *face = d;
        } else if n == 0 {
            return Ok(true);
        } else {
            t.native = Some(n - 1);
        }
        t.jump = false;
        t.hop = false;
        t.from = *at;
        t.to = at.offset(*face);
        // The frame that starts the step is its first: 16 frames a tile, as WALK_NORMAL's.
        t.duration = 16;
        t.remaining = 15;
        return Ok(false);
    }
    let action = byte(data, t.pc)?;
    t.pc += 1;
    if action == 0xfe {
        return Ok(true);
    }
    t.from = *at;
    t.to = *at;
    let (dir, frames, walk) = match action {
        0x00..=0x07 => (Some(action % 4), 1, false),
        0x08..=0x0b => (Some(action - 0x08), 31, true),
        0x0c..=0x0f => (Some(action - 0x0c), 23, true),
        0x9b..=0x9e => (Some(action - 0x9b), 160, true),
        0x10..=0x13 => (Some(action - 0x10), 16, true),
        // MOVEMENT_ACTION_JUMP_2_DOWN/UP/LEFT/RIGHT (event_object_movement.c 5816-5880: InitJumpRegular with
        // JUMP_DISTANCE_FAR): two cells in DoJumpSpriteMovement's 32 frames (one pixel a frame), below.
        0x14..=0x17 => (Some(action - 0x14), 32, true),
        // MOVEMENT_ACTION_JUMP_IN_PLACE_DOWN/UP/LEFT/RIGHT (event_object_movement.c 6878-6944: InitJumpRegular with JUMP_DISTANCE_IN_PLACE,
        // JUMP_TYPE_HIGH): turned that way, lifted, and back on the same cell after DoJumpSpriteMovement's 16 frames (9089-9120).
        0x52..=0x55 => (Some(action - 0x52), 16, false),
        0x18..=0x1c => (None, 1 << (action - 0x18), false),
        0x1d..=0x20 => (Some(action - 0x1d), 8, true),
        0x21..=0x24 => (Some(action - 0x21), 32, false),
        0x25..=0x28 => (Some(action - 0x25), 16, false),
        0x29..=0x2c => (Some(action - 0x29), 8, false),
        0x2d..=0x30 => (Some(action - 0x2d), 4, false),
        0x35..=0x38 => (Some(action - 0x35), 4, true),
        // MOVEMENT_ACTION_PLAYER_RUN_DOWN/UP/LEFT/RIGHT (event_object_movement.c 6449): StartRunningAnim's MOVE_SPEED_FAST_1, the pace of
        // walk_fast, in the order down, up, left, right.
        0x3d..=0x40 => (Some(action - 0x3d), 8, true),
        // MOVEMENT_ACTION_LOCK_FACING_DIRECTION and _UNLOCK_ (event_object_movement.c 6796-6808): the flag a walk reads to keep the facing.
        0x4c | 0x4d => {
            t.locked = action == 0x4c;
            (None, 1, false)
        }
        // MOVEMENT_ACTION_SLIDE_DOWN/UP/LEFT/RIGHT (event_object_movement.c 6385: InitMovementNormal at MOVE_SPEED_FASTEST, the object
        // turned the way it slides): the thief that falls into the Sapphire Room. Four frames a tile, as WALK_FASTER's.
        0x39..=0x3c => (Some(action - 0x39), 4, true),
        0x4a | 0x4b => {
            let dx = player.0 - at.0;
            let dy = player.1 - at.1;
            *face = if dx.abs() > dy.abs() {
                Cell(dx.signum(), 0)
            } else {
                Cell(0, if dy == 0 { 1 } else { dy.signum() })
            };
            if action == 0x4b {
                *face = Cell(-face.0, -face.1);
            }
            (None, 1, false)
        }
        // MOVEMENT_ACTION_LOCK_FACING_DIRECTION and _UNLOCK_ (event_object_movement.c): one frame that sets or clears the lock on his
        // facing, which the walks here never turn.
        0x4c | 0x4d => (None, 1, false),
        0x5a => {
            *face = original;
            (None, 1, false)
        }
        // MOVEMENT_ACTION_CUT_TREE (event_object_movement.c 7163-7189): ANIM_REMOVE_OBSTACLE's four frames of 6, then 32 frames in
        // which the object blinks, and it is invisible. MOVEMENT_ACTION_ROCK_SMASH_BREAK (7135-7160) is the same: four frames of the
        // animation and 32 of blinking.
        0x68 | 0x69 => {
            t.cut = true;
            (None, CUT_TREE_FRAMES, false)
        }
        // BOW_ACTION: MovementAction_NurseJoyBowDown starts the sprite's sAnim_NurseBow and waits for it (WaitSpriteAnim): 8 + 32 + 8
        // frames. (The coverage test reads this table by its numbers.)
        0x5b => (Some(0), BOW_FRAMES, false),
        // DISABLE_ANIMATION / RESTORE_ANIMATION (event_object_movement.c 7040-7052) stop and start the sprite's walking frames: the thief
        // of the Sapphire Room falls without them. The frames are the sprite's, so they take no time here.
        0x5e | 0x5f | 0x60 | 0x61 | 0x67 => (None, 1, false),
        _ => return Err(format!("Unported original movement action {action:#x}")),
    };
    if let Some(d) = dir {
        // A walk with the facing locked goes the way it says and keeps the way the person faces (the step is `d`'s, not `face`'s).
        let way = direction(d + 1)?;
        if !(t.locked && walk) {
            *face = way;
        }
        if walk {
            t.to = at.offset(way);
            if (0x14..=0x17).contains(&action) {
                t.to = t.to.offset(way);
            }
        }
    }
    if !matches!(action, 0x68 | 0x69) {
        t.cut = false;
    }
    t.jump = (0x14..=0x17).contains(&action);
    t.hop = (0x52..=0x55).contains(&action);
    t.duration = frames;
    t.remaining = frames;
    Ok(false)
}

/// The tree's cut: the animation (4 frames of 6) and the 32 frames of blinking after it.
pub const CUT_TREE_ANIMATION: u16 = 24;
pub const CUT_TREE_FRAMES: u16 = CUT_TREE_ANIMATION + 32;
/// Frames a boulder takes to sink into a hole (about half a second at FireRed's 60 a second).
pub const BOULDER_FALL_FRAMES: u16 = 30;

/// Bounded native startup integration, not original-C parity verification.
pub fn check(world: &World) -> Result<(), String> {
    let data = Data::source();
    let scripts = Scripts::source();
    let core = crate::core::Data::source();
    if data.revision != scripts.revision || data.revision != core.revision {
        return Err("Actor revision mismatch".into());
    }
    let mut state = State::new(&core, 42, 1234);
    let mut reset = crate::field::Vm::start(&scripts, "EventScript_ResetAllMapFlags")?;
    if reset.run(&scripts, &core, &mut state, 1024)? != crate::field::Step::End {
        return Err("Map reset failed".into());
    }
    let mut actors = Actors::default();
    actors.load(&data, "pallet", &state, &[])?;
    if actors
        .actors
        .iter()
        .any(|a| a.object.local_id == 3 && a.present)
    {
        return Err("Original hidden actor flag failed".into());
    }
    if data.table(&scripts, "pallet", 3, &state)?.is_none() {
        return Err("Map transition table missing".into());
    }
    let mut game = Game::new(world, "pallet");
    let start = actors.actors[0].at;
    actors.apply(
        1,
        scripts.label("PalletTown_Movement_SignLadyMoveOutOfWayRight")?,
        &game,
    );
    // Original scheduler refuses a replacement while this object is still moving.
    actors.apply(
        1,
        scripts.label("PalletTown_Movement_SignLadyMoveOutOfWayLeft")?,
        &game,
    );
    actors.apply(
        0xff,
        scripts.label("Common_Movement_WalkInPlaceFasterLeft")?,
        &game,
    );
    let mut parallel = false;
    let around = Around { world, frozen: true, selected: 0 };
    for _ in 0..80 {
        actors.tick(&scripts, &mut game, &around)?;
        if actors.finished(0) && actors.busy() {
            parallel = true;
        }
    }
    if !parallel
        || actors.busy()
        || actors.actors[0].at != start.offset(crate::EAST)
        || game.facing != crate::WEST
    {
        return Err("Original movement queue/parallel wait integration failed".into());
    }
    let saved = actors.templates();
    let mut restored = Actors::default();
    restored.load(&data, "pallet", &state, &saved)?;
    if restored.templates() != saved {
        return Err("Actor template restore failed".into());
    }
    Ok(())
}

/// sJumpY_High (event_object_movement.c 9051-9054): JUMP_TYPE_HIGH's lift in pixels (y2, up is negative), one entry a frame of
/// DoJumpSpriteMovement's 16 for a hop in place (JUMP_DISTANCE_IN_PLACE: no shift, 9089-9120).
pub const JUMP_Y_HIGH: [i8; 16] = [-4, -6, -8, -10, -11, -12, -12, -12, -11, -10, -9, -8, -6, -4, 0, 0];

/// The lift of a hop in place `frame` frames into it (DoJumpSpriteMovement: y2 = sJumpY_High[sTimer], then sTimer++), in tiles: a tile is
/// 16 pixels. The hop lasts the table's 16 frames (a task's `duration`), and the callers ask only while it runs, so `frame` is 0 to 15; any
/// other frame is a fault and panics on the index.
pub fn hop_lift(frame: u16) -> f32 {
    -f32::from(JUMP_Y_HIGH[usize::from(frame)]) / 16.
}

#[cfg(test)]
mod tests {
    /// BUG-5e1a7c7e: rocks, boulders and CUT trees turned on the spot like people. Every thing FireRed places, on every map, is drawn by
    /// the side it was laid with, whichever way it is turned; a person and the boat show their turn.
    #[test]
    fn a_thing_is_drawn_by_the_side_it_was_laid_with() {
        use super::{Actor, Actors, Data, Object, facing};
        let table = crate::people_models::table();
        let mut held = std::collections::BTreeSet::new();
        let shows = |object: &Object, way| {
            let mut actors = Actors::default();
            actors.actors = vec![Actor::new(object.clone(), true, true)];
            actors.actors[0].facing = way;
            actors.displayed_apart(object.local_id).expect("shown").1
        };
        for map in Data::source().maps.values() {
            for object in &map.objects {
                let kind = table.kind(&object.graphics);
                for way in super::STANDARD {
                    if ["ITEM_BALL", "CUT_TREE", "PUSHABLE_BOULDER", "ROCK_SMASH_ROCK", "CLIPBOARD", "POKEDEX", "FOSSIL", "OLD_AMBER"].contains(&kind) {
                        assert_eq!(shows(object, way), facing(object.movement), "{} turned {way:?}", object.graphics);
                        held.insert(kind.to_string());
                    } else if kind == "SEAGALLOP" || table.is_person(&object.graphics) {
                        assert_eq!(shows(object, way), way, "{} turned {way:?}", object.graphics);
                        held.insert(if kind == "SEAGALLOP" { kind.to_string() } else { "a person".to_string() });
                    }
                }
            }
        }
        for kind in ["ITEM_BALL", "CUT_TREE", "PUSHABLE_BOULDER", "ROCK_SMASH_ROCK", "SEAGALLOP", "a person"] {
            assert!(held.contains(kind), "{kind} is on a map");
        }
    }

    /// BUG (Cinnabar, 12-26): FireRed does not call its ferry inanimate, so the boat was set on a walked cell and sailed over the lawn.
    #[test]
    fn a_boat_is_set_where_the_map_lays_it_and_a_person_on_a_walked_cell() {
        for thing in ["OBJ_EVENT_GFX_SEAGALLOP", "OBJ_EVENT_GFX_SS_ANNE", "OBJ_EVENT_GFX_ITEM_BALL"] {
            assert!(!super::Data::is_walker(thing), "{thing}");
        }
        assert!(super::Data::is_walker("OBJ_EVENT_GFX_BILL"));
    }

    /// Of FireRed's WORKER_M, the ones who serve across a counter are drawn as the Mart's clerk and every other one stays the engineer.
    // FireRed's list comes to RED from the north and ends walking in place east: BLUE west of him, looking at him. A made row whose
    // side is shut puts BLUE north of RED; both turn to each other.
    #[test]
    fn one_who_comes_to_red_on_another_side_than_firered_s_turns_to_him_and_he_to_them() {
        let list = [0x08, 0x08, 0x30, 0xfe];
        let east = list_faces(&list, 0);
        assert_eq!(east, Some(Cell(1, 0)));
        assert_eq!(list_faces(&[0x08, 0x0b, 0x19, 0xfe], 0), Some(Cell(1, 0)), "a delay turns nobody");
        assert_eq!(list_faces(&[0x08, 0x4a, 0xfe], 0), None, "he faces the player by himself");
        assert_eq!(way_end(Cell(5, 0), &[Cell(0, 1), Cell(0, 0), turned(0x30)]), Cell(5, 1));
        assert_eq!(meet(Cell(27, 14), Cell(28, 14), east), Some((3, None)), "FireRed's side: he faces RED, RED keeps his own list");
        assert_eq!(meet(Cell(28, 13), Cell(28, 14), east), Some((0, Some(Cell(0, -1)))), "north of RED: south, and RED north");
        assert_eq!(meet(Cell(27, 13), Cell(28, 14), east), None, "not beside him");
    }

    #[test]
    fn a_worker_behind_a_counter_wears_the_clerk_s_model() {
        let data = super::Data::source();
        let mut world = crate::World::load(&crate::game_data("world.json")).unwrap();
        let state = crate::core::State::new(&crate::core::Data::source(), 1, 2);
        let table = crate::people_models::table();
        let key = |g: &str| table.row(g).and_then(|r| r.key());
        let (clerk, engineer) = (key("OBJ_EVENT_GFX_CLERK"), key("OBJ_EVENT_GFX_WORKER_M"));
        assert!(clerk.is_some() && engineer.is_some() && clerk != engineer);
        let worker = |o: &&super::Object| o.graphics == "OBJ_EVENT_GFX_WORKER_M";
        let mut ids: Vec<&String> = data.maps.iter().filter(|(_, m)| m.objects.iter().any(|o| worker(&o))).map(|(id, _)| id).collect();
        ids.sort();
        let (mut clerks, mut engineers) = (Vec::new(), 0);
        for id in ids {
            if !world.maps.iter().any(|m| &m.id == id) {
                continue;
            }
            let mut actors = super::Actors::default();
            actors.load(&data, id, &state, &[]).unwrap();
            actors.actors.iter_mut().for_each(|a| a.present = true);
            actors.sync(&mut world, &state);
            for o in data.maps[id].objects.iter().filter(worker) {
                let n = world.map(id).npcs.iter().find(|n| n.local_id == o.local_id).unwrap();
                match key(&n.graphics) {
                    k if k == clerk => clerks.push(format!("{id} {},{}", n.at.0, n.at.1)),
                    k if k == engineer => engineers += 1,
                    k => panic!("{id}: {} is drawn by {k:?}", n.graphics),
                }
            }
        }
        clerks.sort();
        let behind = [
            "celadon_game_corner 6,2",
            "celadon_prize_room 2,2",
            "celadon_prize_room 4,2",
            "celadon_prize_room 6,2",
            "pewter_museum 16,5",
            "safari_zone_entrance 1,6",
            "safari_zone_entrance 7,3",
        ];
        assert_eq!(clerks, behind, "engineers {engineers}");
        assert_eq!(engineers, 20, "{clerks:?}");
    }

    #[test]
    fn a_list_that_ends_in_a_hiding_is_told_from_one_that_shows_again() {
        assert!(super::ends_hidden(&[0x0a, 0x18, 0x60, 0xfe, 0x61], 0));
        assert!(!super::ends_hidden(&[0x60, 0x18, 0x61, 0xfe], 0));
        assert!(!super::ends_hidden(&[0x0a, 0xfe, 0x60], 0));
    }

    /// FireRed's Rocket2Exit at Icefall Cave: a delay of 16 frames, then left and down. The zone's way keeps the wait before its
    /// first step, and a delay between two steps stays between them.
    #[test]
    fn a_zone_s_way_keeps_the_delays_of_firered_s_walk() {
        let (west, south, wait) = (Cell(-1, 0), Cell(0, 1), Cell(0, 0));
        // delay_4, walk_left, delay_2, walk_down, end
        let list = [0x1a, 0x0a, 0x19, 0x08, 0xfe];
        let got = keep_delays(vec![west, south], &list, 0);
        assert_eq!(got, [vec![wait; 4], vec![west], vec![wait; 2], vec![south]].concat());
        // A longer way than the list's keeps them where the list had them; a shorter one still waits them all.
        assert_eq!(keep_delays(vec![west], &list, 0), [vec![wait; 4], vec![west], vec![wait; 2]].concat());
        assert_eq!(keep_delays(vec![south; 3], &[0x08, 0xfe], 0), vec![south; 3]);
    }


    /// cinnabar_center-1: BILL's list ends delay, set_invisible. The made way keeps both after its last step, however long it is,
    /// and the walker is hidden there.
    #[test]
    fn a_zone_s_way_keeps_the_hiding_of_firered_s_walk() {
        use super::{Actor, Actors, Around, HIDE, Object};
        use crate::Cell;
        let (west, south, wait) = (Cell(-1, 0), Cell(0, 1), Cell(0, 0));
        // walk_left, delay_1, set_invisible, end
        let got = keep_delays(vec![west, south], &[0x0a, 0x18, 0x60, 0xfe], 0);
        assert_eq!(got, vec![west, south, wait, HIDE]);
        let world = crate::World::load(&crate::game_data("world.json")).unwrap();
        let object = serde_json::from_value::<Object>(serde_json::json!({
            "local_id": 1, "at": [5, 5], "movement": 8, "graphics": "0", "script": "0", "flag": 0, "trainer_type": 0, "trainer_sight": 0, "range": [0, 0], "elevation": 3
        })).unwrap();
        let mut actors = Actors::default();
        actors.actors = vec![Actor::new(object, true, true)];
        let mut game = crate::Game::new(&world, "pallet");
        actors.apply_way(1, got, &game);
        let scripts = crate::field::Data::source();
        for _ in 0..60 {
            actors.tick(&scripts, &mut game, &Around { world: &world, frozen: true, selected: 0 }).unwrap();
        }
        assert!(!actors.actors[0].visible, "hidden at the end of his way");
    }

    /// S.S. ANNE 2F: BLUE's made way ended looking past RED, his list's `walk_in_place_faster_right` left out.
    #[test]
    fn a_zone_s_way_ends_with_the_list_s_last_turn() {
        use super::{Actor, Actors, Around, Object, turned};
        use crate::Cell;
        let south = Cell(0, 1);
        // walk_down, walk_in_place_faster_right, end
        let got = keep_delays(vec![south; 2], &[0x08, 0x30, 0xfe], 0);
        assert_eq!(got, vec![south, south, turned(0x30)]);
        assert_eq!(keep_delays(vec![south], &[0x30, 0x08, 0xfe], 0), vec![south], "a turn ahead of a step is the step's");
        let world = crate::World::load(&crate::game_data("world.json")).unwrap();
        let object = serde_json::from_value::<Object>(serde_json::json!({
            "local_id": 1, "at": [5, 5], "movement": 8, "graphics": "0", "script": "0", "flag": 0, "trainer_type": 0, "trainer_sight": 0, "range": [0, 0], "elevation": 3
        })).unwrap();
        let mut actors = Actors::default();
        actors.actors = vec![Actor::new(object, true, true)];
        let mut game = crate::Game::new(&world, "pallet");
        actors.apply_way(1, got, &game);
        let scripts = crate::field::Data::source();
        for _ in 0..80 {
            actors.tick(&scripts, &mut game, &Around { world: &world, frozen: true, selected: 0 }).unwrap();
        }
        assert_eq!((actors.actors[0].at, actors.actors[0].facing), (Cell(5, 7), Cell(1, 0)));
    }

    /// The ending at Indigo Plateau's door: BLUE comes out on RED's cell and both lists start together. The made door has one way out,
    /// so RED's push goes down and then left: BLUE's step down waits until he has left.
    #[test]
    fn one_who_comes_out_on_the_player_s_cell_waits_for_him_to_leave_the_only_way() {
        use super::{Actor, Actors, Around, Object};
        use crate::Cell;
        let (south, west) = (Cell(0, 1), Cell(-1, 0));
        let world = crate::World::load(&crate::game_data("world.json")).unwrap();
        let scripts = crate::field::Data::source();
        let object = serde_json::from_value::<Object>(serde_json::json!({
            "local_id": 1, "at": [12, 2], "movement": 8, "graphics": "0", "script": "0", "flag": 0, "trainer_type": 0, "trainer_sight": 0, "range": [0, 0], "elevation": 3
        })).unwrap();
        let mut actors = Actors::default();
        actors.actors = vec![Actor::new(object, true, true)];
        let mut game = crate::Game::new(&world, "pallet");
        game.position = Cell(12, 2);
        actors.apply(1, scripts.labels["IndigoPlateau_Exterior_Movement_RivalExitBuilding"], &game);
        actors.apply_way(0xff, vec![south, west], &game);
        for frame in 0..120 {
            actors.tick(&scripts, &mut game, &Around { world: &world, frozen: true, selected: 0 }).unwrap();
            assert!(game.position == Cell(12, 2) || actors.actors[0].at != game.position, "frame {frame}: two on {:?}", game.position);
            if actors.finished(0) {
                break;
            }
        }
        assert_eq!((game.position, actors.actors[0].at), (Cell(11, 3), Cell(12, 3)), "both walks done when the wait ends");
    }

    /// Pallet's lab door (12-26): OAK, given his step into it, still counted as standing under it, and RED was led round him.
    #[test]
    fn one_given_a_walk_no_longer_stands_in_another_s_way() {
        use super::{Actor, Actors, Around, Object};
        use crate::Cell;
        let world = crate::World::load(&crate::game_data("world.json")).unwrap();
        let object = serde_json::from_value::<Object>(serde_json::json!({
            "local_id": 1, "at": [5, 5], "movement": 8, "graphics": "0", "script": "0", "flag": 0, "trainer_type": 0, "trainer_sight": 0, "range": [0, 0], "elevation": 3
        })).unwrap();
        let mut actors = Actors::default();
        actors.actors = vec![Actor::new(object, true, true)];
        let mut game = crate::Game::new(&world, "pallet");
        assert_eq!(actors.others_standing(0xff), vec![Cell(5, 5)]);
        actors.apply_way(1, vec![Cell(1, 0)], &game);
        actors.sets_off(1, true);
        assert!(actors.others_standing(0xff).is_empty(), "he is leaving it");
        let scripts = crate::field::Data::source();
        for _ in 0..40 {
            actors.tick(&scripts, &mut game, &Around { world: &world, frozen: true, selected: 0 }).unwrap();
        }
        assert_eq!(actors.others_standing(0xff), vec![Cell(6, 5)], "arrived, he stands again");
        actors.apply_way(1, vec![crate::actors::turned(0x30)], &game);
        actors.sets_off(1, false);
        assert_eq!(actors.others_standing(0xff), vec![Cell(6, 5)], "a turn leaves no cell");
    }

    /// The same scene: `waitmovement 0` waited for the player, moved last, and BLUE's box opened while he was still out of the picture.
    #[test]
    fn a_wait_for_the_last_one_moved_waits_for_every_made_way() {
        use super::{Actor, Actors, Around, Object};
        use crate::Cell;
        let east = Cell(1, 0);
        let world = crate::World::load(&crate::game_data("world.json")).unwrap();
        let scripts = crate::field::Data::source();
        let object = serde_json::from_value::<Object>(serde_json::json!({
            "local_id": 1, "at": [5, 5], "movement": 8, "graphics": "0", "script": "0", "flag": 0, "trainer_type": 0, "trainer_sight": 0, "range": [0, 0], "elevation": 3
        })).unwrap();
        let mut actors = Actors::default();
        actors.actors = vec![Actor::new(object, true, true)];
        let mut game = crate::Game::new(&world, "pallet");
        game.position = Cell(5, 9);
        actors.apply_way(1, vec![east; 6], &game);
        actors.apply_way(0xff, vec![east], &game);
        let mut tick = |actors: &mut Actors, frames: usize| {
            for _ in 0..frames {
                actors.tick(&scripts, &mut game, &Around { world: &world, frozen: true, selected: 0 }).unwrap();
            }
        };
        tick(&mut actors, 40);
        assert!(!actors.finished(0), "the other walker is still on his way");
        tick(&mut actors, 120);
        assert!(actors.finished(0));
    }

    #[test]
    fn a_laid_way_stops_before_the_standing_player_and_follows_the_walking_one() {
        use super::{Actor, Actors, Around, Object};
        use crate::Cell;
        let east = Cell(1, 0);
        let world = crate::World::load(&crate::game_data("world.json")).unwrap();
        let scripts = crate::field::Data::source();
        for (he_walks, ends) in [(false, Cell(6, 5)), (true, Cell(8, 5))] {
            let object = serde_json::from_value::<Object>(serde_json::json!({
                "local_id": 1, "at": [5, 5], "movement": 8, "graphics": "0", "script": "0", "flag": 0, "trainer_type": 0, "trainer_sight": 0, "range": [0, 0], "elevation": 3
            })).unwrap();
            let mut actors = Actors::default();
            actors.actors = vec![Actor::new(object, true, true)];
            let mut game = crate::Game::new(&world, "pallet");
            game.position = Cell(7, 5);
            if he_walks {
                actors.apply_way(0xff, vec![east; 3], &game);
            }
            actors.apply_way(1, vec![east; 3], &game);
            for _ in 0..80 {
                actors.tick(&scripts, &mut game, &Around { world: &world, frozen: true, selected: 0 }).unwrap();
            }
            assert_eq!(actors.actors[0].at, ends, "he walks: {he_walks}");
        }
    }

    /// A world that changed under a save: a person saved on a cell no longer walked is left at his own place, the others are laid.
    #[test]
    fn a_saved_cell_no_longer_walked_leaves_the_person_at_home() {
        use super::{Actor, Actors, Object, Standing};
        use crate::Cell;
        let object = |local_id: u16, x: i32| serde_json::from_value::<Object>(serde_json::json!({
            "local_id": local_id, "at": [x, 1], "movement": 8, "graphics": "0", "script": "0", "flag": 0, "trainer_type": 0, "trainer_sight": 0, "range": [0, 0], "elevation": 3
        })).unwrap();
        let mut actors = Actors::default();
        actors.actors = vec![Actor::new(object(1, 1), true, true), Actor::new(object(2, 3), true, true)];
        let kept = |local_id, x| Standing { local_id, at: Cell(x, 2), facing: Cell(1, 0), home: Cell(x, 2) };
        actors.stand(&[kept(1, 1), kept(2, 3)], |c| c == Cell(1, 2));
        assert_eq!((actors.actors[0].at, actors.actors[0].facing), (Cell(1, 2), Cell(1, 0)), "laid where the cell is walked");
        assert_eq!(actors.actors[1].at, Cell(3, 1), "left at home");
    }
    /// A made-up scene with a trigger line one step ahead: the step is straight on; off the line, to the nearest cell of it from a walked
    /// neighbour; a line whose variable is not at its value is none.
    /// A thing of the made world is there as long as FireRed's object on its cell is, and goes where that object is pushed.
    #[test]
    fn a_thing_s_object_says_whether_it_is_there_and_where() {
        use crate::Cell;
        let data: super::Data = serde_json::from_value(serde_json::json!({"revision": "r", "inanimate": [], "maps": {"m": {"number": [0, 0], "script": "s", "coords": [],
            "objects": [{"local_id": 7, "at": [4, 2], "elevation": 3, "flag": 48, "movement": 0, "graphics": "OBJ_EVENT_GFX_CUT_TREE", "script": "s", "trainer_type": 0, "trainer_sight": 0}]}}})).unwrap();
        let map = &data.maps["m"];
        let mut state = crate::core::State::new(&crate::core::Data::source(), 1, 2);
        let on = |live: Option<&super::Actors>, off: Cell, cell: Cell, state: &crate::core::State| super::thing_on(map, off, live, cell, state);
        assert_eq!(on(None, Cell(0, 0), Cell(4, 2), &state), Some((7, true, [0., 0.])));
        assert_eq!(on(None, Cell(10, 0), Cell(14, 2), &state), Some((7, true, [0., 0.])), "a map that lies beside the drawn one");
        assert_eq!(on(None, Cell(0, 0), Cell(5, 2), &state), None);
        let mut actors = super::Actors::default();
        actors.load(&data, "m", &state, &[]).unwrap();
        assert_eq!(on(Some(&actors), Cell(0, 0), Cell(4, 2), &state), Some((7, true, [0., 0.])));
        actors.actors[0].at = Cell(5, 2);
        assert_eq!(on(Some(&actors), Cell(0, 0), Cell(4, 2), &state), Some((7, true, [1., 0.])), "pushed one cell east");
        actors.remove(7, &mut state);
        assert_eq!(on(Some(&actors), Cell(0, 0), Cell(4, 2), &state).map(|t| t.1), Some(false), "taken: gone");
        assert_eq!(on(None, Cell(0, 0), Cell(4, 2), &state).map(|t| t.1), Some(false), "and gone when seen from the next map: its flag is set");
    }

    #[test]
    fn one_whose_hide_flag_is_set_is_not_shown() {
        let person = |id: u16, x: i32, flag: u16| serde_json::json!({"local_id": id, "at": [x, 2], "elevation": 3, "flag": flag, "movement": 0, "graphics": "OBJ_EVENT_GFX_MAN", "script": "s", "trainer_type": 0, "trainer_sight": 0});
        let data: super::Data = serde_json::from_value(serde_json::json!({"revision": "r", "inanimate": [], "maps": {"m": {"number": [0, 0], "script": "s", "coords": [],
            "objects": [person(1, 1, 0), person(2, 2, 48)]}}})).unwrap();
        let mut state = crate::core::State::new(&crate::core::Data::source(), 1, 2);
        let shown = |state: &crate::core::State| {
            let mut actors = super::Actors::default();
            actors.load(&data, "m", state, &[]).unwrap();
            actors.shown().map(|a| a.object.local_id).collect::<Vec<_>>()
        };
        assert_eq!(shown(&state), [1, 2]);
        state.events.flag_set(48);
        assert_eq!(shown(&state), [1], "hidden by the story");
    }

    #[test]
    fn a_scene_s_first_step_goes_into_its_trigger_line() {
        use crate::{Cell, NORTH, SOUTH, EAST};
        let map: super::Map = serde_json::from_value(serde_json::json!({"number": [0, 0], "script": "s", "objects": [],
            "coords": [{"at": [3, 2], "elevation": 0, "variable": 0, "value": 0, "script": "Line"}, {"at": [4, 2], "elevation": 0, "variable": 0, "value": 0, "script": "Line"}]})).unwrap();
        let state = crate::core::State::new(&crate::core::Data::source(), 1, 2);
        let all = |_: Cell| true;
        let step = |from, facing, walked: &dyn Fn(Cell) -> bool| map.line_step(from, facing, 3, &state, walked).unwrap();
        assert_eq!(step(Cell(3, 3), NORTH, &all), Some((Cell(3, 3), NORTH)), "one step ahead");
        assert_eq!(step(Cell(6, 3), NORTH, &all), Some((Cell(4, 3), NORTH)), "the nearest cell of the line");
        assert_eq!(step(Cell(3, 3), NORTH, &|c| c.1 != 3), Some((Cell(3, 1), SOUTH)), "from the side that is walked");
        assert_eq!(step(Cell(2, 2), EAST, &all), Some((Cell(2, 2), EAST)));
        assert_eq!(step(Cell(3, 4), NORTH, &|c| c != Cell(3, 2)), Some((Cell(4, 3), NORTH)), "a line's cell in a wall is stepped into by nobody");
        // The cell a step would be taken from is a person's (Pewter's aide beside his line): he is not stood on.
        let held: super::Map = serde_json::from_value(serde_json::json!({"number": [0, 0], "script": "s",
            "objects": [{"local_id": 1, "at": [4, 3], "elevation": 3, "flag": 0, "movement": 0, "graphics": "g", "script": "s", "trainer_type": 0, "trainer_sight": 0}],
            "coords": [{"at": [4, 2], "elevation": 0, "variable": 0, "value": 0, "script": "Line"}]})).unwrap();
        assert_eq!(held.line_step(Cell(6, 3), NORTH, 3, &state, &all).unwrap(), Some((Cell(4, 1), SOUTH)));
        let off: super::Map = serde_json::from_value(serde_json::json!({"number": [0, 0], "script": "s", "objects": [],
            "coords": [{"at": [3, 2], "elevation": 0, "variable": 16464, "value": 7, "script": "Line"}]})).unwrap();
        assert_eq!(off.line_step(Cell(3, 3), NORTH, 3, &state, &all).unwrap(), None);
    }

    /// BUG-f3d4a4ba: the lab's three balls stand on three pedestals a little over half a cell apart. A thing is no body a cell wide:
    /// drawn from its own cell (the layer's point is laid on top of that), it is never eased apart and it eases nobody.
    #[test]
    fn a_thing_is_never_eased_apart_and_eases_nobody() {
        let object = |id: u16, x: i32, graphics: &str| serde_json::json!({"local_id": id, "at": [x, 11], "elevation": 3, "flag": 0,
            "movement": 8, "graphics": graphics, "script": "", "trainer_type": 0, "trainer_sight": 0});
        let data: super::Data = serde_json::from_value(serde_json::json!({"revision": "", "inanimate": [], "maps": {"lab": {"number": [0, 0], "script": "",
            "objects": [object(5, 15, "OBJ_EVENT_GFX_ITEM_BALL"), object(6, 16, "OBJ_EVENT_GFX_ITEM_BALL"), object(7, 17, "OBJ_EVENT_GFX_ITEM_BALL"),
                object(1, 14, "OBJ_EVENT_GFX_BOY")], "coords": [], "hidden": []}}})).unwrap();
        let state = crate::core::State::new(&crate::core::Data::source(), 1, 2);
        let mut actors = super::Actors::default();
        actors.load(&data, "lab", &state, &[]).unwrap();
        for (id, x) in [(5, 15.), (6, 16.), (7, 17.), (1, 14.)] {
            assert_eq!(actors.displayed_apart(id).expect("drawn").0, [x, 11.], "object {id}");
        }
    }

    /// A shot run's people are a new game's: both sleeping SNORLAX are there, the free play load has neither, and a person the
    /// new game hides (OAK in PALLET TOWN) is in neither.
    #[test]
    fn a_shot_run_has_the_people_a_new_game_shows() {
        let core = crate::core::Data::source();
        let people = super::Data::source().new_game_people(&core, &crate::field::Data::source()).unwrap();
        let path = crate::game_data("world.json");
        let shots = crate::World::load_keeping(&path, &|map, n| n.always_there() || people.contains(&(map.to_string(), n.local_id))).unwrap();
        let free = crate::World::load(&path).unwrap();
        let has = |w: &crate::World, map: &str, graphics: &str| w.map(map).npcs.iter().any(|n| n.graphics == graphics);
        for map in ["route12", "route16"] {
            assert!(has(&shots, map, "OBJ_EVENT_GFX_SNORLAX"), "{map}");
            assert!(!has(&free, map, "OBJ_EVENT_GFX_SNORLAX"), "{map}: free play places no object a flag can hide");
        }
        assert!(!has(&shots, "pallet", "OBJ_EVENT_GFX_PROF_OAK"), "the new game hides OAK");
    }
    use super::*;

    /// Every frame of the people's own movement on `map` (MAP SCENES off, the fixture), the player standing
    /// still at `player`: calls `look` after each frame with the people as they stand, until it says stop.
    fn run_map(world: &mut World, data: &Data, map: &str, player: Cell, frames: u32, mut look: impl FnMut(&Actors, &Game) -> bool) {
        let scripts = Scripts::source();
        let mut actors = Actors::default();
        actors.load_fixture(data, map, world);
        let mut game = Game::new(world, map);
        game.position = player;
        for _ in 0..frames {
            let around = Around { world, frozen: false, selected: 0 };
            actors.tick(&scripts, &mut game, &around).unwrap();
            actors.sync_fixture(world);
            if !look(&actors, &game) {
                break;
            }
        }
    }

    /// C-3 test 1: for each movement type that moves a person (every one the imported maps use), a seeded
    /// walk of ten thousand steps over the maps that have it never leaves the type's range, never enters a
    /// blocked cell (not walkable, a ledge, off the map), never jumps, and never stands on the player's cell
    /// or another person's.
    #[test]
    fn ten_thousand_steps_per_movement_type_stay_in_range_and_on_free_ground() {
        let data = Data::source();
        let base = World::load(&crate::game_data("world.json")).unwrap();
        let object = |map: &str, n: &Npc| data.maps[map].objects.iter().find(|o| o.at == n.at && o.script == n.script).cloned();
        let mut types: Vec<u8> = Vec::new();
        for m in &base.maps {
            for n in &m.npcs {
                if let Some(o) = object(&m.id, n) {
                    if matches!(kind(o.movement), Kind::Wander { .. } | Kind::BackAndForth { .. } | Kind::Sequence { .. }) && !types.contains(&o.movement) {
                        types.push(o.movement);
                    }
                }
            }
        }
        types.sort();
        // 0x31 (Three Isle Port's walkers) is no type of this list: free play leaves out an object FireRed hides behind a flag (World::load), and
        // both of its objects are; its route is checked by the walk-sequence test.
        assert_eq!(types, vec![0x02, 0x03, 0x05, 0x19, 0x1a, 0x1b, 0x1c, 0x25, 0x28, 0x29, 0x2e, 0x2f, 0x32, 0x34, 0x50]);
        let mut report = Vec::new();
        for t in types {
            let maps: Vec<String> = base
                .maps
                .iter()
                .filter(|m| m.npcs.iter().any(|n| object(&m.id, n).is_some_and(|o| o.movement == t)))
                .map(|m| m.id.clone())
                .collect();
            let goal = 10_000usize;
            let wanted = goal.div_ceil(maps.len());
            let mut steps = 0usize;
            for map in &maps {
                let mut world = base.clone();
                let mut last: HashMap<u16, Cell> = HashMap::new();
                let player = Game::new(&world, map).position;
                let w = base.map(map).clone();
                let mut counted = 0usize;
                run_map(&mut world, &data, map, player, 3_000_000, |actors, game| {
                    for (i, a) in actors.actors.iter().enumerate() {
                        let id = a.object.local_id;
                        let [rx, ry] = a.object.range;
                        assert!(rx == 0 || (a.at.0 - a.home.0).abs() <= i32::from(rx), "{map} {id}: out of range {:?} from {:?}", a.at, a.home);
                        assert!(ry == 0 || (a.at.1 - a.home.1).abs() <= i32::from(ry), "{map} {id}: out of range {:?} from {:?}", a.at, a.home);
                        let cells: Vec<Cell> = std::iter::once(a.at).chain(a.also()).collect();
                        assert!(!cells.contains(&game.position), "{map} {id}: on the player's cell");
                        assert!(
                            !actors.actors.iter().enumerate().any(|(j, b)| j != i && b.present && cells.iter().any(|c| b.covers(*c))),
                            "{map} {id}: shares a cell with another person {cells:?}"
                        );
                        let before = last.insert(id, a.at).unwrap_or(a.home);
                        if before != a.at {
                            assert!(
                                w.in_bounds(a.at) && w.terrain_walkable(a.at) && !(0x38..=0x3b).contains(&w.behavior(a.at)),
                                "{map} {id}: stepped onto a blocked cell {:?}",
                                a.at
                            );
                            assert_eq!((a.at.0 - before.0).abs() + (a.at.1 - before.1).abs(), 1, "{map} {id}: jumped");
                            if a.object.movement == t {
                                counted += 1;
                            }
                        }
                    }
                    counted < wanted
                });
                steps += counted;
            }
            report.push(format!("{t:#04x}: {steps} steps on {} map(s)", maps.len()));
            assert!(steps >= goal, "type {t:#x}: only {steps} steps on {maps:?}");
        }
        eprintln!("{}", report.join("\n"));
    }

    /// FireRed's wander never steps into a cell another object event stands on or came from, the player included (GetCollisionAtCoords 4820-4860 ->
    /// DoesObjectCollideWithObjectAt 4899-4917: currentCoords or previousCoords equal to the cell). Pallet Town's wanderers, the player standing still
    /// on every walkable cell within reach of each one's range, never share a cell with him in 4000 frames, nor start a step into his.
    #[test]
    fn pallet_wanderers_never_step_into_the_player_wherever_he_stands() {
        let data = Data::source();
        let base = World::load(&crate::game_data("world.json")).unwrap();
        let objects = &data.maps["pallet"].objects;
        let wanderers: Vec<&Object> = objects.iter().filter(|o| matches!(kind(o.movement), Kind::Wander { .. })).collect();
        assert!(!wanderers.is_empty(), "Pallet Town has people who wander");
        let mut tried = 0;
        for w in &wanderers {
            for dy in -3..=3 {
                for dx in -3..=3 {
                    let c = Cell(w.at.0 + dx, w.at.1 + dy);
                    let map = base.map("pallet");
                    if !map.in_bounds(c) || !map.terrain_walkable(c) || objects.iter().any(|o| o.at == c) {
                        continue;
                    }
                    tried += 1;
                    let mut world = base.clone();
                    run_map(&mut world, &data, "pallet", c, 4000, |actors, game| {
                        for a in &actors.actors {
                            let cells: Vec<Cell> = std::iter::once(a.at).chain(a.also()).collect();
                            assert!(!cells.contains(&game.position), "{}: on the player's cell {:?} (he stands there, it came from {:?})", a.object.local_id, game.position, w.at);
                        }
                        true
                    });
                }
            }
        }
        assert!(tried > 20, "{tried} placements tried");
    }

    /// A run puts the player on a cell with Simulation::place, without a map reload. FireRed cannot do that to a person already stepping: a warp
    /// reloads the map and every object event with it, so two never share a cell. Here the placement lands on the cell a wanderer has begun to step
    /// into (`at` is its destination from the step's first frame, ShiftObjectEventCoords): the person is inside him, and stays there until its next
    /// step. This pins what the people alone do (the cause of pallet-npc-walks-through-player: the run's placement, not a walk decision): nothing in
    /// `Actors` moves a person off a cell the player is put on. The fix is in `Simulation::place` (main.rs): a placement onto the map he is on loads the
    /// people afresh, as a warp does (field_screen.rs, `a_player_placed_on_the_map_he_is_on_has_its_people_loaded_afresh_and_none_inside_him`).
    #[test]
    fn a_player_placed_on_the_cell_a_wanderer_is_stepping_into_shares_it_until_its_next_step() {
        let data = Data::source();
        let mut world = World::load(&crate::game_data("world.json")).unwrap();
        let scripts = Scripts::source();
        let mut actors = Actors::default();
        actors.load_fixture(&data, "pallet", &mut world);
        let mut game = Game::new(&world, "pallet");
        let mut who = None;
        for _ in 0..20_000 {
            let around = Around { world: &world, frozen: false, selected: 0 };
            actors.tick(&scripts, &mut game, &around).unwrap();
            actors.sync_fixture(&mut world);
            if let Some(i) = actors.actors.iter().position(|a| matches!(kind(a.object.movement), Kind::Wander { .. }) && a.also().is_some()) {
                who = Some(i);
                break;
            }
        }
        let i = who.expect("a wanderer begins a step");
        let (into, from) = (actors.actors[i].at, actors.actors[i].also().unwrap());
        assert_ne!(into, from);
        game.position = into;
        let mut overlapped = false;
        for _ in 0..40 {
            let around = Around { world: &world, frozen: false, selected: 0 };
            actors.tick(&scripts, &mut game, &around).unwrap();
            actors.sync_fixture(&mut world);
            overlapped |= actors.actors[i].at == game.position;
        }
        assert!(overlapped, "the person ends its step on the cell the player was placed on: nothing moves it out");
    }

    /// BUG-c7b2fd22 (C05): a wandering person never steps onto the cell of a wild roaming Pokemon (`Actors::wild`), as the Pokemon keep off people.
    #[test]
    fn a_wanderer_does_not_step_onto_a_wild_pokemon_s_cell() {
        let data = Data::source();
        let mut world = World::load(&crate::game_data("world.json")).unwrap();
        let scripts = Scripts::source();
        let mut actors = Actors::default();
        actors.load_fixture(&data, "pallet", &mut world);
        let mut game = Game::new(&world, "pallet");
        let i = actors.actors.iter().position(|a| matches!(kind(a.object.movement), Kind::Wander { .. })).expect("Pallet has a wanderer");
        let home = actors.actors[i].at;
        // control: with no wild Pokemon about it leaves its cell
        let mut moved = false;
        for _ in 0..20_000 {
            actors.tick(&scripts, &mut game, &Around { world: &world, frozen: false, selected: 0 }).unwrap();
            actors.sync_fixture(&mut world);
            moved |= actors.actors[i].at != home;
        }
        assert!(moved, "control: a wanderer with nothing in its way leaves its cell");
        // wait for it to stand still (a step in hand has its two cells), then every cell round it holds a wild Pokemon: it never steps onto one
        for _ in 0..2_000 {
            if actors.actors[i].also().is_none() {
                break;
            }
            actors.tick(&scripts, &mut game, &Around { world: &world, frozen: false, selected: 0 }).unwrap();
            actors.sync_fixture(&mut world);
        }
        assert!(actors.actors[i].also().is_none(), "it comes to rest");
        let at = actors.actors[i].at;
        let ring: Vec<Cell> = (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (dx, dy))).filter(|&d| d != (0, 0)).map(|(dx, dy)| Cell(at.0 + dx, at.1 + dy)).collect();
        actors.wild = ring.clone();
        for f in 0..20_000 {
            actors.tick(&scripts, &mut game, &Around { world: &world, frozen: false, selected: 0 }).unwrap();
            actors.sync_fixture(&mut world);
            let a = &actors.actors[i];
            assert!(!ring.contains(&a.at) && a.also().is_none_or(|c| !ring.contains(&c)), "frame {f}: the person is on a wild Pokemon's cell {:?}", a.at);
        }
    }

    /// 0.19.0 (Seafoam, HandleBoulderFallThroughHole): a boulder at rest on a hole falls through and gives back the flag its template
    /// names (the boulder of the floor below is shown when it is cleared); one anywhere else, or still walking, stays.
    #[test]
    fn a_boulder_at_rest_on_a_hole_falls_through_and_names_its_reveal_flag() {
        let data = Data::source();
        let mut world = World::load(&crate::game_data("world.json")).unwrap();
        let object = data.maps["seafoam_islands_1f"].objects.iter().find(|o| o.script == "EventScript_StrengthBoulder").cloned().expect("the 1F has boulders");
        assert_ne!(object.trainer_type, 0, "a boulder's template names the flag of the one below");
        let core = crate::core::Data::source();
        let mut state = State::new(&core, 1, 2);
        let mut actors = Actors::default();
        actors.map = "seafoam_islands_1f".to_string();
        actors.push_actor(object.clone(), true, true);
        assert!(actors.boulders_through_holes(&world, &mut state).is_empty(), "on its own cell it is not on a hole");
        actors.actors[0].at = Cell(21, 8);
        actors.sync(&mut world, &state);
        let on_the_hole = |w: &World| w.map("seafoam_islands_1f").npcs.iter().any(|n| n.claims(Cell(21, 8)));
        assert!(on_the_hole(&world), "the player is stopped by it while it is there");
        assert_eq!(actors.boulders_through_holes(&world, &mut state), vec![u16::from(object.trainer_type)]);
        let id = object.local_id;
        assert_eq!(actors.fall_progress(id), Some(0.), "it sinks first");
        assert!(actors.boulders_through_holes(&world, &mut state).is_empty(), "and falls once");
        for _ in 0..BOULDER_FALL_FRAMES - 1 {
            actors.advance_falls(&mut world);
        }
        assert!(actors.fall_progress(id).is_some_and(|p| p > 0.9), "nearly down");
        actors.advance_falls(&mut world);
        assert!(!actors.actors[0].present, "it is gone from the room");
        assert!(!on_the_hole(&world), "and the hole is open to the player, with no script run since");
    }

    /// BUG-08d25b3b (the play test at Seafoam Islands 1F): HandleBoulderFallThroughHole removes the boulder as `removeobject` removes an object
    /// (RemoveObjectEventByLocalIdAndMap sets its own flag, event_object_movement.c 1525), so the field's remaking of a person whose flag is clear
    /// (`spawn_cleared`, every frame) does not put it back on its own cell, and nor does the room's next making. Out on Route 20, its
    /// OnTransition clears the flags (Route20_EventScript_ResetSeafoamBouldersForB3F, while the current of B3F runs) and the boulder is back.
    #[test]
    fn a_boulder_down_a_hole_stays_gone_until_route_20_resets_the_puzzle() {
        use crate::field::{Step, Vm};
        let (data, scripts, core) = (Data::source(), Scripts::source(), crate::core::Data::source());
        let world = World::load(&crate::game_data("world.json")).unwrap();
        let mut state = State::new(&core, 42, 1234);
        let run = |state: &mut State, label: &str| {
            let mut vm = Vm::start(&scripts, label).unwrap();
            assert_eq!(vm.run(&scripts, &core, state, 1024).unwrap(), Step::End, "{label}");
        };
        run(&mut state, "EventScript_ResetAllMapFlags");
        // The way in is from Route 20: its OnTransition sets the puzzle up (the boulders below hidden, the 1F's shown).
        run(&mut state, "Route20_OnTransition");
        let mut actors = Actors::default();
        actors.load(&data, "seafoam_islands_1f", &state, &[]).unwrap();
        let i = actors.actors.iter().position(|a| a.object.script == "EventScript_StrengthBoulder" && a.present).expect("the 1F has its boulders");
        let (id, flag, reveal, home) = {
            let o = &actors.actors[i].object;
            (o.local_id, o.flag, u16::from(o.trainer_type), o.at)
        };
        assert!(flag != 0 && state.events.flag_get(reveal), "the boulder has its own flag, and the one below is hidden");
        actors.actors[i].at = Cell(21, 8);
        assert_eq!(actors.boulders_through_holes(&world, &mut state), vec![reveal]);
        assert!(state.events.flag_get(flag), "removed: its own flag is set");
        assert!(!state.events.flag_get(reveal), "the boulder below is shown");
        for _ in 0..BOULDER_FALL_FRAMES {
            actors.advance_falls(&mut world.clone());
        }
        assert!(!actors.actors[i].present, "it has gone down");
        assert!(!actors.spawn_cleared(&state) && !actors.actors[i].present, "it is not made again on its own cell {home:?}");
        actors.load(&data, "seafoam_islands_1f", &state, &[]).unwrap();
        assert!(!actors.actors.iter().any(|a| a.object.local_id == id && a.present), "nor when the room is made again");
        run(&mut state, "Route20_OnTransition");
        assert!(!state.events.flag_get(flag) && state.events.flag_get(reveal), "Route 20 resets the puzzle");
        actors.load(&data, "seafoam_islands_1f", &state, &[]).unwrap();
        assert!(actors.actors.iter().any(|a| a.object.local_id == id && a.present && a.at == home), "the boulder is back on its own cell");
    }

    /// A story game's people are rebuilt from the actors: the box's tag for Viridian's old man (his picture is a variable) is the
    /// name the talk hands the script, and it must be none.
    #[test]
    fn a_talk_with_a_person_drawn_by_a_variable_names_no_speaker() {
        let data = Data::source();
        let mut world = World::load(&crate::game_data("world.json")).unwrap();
        let state = crate::core::State::new(&crate::core::Data::source(), 1, 2);
        let mut actors = Actors::default();
        actors.load(&data, "viridian", &state, &[]).unwrap();
        actors.sync(&mut world, &state);
        let talk = |world: &World, id: u16| {
            let man = world.map("viridian").npcs.iter().find(|n| n.local_id == id).expect("on the map").clone();
            let mut game = crate::Game::new(world, "viridian");
            game.field_scripts = true;
            game.position = crate::Cell(man.at.0, man.at.1 + 1);
            game.facing = crate::Cell(0, -1);
            game.elevation = man.elevation;
            game.tick(world, crate::Input { direction: None, run: false, interact: true });
            game.pending_script
        };
        assert_eq!(talk(&world, 4), Some(("ViridianCity_EventScript_TutorialOldMan".to_owned(), String::new())), "no tag at all");
        assert_eq!(talk(&world, 5).map(|(_, speaker)| speaker), Some("WOMAN".to_owned()), "a person with a picture of their own keeps the name, less the file's number");
    }

    /// The rule for every map, not Viridian's alone: the Trainer Tower's trainers, the Union Room's people, the old man and the rest.
    /// BUG-5e1a7b93: a story game's people are the actors, and their boxes read the picture's name (WOMAN 2 over SELPHY's first words).
    #[test]
    fn no_actor_s_tag_is_a_word_of_the_files() {
        const NEVER: [&str; 11] = ["MEW TRUCK", "MEW GATE", "MEW SWITCH", "REMAKER DESK", "SEAGALLOP", "SS ANNE", "HO OH", "MR FUJI", "PROF OAK", "LT SURGE", "DUDE"];
        let data = Data::source();
        let mut world = World::load(&crate::game_data("world.json")).unwrap();
        let state = crate::core::State::new(&crate::core::Data::source(), 1, 2);
        let mut seen = 0;
        let mut wrong = std::collections::BTreeSet::new();
        let maps: Vec<String> = data.maps.keys().filter(|id| world.maps.iter().any(|m| &m.id == *id)).cloned().collect();
        for id in maps {
            let mut actors = Actors::default();
            actors.load(&data, &id, &state, &[]).unwrap();
            actors.actors.iter_mut().for_each(|a| a.present = true);
            actors.sync(&mut world, &state);
            for n in &world.map(&id).npcs {
                seen += 1;
                let last = n.name.rsplit(' ').next().unwrap_or("");
                let files = !n.name.is_empty() && (last.len() < 2 || last.chars().any(|c| c.is_ascii_digit()));
                if files || NEVER.iter().any(|w| n.name.contains(w)) || n.name.contains("DELIVERYMAN") || n.name.contains("GBA") || n.name.contains("UNION ROOM") {
                    wrong.insert(n.name.clone());
                }
            }
        }
        assert!(seen > 1000 && wrong.is_empty(), "{seen} actors: {wrong:?}");
        let said = |map: &str, local: u16, world: &mut World| {
            let mut actors = Actors::default();
            actors.load(&data, map, &state, &[]).unwrap();
            actors.actors.iter_mut().for_each(|a| a.present = true);
            actors.sync(world, &state);
            world.map(map).npcs.iter().find(|n| n.local_id == local).map(|n| n.name.clone())
        };
        assert_eq!(said("lost_cave_room10", 1, &mut world).as_deref(), Some("SELPHY"), "her object has no script of its own");
    }

    #[test]
    fn no_person_drawn_by_a_variable_is_named_after_it() {
        let data = Data::source();
        let mut world = World::load(&crate::game_data("world.json")).unwrap();
        let state = crate::core::State::new(&crate::core::Data::source(), 1, 2);
        let mut seen = 0;
        let maps: Vec<String> = data.maps.iter().filter(|(_, m)| m.objects.iter().any(|o| o.graphics.starts_with("OBJ_EVENT_GFX_VAR_"))).map(|(id, _)| id.clone()).collect();
        for id in maps {
            if !world.maps.iter().any(|m| m.id == id) {
                continue;
            }
            let mut actors = Actors::default();
            actors.load(&data, &id, &state, &[]).unwrap();
            actors.actors.iter_mut().for_each(|a| a.present = true);
            actors.sync(&mut world, &state);
            let drawn: Vec<u16> = data.maps[&id].objects.iter().filter(|o| o.graphics.starts_with("OBJ_EVENT_GFX_VAR_")).map(|o| o.local_id).collect();
            for n in world.map(&id).npcs.iter().filter(|n| drawn.contains(&n.local_id)) {
                assert_eq!(n.name, "", "{id} local id {}", n.local_id);
                seen += 1;
            }
        }
        assert!(seen >= 36, "the Trainer Tower's 32, Viridian's old man and the others: {seen}");
    }

    /// 0.21.0 (Victory Road, HandleBoulderActivateVictoryRoadSwitch): a boulder at rest on a floor switch runs the coord event of its cell, once
    /// until it has left and come back; one still walking, or anywhere else, runs nothing; and nothing is pressed while a script holds the field.
    #[test]
    fn a_boulder_at_rest_on_a_floor_switch_runs_its_cells_script_once() {
        let data = Data::source();
        let world = World::load(&crate::game_data("world.json")).unwrap();
        for (map, switches) in [("victory_road_1f", 1), ("victory_road_2f", 2), ("victory_road_3f", 1)] {
            let m = &data.maps[map];
            let found: Vec<&Coord> = m.coords.iter().filter(|c| c.script.contains("_FloorSwitch")).collect();
            assert_eq!(found.len(), switches, "{map}: the floor switches of its coord events");
            let object = m.objects.iter().find(|o| o.script == "EventScript_StrengthBoulder").cloned().expect("a boulder in the room");
            let mut actors = Actors::default();
            actors.map = map.to_string();
            actors.push_actor(object, true, true);
            let off = actors.actors[0].at;
            assert!(actors.boulder_buttons(&world, &m.coords, true).is_empty() || world.maps.iter().any(|w| w.id == map && w.behavior(off) == crate::MB_STRENGTH_BUTTON), "{map}: on its own cell it presses nothing");
            for coord in &found {
                // Off every switch first: a boulder that goes from one switch straight onto the next has not left the first.
                actors.actors[0].at = off;
                actors.boulder_buttons(&world, &m.coords, true);
                actors.actors[0].at = coord.at;
                assert!(actors.boulder_buttons(&world, &m.coords, false).is_empty(), "{map}: not while a script holds the field");
                assert_eq!(actors.boulder_buttons(&world, &m.coords, true), vec![coord.script.clone()], "{map}: it presses");
                assert!(actors.boulder_buttons(&world, &m.coords, true).is_empty(), "{map}: once");
                actors.actors[0].at = off;
                actors.boulder_buttons(&world, &m.coords, true);
                actors.actors[0].at = coord.at;
                assert_eq!(actors.boulder_buttons(&world, &m.coords, true).len(), 1, "{map}: again when it has come back");
            }
        }
    }

    /// C-3 test 2: spoken to, a person finishes the step it is taking, turns to the player and stays turned
    /// on its cell while the words are open (FireRed's lock and faceplayer); everyone else stands still,
    /// even half-way through a step. When the words close, it goes on moving.
    #[test]
    fn a_person_spoken_to_turns_to_the_player_and_stays_until_the_talk_ends() {
        let data = Data::source();
        let scripts = Scripts::source();
        let mut world = World::load(&crate::game_data("world.json")).unwrap();
        let mut actors = Actors::default();
        actors.load_fixture(&data, "pallet", &mut world);
        let mut game = Game::new(&world, "pallet");
        game.position = Cell(0, 0);
        // Wait until the sign lady (a wanderer) is half-way through a step north, east or west.
        let lady = actors.actors.iter().position(|a| a.object.script == "PalletTown_EventScript_SignLady").unwrap();
        let id = actors.actors[lady].object.local_id;
        let mut frames = 0;
        while !actors.actors[lady].walk.step.as_ref().is_some_and(|s| s.remaining == 8 && s.from != s.to && s.to.1 <= s.from.1) {
            let around = Around { world: &world, frozen: false, selected: 0 };
            actors.tick(&scripts, &mut game, &around).unwrap();
            actors.sync_fixture(&mut world);
            frames += 1;
            assert!(frames < 200_000, "the sign lady never steps");
        }
        // The talk begins: the player stands south of the cell she steps onto, facing north.
        let her = actors.actors[lady].at;
        game.position = her.offset(SOUTH);
        game.facing = NORTH;
        let others: Vec<(Cell, Option<Stride>)> = actors.actors.iter().map(|a| (a.at, a.walk.step.clone())).collect();
        for f in 0..2000 {
            let around = Around { world: &world, frozen: true, selected: id };
            actors.tick(&scripts, &mut game, &around).unwrap();
            if !actors.stepping(id) {
                actors.face_talker(&game, false); // faceplayer, once lock has waited for her step
            }
            let a = &actors.actors[lady];
            assert_eq!(a.at, her, "frame {f}: she left her cell");
            if f >= 8 {
                assert!(!a.walk.stepping(), "frame {f}: still stepping");
                assert_eq!(a.facing, SOUTH, "frame {f}: not facing the player");
            }
            for (i, b) in actors.actors.iter().enumerate() {
                if i != lady {
                    assert_eq!((b.at, b.walk.step.clone()), others[i], "frame {f}: someone else moved");
                }
            }
        }
        // The words close: she goes back to her own movement and turns or steps again.
        let mut moved = false;
        for _ in 0..5000 {
            let around = Around { world: &world, frozen: false, selected: 0 };
            actors.tick(&scripts, &mut game, &around).unwrap();
            let a = &actors.actors[lady];
            if a.at != her || a.facing != SOUTH {
                moved = true;
                break;
            }
        }
        assert!(moved, "she never moved again after the talk");
    }

    /// event_object_lock.c: `lockall` freezes everyone where they stand, even the person spoken to half-way through a
    /// step (FreezeObjects_WaitForPlayer waits for the player only); `release` frees them at that command, while the
    /// script itself has not ended (UnfreezeObjectEvents).
    #[test]
    fn lockall_holds_a_person_mid_step_and_release_lets_go_at_once() {
        let data = Data::source();
        let scripts = Scripts::source();
        let mut world = World::load(&crate::game_data("world.json")).unwrap();
        let mut actors = Actors::default();
        actors.load_fixture(&data, "pallet", &mut world);
        let mut game = Game::new(&world, "pallet");
        game.position = Cell(0, 0);
        let lady = actors.actors.iter().position(|a| a.object.script == "PalletTown_EventScript_SignLady").unwrap();
        let id = actors.actors[lady].object.local_id;
        let mut frames = 0;
        while !actors.actors[lady].walk.step.as_ref().is_some_and(|s| s.remaining == 8 && s.from != s.to) {
            let around = Around { world: &world, frozen: false, selected: 0 };
            actors.tick(&scripts, &mut game, &around).unwrap();
            actors.sync_fixture(&mut world);
            frames += 1;
            assert!(frames < 200_000, "the sign lady never steps");
        }
        let held = (actors.actors[lady].at, actors.actors[lady].walk.step.clone());
        let mut hold = Hold { all: true, released: false };
        for f in 0..300 {
            let around = hold.around(&world, true, id);
            actors.tick(&scripts, &mut game, &around).unwrap();
            assert_eq!((actors.actors[lady].at, actors.actors[lady].walk.step.clone()), held, "frame {f}: she moved under lockall");
        }
        // lock (not all) lets her end the step; release frees her though the script still runs.
        hold = Hold { all: false, released: false };
        let around = hold.around(&world, true, id);
        assert_eq!((around.frozen, around.selected), (true, id));
        let mut done = false;
        for _ in 0..40 {
            actors.tick(&scripts, &mut game, &hold.around(&world, true, id)).unwrap();
            done |= !actors.stepping(id);
        }
        assert!(done, "lock: she never ended her step");
        hold.released = true;
        assert!(!hold.around(&world, true, id).frozen, "release: still frozen");
        let mut moved = false;
        for _ in 0..5000 {
            actors.tick(&scripts, &mut game, &hold.around(&world, true, id)).unwrap();
            moved |= actors.stepping(id);
        }
        assert!(moved, "she never moved again after release");
    }

    /// A script's own movement of a person is not what `lock` freezes (event_object_lock.c freezes the person's movement
    /// type; ScriptMovement runs on): a trainer walking up to the player under lockall, and the locked person a script
    /// moves, both still walk.
    #[test]
    fn a_script_moves_a_locked_person_and_a_trainer_walks_up_under_lockall() {
        let data = Data::source();
        let scripts = Scripts::source();
        for hold in [Hold { all: true, released: false }, Hold { all: false, released: false }] {
            let mut world = World::load(&crate::game_data("world.json")).unwrap();
            let mut actors = Actors::default();
            actors.load_fixture(&data, "pallet", &mut world);
            let mut game = Game::new(&world, "pallet");
            let lady = actors.actors.iter().position(|a| a.object.script == "PalletTown_EventScript_SignLady").unwrap();
            let id = actors.actors[lady].object.local_id;
            let from = actors.actors[lady].at;
            game.position = from.offset(Cell(0, 3));
            actors.approach(id, 2);
            for _ in 0..120 {
                actors.tick(&scripts, &mut game, &hold.around(&world, true, id)).unwrap();
            }
            assert_ne!(actors.actors[lady].at, from, "hold {hold:?}: the person a script moves stood still");
        }
    }

    /// FireRed's Movement_Bow (`nurse_joy_bow`, then `delay_4`) applied to a person counts ONE bow for them (whoever they are), the
    /// movement lasts FireRed's 48 frames of the bow plus the delay, and nothing else counts it again.
    #[test]
    fn a_movement_with_a_bow_counts_one_bow_and_lasts_the_frames_of_the_bow() {
        let data = Data::source();
        let scripts = Scripts::source();
        let mut world = World::load(&crate::game_data("world.json")).unwrap();
        let mut actors = Actors::default();
        actors.load_fixture(&data, "pallet", &mut world);
        let mut game = Game::new(&world, "pallet");
        let lady = actors.actors.iter().find(|a| a.object.script == "PalletTown_EventScript_SignLady").unwrap().object.local_id;
        let bow = scripts.labels["Movement_Bow"];
        assert_eq!(actors.bows_of(lady), 0);
        actors.count_bows(&scripts, lady, bow);
        actors.apply(lady, bow, &game);
        let around = Around { world: &world, frozen: true, selected: lady };
        let mut frames = 0;
        while !actors.finished(lady) && frames < 400 {
            actors.tick(&scripts, &mut game, &around).unwrap();
            frames += 1;
        }
        assert_eq!(actors.bows_of(lady), 1, "one bow for one Movement_Bow");
        assert!((i32::from(BOW_FRAMES)..=i32::from(BOW_FRAMES) + 8).contains(&frames), "the movement waits {frames} frames: the bow's 48 and the delay");
    }

    /// BUG-ab167c6f: the slot machines' smiley (FLDEFF_SMILEY_FACE_ICON, dofieldeffect then waitfieldeffect) shows over the player for the
    /// emote's 60 frames, as its own kind; a script's "!" afterwards is a "!" again.
    #[test]
    fn the_slot_machines_smiley_shows_over_the_player_for_sixty_frames() {
        let data = Data::source();
        let scripts = Scripts::source();
        let mut world = World::load(&crate::game_data("world.json")).unwrap();
        let mut actors = Actors::default();
        actors.load_fixture(&data, "pallet", &mut world);
        let mut game = Game::new(&world, "pallet");
        let around = Around { world: &world, frozen: true, selected: 0 };
        assert_eq!(actors.player_emote, 0);
        actors.player_mark(EMOTE_SMILEY);
        assert_eq!((actors.player_emote, actors.player_emote_kind), (EMOTE_FRAMES, EMOTE_SMILEY));
        let mut frames = 0;
        while actors.player_emote > 0 {
            actors.tick(&scripts, &mut game, &around).unwrap();
            frames += 1;
        }
        assert_eq!(frames, EMOTE_FRAMES, "the smiley's 4 + 4 + 52 frames");
        let pc = scripts.labels["Common_Movement_ExclamationMark"];
        actors.apply(0xff, pc, &game);
        actors.tick(&scripts, &mut game, &around).unwrap();
        assert_eq!(actors.player_emote_kind, EMOTE_EXCLAMATION);
    }

    /// S-4 (Oak at the grass, PalletTown_EventScript_OakTrigger): a script's emote_exclamation_mark on the player
    /// (Common_Movement_ExclamationMark) shows the "!" over the player for trainer_see.c's 60 frames, and the movement
    /// ends at once, as the source completes the held action (so `waitmovement` goes on).
    #[test]
    fn the_player_shows_the_exclamation_mark_a_script_gives() {
        let data = Data::source();
        let scripts = Scripts::source();
        let mut world = World::load(&crate::game_data("world.json")).unwrap();
        let mut actors = Actors::default();
        actors.load_fixture(&data, "pallet", &mut world);
        let mut game = Game::new(&world, "pallet");
        let pc = scripts.labels["Common_Movement_ExclamationMark"];
        actors.apply(0xff, pc, &game);
        let around = Around { world: &world, frozen: true, selected: 0 };
        actors.tick(&scripts, &mut game, &around).unwrap();
        assert!(actors.finished(0xff), "the movement ends at once");
        assert_eq!(actors.player_emote, EMOTE_FRAMES);
        let mut shown = 1;
        while actors.player_emote > 0 {
            actors.tick(&scripts, &mut game, &around).unwrap();
            shown += 1;
            assert!(shown <= 61);
        }
        assert_eq!(shown, 61, "60 frames shown");
    }

    /// A movement action FireRed has and the runner does not build ends the movement with "Unported original movement action", which
    /// `own_words::unported_fault` counts as a fault, so a smoke run that reaches one fails (field_screen::end_early).
    #[test]
    fn an_unbuilt_movement_action_is_a_fault_a_smoke_fails_on() {
        let scripts = Scripts::source();
        // MOVEMENT_ACTION_JUMP_SPECIAL_DOWN (0x46, include/constants/event_object_movement.h 158): no script of the game uses it and
        // the runner does not build it. The step reads it from the archive's own bytes.
        let pc = scripts.bytes.iter().position(|&b| b == 0x46).expect("a 0x46 byte in the script archive") as u32;
        let mut t = Task { pc, remaining: 0, duration: 0, from: Cell(5, 5), to: Cell(5, 5), native: None, way: Default::default(), cut: false, jump: false, hop: false, locked: false, made: false };
        let (mut at, mut face) = (Cell(5, 5), NORTH);
        let error = step(&mut t, &scripts, &mut at, &mut face, SOUTH, Cell(0, 0)).unwrap_err();
        assert_eq!(error, "Unported original movement action 0x46");
        assert!(crate::own_words::unported_fault(&error), "a smoke run that reaches it fails");
    }

    /// S-4 (Viridian City's scripts use jump_2_down): a far jump moves two cells in DoJumpSpriteMovement's 32 frames.
    #[test]
    fn a_far_jump_moves_two_cells_in_32_frames() {
        let scripts = Scripts::source();
        // ViridianCity_Movement_JumpDownLedge: jump_2_down, then step_end (FireRed's own movement).
        let pc = scripts.labels["ViridianCity_Movement_JumpDownLedge"];
        let mut t = Task { pc, remaining: 0, duration: 0, from: Cell(5, 5), to: Cell(5, 5), native: None, way: Default::default(), cut: false, jump: false, hop: false, locked: false, made: false };
        let (mut at, mut face) = (Cell(5, 5), NORTH);
        let mut frames = 0;
        while !step(&mut t, &scripts, &mut at, &mut face, SOUTH, Cell(0, 0)).unwrap() {
            frames += 1;
            assert!(frames < 100);
        }
        assert_eq!((at, face), (Cell(5, 7), SOUTH));
        assert_eq!(frames, 1 + 32, "the jump's 32 frames after the step that starts it");
    }

    /// MOVEMENT_ACTION_JUMP_IN_PLACE_* (the Cape Brink tutor's hops): the person turns to the way it names, hops on its own cell and is lifted for
    /// DoJumpSpriteMovement's 16 frames (event_object_movement.c 6878-6944, 9089-9120).
    #[test]
    fn a_jump_in_place_stays_on_its_cell_turned_and_lifted_for_16_frames() {
        // JUMP_Y_HIGH is the decompilation's sJumpY_High, read from event_object_movement.c, entry for entry.
        let c = std::fs::read_to_string("reference/pokefirered/src/event_object_movement.c").expect("the decomp's event_object_movement.c");
        let table = &c[c.find("static const s8 sJumpY_High[] = {").expect("sJumpY_High")..];
        let table = &table[table.find('{').unwrap() + 1..table.find('}').unwrap()];
        let decomp: Vec<i8> = table.split(',').map(str::trim).filter(|v| !v.is_empty()).map(|v| v.parse().unwrap()).collect();
        assert_eq!(decomp, JUMP_Y_HIGH.to_vec());
        // The lift the people (`hop_of`) and the player (`player_rise`) are drawn with on each frame of the real movement: sJumpY_High's
        // entries in order, in tiles (16 pixels a tile).
        let want: Vec<f32> = decomp.iter().map(|&y| -f32::from(y) / 16.).collect();
        let scripts = Scripts::source();
        for (label, face) in [("Movement_JumpInPlaceDown", SOUTH), ("Movement_JumpInPlaceUp", NORTH), ("Movement_JumpInPlaceLeft", WEST), ("Movement_JumpInPlaceRight", EAST)] {
            let pc = scripts.labels[label];
            let mut t = Task { pc, remaining: 0, duration: 0, from: Cell(5, 5), to: Cell(5, 5), native: None, way: Default::default(), cut: false, jump: false, hop: false, locked: false, made: false };
            let (mut at, mut turned) = (Cell(5, 5), if face == SOUTH { NORTH } else { SOUTH });
            let (mut frames, mut lifts) = (0, Vec::new());
            while !step(&mut t, &scripts, &mut at, &mut turned, SOUTH, Cell(0, 0)).unwrap() {
                frames += 1;
                assert!(frames <= 1 + 16, "{label}: the hop runs past its 16 frames");
                assert!(t.hop && !t.jump, "{label}: a hop, not a ledge's jump");
                if t.remaining > 0 {
                    lifts.push(hop_lift(t.duration - t.remaining));
                }
            }
            assert_eq!((at, turned), (Cell(5, 5), face), "{label}");
            assert_eq!(frames, 1 + 16, "{label}: the hop's 16 frames after the step that starts it");
            assert_eq!(lifts, want, "{label}: the lift on each of the hop's frames");
        }
    }

    /// Point 6 of the review: the player's collision sees the cell a person is leaving as well as the one it stands
    /// on, until its step ends.
    #[test]
    fn the_cell_a_person_leaves_stays_taken_until_its_step_ends() {
        let mut world = World::load(&crate::game_data("world.json")).unwrap();
        let game = Game::new(&world, "pallet");
        let p = game.position;
        let d = [SOUTH, NORTH, WEST, EAST]
            .into_iter()
            .find(|d| crate::collision(&world, "pallet", p, game.elevation, *d) == Collision::None)
            .expect("an open way from the spawn");
        let m = world.maps.iter_mut().find(|m| m.id == "pallet").unwrap();
        m.npcs[0].leaving = Some(p.offset(d));
        assert_eq!(crate::collision(&world, "pallet", p, game.elevation, d), Collision::Npc);
        let m = world.maps.iter_mut().find(|m| m.id == "pallet").unwrap();
        m.npcs[0].leaving = None;
        assert_eq!(crate::collision(&world, "pallet", p, game.elevation, d), Collision::None);
    }

    /// Guard (0.9.0 C-4 brief, point 3): every movement type the importer meets in the ten areas from Pallet Town to
    /// Route 4 (every map of the world data before Cerulean City, rooms included) has its rule in the game, so a new
    /// area cannot bring a person who stands still by accident: the count of types with no rule is zero.
    #[test]
    fn every_movement_type_from_pallet_town_to_route_4_has_its_rule() {
        let data = Data::source();
        let world = World::load(&crate::game_data("world.json")).unwrap();
        let end = world.maps.iter().position(|m| m.id == "cerulean").expect("Cerulean City in the world data");
        let mut met: Vec<u8> = world.maps[..end].iter().flat_map(|m| data.maps[&m.id].objects.iter().map(|o| o.movement)).collect();
        met.sort();
        met.dedup();
        let without: Vec<u8> = met.iter().copied().filter(|t| !has_rule(*t)).collect();
        eprintln!("{} maps, movement types met: {:x?}; without a rule: {}", end, met, without.len());
        assert!(met.len() > 5, "{met:x?}");
        assert!(without.is_empty(), "movement types with no rule: {without:x?}");
    }

    /// The initial facings follow gInitialMovementTypeFacingDirections, and the types' kinds are FireRed's.
    #[test]
    fn movement_types_face_and_move_as_firered_has_them() {
        assert_eq!(facing(0x03), NORTH); // WANDER_UP_AND_DOWN
        assert_eq!(facing(0x05), WEST); // WANDER_LEFT_AND_RIGHT
        assert_eq!(facing(0x07), NORTH);
        assert_eq!(facing(0x0a), EAST);
        assert_eq!(facing(0x1a), SOUTH); // WALK_DOWN_AND_UP
        assert_eq!(facing(0x34), EAST); // WALK_SEQUENCE_RIGHT_DOWN_LEFT_UP
        // The Sevii islands' three (event_object_movement.c, movement_type_func_tables.h): each walks its four legs in order and skips the
        // third once it stands on the home row again (the Step1 of each compares the y of the start and the place).
        for (movement, route) in [(0x2e, [SOUTH, EAST, NORTH, WEST]), (0x31, [NORTH, EAST, SOUTH, WEST]), (0x32, [SOUTH, WEST, NORTH, EAST])] {
            assert_eq!(kind(movement), Kind::Sequence { route, skip: 2, by_row: true }, "{movement:#x}");
            assert!(has_rule(movement));
            assert_eq!(facing(movement), route[0]);
        }
        assert_eq!(facing(0x50), SOUTH);
        assert_eq!(kind(0x08), Kind::Stand);
        assert_eq!(kind(0x4c), Kind::Stand);
        assert!(matches!(kind(0x01), Kind::Look { delays, .. } if delays == &DELAYS_MEDIUM));
        assert!(matches!(kind(0x0f), Kind::Look { delays, .. } if delays == &DELAYS_SHORT));
        assert!(matches!(kind(0x50), Kind::Wander { frames: 32, .. }));
    }

    const GAME_CORNER: &str = "two_island_game_corner";
    const DADDY: &str = "TwoIsland_JoyfulGameCorner_EventScript_LostellesDaddy";

    /// BUG-77067ad1: after LOSTELLE's rescue the player walked into her DADDY's cell in Two Island's Joyful Game Corner, and the talk never
    /// found him, so the METEORITE was never handed over. Their templates say elevation 1 (TwoIsland_JoyfulGameCorner/map.json) and the floor
    /// they stand on is 3 (0x32e0): FireRed makes them at the floor's 3 (ObjectEventUpdateElevation), the field kept their template's 1, and a
    /// player at 3 met nobody there. Now each is met at 3: the step onto them from below is theirs; the player walking north at the DADDY
    /// stays below him, and A then starts his script.
    #[test]
    fn the_joyful_game_corners_daddy_stands_at_the_floors_elevation_and_is_met_there() {
        let (data, core) = (Data::source(), crate::core::Data::source());
        let mut world = World::load(&crate::game_data("world.json")).unwrap();
        let state = State::new(&core, 42, 1234);
        let mut actors = Actors::default();
        actors.load(&data, GAME_CORNER, &state, &[]).unwrap();
        actors.sync(&mut world, &state);
        let floor = world.map(GAME_CORNER);
        for (script, at) in [(DADDY, Cell(5, 5)), ("TwoIsland_JoyfulGameCorner_EventScript_Lostelle", Cell(6, 5))] {
            let a = actors.actors.iter().find(|a| a.present && a.object.script == script).unwrap_or_else(|| panic!("{script} is there"));
            assert_eq!((a.at, a.object.elevation, floor.elevation(at)), (at, 1, 3), "{script}: the template's 1 on the floor's 3");
            assert_eq!(floor.npcs.iter().find(|n| n.script == script).map(|n| n.elevation), Some(3), "{script}: met at the floor's elevation");
            assert_eq!(crate::collision(&world, GAME_CORNER, Cell(at.0, at.1 + 1), 3, NORTH), Collision::Npc, "{script}: the step north onto him");
        }
        let mut game = Game::new(&world, GAME_CORNER);
        (game.position, game.facing, game.elevation) = (Cell(5, 6), NORTH, 3);
        for _ in 0..40 {
            game.tick(&world, crate::Input { direction: Some(NORTH), run: false, interact: false });
        }
        assert_eq!((game.position, game.facing), (Cell(5, 6), NORTH), "he did not walk into the DADDY");
        game.field_scripts = true;
        game.interact(&world);
        assert_eq!(game.pending_script.as_ref().map(|(s, _)| s.as_str()), Some(DADDY), "A on him starts his script");
    }

    /// ObjectEventUpdateElevation's own cases: on a cell of 15 (a bridge's, both heights at once) a person keeps the elevation it has, its
    /// template's when it is made there and the one it came with after that; a cell of 0 gives 0, which meets every elevation.
    #[test]
    fn on_a_cell_of_15_a_person_keeps_its_elevation_and_on_a_cell_of_0_it_has_0() {
        let (data, core) = (Data::source(), crate::core::Data::source());
        let mut world = World::load(&crate::game_data("world.json")).unwrap();
        let state = State::new(&core, 42, 1234);
        let mut actors = Actors::default();
        actors.load(&data, GAME_CORNER, &state, &[]).unwrap();
        let i = actors.actors.iter().position(|a| a.object.script == DADDY).unwrap();
        let set = |world: &mut World, e: u16| {
            let m = world.maps.iter_mut().find(|m| m.id == GAME_CORNER).unwrap();
            let k = 5 * m.width() + 5;
            m.cells[k] = (m.cells[k] & 0x0fff) | (e << 12);
        };
        set(&mut world, 15);
        assert_eq!(actors.actors[i].current_elevation(world.map(GAME_CORNER)), 1, "made on a 15: the template's");
        set(&mut world, 3);
        actors.follow_ground(&world);
        set(&mut world, 15);
        assert_eq!(actors.actors[i].current_elevation(world.map(GAME_CORNER)), 3, "on a 15 after a 3: the 3 it had");
        set(&mut world, 0);
        assert_eq!(actors.actors[i].current_elevation(world.map(GAME_CORNER)), 0);
        actors.sync(&mut world, &state);
        assert_eq!(world.map(GAME_CORNER).npcs.iter().find(|n| n.script == DADDY).map(|n| n.elevation), Some(0));
    }

    /// The world's own list is what a neighbouring map's people, and a game whose map scenes are off, are drawn from: a class with a model of
    /// its own is marked there too (the six BURGLARS walked about in the POKeMANIAC's costume; FireRed lends both one picture).
    #[test]
    fn the_world_s_own_people_are_drawn_as_their_trainer_s_class() {
        let world = World::load(&crate::game_data("world.json")).unwrap();
        let drawn = |map: &str, script: &str| {
            let n = world.map(map).npcs.iter().find(|n| n.script == script).unwrap_or_else(|| panic!("{script} on {map}"));
            (crate::people_models::model_key(&n.graphics), n.graphics.clone())
        };
        for (map, script) in [("pokemon_mansion_2f", "PokemonMansion_2F_EventScript_Arnie"), ("pokemon_mansion_3f", "PokemonMansion_3F_EventScript_Simon"),
            ("pokemon_mansion_b1f", "PokemonMansion_B1F_EventScript_Lewis"), ("cinnabar_gym", "CinnabarIsland_Gym_EventScript_Quinn")] {
            let (key, graphics) = drawn(map, script);
            assert_eq!(key, Some("tr0038_00_thief"), "{script}: {graphics}");
        }
        // The POKeMANIACs keep the costume.
        let (key, graphics) = drawn("rock_tunnel_1f", "RockTunnel_1F_EventScript_Ashton");
        assert_eq!(key, Some("tr0039_00_pokemaniac"), "{graphics}");
    }

    /// A trainer of a class with a model of its own is drawn as that class on the map: Route 13's BIRD KEEPER Sebastian walks as a ROCKER in FireRed's
    /// data and is drawn with the bird keeper's model; the PICNICKER beside him, whose class has no model of its own, stays what FireRed lends it.
    #[test]
    fn a_trainer_of_a_class_with_a_model_of_its_own_is_drawn_as_that_class() {
        let (data, core) = (Data::source(), crate::core::Data::source());
        let mut world = World::load(&crate::game_data("world.json")).unwrap();
        let state = State::new(&core, 42, 1234);
        let mut actors = Actors::default();
        actors.load(&data, "route13", &state, &[]).unwrap();
        actors.sync(&mut world, &state);
        let table = crate::people_models::table();
        let sebastian = world.map("route13").npcs.iter().find(|n| n.script == "Route13_EventScript_Sebastian").expect("Sebastian");
        assert_eq!(crate::people_models::model_key(&sebastian.graphics), Some("tr0043_00_birdkeeper"), "{}", sebastian.graphics);
        assert!(table.is_person(&sebastian.graphics));
        let alma = world.map("route13").npcs.iter().find(|n| n.script == "Route13_EventScript_Alma").expect("Alma");
        assert_eq!(alma.graphics, "OBJ_EVENT_GFX_PICNICKER", "a class with no model of its own keeps its picture");
    }

    /// PM-8 (BL-3109, design test 4): Viridian's transition script sets the old man's picture through
    /// VAR_OBJ_GFX_ID_0, and the field's people list shows the picture it set: lying across the road before the
    /// parcel (scene 0), standing after it (scene 2). The variable picture itself is never what the field draws.
    #[test]
    fn a_picture_a_script_sets_is_the_one_drawn() {
        let (data, scripts, core) = (Data::source(), Scripts::source(), crate::core::Data::source());
        let mut world = World::load(&crate::game_data("world.json")).unwrap();
        for (scene, picture) in [(0, "OBJ_EVENT_GFX_OLD_MAN_LYING_DOWN"), (2, "OBJ_EVENT_GFX_OLD_MAN_1")] {
            let mut state = State::new(&core, 42, 1234);
            let scene_var = 0x4051; // VAR_MAP_SCENE_VIRIDIAN_CITY_OLD_MAN (include/constants/vars.h)
            state.events.var_set(scene_var, scene).unwrap();
            let mut actors = Actors::default();
            actors.load(&data, "viridian", &state, &[]).unwrap();
            assert_eq!(data.table(&scripts, "viridian", 3, &state).unwrap(), Some(scripts.label("ViridianCity_OnTransition").unwrap()));
            let mut vm = crate::field::Vm::start(&scripts, "ViridianCity_OnTransition").unwrap();
            // The script hands the old man's place and way of moving to the field (Host steps); only its picture
            // matters here, so those are passed over until it ends.
            let mut steps = 0;
            while vm.run(&scripts, &core, &mut state, 1024).unwrap() != crate::field::Step::End {
                steps += 1;
                assert!(steps < 8, "Viridian's transition script did not end");
            }
            actors.sync(&mut world, &state);
            let drawn: Vec<&str> = world.map("viridian").npcs.iter().map(|n| n.graphics.as_str()).collect();
            assert!(drawn.contains(&picture), "scene {scene}: {drawn:?}");
            assert!(!drawn.contains(&"OBJ_EVENT_GFX_VAR_0"), "scene {scene}: {drawn:?}");
        }
    }

    /// What FireRed's own movement list moves by, in cells: its `walk_*` lines (any speed) and nothing else; Err when it has
    /// a line this does not read as plain walking (a jump, a slide), which a test names and leaves out.
    fn firered_walk(text: &HashMap<String, Vec<String>>, label: &str) -> Result<(i32, i32), String> {
        let lines = text.get(label).ok_or_else(|| format!("{label}: not in the decompilation's scripts"))?;
        let (mut x, mut y) = (0, 0);
        for l in lines {
            let word = l.split_whitespace().next().unwrap_or("");
            if text.contains_key(&format!("macro:{word}")) {
                // A macro is its lines, read the same way.
                let (dx, dy) = firered_walk(text, &format!("macro:{word}")).map_err(|e| format!("{label}: {e}"))?;
                (x, y) = (x + dx, y + dy);
                continue;
            }
            let dir = |name: &str| word.strip_prefix(name).filter(|d| matches!(*d, "up" | "down" | "left" | "right"));
            let walking = ["walk_", "walk_slow_", "walk_slower_", "walk_fast_", "walk_faster_", "player_run_", "run_"].iter().find_map(|f| dir(f));
            match walking {
                Some("up") => y -= 1,
                Some("down") => y += 1,
                Some("left") => x -= 1,
                Some("right") => x += 1,
                _ if word.contains("jump") || word.contains("slide") || word.contains("diag") || word.contains("ride") => {
                    return Err(format!("{label}: {word}"));
                }
                _ => {}
            }
        }
        // A list with no step_end runs on into the label that follows it, as the bytes do (TrainerTower_Movement_SingleTrainerApproach is one
        // walk_left of four: RightKnockoutTrainerApproach and PushPlayerBack follow it, and the last has the step_end).
        if !lines.iter().any(|l| l == "step_end") {
            if let Some(next) = text.get(&format!("next:{label}")).and_then(|n| n.first()) {
                let (dx, dy) = firered_walk(text, next)?;
                (x, y) = (x + dx, y + dy);
            }
        }
        Ok((x, y))
    }

    /// Every movement list of FireRed's scripts (a label and its lines up to the next label), read from the decompilation.
    fn firered_movements() -> HashMap<String, Vec<String>> {
        fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(&p, out);
                } else if p.extension().is_some_and(|x| x == "inc" || x == "s") {
                    out.push(p);
                }
            }
        }
        let mut files = Vec::new();
        walk(std::path::Path::new("reference/pokefirered/data/maps"), &mut files);
        walk(std::path::Path::new("reference/pokefirered/data/scripts"), &mut files);
        let mut out = HashMap::new();
        for f in files {
            let Ok(text) = std::fs::read_to_string(&f) else { continue };
            let mut current: Option<(String, Vec<String>)> = None;
            for line in text.lines() {
                let t = line.trim();
                // A macro (walk_to_lab, walk_to_gym) is a list of lines of its own, kept as "macro:NAME".
                if let Some(name) = t.strip_prefix(".macro ") {
                    if let Some((n, l)) = current.take() {
                        out.insert(n, l);
                    }
                    current = Some((format!("macro:{}", name.split_whitespace().next().unwrap_or("")), Vec::new()));
                } else if t == ".endm" {
                    if let Some((n, l)) = current.take() {
                        out.insert(n, l);
                    }
                } else if let Some(name) = t.strip_suffix("::").or_else(|| t.strip_suffix(':')) {
                    if let Some((n, l)) = current.take() {
                        // The label this one's lines run on into when they stop without a step_end ("next:LABEL"; a macro has none).
                        if !n.starts_with("macro:") {
                            out.insert(format!("next:{n}"), vec![name.to_string()]);
                        }
                        out.insert(n, l);
                    }
                    current = Some((name.to_string(), Vec::new()));
                } else if let Some((_, lines)) = current.as_mut() {
                    if !t.is_empty() {
                        lines.push(t.to_string());
                    }
                }
            }
            if let Some((n, l)) = current {
                out.insert(n, l);
            }
        }
        out
    }

    /// The rule for every scene: a scripted walk starts where FireRed starts it, so it ends on FireRed's cell. Through the
    /// real path (the map's own tables, FireRed's script run command by command, the field's own object commands and
    /// movement), EVERY scene the story's maps can start from an OnFrame table or a trigger cell is run; each
    /// `applymovement`, of the player or of a person, must end on the start cell plus what FireRed's own movement list
    /// walks (read from the decompilation's text, not from the game's data). And the entry scripts place people before
    /// they are made: OAK is made at the lab's door (6,11), walks six up inside the room and is at his table (6,3) after
    /// the scene; the sign lady stands at (5,15), the old man lies across Viridian's road, and DAISY, whose script sets
    /// her movement type before her cell, sits at (5,4).
    #[test]
    fn every_scene_walks_to_firered_s_cell_and_entry_scripts_place_people_first() {
        use crate::field::{Host, Step, Vm};
        let (data, scripts, core) = (Data::source(), Scripts::source(), crate::core::Data::source());
        let world = World::load(&crate::game_data("world.json")).unwrap();
        let movements = firered_movements();
        assert!(movements.len() > 500, "the decompilation's scripts are read ({})", movements.len());
        let new_state = || {
            let mut state = State::new(&core, 42, 1234);
            let mut reset = Vm::start(&scripts, "EventScript_ResetAllMapFlags").unwrap();
            assert_eq!(reset.run(&scripts, &core, &mut state, 1024).unwrap(), Step::End);
            state
        };
        let label_of = |address: u32| scripts.labels.iter().find(|(_, a)| **a == address).map(|(l, _)| l.clone()).unwrap_or_default();
        let cell_of = |actors: &Actors, game: &Game, id: u16| -> Option<Cell> {
            if id == 0xff {
                Some(game.position)
            } else {
                actors.actors.iter().find(|a| a.object.local_id == id as u8 as u16 && a.present).map(|a| a.at)
            }
        };
        let (mut checked, mut left_out, mut wrong): (Vec<String>, Vec<String>, Vec<String>) = Default::default();
        // Runs a script as the field does; every applymovement is checked where its wait ends.
        let mut run = |state: &mut State, actors: &mut Actors, game: &mut Game, label: &str, until_player_walk: bool, seen: &mut dyn FnMut(&Actors)| {
            let mut vm = Vm::start(&scripts, label).unwrap();
            let mut pending: Vec<(u16, Cell, String)> = Vec::new();
            let around = Around { world: &world, frozen: true, selected: 0 };
            for _ in 0..4000 {
                actors.spawn_cleared(state);
                let step = match vm.run(&scripts, &core, state, 256) {
                    Ok(step) => step,
                    // A command the game does not have yet (beyond the story's first part): named, and left out.
                    Err(why) => {
                        left_out.push(format!("{label}: {why}"));
                        return;
                    }
                };
                // A message is read while the people finish what they were told (the field ticks them under it): the next movement is
                // given to people who are free, as FireRed's frames leave them.
                let finish = matches!(step, Step::End) || matches!(step, Step::Host(Host::WaitMovement { .. } | Host::Message(_)));
                if finish && !pending.is_empty() {
                    for _ in 0..8000 {
                        actors.tick(&scripts, game, &around).unwrap();
                        seen(actors);
                        if !actors.busy() {
                            break;
                        }
                    }
                    for (id, before, movement) in pending.drain(..) {
                        let Some(after) = cell_of(actors, game, id) else { continue };
                        match firered_walk(&movements, &movement) {
                            Ok((dx, dy)) if after == Cell(before.0 + dx, before.1 + dy) => checked.push(format!("{label}: {movement}")),
                            Ok((dx, dy)) => wrong.push(format!("{label}: {movement} for {id:#x}: from {before:?} FireRed ends on ({}, {}), the game on {after:?}", before.0 + dx, before.1 + dy)),
                            Err(why) => left_out.push(why),
                        }
                    }
                }
                match step {
                    Step::End => return,
                    Step::Budget => {}
                    Step::Host(Host::ApplyMovement { id, address, .. }) => {
                        if let Some(before) = cell_of(actors, game, id) {
                            pending.push((id, before, label_of(address)));
                        }
                        actors.apply(id, address, game);
                    }
                    Step::Host(Host::WaitMovement { id, .. }) => {
                        if until_player_walk && id == 0xff {
                            return;
                        }
                    }
                    Step::Host(Host::Object { command, id, values, .. }) => {
                        assert!(actors.command(state, &command, id, &values).unwrap(), "{command}");
                    }
                    Step::Host(_) => {}
                }
            }
            panic!("{label} did not end");
        };
        // A map entered: its people loaded, its OnTransition script run, then its people made.
        let enter = |run: &mut dyn FnMut(&mut State, &mut Actors, &mut Game, &str, bool, &mut dyn FnMut(&Actors)), state: &mut State, map: &str, saved: &[Template]| {
            let mut actors = Actors::default();
            actors.load(&data, map, state, saved).unwrap();
            let mut game = Game::new(&world, map);
            if let Some(address) = data.table(&scripts, map, 3, state).unwrap() {
                run(state, &mut actors, &mut game, &label_of(address), false, &mut |_| {});
                actors.make_from_templates(state);
            }
            (actors, game)
        };
        let at = |a: &Actors, local: u16| {
            let a = a.actors.iter().find(|a| a.object.local_id == local).unwrap();
            (a.present, a.at, a.facing)
        };
        // The entry scripts place people before they are made.
        let mut state = new_state();
        let (pallet, _) = enter(&mut run, &mut state, "pallet", &[]);
        assert_eq!(at(&pallet, 1), (true, Cell(5, 15), crate::NORTH), "the sign lady stands at the TRAINER TIPS sign");
        let (viridian, _) = enter(&mut run, &mut state, "viridian", &[]);
        let old_man = viridian.actors.iter().find(|a| a.object.at == Cell(21, 11)).expect("the old man's template is (21,11)");
        assert_eq!((old_man.present, old_man.at, old_man.facing), (true, Cell(21, 11), crate::SOUTH));
        let (home, _) = enter(&mut run, &mut state, "rival_home", &[]);
        let daisy = home.actors.iter().find(|a| a.object.script.ends_with("EventScript_Daisy")).unwrap();
        assert_eq!((daisy.present, daisy.at, daisy.facing), (true, Cell(5, 4), crate::EAST), "DAISY sits at the table");
        // The sign lady once the story has her at the route's entrance: she says her tip there (her trigger's scene), the
        // map is loaded again, and she is not there: FireRed loads her template from the header and her entry script has no
        // place for her once the variable says the tip was said, so she stands at (3,10), not in the way to Route 1.
        let mut state = new_state();
        state.events.flag_set(0x291); // FLAG_PALLET_LADY_NOT_BLOCKING_SIGN
        let (mut pallet, mut game) = enter(&mut run, &mut state, "pallet", &[]);
        assert_eq!(at(&pallet, 1), (true, Cell(12, 2), crate::SOUTH), "the sign lady waits at the route's entrance");
        run(&mut state, &mut pallet, &mut game, "PalletTown_EventScript_SignLadyTrigger", false, &mut |_| {});
        let mut saved: HashMap<String, Vec<Template>> = HashMap::new();
        saved.insert("pallet".into(), pallet.templates());
        forget_templates(&mut saved, "pallet");
        let (pallet, _) = enter(&mut run, &mut state, "pallet", saved.get("pallet").map_or(&[], Vec::as_slice));
        assert_eq!(at(&pallet, 1).1, Cell(3, 10), "after the tip and a new load she is at her own place, off the way to Route 1");
        // Every scene of every map: each OnFrame table entry, with its variable set, and each trigger cell.
        let mut maps: Vec<&String> = data.maps.keys().collect();
        maps.sort();
        let mut scenes = 0;
        let mut no_scripts: Vec<String> = Vec::new();
        for map in maps {
            let mut starts: Vec<(String, Option<(u16, u16)>, Cell)> = Vec::new();
            // A map whose scripts the game does not have (beyond the story's first part) has no scene to walk.
            let Ok(frame) = data.frame_scenes(&scripts, map) else {
                no_scripts.push(map.clone());
                continue;
            };
            for (var, value, address) in frame {
                starts.push((label_of(address), Some((var, value)), Game::new(&world, map).position));
            }
            for coord in &data.maps[map].coords {
                starts.push((coord.script.clone(), (coord.variable != 0).then_some((coord.variable, coord.value)), coord.at));
            }
            for (label, var, start) in starts {
                scenes += 1;
                let mut state = new_state();
                if let Some((var, value)) = var {
                    state.events.var_set(var, value).unwrap();
                }
                // Everyone the map keeps hidden is there to be walked (the story shows them before the scene).
                for o in &data.maps[map].objects {
                    if o.flag != 0 {
                        state.events.flag_clear(o.flag);
                    }
                }
                let (mut actors, mut game) = enter(&mut run, &mut state, map, &[]);
                game.position = start;
                let (mut lowest, mut inside, mut walked) = (i32::MAX, true, false);
                let until = label == "PalletTown_ProfessorOaksLab_ChooseStarterScene";
                run(&mut state, &mut actors, &mut game, &label, until, &mut |a| {
                    if until {
                        if let Some(o) = a.actors.iter().find(|o| o.object.local_id == 4).filter(|o| o.present) {
                            lowest = lowest.min(o.at.1);
                            inside &= (0..=12).contains(&o.at.0) && (0..=13).contains(&o.at.1);
                            walked |= o.at == Cell(6, 5);
                        }
                    }
                });
                if until {
                    // OAK is made at the door, walks six up inside the room, and is back at his table, FireRed's cell and way.
                    assert!(inside && walked && lowest >= 3, "OAK walked from (6,11) to (6,5), inside the room (x 0..12, y 0..13): lowest row {lowest}, reached (6,5) {walked}");
                    assert_eq!(at(&actors, 4), (true, Cell(6, 3), crate::SOUTH), "OAK is at his table after the scene");
                }
            }
        }
        println!("{scenes} scenes run, {} movements checked; left out: {left_out:?}; maps without scripts: {no_scripts:?}", checked.len());
        assert!(wrong.is_empty(), "a scripted walk ends off FireRed's cell:\n{}", wrong.join("\n"));
        assert!(scenes > 20 && checked.len() > 20, "{scenes} scenes, {} movements", checked.len());
    }

    /// CUT (0.12.0, T-3) through the player's own start: A on Vermilion's tree (19,24) from the cell below it. With the badge and
    /// a Pokemon that knows CUT FireRed's script asks, the field effect runs for the party slot of the Pokemon (`checkpartymove`,
    /// `setfieldeffectargument`, `bufferpartymonnick`, `buffermovename`), the tree's cut movement (0x69) plays and the tree is gone
    /// for the visit, its cell open; the map entered again brings it back (FLAG_TEMP_12 is a temporary flag). Without the badge, and
    /// with the badge but no Pokemon that knows CUT, the script ends at FireRed's one refusal.
    #[test]
    fn cut_on_a_tree_runs_the_script_removes_the_tree_for_the_visit_and_the_map_brings_it_back() {
        cut_on(World::load(&crate::game_data("world.json")).unwrap(), Data::source(), Cell(0, 0));
    }

    #[test]
    fn cut_on_a_made_zone_takes_the_tree_for_the_visit_and_entering_again_brings_it_back() {
        let by = Cell(1, 1);
        let world = crate::made_grids::laid(&World::load(&crate::game_data("world.json")).unwrap(), &["vermilion"], by);
        let mut data = Data::source();
        world.laid.as_deref().expect("laid").lay_actors(&mut data);
        cut_on(world, data, by);
    }

    /// Vermilion's tree, `by` cells further than FireRed's on a made zone.
    fn cut_on(world: World, data: Data, by: Cell) {
        use crate::field::{Host, Step};
        let scripts = Scripts::source();
        let core = crate::core::Data::source();
        let tree_cell = Cell(19, 24).offset(by);
        // One visit: A on the tree; the party and the badge as given; yes to the question. Returns what the script did.
        struct Visit {
            asked: bool,
            effect_slot: Option<i16>,
            cut_frames: u16,
            strings: [String; 3],
            lines: Vec<String>,
        }
        let visit = |state: &mut State, actors: &mut Actors, game: &mut Game, world: &mut World| -> Visit {
            // A Story game's people are the actors: the field puts the ones that are there on the map (`Actors::sync`) before A.
            actors.sync(world, state);
            game.interact_at(world, tree_cell);
            let (label, _) = game.pending_script.take().expect("A on the tree starts its script");
            assert_eq!(label, "EventScript_CutTree");
            // Modern, CUT on (the badge and the HM): no question, the effect itself (field_screen.rs, field_move::tree_visit).
            let lent = crate::field_move::tree_visit(&core, state);
            let tree = actors.actors.iter().find(|a| a.object.script == label && a.at == tree_cell && a.present).expect("the tree stands there").object.local_id;
            let label = lent.map_or(label, |(effect, _)| effect.to_string());
            state.events.var_set(0x800f, tree).unwrap();
            let mut vm = crate::field::Vm::start(&scripts, &label).unwrap();
            if let Some((_, who)) = lent {
                vm.field_effect_arguments[0] = who.slot() as i16;
                vm.lent = match who {
                    crate::field_move::Doer::Lent(species) => Some(species),
                    crate::field_move::Doer::Team(_) => None,
                };
            }
            let mut out = Visit { asked: false, effect_slot: None, cut_frames: 0, strings: Default::default(), lines: vec![] };
            for _ in 0..200 {
                match vm.run(&scripts, &core, state, 10_000).unwrap() {
                    Step::End => break,
                    Step::Budget => panic!("the script never ended"),
                    Step::Host(Host::Message(address)) => out.lines.push(scripts.text(address).unwrap().to_string()),
                    Step::Host(Host::Choice(_)) => {
                        out.asked = true;
                        state.events.var_set(0x800d, 1).unwrap();
                    }
                    Step::Host(Host::DoFieldEffect(2)) => out.effect_slot = Some(vm.field_effect_arguments[0]),
                    Step::Host(Host::ApplyMovement { id, address, .. }) => actors.apply(id, address, game),
                    Step::Host(Host::WaitMovement { .. }) => {
                        let hold = Hold { all: true, released: false };
                        for _ in 0..400 {
                            out.cut_frames = out.cut_frames.max(actors.cut_frames(tree).unwrap_or(0));
                            if !actors.moving(tree) {
                                break;
                            }
                            actors.tick(&scripts, game, &hold.around(&*world, true, tree)).unwrap();
                        }
                    }
                    Step::Host(Host::Object { command, id, .. }) if command == "removeobject" => actors.remove(id, state),
                    Step::Host(_) => {}
                }
            }
            out.strings = vm.strings.clone();
            out
        };
        let mut start = || {
            let mut state = State::new(&core, 1, 2);
            let mut mon = crate::core::Pokemon::create(&core, &mut state.rng, core.ids["SPECIES_BULBASAUR"], 20, 31, Some(0), crate::core::OtId::Player, state.trainer_id).unwrap();
            mon.nickname = Some("SKY".into());
            state.party = vec![mon];
            let mut game = Game::new(&world, "vermilion");
            game.position = Cell(19, 25).offset(by);
            game.facing = NORTH;
            game.field_scripts = true;
            let mut actors = Actors::default();
            actors.load(&data, "vermilion", &state, &[]).unwrap();
            (state, actors, game)
        };
        let standing = |actors: &Actors| actors.actors.iter().any(|a| a.at == tree_cell && a.object.script == "EventScript_CutTree" && a.present);
        // Without the badge: FireRed's refusal, no question, the tree stays.
        let (mut state, mut actors, mut game) = start();
        state.party[0].moves[1] = core.ids["MOVE_CUT"];
        let v = visit(&mut state, &mut actors, &mut game, &mut world.clone());
        assert!(!v.asked && v.effect_slot.is_none() && standing(&actors), "no badge: {:?}", v.lines);
        assert_eq!(v.lines.iter().map(|l| l.trim_end_matches('$').replace("\\n", " ").replace('\n', " ")).collect::<Vec<_>>(), ["This tree looks like it can be CUT down!"], "FireRed's one refusal");
        // With the badge but no Pokemon that knows CUT: the same refusal.
        let (mut state, mut actors, mut game) = start();
        state.events.flag_set(0x821);
        let v = visit(&mut state, &mut actors, &mut game, &mut world.clone());
        assert!(!v.asked && v.effect_slot.is_none() && standing(&actors), "no move: {:?}", v.lines);
        assert_eq!(v.lines.iter().map(|l| l.trim_end_matches('$').replace("\\n", " ").replace('\n', " ")).collect::<Vec<_>>(), ["This tree looks like it can be CUT down!"]);
        // With both: the question, the effect for party slot 0, the cut and the tree gone, its cell open.
        let (mut state, mut actors, mut game) = start();
        state.events.flag_set(0x821);
        state.party[0].moves[1] = core.ids["MOVE_CUT"];
        let v = visit(&mut state, &mut actors, &mut game, &mut world.clone());
        assert!(v.asked && v.effect_slot == Some(0), "asked {}, effect {:?}", v.asked, v.effect_slot);
        assert_eq!((v.strings[0].as_str(), v.strings[1].as_str()), ("SKY", "CUT"), "the nickname and the move name, buffered for FireRed's line");
        assert!(v.cut_frames > 0 && v.cut_frames < CUT_TREE_FRAMES, "the cut movement played ({} frames seen)", v.cut_frames);
        assert!(!standing(&actors), "the tree is gone");
        // Entering the map again clears the temporary flag: the tree is back.
        state.events.clear_temp();
        actors.load(&data, "vermilion", &state, &[]).unwrap();
        assert!(standing(&actors), "the tree is back when the map is entered again");

        // No HMs (FIELD-no-hms.md FH-15 to FH-18, the owner 2026-12-04): the technique is the player's. With the badge AND the HM given (in the BAG)
        // the same A on the tree cuts at once with no question (FH-5) and with no Pokemon that knows CUT: the first team Pokemon on FireRed's
        // learner list does it (here the Bulbasaur, which only could learn it), and with nobody on the list the technique's own default,
        // FARFETCH'D, is lent (slot 7, never in the team).
        let hm_given = |state: &mut State| assert!(state.bag.add(&core, &mut state.events, core.ids["ITEM_HM01"], 1));
        let (mut state, mut actors, mut game) = start();
        state.events.flag_set(0x821);
        hm_given(&mut state);
        let v = visit(&mut state, &mut actors, &mut game, &mut world.clone());
        // D-583: the Bulbasaur could learn CUT but was never taught it: it is not the doer, the default is lent.
        assert!(!v.asked && v.effect_slot == Some(crate::field_move::LENT_SLOT as i16), "a team Pokemon that could learn it but does not know it: the default is lent, no question: asked {}, effect {:?}", v.asked, v.effect_slot);
        assert!(!standing(&actors), "the tree is gone");
        // The same team with the Bulbasaur taught CUT: it does it itself.
        let (mut state, mut actors, mut game) = start();
        state.events.flag_set(0x821);
        hm_given(&mut state);
        state.party[0].moves[1] = core.ids["MOVE_CUT"];
        let v = visit(&mut state, &mut actors, &mut game, &mut world.clone());
        assert!(!v.asked && v.effect_slot == Some(0), "a team Pokemon that knows it does it: asked {}, effect {:?}", v.asked, v.effect_slot);
        let cut_machine = 50; // CanMonLearnTMHM counts HM01 as 50
        let cannot = *core.tmhm_learnsets.keys().filter(|s| !core.can_learn_tmhm(**s, cut_machine)).min().expect("a kind that cannot learn CUT");
        let (mut state, mut actors, mut game) = start();
        state.party[0].species = cannot;
        state.events.flag_set(0x821);
        hm_given(&mut state);
        let v = visit(&mut state, &mut actors, &mut game, &mut world.clone());
        assert!(!v.asked && v.effect_slot == Some(crate::field_move::LENT_SLOT as i16), "nobody on the list: the lent default: effect {:?}", v.effect_slot);
        assert!(v.cut_frames > 0 && !standing(&actors), "the tree is cut all the same");
        assert_eq!(state.party.len(), 1, "a lent Pokemon never enters the team");
        // Refused: the HM alone (no badge), the badge alone (no HM): FireRed's one line, no question, the tree stays.
        let (mut state, mut actors, mut game) = start();
        state.party[0].species = cannot;
        hm_given(&mut state);
        let v = visit(&mut state, &mut actors, &mut game, &mut world.clone());
        assert!(!v.asked && v.effect_slot.is_none() && standing(&actors), "no badge: {:?}", v.lines);
        let (mut state, mut actors, mut game) = start();
        state.party[0].species = cannot;
        state.events.flag_set(0x821);
        let v = visit(&mut state, &mut actors, &mut game, &mut world.clone());
        assert!(!v.asked && v.effect_slot.is_none() && standing(&actors), "no HM: {:?}", v.lines);
        // FH-14: under FireRed original none of it. With the badge and the HM, no Pokemon that knows CUT: FireRed's refusal; one that knows
        // it: FireRed's question, FireRed's own words and the Pokemon's slot.
        let original = |state: &mut State| state.rules = Some(crate::core::Rules::firered());
        let (mut state, mut actors, mut game) = start();
        original(&mut state);
        state.events.flag_set(0x821);
        hm_given(&mut state);
        let v = visit(&mut state, &mut actors, &mut game, &mut world.clone());
        assert!(!v.asked && v.effect_slot.is_none() && standing(&actors), "FireRed original, nobody knows CUT: {:?}", v.lines);
        let (mut state, mut actors, mut game) = start();
        original(&mut state);
        state.events.flag_set(0x821);
        hm_given(&mut state);
        state.party[0].moves[1] = core.ids["MOVE_CUT"];
        let v = visit(&mut state, &mut actors, &mut game, &mut world.clone());
        assert!(v.asked && v.effect_slot == Some(0), "FireRed original, a Pokemon that knows CUT: the question");
        assert_eq!((v.strings[0].as_str(), v.strings[1].as_str()), ("SKY", "CUT"));
    }

    /// ROCK SMASH (0.23.0) through the player's own start: A on a breakable rock of Rock Tunnel's B1F from the cell below it. FireRed's
    /// own script (data/scripts/field_moves.inc EventScript_RockSmash) gates it with BADGE06 and a party Pokemon that knows the move, asks,
    /// runs the effect for that party slot, plays the break (movement 0x68), removes the rock and asks the field for the rock smash
    /// encounter (`special RockSmashWildEncounter`). With no badge: the one refusal. Modern: the badge and HM06 are the technique, no
    /// question, FH-17's Pokemon (nobody on the list: the default, lent) and the same effect script as the card's.
    #[test]
    fn rock_smash_runs_the_script_breaks_the_rock_and_asks_for_the_encounter_under_both_presets() {
        use crate::field::{Host, Step};
        let mut world = World::load(&crate::game_data("world.json")).unwrap();
        let data = Data::source();
        let scripts = Scripts::source();
        let core = crate::core::Data::source();
        let map = "rock_tunnel_b1f";
        let rock = data.maps[map].objects.iter().find(|o| o.script == "EventScript_RockSmash").expect("a rock on the map");
        let rock_cell = rock.at;
        struct Visit {
            asked: bool,
            effect_slot: Option<i16>,
            break_frames: u16,
            encounter_asked: bool,
            strings: [String; 3],
            lines: Vec<String>,
        }
        let visit = |state: &mut State, actors: &mut Actors, game: &mut Game, world: &mut World| -> Visit {
            actors.sync(world, state);
            game.interact_at(world, rock_cell);
            let (label, _) = game.pending_script.take().expect("A on the rock starts its script");
            assert_eq!(label, "EventScript_RockSmash");
            let lent = crate::field_move::rock_visit(&core, state);
            let id = actors.actors.iter().find(|a| a.object.script == label && a.at == rock_cell && a.present).expect("the rock stands there").object.local_id;
            let label = lent.map_or(label, |(effect, _)| effect.to_string());
            state.events.var_set(0x800f, id).unwrap();
            let mut vm = crate::field::Vm::start(&scripts, &label).unwrap();
            if let Some((_, who)) = lent {
                vm.field_effect_arguments[0] = who.slot() as i16;
                vm.lent = match who {
                    crate::field_move::Doer::Lent(species) => Some(species),
                    crate::field_move::Doer::Team(_) => None,
                };
            }
            let mut out = Visit { asked: false, effect_slot: None, break_frames: 0, encounter_asked: false, strings: Default::default(), lines: vec![] };
            for _ in 0..200 {
                match vm.run(&scripts, &core, state, 10_000).unwrap() {
                    Step::End => break,
                    Step::Budget => panic!("the script never ended"),
                    Step::Host(Host::Message(address)) => out.lines.push(scripts.text(address).unwrap().to_string()),
                    Step::Host(Host::Choice(_)) => {
                        out.asked = true;
                        state.events.var_set(0x800d, 1).unwrap();
                    }
                    Step::Host(Host::DoFieldEffect(37)) => out.effect_slot = Some(vm.field_effect_arguments[0]),
                    Step::Host(Host::ApplyMovement { id, address, .. }) => actors.apply(id, address, game),
                    Step::Host(Host::WaitMovement { .. }) => {
                        let hold = Hold { all: true, released: false };
                        for _ in 0..400 {
                            out.break_frames = out.break_frames.max(actors.cut_frames(id).unwrap_or(0));
                            if !actors.moving(id) {
                                break;
                            }
                            actors.tick(&scripts, game, &hold.around(&world, true, id)).unwrap();
                        }
                    }
                    Step::Host(Host::Object { command, id, .. }) if command == "removeobject" => actors.remove(id, state),
                    Step::Host(Host::Special { name, .. }) if name == "RockSmashWildEncounter" => {
                        out.encounter_asked = true;
                        state.events.var_set(0x800d, 0).unwrap();
                    }
                    Step::Host(_) => {}
                }
            }
            out.strings = vm.strings.clone();
            out
        };
        let fixed = world.clone();
        let start = || {
            let mut state = State::new(&core, 1, 2);
            let mut mon = crate::core::Pokemon::create(&core, &mut state.rng, core.ids["SPECIES_MACHOP"], 20, 31, Some(0), crate::core::OtId::Player, state.trainer_id).unwrap();
            mon.nickname = Some("SKY".into());
            state.party = vec![mon];
            let mut game = Game::new(&fixed, map);
            game.position = Cell(rock_cell.0, rock_cell.1 + 1);
            game.facing = NORTH;
            game.field_scripts = true;
            let mut actors = Actors::default();
            actors.load(&data, map, &state, &[]).unwrap();
            (state, actors, game)
        };
        let standing = |actors: &Actors| actors.actors.iter().any(|a| a.at == rock_cell && a.object.script == "EventScript_RockSmash" && a.present);
        let badge06 = 0x820 + 5;
        let original = |state: &mut State| state.rules = Some(crate::core::Rules::firered());
        // FireRed original, the badge and a Pokemon that knows it: the question, the effect for slot 0, the break, the rock gone, the encounter asked.
        let (mut state, mut actors, mut game) = start();
        original(&mut state);
        state.events.flag_set(badge06);
        state.party[0].moves[1] = core.ids["MOVE_ROCK_SMASH"];
        let v = visit(&mut state, &mut actors, &mut game, &mut world);
        assert!(v.asked && v.effect_slot == Some(0) && v.encounter_asked, "asked {}, effect {:?}, encounter {}", v.asked, v.effect_slot, v.encounter_asked);
        assert_eq!((v.strings[0].as_str(), v.strings[1].as_str()), ("SKY", "ROCK SMASH"));
        assert!(v.break_frames > 0 && v.break_frames < CUT_TREE_FRAMES && !standing(&actors), "the rock broke ({} frames seen) and is gone", v.break_frames);
        // Without the badge (BADGE06 is the one FireRed reads), or with it and nobody who knows the move: the one refusal; the rock stays.
        for (badge, knows) in [(false, true), (true, false)] {
            let (mut state, mut actors, mut game) = start();
            original(&mut state);
            state.events.flag_set(0x824);
            if badge {
                state.events.flag_set(badge06);
            }
            if knows {
                state.party[0].moves[1] = core.ids["MOVE_ROCK_SMASH"];
            }
            let v = visit(&mut state, &mut actors, &mut game, &mut world);
            assert!(!v.asked && v.effect_slot.is_none() && !v.encounter_asked && standing(&actors), "badge {badge}, knows {knows}: {:?}", v.lines);
            assert!(v.lines.len() == 1 && v.lines[0].starts_with("It's a rugged rock"), "FireRed's one refusal: {:?}", v.lines);
        }
        // Modern, BADGE06 and HM06 in the bag: no question; a team Pokemon that can learn it (the Machop), else the lent default (RHYHORN).
        let hm_given = |state: &mut State| assert!(state.bag.add(&core, &mut state.events, core.ids["ITEM_HM06"], 1));
        let (mut state, mut actors, mut game) = start();
        state.events.flag_set(badge06);
        hm_given(&mut state);
        let v = visit(&mut state, &mut actors, &mut game, &mut world);
        assert!(!v.asked && v.effect_slot == Some(crate::field_move::LENT_SLOT as i16) && v.encounter_asked && !standing(&actors), "Modern, a team Pokemon that could learn it but does not know it (D-583): the default is lent: asked {}, effect {:?}", v.asked, v.effect_slot);
        let (mut state, mut actors, mut game) = start();
        state.events.flag_set(badge06);
        hm_given(&mut state);
        state.party[0].moves[1] = core.ids["MOVE_ROCK_SMASH"];
        let v = visit(&mut state, &mut actors, &mut game, &mut world);
        assert!(!v.asked && v.effect_slot == Some(0) && v.encounter_asked && !standing(&actors), "Modern, a team Pokemon that knows it: asked {}, effect {:?}", v.asked, v.effect_slot);
        let cannot = *core.tmhm_learnsets.keys().filter(|s| !core.can_learn_tmhm(**s, 55)).min().expect("a kind that cannot learn ROCK SMASH");
        let (mut state, mut actors, mut game) = start();
        state.party[0].species = cannot;
        state.events.flag_set(badge06);
        hm_given(&mut state);
        let v = visit(&mut state, &mut actors, &mut game, &mut world);
        assert!(!v.asked && v.effect_slot == Some(crate::field_move::LENT_SLOT as i16) && v.encounter_asked && !standing(&actors), "Modern, the lent default: {:?}", v.effect_slot);
        assert_eq!(state.party.len(), 1, "a lent Pokemon never enters the team");
        // Modern without the HM (or without the badge): the refusal, the rock stays.
        let (mut state, mut actors, mut game) = start();
        state.events.flag_set(badge06);
        let v = visit(&mut state, &mut actors, &mut game, &mut world);
        assert!(!v.asked && v.effect_slot.is_none() && standing(&actors), "no HM: {:?}", v.lines);
    }

    /// RUNNING SHOES by preset (the owner's choice, 2026-12-04): the aide's scene in Pewter City is FireRed's own, and under Modern it never
    /// plays. Through the real lookup (Map::coord_at, the one the field asks): BROCK's win sets the scene variable to 1 and shows the aide
    /// (PewterCity_Gym/scripts.inc 16 and 18); under FireRed original the three trigger cells (46,21), (46,22), (46,23) fire the aide's own
    /// scripts and the aide stands; under Modern, where the rules have given the shoes (FLAG_SYS_B_DASH, the rule every frame asks), no
    /// cell fires and he is gone, whatever order BROCK's win and the grant came in.
    #[test]
    fn the_aide_s_trigger_cells_fire_under_firered_original_and_never_under_modern() {
        use crate::field::{Step, Vm};
        use crate::core::{Rules, FLAG_HIDE_PEWTER_CITY_RUNNING_SHOES_GUY, VAR_MAP_SCENE_PEWTER_CITY};
        let (data, scripts, core) = (Data::source(), Scripts::source(), crate::core::Data::source());
        let pewter = &data.maps["pewter"];
        let aide = pewter.objects.iter().find(|o| o.script == "PewterCity_EventScript_RunningShoesAide").expect("the aide is on the map");
        assert_eq!(aide.flag, FLAG_HIDE_PEWTER_CITY_RUNNING_SHOES_GUY, "FireRed's hide flag");
        let cells = [(Cell(46, 21), "PewterCity_EventScript_RunningShoesAideTriggerTop"), (Cell(46, 22), "PewterCity_EventScript_RunningShoesAideTriggerMid"), (Cell(46, 23), "PewterCity_EventScript_RunningShoesAideTriggerBottom")];
        for (rules, scene) in [(Rules::firered(), true), (Rules::modern(), false)] {
            for grant_first in [false, true] {
                let mut state = State::new(&core, 42, 1234);
                let mut reset = Vm::start(&scripts, "EventScript_ResetAllMapFlags").unwrap();
                assert_eq!(reset.run(&scripts, &core, &mut state, 1024).unwrap(), Step::End);
                state.rules = Some(rules);
                assert!(!aide.here(&state), "the aide is hidden until BROCK is beaten");
                if grant_first {
                    state.follow_running_shoes();
                }
                // BROCK's win, as PewterCity_Gym's script does it (a variable, a flag), then the frame's rule.
                state.events.var_set(VAR_MAP_SCENE_PEWTER_CITY, 1).unwrap();
                state.events.flag_clear(FLAG_HIDE_PEWTER_CITY_RUNNING_SHOES_GUY);
                state.follow_running_shoes();
                for (cell, label) in cells {
                    let fired = pewter.coord_at(cell, 3, &state).unwrap().map(|c| c.script.as_str());
                    assert_eq!(fired, scene.then_some(label), "{rules:?} grant first {grant_first}: {cell:?}");
                }
                assert_eq!(aide.here(&state), scene, "{rules:?}: the aide stands only where his scene plays");
                assert_eq!(state.has_running_shoes(), !scene, "{rules:?}: the flag is the player's only without the scene");
            }
        }
    }

    /// A boulder pushed is moved to the end of its step whatever the room is doing: with a script's lock or words open (the room's people
    /// stand still) the step was never counted down, the boulder stayed half-moved ("leaving" its old cell) for good, and the push's own
    /// test (a boulder that is not leaving) could never pass again (Victory Road 3F's switch boulder).
    #[test]
    fn a_pushed_boulder_always_ends_its_step_even_while_the_room_is_held() {
        let data = Data::source();
        let scripts = Scripts::source();
        let mut world = World::load(&crate::game_data("world.json")).unwrap();
        let mut actors = Actors::default();
        actors.load_fixture(&data, "victory_road_3f", &mut world);
        let mut game = Game::new(&world, "victory_road_3f");
        let b = actors.actors.iter().position(|a| a.object.script == "EventScript_StrengthBoulder" && a.present).expect("a boulder");
        let from = actors.actors[b].at;
        assert!(actors.push_boulder(from, WEST));
        for _ in 0..200 {
            let around = Around { world: &world, frozen: true, selected: 0 };
            actors.tick(&scripts, &mut game, &around).unwrap();
        }
        actors.sync_fixture(&mut world);
        let a = &actors.actors[b];
        assert_eq!(a.at, from.offset(WEST));
        assert!(!a.walk.stepping() && a.also().is_none(), "the push never ended: still leaving {:?}", a.also());
    }
}
