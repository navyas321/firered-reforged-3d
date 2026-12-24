//! What each FireRed metatile is (room-kinds.json): the kind of a cell.

use crate::{Cell, Map, Warp, LANE};
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;
use crate::floor_geom::{Rect, Side};
use crate::stair_lanes::*;
use crate::open_sky::*;
use crate::furniture_plan::*;

/// The kind table (FA-5), made by tools/make_room_kinds.py.
pub const KINDS_JSON: &str = include_str!("../room-kinds.json");

/// The rooms built and the corrections table (FA-13).
pub const ROOMS_JSON: &str = include_str!("../rooms.json");

/// Where a metatile number becomes the second tileset's own.
pub(crate) const PRIMARY_COUNT: u16 = 0x280;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    /// Built from the grid: walls, floor, ways through.
    Structure,
    /// Hung flat on the wall it is drawn on (a window, a picture, a notice): blocks nothing of its own.
    Wall,
    /// A thing standing on its cells.
    Piece,
    /// Not named yet (FA-11): a room that holds one is not built.
    Unclear,
    /// RC-15: a floor covering (a rug) laid exactly on its cells; one walks on it.
    Cover,
    /// RC-15a: a seat on a cell one walks on: a flat cushion laid on its own cell.
    Cushion,
}

#[derive(Clone, Debug)]
pub struct KindInfo {
    pub class: Class,
    /// FA-8: one stands on it where FireRed lets one walk (a bed's head and middle).
    pub stand: bool,
    /// RC-19 (i): a kind that repeats: whole pieces side by side fill its cells.
    pub repeat: bool,
    /// The words of Let's Go's piece and part names that are this kind, best first.
    pub letsgo: Vec<String>,
}

pub struct Kinds {
    /// Tileset folder (pret's, as world.json names it) -> (first metatile number, how many it has).
    pub tilesets: HashMap<String, (u16, u16)>,
    pub by_metatile: HashMap<(String, u16), String>,
    pub kinds: HashMap<String, KindInfo>,
    /// walkable-furniture: metatiles that are a part of a thing (its top, foot or side): no piece of their own on a walked cell.
    pub parts: HashSet<(String, u16)>,
    /// The upper metatile of a thing two cells high ("things"): on a walked cell the chair below draws it.
    pub tops: HashSet<(String, u16)>,
}

pub(crate) fn parse_kinds(text: &str) -> Kinds {
    let v: serde_json::Value = serde_json::from_str(text).expect("room-kinds.json");
    let tilesets = v["tilesets"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(k, t)| (k.clone(), (t["first"].as_u64().unwrap_or(0) as u16, t["count"].as_u64().unwrap_or(0) as u16)))
        .collect();
    let mut by_metatile = HashMap::new();
    for row in v["rows"].as_array().into_iter().flatten() {
        let ts = row["tileset"].as_str().unwrap_or_default().to_string();
        let kind = row["kind"].as_str().unwrap_or_default().to_string();
        for id in row["ids"].as_array().into_iter().flatten().filter_map(|i| i.as_str()) {
            by_metatile.insert((ts.clone(), u16::from_str_radix(id, 16).unwrap_or(u16::MAX)), kind.clone());
        }
    }
    let kinds = v["kinds"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(k, i)| {
            let class = match i["class"].as_str() {
                Some("structure") => Class::Structure,
                Some("wall") => Class::Wall,
                Some("piece") => Class::Piece,
                Some("cover") => Class::Cover,
                Some("cushion") => Class::Cushion,
                _ => Class::Unclear,
            };
            let letsgo = i["letsgo"].as_array().into_iter().flatten().filter_map(|w| w.as_str().map(String::from)).collect();
            (k.clone(), KindInfo { class, stand: i["stand"].as_bool().unwrap_or(false), repeat: i["repeat"].as_bool().unwrap_or(false), letsgo })
        })
        .collect();
    let ids = |ts: &serde_json::Value, ids: &serde_json::Value| -> Vec<(String, u16)> {
        let ts = ts.as_str().unwrap_or_default();
        ids.as_array().into_iter().flatten().filter_map(|i| i.as_str()).map(|i| (ts.to_string(), u16::from_str_radix(i, 16).unwrap_or(u16::MAX))).collect()
    };
    let parts = v["parts"].as_array().into_iter().flatten().flat_map(|p| ids(&p["tileset"], &p["ids"])).collect();
    let tops = v["things"].as_array().into_iter().flatten().filter(|t| t["ids"].as_array().is_some_and(|r| r.len() == 2)).flat_map(|t| ids(&t["tileset"], &t["ids"][0])).collect();
    Kinds { tilesets, by_metatile, kinds, parts, tops }
}

pub fn kinds() -> &'static Kinds {
    static K: OnceLock<Kinds> = OnceLock::new();
    K.get_or_init(|| parse_kinds(KINDS_JSON))
}

#[derive(Clone, Debug)]
pub struct Room {
    /// FireRed's map name (pret's), as `Map::source`.
    pub map: String,
    /// The Let's Go room of the same place, folder/model.
    pub letsgo: String,
    pub building: String,
    /// Empty for a built room; otherwise why it is not built yet ("candidates", or "left: <fixture and reason>"),
    /// named by RC-9's count.
    pub status: String,
    /// RC-24: a room the newest release shipped as built is never taken back by a new rule: RC-19's bound lists its squeeze
    /// as a fault to fix and the room stays built. The set is "the rooms the newest release shipped as built" and grows
    /// with every release (0.10.3 shipped these ten).
    pub released: bool,
    /// A released room shipped before RC-11n keeps its plan without the long-piece turn; one that shipped after it (0.10.5's
    /// Gym and two Marts) shipped WITH the turn, so its plan keeps it. Only read for a released room.
    pub turned: bool,
    /// RC-27: ways through that carry no doormat (a hole in a broken wall: Cerulean's burgled house), drawn as the broken wall
    /// (`is_broken_wall`).
    pub bare: Vec<Cell>,
    /// The room is drawn as one whole Let's Go scene (the S.S. Anne's deck): `scene_stands` says whether the import's census leaves no walkable cell of it without ground.
    pub scene: bool,
    /// room-low-blocks (c): a room with no ceiling and no back wall (a roof): every wall cell is a parapet, never a full-height wall.
    pub roof: bool,
    /// trainer-tower-roof-block (BUG-2f7c85f3): what the walls' picture is multiplied by (linear), where FireRed draws them another colour than Let's Go's.
    pub wall_tint: Option<[f32; 3]>,
}

#[derive(Clone, Debug)]
pub struct Correction {
    pub map: String,
    pub at: Cell,
    /// The kind chosen by hand for the piece on this cell, when the table's is not the one to use.
    pub kind: Option<String>,
    /// The Let's Go piece chosen by hand (folder/model:bone), for the importer.
    pub piece: Option<String>,
    pub why: String,
}

pub struct Rooms {
    pub rooms: Vec<Room>,
    pub corrections: Vec<Correction>,
    /// (map, kind) of the table's `made_by_rule` rows: the piece is made by rule, so no shipped piece holds its cells.
    pub made: Vec<(String, String)>,
}

pub(crate) fn parse_rooms(text: &str) -> Rooms {
    let v: serde_json::Value = serde_json::from_str(text).expect("rooms.json");
    let s = |x: &serde_json::Value| x.as_str().unwrap_or_default().to_string();
    let rooms = v["rooms"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|r| Room { map: s(&r["map"]), letsgo: s(&r["letsgo"]), building: s(&r["building"]), status: s(&r["status"]), released: r["released"].as_bool().unwrap_or(false), turned: r["turned"].as_bool().unwrap_or(false), scene: r["scene"].as_bool().unwrap_or(false), roof: r["roof"].as_bool().unwrap_or(false), wall_tint: r["wall_tint"].as_array().map(|c| [0, 1, 2].map(|i| c.get(i).and_then(|v| v.as_f64()).unwrap_or(1.) as f32)), bare: r["bare"].as_array().into_iter().flatten().map(|c| Cell(c[0].as_i64().unwrap_or(-1) as i32, c[1].as_i64().unwrap_or(-1) as i32)).collect() })
        .collect();
    let corrections = v["corrections"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|r| Correction {
            map: s(&r["map"]),
            at: Cell(r["at"][0].as_i64().unwrap_or(-1) as i32, r["at"][1].as_i64().unwrap_or(-1) as i32),
            kind: r["kind"].as_str().map(String::from),
            piece: r["piece"].as_str().map(String::from),
            why: s(&r["why"]),
        })
        .collect();
    let made = v["made_by_rule"].as_array().into_iter().flatten().map(|r| (s(&r["map"]), s(&r["kind"]))).collect();
    Rooms { rooms, corrections, made }
}

pub fn rooms() -> &'static Rooms {
    static R: OnceLock<Rooms> = OnceLock::new();
    R.get_or_init(|| parse_rooms(ROOMS_JSON))
}

/// What stands on a cell, by the kind table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CellKind {
    /// Plain floor: no behaviour, no collision (FireRed's walkable chairs and rugs are this too).
    Plain,
    Kind(String),
    /// A fixture cell whose metatile has no row (FA-5: it stops its room).
    Missing(u16),
}

/// An open cell of FireRed's that no one can step on: plain (not a fixture: no behaviour, no collision) and every cell beside it blocked or
/// off the map. FireRed leaves such a cell open where it draws something over a wall (a Pokemon Center's plant top at (1,0)) because the
/// player can never reach it; a room in three dimensions draws it as the wall it stands in when its north is wall (`plan`).
pub fn sealed(map: &Map, c: Cell) -> bool {
    if !map.shipped_walkable(c) {
        return false;
    }
    // (what FireRed gives a behaviour of its own and draws as a wall thing is wall all the same where no one gets to it: the Cerulean Gym's lamps
    // carry water's behaviour, frdraw CeruleanCity_Gym's back wall)
    if is_fixture(map, c) {
        return kinds().by_metatile.get(&metatile(map, c)).and_then(|k| kinds().kinds.get(k)).is_some_and(|i| i.class == Class::Wall) && pocket(map, c).is_some();
    }
    [Cell(0, 1), Cell(0, -1), Cell(1, 0), Cell(-1, 0)].iter().all(|d| !map.shipped_walkable(c.offset(*d))) || walled_off(map, c)
}

/// The same for open cells side by side: the ones joined to `c` hold no warp and no person, so no one gets there, and FireRed draws something
/// of the wall on one of them (Pewter Gym's four windows stand in an open row of five).
pub(crate) fn walled_off(map: &Map, c: Cell) -> bool {
    pocket(map, c).is_some_and(|joined| joined.iter().any(|&j| !is_fixture(map, j) && kinds().by_metatile.get(&metatile(map, j)).and_then(|k| kinds().kinds.get(k)).is_some_and(|i| i.class == Class::Wall)))
}

/// The open cells joined to `c`, where they are few and hold no warp and no person: no one gets there.
pub(crate) fn pocket(map: &Map, c: Cell) -> Option<Vec<Cell>> {
    let (mut joined, mut i) = (vec![c], 0);
    while i < joined.len() {
        let at = joined[i];
        if map.warps.iter().any(|w| w.at == at) || map.npcs.iter().any(|n| n.at == at) {
            return None;
        }
        for d in [Cell(0, 1), Cell(0, -1), Cell(1, 0), Cell(-1, 0)] {
            let o = at.offset(d);
            if map.shipped_walkable(o) && !joined.contains(&o) {
                // (a floor is larger than any wall's open row: the flood ends there)
                if joined.len() > 8 {
                    return None;
                }
                joined.push(o);
            }
        }
        i += 1;
    }
    Some(joined)
}

/// The fixture rule of the facts (research/furniture-facts.md): a cell counts when its behaviour is not
/// MB_NORMAL or its collision bits are set.
pub fn is_fixture(map: &Map, c: Cell) -> bool {
    // Read as shipped: a gate a script opens (setmetatile) is still the room's fixture, so the room keeps its Let's Go look.
    map.in_bounds(c) && (map.shipped_behavior(c) != 0 || (map.shipped_cell(c) >> 10) & 3 != 0)
}

/// The Pokemon Mansion's columns are two or three cells high: the top tile (2bd) is also where any wall ends, so it is a column's only over a column's
/// shaft (2c5) or foot (2cd).
pub(crate) fn column_top(map: &Map, c: Cell) -> bool {
    let below = Cell(c.0, c.1 + 1);
    let of = |c: Cell, ids: &[u16]| {
        let (ts, id) = metatile(map, c);
        ts == "secondary/pokemon_mansion" && ids.contains(&id)
    };
    of(c, &[0x2bd]) && map.in_bounds(below) && of(below, &[0x2c5, 0x2cd])
}

/// The metatile of a cell and its tileset's folder.
pub fn metatile(map: &Map, c: Cell) -> (String, u16) {
    let mid = map.shipped_cell(c) & 0x3ff;
    let ts = map.tilesets.get(usize::from(mid >= PRIMARY_COUNT)).cloned().unwrap_or_default();
    (ts, mid)
}

/// The kind the cell's metatile NOW has in the room's kind table (a script's setmetatile changes it; `cell_kind` reads the shipped one).
pub fn kind_now(map: &Map, c: Cell) -> Option<String> {
    let mid = map.cell(c) & 0x3ff;
    let ts = map.tilesets.get(usize::from(mid >= PRIMARY_COUNT)).cloned().unwrap_or_else(|| panic!("{}: no tileset for metatile {mid:#x}", map.id));
    kinds().by_metatile.get(&(ts, mid)).cloned()
}

/// The kinds that are a thing standing in the room wherever FireRed draws them, on a blocked cell or a walked one.
// (no "network machine": one walks on none, and the one walked cell the table calls so is a Center 2F's wall corner, metatile 320, One Island's machine's too)
pub const WALKED_FURNITURE: [&str; 14] = ["telephone", "chair", "stool", "sofa", "deck chair", "bed", "desk", "display case", "register", "plant", "boxes", "game console", "machine", "bicycle parts"];

/// walkable-furniture (owner 12-21): furniture one walks on is furniture all the same, under its own kind name ("walked chair"), so no piece a room
/// shipped changes. A walked cell over a blocked cell of the same kind is that piece's top: the piece's own height draws it.
/// One right under a blocked cell of the same kind is that piece's foot, drawn by the piece behind it: no second thing (`is_foot`). A machine's foot lies
/// under a computer too (the Pokemon Mansion's cabinets: FireRed draws both down to the same base tiles).
pub(crate) fn under_its_own(n: &str, above: Option<&str>) -> bool {
    above == Some(n) || (n == "machine" && above == Some("computer"))
}

pub(crate) fn is_foot(map: &Map, c: Cell) -> bool {
    let named = |c: Cell| kinds().by_metatile.get(&metatile(map, c)).map(String::as_str);
    let above = Cell(c.0, c.1 - 1);
    let n = named(c).filter(|n| WALKED_FURNITURE.contains(n));
    n.is_some_and(|n| map.shipped_walkable(c) && map.in_bounds(above) && !map.shipped_walkable(above) && under_its_own(n, named(above)))
}

pub(crate) fn walked_kind(map: &Map, c: Cell) -> Option<String> {
    let named = |c: Cell| kinds().by_metatile.get(&metatile(map, c)).map(String::as_str);
    let below = Cell(c.0, c.1 + 1);
    let n = named(c).filter(|n| WALKED_FURNITURE.contains(n))?;
    let key = metatile(map, c);
    if kinds().parts.contains(&key) || (n == "chair" && kinds().tops.contains(&key)) || is_foot(map, c) {
        return None;
    }
    let top = map.in_bounds(below) && !map.shipped_walkable(below) && named(below) == Some(n);
    (!top).then(|| format!("{WALKED}{n}"))
}

pub fn cell_kind(map: &Map, c: Cell) -> CellKind {
    if !is_fixture(map, c) {
        // RC-15: a rug or a chair at a table is a plain cell in FireRed's data, named by its metatile.
        let walk_on = kinds()
            .by_metatile
            .get(&metatile(map, c))
            // (and what hangs on a cell no one can step on: the Celadon and Cinnabar Gyms' crests are on open, sealed cells)
            // (a mark painted in the floor is walked over: the Celadon Gym's flowers, the burgled house's tracks)
            .filter(|k| *k == "floor mark" || kinds().kinds.get(*k).is_some_and(|i| matches!(i.class, Class::Cover | Class::Cushion) || i.class == Class::Wall && sealed(map, c)));
        if let Some(k) = walk_on {
            return CellKind::Kind(k.clone());
        }
        return walked_kind(map, c).map_or(CellKind::Plain, CellKind::Kind);
    }
    if let Some(k) = rooms().corrections.iter().find(|k| k.map == map.source && k.at == c).and_then(|k| k.kind.clone()) {
        return CellKind::Kind(k);
    }
    // FireRed's behaviour names a counter, whatever its metatile looks like: MB_COUNTER (metatile_behaviors.h:91, 0x80) is the cell one talks
    // across (field_control_avatar.c:432-446 GetInteractedObjectEventScript: on MetatileBehavior_IsCounter, metatile_behavior.c:390-396, it
    // takes the person one cell beyond). The Saffron gates' long side counters are
    // metatile 28d of generic_building_2, which the kind table, by its picture, calls a gatehouse wall.
    if map.shipped_behavior(c) == crate::MB_COUNTER {
        return CellKind::Kind("counter".to_string());
    }
    let key = metatile(map, c);
    if column_top(map, c) {
        return CellKind::Kind("pillar".to_string());
    }
    // A walked cell FireRed gives a behaviour of its own (a sofa one walks on from the front) is walked furniture too. A kind one stands on already
    // takes its walked cells (FA-8), so it keeps its own name and no shipped plan changes.
    if map.shipped_walkable(c) && !kinds().by_metatile.get(&key).and_then(|k| kinds().kinds.get(k)).is_some_and(|i| i.stand) {
        if let Some(k) = walked_kind(map, c) {
            return CellKind::Kind(k);
        }
        if is_foot(map, c) {
            return CellKind::Plain;
        }
    }
    match kinds().by_metatile.get(&key) {
        Some(k) => CellKind::Kind(k.clone()),
        None => CellKind::Missing(key.1),
    }
}

#[derive(Clone, Debug)]
pub struct Piece {
    pub kind: String,
    pub class: Class,
    /// The cells it stands on (for a thing hung on the wall: the wall cells it is drawn on).
    pub cells: Vec<Cell>,
    /// Where it stands (FA-6, RC-11e): its cells, a little inside their edge. A thing on the wall: a line on the
    /// wall's face (no depth).
    pub rect: Rect,
    pub front: Side,
    /// FA-8: one stands on it.
    pub stand: bool,
    /// It stands against a wall (its front then looks away from it); a free-standing piece may be turned a quarter
    /// so its long side lies along its cells' (presentation.rs).
    pub against_wall: bool,
    /// RC-11k: a piece cut from a group of one kind that is not a rectangle: the whole group's bounding box, and
    /// whether this is the group's first rectangle (the game lays one piece over the box there, when the import
    /// found one that leaves the open cells free).
    pub group: Option<(Rect, bool)>,
    /// For stairs: up or down, and the side one steps on from (the landing's side).
    pub stairs: Option<(bool, Side)>,
}

impl Side {
    pub fn name(self) -> &'static str {
        match self {
            Side::South => "south",
            Side::East => "east",
            Side::North => "north",
            Side::West => "west",
        }
    }
}
