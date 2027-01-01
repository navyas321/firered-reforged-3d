//! 2.0.0, the game's side of the world (design 2.0.0 sections 4 and 7; the files: tools/letsgo/world/FORM.md): the made zones read and given
//! to the game through the ONE way a place's grid, heights, doors and joins reach it. Both sources fill the same [`World`]: the present one
//! reads world.json, the other the world's zones. The setting is off by default, and off is the present path unchanged.
use crate::world_layer;
use crate::{Cell, Connection, EAST, Map, NORTH, Npc, SOUTH, WEST, Warp, World, read_place_file};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use std::path::{Path, PathBuf};

/// The setting that turns the world's zones on: the folder the made world lies in (assets/letsgo/world). Unset or empty: off.
pub const SETTING: &str = "FR3D_WORLD_ZONES";

/// The form's cell (c, r) covers c to c + 1; the game's cell (x, z) is centred on (x, z). A zone's model and pieces are placed this far off
/// their own zero, on both axes (the files stay as they are).
pub const CELL_SHIFT: f32 = -0.5;

/// Where a point of a zone's files stands in the game (`at`: x, y up, z, in cells).
pub fn placed(at: [f32; 3]) -> [f32; 3] {
    [at[0] + CELL_SHIFT, at[1], at[2] + CELL_SHIFT]
}

/// The setting's value as `setting` gives it (the process's, or a test's).
pub fn setting(value: Option<std::ffi::OsString>) -> Option<PathBuf> {
    value.filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// The folder the game reads the made world from: the setting's where it names one, none where it says "0" or nothing at all, and where it is not
/// set the world Setup makes in the game's own `assets`, when it is there.
pub fn folder(value: Option<std::ffi::OsString>, assets: &Path) -> Option<PathBuf> {
    match value {
        Some(v) if v.is_empty() || v == "0" => None,
        Some(v) => Some(PathBuf::from(v)),
        // `whole`: written by Setup's stage when its run went through, taken away when one begins.
        None => Some(assets.join("letsgo").join("world")).filter(|f| f.join("index.json").is_file() && f.join("whole").is_file()),
    }
}

/// Where the game's places come from: the one question the game asks.
pub trait PlaceSource {
    fn world(&self, keep: &dyn Fn(&str, &Npc) -> bool) -> Result<World, String>;
}

/// The present source: world.json, read and completed as `World::load_keeping` does it.
pub struct PresentPlaces(pub PathBuf);

impl PlaceSource for PresentPlaces {
    fn world(&self, keep: &dyn Fn(&str, &Npc) -> bool) -> Result<World, String> {
        World::load_keeping(&self.0, keep)
    }
}

/// A direction as the made files write it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    North,
    South,
    East,
    West,
}

impl Side {
    pub fn step(self) -> Cell {
        match self {
            Side::North => NORTH,
            Side::South => SOUTH,
            Side::East => EAST,
            Side::West => WEST,
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Door {
    pub cells: Vec<Cell>,
    /// With a way it takes one who walks that way on a door cell (a mat at a room's edge); without, whoever steps onto the cell.
    pub dir: Option<Side>,
    /// The zone it leads to, the cell one arrives on and the way one then faces.
    pub to: String,
    pub arrive: Cell,
    pub face: Side,
}

/// A neighbour met by an edge: cell `c` here is cell `c - offset` there.
#[derive(Clone, Debug, Deserialize)]
pub struct Join {
    pub to: String,
    pub side: Side,
    pub offset: [i32; 2],
}

/// A named place of a zone a walk can be sent to.
#[derive(Clone, Debug, Deserialize)]
pub struct Spot {
    pub id: String,
    pub kind: String,
    pub cell: Cell,
    #[serde(default)]
    pub facing: Option<Side>,
    /// A mover's way: 0 north, 1 south, 2 west, 3 east, 4 stops.
    #[serde(default)]
    pub way: u8,
    /// A mover's kind: 0 a floor's arrow, 1 a water current, 2 ice.
    #[serde(default, rename = "type")]
    pub floor: u8,
}

/// One zone as `zones/<zone>.json` holds it (what the game reads of it).
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Zone {
    pub zone: String,
    pub kind: String,
    /// `.` walked, `#` blocked, `~` water, `^` `v` `>` `<` a ledge jumped that way, blank outside the zone.
    pub cells: Vec<String>,
    /// The floor's height at each cell's centre, in hundredths of a cell.
    pub heights: Vec<Vec<i32>>,
    /// [x, z, hundredths]: cells a script walks somebody across under a tree's crown (the maker's, D-2172).
    #[serde(default)]
    pub over: Vec<[i32; 3]>,
    /// Let's Go's own cameras of parts of the place (placement list 6).
    #[serde(default)]
    pub cameras: Vec<crate::riding::PlaceCamera>,
    /// The cells of tall grass.
    #[serde(default)]
    pub grass: Vec<Cell>,
    #[serde(default)]
    pub doors: Vec<Door>,
    #[serde(default)]
    pub joins: Vec<Join>,
    /// Cells written blocked that the zone's layer opens (the Safari's meadow, shut all over).
    #[serde(default)]
    pub shut: Vec<Cell>,
    #[serde(default)]
    pub spots: Vec<Spot>,
    /// FireRed's other layouts of the place, by FireRed's name for each (the Trainer Tower's `doubles` and `knockout`): the same size.
    #[serde(default)]
    pub forms: std::collections::BTreeMap<String, Form>,
    /// Let's Go's floor kinds used here by their character, and `floor`, one character a cell.
    #[serde(default)]
    pub floor_kinds: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    pub floor: Vec<String>,
    /// A floor kind's arena, and `~` the water's.
    #[serde(default)]
    pub arenas: std::collections::BTreeMap<String, String>,
    /// The arena of the ground most of the place is walked on.
    #[serde(default)]
    pub arena: Option<String>,
}

/// One other layout of a zone: its cells, written as the zone's own.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Form {
    pub cells: Vec<String>,
}

#[derive(Deserialize)]
struct Start {
    zone: String,
    cell: Cell,
}

#[derive(Deserialize)]
struct Index {
    format: u32,
    zones: Vec<String>,
    start: Start,
}

/// The zones the game can take, and a line for each it cannot (D-1543: one zone never refuses the world). One is left out at a time:
/// a join or a door to it goes with it, so what stays is judged again.
fn taken(mut zones: Vec<Zone>) -> (Vec<Zone>, Vec<String>) {
    let mut left = Vec::new();
    loop {
        let mut seen = std::collections::HashSet::new();
        let fault = zones.iter().enumerate().find_map(|(i, zone)| {
            let fault = if seen.insert(zone.zone.clone()) { zone.map(&zones).err() } else { Some(format!("Zone {}: listed twice", zone.zone)) };
            fault.map(|e| (i, format!("zone {} left out: {e}", zone.zone)))
        });
        let Some((i, line)) = fault else { return (zones, left) };
        zones.remove(i);
        left.push(line);
    }
}

/// The made world: its zones and where a walk of the world alone begins.
#[derive(Debug)]
pub struct Made {
    pub zones: Vec<Zone>,
    pub start: (String, Cell),
    /// A line for each zone the game could not take, with its cause.
    pub left: Vec<String>,
    /// A line for each fault a zone is drawn with.
    pub faults: Vec<String>,
}

fn parsed<T: DeserializeOwned>(path: &Path) -> Result<T, String> {
    let text = read_place_file(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// A made world's json file, parsed once and kept while the file stays as it is (its length and time).
pub fn kept_json(path: &Path) -> Result<std::sync::Arc<serde_json::Value>, String> {
    // (with each file, when it came in: the number of the read that put it there)
    type Kept = std::collections::HashMap<PathBuf, (std::time::SystemTime, u64, std::sync::Arc<serde_json::Value>, u64)>;
    static READS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    static KEPT: std::sync::LazyLock<std::sync::Mutex<Kept>> = std::sync::LazyLock::new(Default::default);
    let failed = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    let now = std::fs::metadata(path).and_then(|m| Ok((m.modified()?, m.len()))).map_err(|e| failed(&e))?;
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((when, long, json, _)) = kept.get(path) && (*when, *long) == now {
        return Ok(json.clone());
    }
    let json = std::sync::Arc::new(parsed::<serde_json::Value>(path)?);
    // (the zones round the player are a few files: what came in longest ago is let go, one for one, rather than held for the whole play;
    // emptying the store whole had the files of the place stood on parsed again on a crossing's frame, BUG-24511ded)
    if kept.len() >= KEPT_FILES && !kept.contains_key(path) && let Some(oldest) = kept.iter().min_by_key(|(_, row)| row.3).map(|(file, _)| file.clone()) {
        kept.remove(&oldest);
    }
    kept.insert(path.to_owned(), (now.0, now.1, json.clone(), READS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    Ok(json)
}
const KEPT_FILES: usize = 64;

/// `kept_json` read as `T`.
fn kept<T: DeserializeOwned>(path: &Path) -> Result<T, String> {
    T::deserialize(&*kept_json(path)?).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod kept_tests {
    use super::kept_json;

    /// The crossing's pause: a zone's file asked for again is not parsed again; one that changed is.
    #[test]
    fn a_zone_s_file_is_parsed_once_and_again_only_when_it_changes() {
        let dir = crate::TestPath::new(format!("kept-json-{}", crate::test_run_id()));
        std::fs::create_dir_all(&*dir).unwrap();
        let file = dir.join("pallet.json");
        std::fs::write(&file, r#"{"water": 1}"#).unwrap();
        let (first, again) = (kept_json(&file).unwrap(), kept_json(&file).unwrap());
        assert!(std::sync::Arc::ptr_eq(&first, &again), "parsed once");
        std::fs::write(&file, r#"{"water": 0, "tops": []}"#).unwrap();
        assert_eq!(kept_json(&file).unwrap()["water"], 0, "a file written anew is read anew");
        std::fs::remove_file(&file).unwrap();
        assert!(kept_json(&file).is_err(), "a file that is gone is not answered from what was kept");
    }
}

#[cfg(test)]
#[path = "world_zone_kept_test.rs"]
mod kept_room_test;

/// How many of the folder's zones the game takes, and the others by their cause.
pub fn coverage(made: &Made, folder: &Path) -> String {
    let mut causes = std::collections::BTreeMap::<&str, Vec<&str>>::new();
    // A zone with no layers file holds no place of FireRed's: it is named apart and not counted.
    let mut unused = Vec::new();
    for line in &made.left {
        // "zone <id> left out: Zone <id>: <cause>[, <where>]"
        let (zone, rest) = line.strip_prefix("zone ").and_then(|l| l.split_once(" left out: ")).unwrap_or(("?", line));
        let cause = rest.strip_prefix("Zone ").and_then(|r| r.split_once(": ")).map_or(rest, |r| r.1);
        if folder.join("layers").join(format!("{zone}.json")).is_file() {
            causes.entry(cause.split(", ").next().unwrap_or(cause)).or_default().push(zone);
        } else {
            unused.push(zone);
        }
    }
    let drawn = made.zones.len();
    let not: Vec<String> = causes.iter().map(|(cause, zones)| format!("{} for {cause} ({})", zones.len(), zones.join(", "))).collect();
    let used = drawn + made.left.len() - unused.len();
    let apart = if unused.is_empty() { String::new() } else { format!("; {} not used by FireRed ({})", unused.len(), unused.join(", ")) };
    let tail = if not.is_empty() { String::new() } else { format!("; not drawn: {}", not.join("; ")) };
    // One count of what is to mend, zero at the cut: a zone not drawn, and every fault one is drawn with.
    let mut kinds = std::collections::BTreeMap::<&str, usize>::new();
    for _ in 0..used - drawn {
        *kinds.entry("zone not drawn").or_default() += 1;
    }
    for line in &made.faults {
        let fault = line.split_once(" drawn with a fault: ").map_or(line.as_str(), |l| l.1);
        *kinds.entry(fault.split(", ").next().unwrap_or(fault)).or_default() += 1;
    }
    let total: usize = kinds.values().sum();
    let kinds: Vec<String> = kinds.iter().map(|(kind, n)| format!("{n} {kind}")).collect();
    let mend = if total == 0 { "; nothing to mend".to_string() } else { format!("; {total} faults to mend ({})", kinds.join(", ")) };
    format!("{drawn} of {used} zones FireRed uses are drawn from the made world{apart}{tail}{mend}")
}

/// Reads `index.json` and every zone it lists. Each file is opened through `read_place_file`.
pub fn read(folder: &Path) -> Result<Made, String> {
    let index: Index = parsed(&folder.join("index.json"))?;
    if index.format != 1 {
        return Err(format!("The world's form {} is not one the game reads", index.format));
    }
    let (mut zones, mut left) = (Vec::new(), Vec::new());
    for z in &index.zones {
        match parsed::<Zone>(&folder.join("zones").join(format!("{z}.json"))) {
            Err(e) => left.push(format!("zone {z} left out: {e}")),
            Ok(zone) if zone.zone != *z => left.push(format!("zone {z} left out: its file names {}", zone.zone)),
            Ok(zone) => zones.push(zone),
        }
    }
    let (zones, more) = taken(zones);
    left.extend(more);
    let mut faults = Vec::new();
    for zone in &zones {
        // (taken: it cannot fail here)
        let mut found = Vec::new();
        let _ = zone.map_noting(&zones, &mut found);
        faults.extend(found.into_iter().map(|f| format!("zone {} drawn with a fault: {f}", zone.zone)));
    }
    let start = match zones.iter().find(|z| z.zone == index.start.zone) {
        Some(_) => (index.start.zone, index.start.cell),
        None => {
            let first = zones.first().ok_or_else(|| format!("{}: the world holds no zone the game can take: {}", folder.display(), left.join("; ")))?;
            (first.zone.clone(), first.map(&zones)?.spawn)
        }
    };
    Ok(Made { zones, start, left, faults })
}

/// MB_* of the cells a zone's files name (metatile_behaviors.h), so the present rules of movement read them. A door without a way is a
/// cave's door (taken by any step), one with a way is that way's arrow warp.
const TALL_GRASS: u16 = 0x02;
const DEEP_WATER: u16 = 0x12;
pub const DOOR_ANY_STEP: u16 = 0x60;
/// The other spinner tiles beside `MB_SPIN_RIGHT` (metatile_behaviors.h).
use crate::MB_SPIN_RIGHT;
const MB_SPIN_LEFT: u16 = 0x55;
const MB_SPIN_UP: u16 = 0x56;
const MB_SPIN_DOWN: u16 = 0x57;
/// A cell's word: blocked is collision 1 (bits 10 and 11); the top four bits are FireRed's elevation, kept only for its one use left in a zone,
/// land and water: a zone has one height a cell and its walls say where one cannot go.
const BLOCKED: u16 = 0x0400;
const LAND: u16 = (crate::surf::LAND as u16) << 12;
const WATER: u16 = 1 << 12;

fn arrow(way: Side) -> u16 {
    match way {
        Side::East => 0x62,
        Side::West => 0x63,
        Side::North => 0x64,
        Side::South => 0x65,
    }
}

impl Zone {
    /// The zone as a place. A door or a join to a zone that is not among `all` is left out: nothing is there to arrive on.
    pub fn map(&self, all: &[Zone]) -> Result<Map, String> {
        self.map_noting(all, &mut Vec::new())
    }

    /// `map`, with a line in `faults` for each fault the zone is drawn with: for 2.0.0 there is no other world to stand in its place, so
    /// what can be drawn is.
    fn map_noting(&self, all: &[Zone], faults: &mut Vec<String>) -> Result<Map, String> {
        let named = |id: &str| all.iter().find(|z| z.zone == id);
        let height = self.cells.len();
        let width = self.cells.first().map_or(0, |r| r.len());
        if width == 0 || self.cells.iter().any(|r| r.len() != width) {
            return Err(format!("Zone {}: rows of one width are needed", self.zone));
        }
        if self.heights.len() != height || self.heights.iter().any(|r| r.len() != width) {
            return Err(format!("Zone {}: a height for every cell is needed", self.zone));
        }
        let index = |c: Cell| (c.0 >= 0 && c.1 >= 0 && (c.0 as usize) < width && (c.1 as usize) < height).then(|| c.1 as usize * width + c.0 as usize);
        let (mut cells, mut behaviors, mut encounters, mut tiles) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for (y, row) in self.cells.iter().enumerate() {
            let mut line = String::new();
            for (x, c) in row.chars().enumerate() {
                // A ledge jumps two cells: with a cell there that is not walked, it is a wall.
                let step = match c { '^' => Some((0, -1)), 'v' => Some((0, 1)), '>' => Some((1, 0)), '<' => Some((-1, 0)), _ => None };
                let landing = step.and_then(|(dx, dy): (i64, i64)| self.cells.get(usize::try_from(y as i64 + dy).ok()?)?.chars().nth(usize::try_from(x as i64 + dx).ok()?));
                let c = if landing.is_some_and(|l| !matches!(l, '.' | ' ')) { '#' } else { c };
                let (word, behavior, encounter, tile) = match c {
                    '.' => (LAND, 0, 0, '.'),
                    '#' => (LAND | BLOCKED, 0, 0, 'X'),
                    ' ' => (LAND | BLOCKED, 0, 0, ' '),
                    '~' => (WATER, DEEP_WATER, 2, 'W'),
                    '^' => (LAND | BLOCKED, 0x3a, 0, 'X'),
                    'v' => (LAND | BLOCKED, 0x3b, 0, 'X'),
                    '>' => (LAND | BLOCKED, 0x38, 0, 'X'),
                    '<' => (LAND | BLOCKED, 0x39, 0, 'X'),
                    other => return Err(format!("Zone {}: no cell is written {other:?}", self.zone)),
                };
                cells.push(word);
                behaviors.push(behavior);
                encounters.push(encounter);
                line.push(tile);
            }
            tiles.push(line);
        }
        let walked = |cells: &[u16], i: usize| cells[i] == LAND;
        let spawn = (0..cells.len()).find(|i| walked(&cells, *i)).or_else(|| self.shut.iter().find_map(|c| index(*c))).ok_or_else(|| format!("Zone {}: no cell of it is walked", self.zone))?;
        for c in &self.grass {
            let Some(i) = index(*c) else {
                faults.push(format!("grass outside it is not taken, {c:?}"));
                continue;
            };
            (behaviors[i], encounters[i]) = (TALL_GRASS, 1);
        }
        // The moving floors, as FireRed's own (the spinner floor and the ice), so the present rules ride them. A current (type 1) is not read
        // here: the layers lay it from Let's Go's boxes (FORM.md `currents`).
        for spot in self.spots.iter().filter(|s| s.kind == "mover") {
            let Some(i) = index(spot.cell).filter(|i| walked(&cells, *i)) else { continue };
            behaviors[i] = match (spot.floor, spot.way) {
                (0, 0) => MB_SPIN_UP,
                (0, 1) => MB_SPIN_DOWN,
                (0, 2) => MB_SPIN_LEFT,
                (0, 3) => MB_SPIN_RIGHT,
                (0, 4) => crate::MB_STOP_SPINNING,
                (2, _) => crate::MB_ICE,
                _ => continue,
            };
        }
        let (mut warps, mut faces) = (Vec::new(), Vec::new());
        for door in &self.doors {
            if named(&door.to).is_none() {
                faults.extend(door.cells.first().map(|at| format!("a door to no zone is dropped, to {} at {at:?}", door.to)));
                continue;
            }
            for &at in &door.cells {
                // A door's cells are walked or water (D-1543): one on water is taken surfing, its height stopping one on foot. A blocked
                // one is opened (FireRed's own door cells are blocked, and are walked into all the same).
                let Some(i) = index(at) else {
                    faults.push(format!("a door outside it is not taken, {at:?}"));
                    continue;
                };
                if !walked(&cells, i) && cells[i] != WATER {
                    faults.push(format!("a door on a blocked cell is opened, {at:?}"));
                    cells[i] = LAND;
                    tiles[at.1 as usize].replace_range(at.0 as usize..=at.0 as usize, ".");
                }
                // Past the other grid, the whole world would be refused (`World::validate`): the door is not taken.
                if named(&door.to).is_some_and(|z| door.arrive.0 < 0 || door.arrive.1 < 0 || door.arrive.1 as usize >= z.cells.len() || z.cells.first().is_none_or(|r| door.arrive.0 as usize >= r.len())) {
                    faults.push(format!("a door arrives past {} and is not taken, {:?}", door.to, door.arrive));
                    continue;
                }
                behaviors[i] = door.dir.map_or(DOOR_ANY_STEP, arrow);
                warps.push(Warp { at, map: door.to.clone(), to: door.arrive, source_index: warps.len(), to_indoor: None });
                faces.push(door.face.step());
            }
        }
        // Out of doors a step-on door takes its whole doorway, when the walked run across the way in is 3 cells or less and shut at
        // both ends: else one walks in beside it and stands under the roof (the gates of Route 23 and Viridian Forest).
        if matches!(self.kind.as_str(), "route" | "town" | "wood") {
            for door in self.doors.iter().filter(|d| d.dir.is_none()) {
                let across = match door.face {
                    Side::North | Side::South => EAST,
                    Side::East | Side::West => SOUTH,
                };
                for &at in &door.cells {
                    let Some(taken) = warps.iter().position(|w| w.at == at && w.map == door.to) else { continue };
                    if !index(at).is_some_and(|i| walked(&cells, i)) {
                        continue;
                    }
                    let mut beside = Vec::new();
                    for way in [across, Cell(-across.0, -across.1)] {
                        let mut c = at.offset(way);
                        while beside.len() < 3 && index(c).is_some_and(|i| walked(&cells, i)) {
                            beside.push(c);
                            c = c.offset(way);
                        }
                    }
                    if beside.len() > 2 {
                        continue;
                    }
                    for c in beside {
                        if warps.iter().any(|w| w.at == c) {
                            continue;
                        }
                        let Some(i) = index(c) else { continue };
                        behaviors[i] = DOOR_ANY_STEP;
                        let like = &warps[taken];
                        warps.push(Warp { at: c, map: like.map.clone(), to: like.to, source_index: warps.len(), to_indoor: None });
                        faces.push(faces[taken]);
                    }
                }
            }
        }
        let (mut connections, mut joined) = (Vec::new(), Vec::new());
        for join in &self.joins {
            let Some(other) = named(&join.to) else { continue };
            let [dx, dz] = join.offset;
            if !other.joins.iter().any(|back| back.to == self.zone && back.offset == [-dx, -dz]) {
                return Err(format!("Zones {} and {}: the join is not written both ways", self.zone, join.to));
            }
            // Grids may lie over one another; a cell of the area is in one of the two and blank in the other.
            let theirs = |c: Cell| other.cells.get(usize::try_from(c.1 - dz).ok()?)?.chars().nth(usize::try_from(c.0 - dx).ok()?);
            for (z, row) in self.cells.iter().enumerate() {
                for (x, mine) in row.chars().enumerate() {
                    let at = Cell(x as i32, z as i32);
                    if mine != ' ' && theirs(at).is_some_and(|t| t != ' ') {
                        return Err(format!("Zones {} and {}: both hold the cell {at:?} of {}", self.zone, join.to, self.zone));
                    }
                }
            }
            let (along, direction) = match join.side {
                Side::North => (dx, "up"),
                Side::South => (dx, "down"),
                Side::West => (dz, "left"),
                Side::East => (dz, "right"),
            };
            connections.push(Connection { direction: direction.into(), offset: along, map: join.to.clone() });
            joined.push((join.to.clone(), Cell(dx, dz)));
        }
        let kind = match self.kind.as_str() {
            "town" => "MAP_TYPE_TOWN",
            "route" | "wood" => "MAP_TYPE_ROUTE",
            "cave" => "MAP_TYPE_UNDERGROUND",
            "room" | "gate" => "MAP_TYPE_INDOOR",
            other => return Err(format!("Zone {}: no kind of zone is {other:?}", self.zone)),
        };
        let mut map = Map::empty(&self.zone, tiles, Cell((spawn % width) as i32, (spawn / width) as i32));
        (map.cells, map.behaviors, map.encounter_types) = (cells, behaviors, encounters);
        (map.map_type, map.indoor) = (kind.into(), kind == "MAP_TYPE_INDOOR");
        (map.warps, map.door_faces, map.connections, map.joined) = (warps, faces, connections, joined);
        map.heights = self.heights.iter().flatten().map(|h| *h as f32 / 100.).collect();
        map.over = self.over.iter().map(|[x, z, h]| (Cell(*x, *z), *h as f32 / 100.)).collect();
        map.cameras = self.cameras.clone();
        map.arenas = self.arenas_by_cell(width, height);
        for (name, form) in &self.forms {
            let shaped = Zone { cells: form.cells.clone(), forms: Default::default(), ..self.clone() }.map(all)?;
            if (shaped.width(), shaped.height()) != (map.width(), map.height()) {
                return Err(format!("Zone {}: the form {name} is not of its size", self.zone));
            }
            map.alt_layouts.push(crate::AltLayout { name: name.clone(), id: 0, tiles: shaped.tiles, cells: shaped.cells, behaviors: shaped.behaviors,
                terrains: shaped.terrains, encounter_types: shaped.encounter_types });
        }
        Ok(map)
    }
}

impl Zone {
    /// The arenas of the zone's cells, from its floor kinds.
    fn arenas_by_cell(&self, width: usize, height: usize) -> crate::Arenas {
        let mut names = vec![String::new()];
        let mut cells = vec![0u8; width * height];
        for (y, row) in self.floor.iter().take(height).enumerate() {
            for (x, c) in row.chars().take(width).enumerate() {
                let Some(name) = self.floor_kinds.get(c.to_string().as_str()).and_then(|kind| self.arenas.get(kind)) else { continue };
                let at = names.iter().position(|n| n == name).unwrap_or_else(|| {
                    names.push(name.clone());
                    names.len() - 1
                });
                cells[y * width + x] = u8::try_from(at).unwrap_or(0);
            }
        }
        crate::Arenas { names, cells, water: self.arenas.get("~").cloned(), other: self.arena.clone() }
    }
}

/// A zone's place the world's own check would take: it starts on a walkable cell of its grid (of a zone with none, a zone shut all
/// over until its layer opens it, the start's own cell is opened). -> what was wrong, for the log.
pub(crate) fn started(map: &mut Map) -> Option<String> {
    if map.terrain_walkable(map.spawn) {
        return None;
    }
    let was = map.spawn;
    let width = map.width();
    let cell = |i: usize| Cell((i % width) as i32, (i / width) as i32);
    let said = match (0..map.cells.len()).map(cell).find(|c| map.terrain_walkable(*c)) {
        Some(found) => {
            map.spawn = found;
            format!("zone {}: its start {was:?} is not walkable, it starts at {found:?}", map.id)
        }
        None => {
            let at = if map.in_bounds(was) { was } else { Cell(0, 0) };
            let i = at.1 as usize * width + at.0 as usize;
            map.cells[i] = LAND;
            map.tiles[at.1 as usize].replace_range(at.0 as usize..=at.0 as usize, ".");
            map.spawn = at;
            format!("zone {}: no cell of it is walked, its start {at:?} is opened", map.id)
        }
    };
    Some(said)
}

/// The zones as a source of places. No file is opened here.
pub struct ZonePlaces(pub Vec<Zone>);

impl PlaceSource for ZonePlaces {
    fn world(&self, _keep: &dyn Fn(&str, &Npc) -> bool) -> Result<World, String> {
        let maps = self.0.iter().map(|z| z.map(&self.0)).collect::<Result<Vec<_>, _>>()?;
        let mut world = World { maps, respawns: Vec::new(), town_map: None, metatile_attributes: Default::default(), laid: None };
        let indoor: std::collections::HashMap<String, bool> = world.maps.iter().map(|m| (m.id.clone(), m.indoor)).collect();
        for warp in world.maps.iter_mut().flat_map(|m| m.warps.iter_mut()) {
            warp.to_indoor = indoor.get(&warp.map).copied();
        }
        // (a start on a shut cell is left as it is: the zone's layer may open it, so it is chosen after the layer, by `start_all`; the
        // check is of the world as it will stand then)
        let mut as_started = world.clone();
        as_started.maps.iter_mut().for_each(|m| {
            started(m);
        });
        as_started.validate()?;
        Ok(world)
    }
}

/// Every place of `world` starts on a walkable cell, what was wrong said in the log.
pub(crate) fn start_all(world: &mut World) {
    world.maps.iter_mut().filter_map(started).for_each(|line| eprintln!("{line}"));
}

/// The game's places by the setting: off (None) the present path, on the made world of that folder.
pub fn places(on: Option<&Path>, present: &Path, keep: &dyn Fn(&str, &Npc) -> bool) -> Result<World, String> {
    match on {
        None => PresentPlaces(present.to_owned()).world(keep),
        Some(folder) => {
            // A folder the game cannot read (no index, no zone it can take: Setup stopped half way) leaves the old places (D-1543).
            let made = match read(folder) {
                Ok(made) => made,
                Err(e) => {
                    eprintln!("the made world is not read, the old places stand: {e}");
                    return PresentPlaces(present.to_owned()).world(keep);
                }
            };
            made.left.iter().chain(&made.faults).for_each(|line| eprintln!("{line}"));
            eprintln!("{}", coverage(&made, folder));
            let heal = made.zones.iter().filter_map(|z| z.spots.iter().find(|s| s.kind == "heal").map(|s| (z.zone.clone(), s.cell))).collect();
            let off = std::env::var_os(world_layer::SETTING).is_some_and(|v| v == "0");
            // With the layer on, a world with no rows to lay (no folder, none readable) has nobody in it: the old places stand.
            let old = || PresentPlaces(present.to_owned()).world(keep);
            if !off && !folder.join("layers").is_dir() {
                eprintln!("{}: no layers folder, the old places stand", folder.display());
                return old();
            }
            let (layers, left) = if off { Default::default() } else { world_layer::read_what_holds(folder)? };
            left.iter().for_each(|line| eprintln!("{line}"));
            let facing = made.zones.iter().flat_map(|z| z.spots.iter().filter_map(|s| s.facing.map(|f| (s.id.clone(), f)))).collect();
            let zones = match ZonePlaces(made.zones).world(keep) {
                Ok(zones) => zones,
                Err(e) => {
                    eprintln!("the made world is not read, the old places stand: {e}");
                    return old();
                }
            };
            if layers.is_empty() {
                let mut zones = zones;
                start_all(&mut zones);
                return if left.is_empty() { Ok(zones) } else { old() };
            }
            let (world, left) = world_layer::lay_what_holds(zones, layers, &PresentPlaces(present.to_owned()).world(keep)?, &heal, &facing);
            left.iter().for_each(|line| eprintln!("{line}"));
            world.iter().flat_map(world_layer::fallbacks).for_each(|line| eprintln!("{line}"));
            match world {
                Ok(world) if world.laid.is_none() => old(),
                world => world,
            }
        }
    }
}

/// One scene to stand on the game's ground: a file under the world's folder, where it stands, its turn about y (radians) and its size.
#[derive(Debug, PartialEq)]
pub struct Placed {
    pub file: String,
    pub at: [f32; 3],
    pub turn: f32,
    pub scale: [f32; 3],
    /// A piece a script makes appear (`shown`): what must all hold for this one row to be shown; empty for every other.
    pub shown_when: Vec<When>,
}

/// Where each door's leaf stands among what `drawing` stands, with the cells of its door (FORM.md "A door"): the maker's piece that
/// names its door in `models/<zone>.json`, the door's cells from `zones/<zone>.json`; and whether he stands before it as it opens
/// (`door_anim::he_stands`, read from the leaf's own model).
pub fn leaves(folder: &Path, zone: &str, offset: Cell) -> Result<Vec<([f32; 3], Vec<Cell>, bool)>, String> {
    #[derive(Deserialize)]
    struct Leaf {
        at: [f32; 3],
        #[serde(default)]
        model: String,
        #[serde(default)]
        turn: f32,
        #[serde(default)]
        scale: Option<[f32; 3]>,
        #[serde(default)]
        door: Option<String>,
    }
    #[derive(Deserialize)]
    struct Listed {
        pieces: Vec<Leaf>,
    }
    #[derive(Deserialize)]
    struct Named {
        #[serde(default)]
        id: String,
        cells: Vec<Cell>,
    }
    #[derive(Deserialize)]
    struct Doors {
        #[serde(default)]
        doors: Vec<Named>,
    }
    let list = folder.join("models").join(format!("{zone}.json"));
    if !list.is_file() {
        return Ok(Vec::new());
    }
    let pieces: Listed = kept(&list)?;
    if pieces.pieces.iter().all(|p| p.door.is_none()) {
        return Ok(Vec::new());
    }
    let doors: Doors = kept(&folder.join("zones").join(format!("{zone}.json")))?;
    Ok(pieces.pieces.into_iter().filter_map(|p| {
        let door = doors.doors.iter().find(|d| Some(&d.id) == p.door.as_ref())?;
        let at = placed([p.at[0] + offset.0 as f32, p.at[1], p.at[2] + offset.1 as f32]);
        // (a north door's piece stands unturned)
        let shapes = if p.turn == 0. { leaf_shapes(&folder.join(&p.model), [p.at[0], p.at[2]], p.scale.map_or(1., |s| s[0])) } else { Vec::new() };
        let stands = !shapes.is_empty() && door.cells.iter().any(|c| crate::door_anim::he_stands(&shapes, (c.0, c.1)));
        Some((at, door.cells.iter().map(|c| c.offset(offset)).collect(), stands))
    }).collect())
}

/// The leaves of a door's model (a GLB: each node with a mesh a cell high or more), stood at `at` at `scale`, with what the model's
/// motion does to each by its last key; none for a file that does not read so.
pub fn leaf_shapes(file: &Path, at: [f32; 2], scale: f32) -> Vec<crate::door_anim::LeafShape> {
    let read = || -> Option<Vec<crate::door_anim::LeafShape>> {
        let data = std::fs::read(file).ok()?;
        let long = u32::from_le_bytes(data.get(12..16)?.try_into().ok()?) as usize;
        let j: serde_json::Value = serde_json::from_slice(data.get(20..20 + long)?).ok()?;
        let bin = data.get(28 + long..)?;
        let num = |v: &serde_json::Value, i: usize| v.get(i).and_then(|v| v.as_f64()).unwrap_or(0.) as f32;
        let index = |v: &serde_json::Value| v.as_u64().map(|n| n as usize);
        // the last value of an accessor of `width` floats
        let last = |accessor: usize, width: usize| -> Option<Vec<f32>> {
            let a = &j["accessors"][accessor];
            let view = &j["bufferViews"][index(&a["bufferView"])?];
            let from = index(&view["byteOffset"]).unwrap_or(0) + index(&a["byteOffset"]).unwrap_or(0) + (index(&a["count"])?.checked_sub(1)?) * width * 4;
            (0..width).map(|i| Some(f32::from_le_bytes(bin.get(from + i * 4..from + i * 4 + 4)?.try_into().ok()?))).collect()
        };
        let motion = &j["animations"][0];
        let mut out = Vec::new();
        for (node, n) in j["nodes"].as_array()?.iter().enumerate() {
            let Some(mesh) = index(&n["mesh"]) else { continue };
            let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
            for part in j["meshes"][mesh]["primitives"].as_array()? {
                let a = &j["accessors"][index(&part["attributes"]["POSITION"])?];
                for i in 0..3 {
                    (lo[i], hi[i]) = (lo[i].min(num(&a["min"], i)), hi[i].max(num(&a["max"], i)));
                }
            }
            // (a handle or a plate is no leaf of its own)
            if hi[1] - lo[1] < 1. {
                continue;
            }
            let shut = [num(&n["translation"], 0), num(&n["translation"], 2)];
            let (mut turn, mut shift) = (0., [0.; 2]);
            for c in motion["channels"].as_array().into_iter().flatten().filter(|c| index(&c["target"]["node"]) == Some(node)) {
                let out_of = index(&motion["samplers"][index(&c["sampler"])?]["output"])?;
                if c["target"]["path"] == "rotation" {
                    let q = last(out_of, 4)?;
                    turn = 2. * q[1].atan2(q[3]);
                } else if c["target"]["path"] == "translation" {
                    let v = last(out_of, 3)?;
                    shift = [(v[0] - shut[0]) * scale, (v[2] - shut[1]) * scale];
                }
            }
            out.push(crate::door_anim::LeafShape { node: [at[0] + shut[0] * scale, at[1] + shut[1] * scale], lo: [lo[0] * scale, lo[2] * scale], hi: [hi[0] * scale, hi[2] * scale], turn, shift });
        }
        Some(out)
    };
    read().unwrap_or_default()
}

/// The pieces of the zone's model that are gates by themselves (FORM.md, `"gate": [[x, z], ...]`): each one's model, where it stands among
/// what `drawing` stands, and the cells it shuts. (The place alone does not name one: a part cut out of the zone's model keeps its points
/// where they lay, so every such piece stands at the zone's origin.)
pub fn gate_pieces(folder: &Path, zone: &str, offset: Cell) -> Result<Vec<(String, [f32; 3], Vec<Cell>)>, String> {
    #[derive(Deserialize)]
    struct Barred {
        model: String,
        at: [f32; 3],
        #[serde(default)]
        gate: Vec<Cell>,
    }
    #[derive(Deserialize)]
    struct Listed {
        pieces: Vec<Barred>,
    }
    let list = folder.join("models").join(format!("{zone}.json"));
    if !list.is_file() {
        return Ok(Vec::new());
    }
    let pieces: Listed = kept(&list)?;
    Ok(pieces.pieces.into_iter().filter(|p| !p.gate.is_empty()).map(|p| {
        let at = placed([p.at[0] + offset.0 as f32, p.at[1], p.at[2] + offset.1 as f32]);
        (p.model, at, p.gate.iter().map(|c| c.offset(offset)).collect())
    }).collect())
}

#[derive(Deserialize)]
struct Piece {
    model: String,
    #[serde(default)]
    removable: Option<Cell>,
    at: [f32; 3],
    #[serde(default)]
    turn: f32,
    #[serde(default = "whole")]
    scale: [f32; 3],
    /// A piece a script makes appear: shown while all of these hold.
    #[serde(default)]
    shown_when: Vec<When>,
    /// Said of what is stood by a rule of ours, not of what Let's Go placed: `dress` by the maker's dress blocks and made walls, `ours`
    /// by everything else of ours (a gate the layers make).
    #[serde(default)]
    dress: Option<serde_json::Value>,
    #[serde(default)]
    ours: bool,
}

/// One condition of a piece that appears (FORM.md, the form of a gate's `opens`): a flag set or clear, or a variable against a value.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct When {
    /// The ice cell whose state `ice` names (`whole`, `cracked` or `broken`): the zone's own cell in the file, the place's once read.
    pub cell: Option<Cell>,
    pub ice: Option<String>,
    pub flag: Option<u16>,
    pub set: Option<bool>,
    pub var: Option<u16>,
    pub op: Option<String>,
    pub value: Option<u16>,
}

impl When {
    /// A form this does not know never holds: the piece then stays away.
    pub fn holds(&self, flag: &dyn Fn(u16) -> bool, var: &dyn Fn(u16) -> Option<u16>) -> bool {
        if let (Some(id), Some(set)) = (self.flag, self.set) {
            return flag(id) == set;
        }
        let (Some(id), Some(op), Some(value)) = (self.var, self.op.as_deref(), self.value) else { return false };
        var(id).is_some_and(|now| match op {
            "==" => now == value,
            "!=" => now != value,
            "<" => now < value,
            "<=" => now <= value,
            ">" => now > value,
            ">=" => now >= value,
            _ => false,
        })
    }
}

fn whole() -> [f32; 3] {
    [1.; 3]
}

#[derive(Deserialize)]
struct Pieces {
    pieces: Vec<Piece>,
    #[serde(default)]
    shown: Vec<Piece>,
}

/// What draws the zone `zone`, lying `offset` cells from the one that is drawn: its model and its pieces (either may be missing), each
/// half a cell off its own zero (`placed`).
pub fn drawing(folder: &Path, zone: &str, offset: Cell) -> Result<Vec<Placed>, String> {
    let stand = |at: [f32; 3]| placed([at[0] + offset.0 as f32, at[1], at[2] + offset.1 as f32]);
    let mut out = Vec::new();
    let model = format!("models/{zone}.glb");
    if folder.join(&model).is_file() {
        out.push(Placed { file: model, at: stand([0.; 3]), turn: 0., scale: whole(), shown_when: Vec::new() });
    }
    let list = folder.join("models").join(format!("{zone}.json"));
    if list.is_file() {
        let pieces: Pieces = kept(&list)?;
        let here = |w: When| When { cell: w.cell.map(|c| c.offset(offset)), ..w };
        // (a condition goes with its own row: two rows of one model on one cell are a switch's two ways round, BUG-5e1a7c4d)
        out.extend(pieces.pieces.into_iter().map(|p| Placed { file: p.model, at: stand(p.at), turn: p.turn.to_radians(), scale: p.scale, shown_when: Vec::new() }));
        out.extend(pieces.shown.into_iter().map(|p| Placed { file: p.model, at: stand(p.at), turn: p.turn.to_radians(), scale: p.scale, shown_when: p.shown_when.into_iter().map(here).collect() }));
    }
    Ok(out)
}

/// The zone's pieces that stand for a thing FireRed takes away (`removable`, FORM.md): where each stands, as `drawing` places it,
/// and the cell of FireRed's object, `offset` as the zone lies.
pub fn removable(folder: &Path, zone: &str, offset: Cell) -> Result<Vec<([f32; 3], Cell)>, String> {
    let list = folder.join("models").join(format!("{zone}.json"));
    if !list.is_file() {
        return Ok(Vec::new());
    }
    let pieces: Pieces = kept(&list)?;
    Ok(pieces.pieces.into_iter().filter_map(|p| {
        let cell = p.removable?.offset(offset);
        Some((placed([p.at[0] + offset.0 as f32, p.at[1], p.at[2] + offset.1 as f32]), cell))
    }).collect())
}

#[cfg(test)]
mod appearing_tests {
    use super::*;

    #[test]
    fn a_piece_a_script_makes_appear_is_drawn_with_the_zone_s_pieces() {
        let dir = crate::TestPath::new(format!("zone-appearing-{}", crate::test_run_id()));
        std::fs::create_dir_all(dir.join("models")).unwrap();
        std::fs::write(dir.join("models").join("t.json"), r#"{"pieces":[{"model":"pieces/post.glb","at":[8.5,0,4.5]}],
            "shown":[{"model":"pieces/arrow.glb","at":[3.5,0,4.5],"removable":[3,4],"shown_when":[{"flag":1823,"set":true}]}]}"#).unwrap();
        let drawn = drawing(&dir, "t", Cell(10, 0)).unwrap();
        assert_eq!(drawn.iter().map(|p| (p.file.as_str(), p.at)).collect::<Vec<_>>(), [("pieces/post.glb", placed([18.5, 0., 4.5])), ("pieces/arrow.glb", placed([13.5, 0., 4.5]))]);
    }
}

#[cfg(test)]
mod removable_tests {
    use super::*;

    #[test]
    fn a_removable_piece_is_named_by_where_it_stands_and_its_object_s_cell() {
        let dir = crate::TestPath::new(format!("zone-removable-{}", crate::test_run_id()));
        std::fs::create_dir_all(dir.join("models")).unwrap();
        std::fs::write(dir.join("models").join("t.json"), r#"{"pieces":[{"model":"pieces/tree.glb","at":[3.5,0,4.5],"removable":[3,4]},{"model":"pieces/post.glb","at":[8.5,0,4.5]}]}"#).unwrap();
        assert_eq!(removable(&dir, "t", Cell(10, 0)).unwrap(), [(placed([13.5, 0., 4.5]), Cell(13, 4))]);
        assert_eq!(removable(&dir, "none", Cell::default()).unwrap(), []);
    }
}

/// The S.S. ANNE where a zone stands her as a piece of its own: the file, where it is placed, and the box of its model.
#[derive(Debug, PartialEq)]
pub struct Ship {
    pub file: String,
    pub at: [f32; 3],
    pub lo: [f32; 3],
    pub hi: [f32; 3],
    /// Where her smoke comes out, in her model's own place: the top middle of her funnel (the nodes named `..._chimney...`), where
    /// Let's Go's leaving scene stands its smoke's locator. None for a model without one.
    pub funnel: Option<[f32; 3]>,
}

/// The ship among the zone's pieces (her parts are named `..._ship_body...`), None where the zone stands none.
pub fn ship(folder: &Path, zone: &str, offset: Cell) -> Option<Ship> {
    drawing(folder, zone, offset).ok()?.into_iter().filter(|p| p.file.starts_with("pieces/")).find_map(|p| {
        let (lo, hi, funnel) = hull(&folder.join(&p.file))?;
        Some(Ship { file: p.file, at: p.at, lo, hi, funnel })
    })
}

/// The box of a model that holds a ship's hull, None for any other model.
fn hull(file: &Path) -> Option<([f32; 3], [f32; 3], Option<[f32; 3]>)> {
    let json = glb_json(file)?;
    let nodes = json["nodes"].as_array()?;
    if !nodes.iter().any(|n| n["name"].as_str().is_some_and(|n| n.contains("_ship_body"))) {
        return None;
    }
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
    for node in nodes {
        let chimney = node["name"].as_str().is_some_and(|n| n.contains("_chimney"));
        let Some(mesh) = node["mesh"].as_u64() else { continue };
        for part in json["meshes"][mesh as usize]["primitives"].as_array()? {
            let accessor = &json["accessors"][part["attributes"]["POSITION"].as_u64()? as usize];
            for k in 0..3 {
                let shift = node["translation"][k].as_f64().unwrap_or(0.) as f32;
                lo[k] = lo[k].min(accessor["min"][k].as_f64()? as f32 + shift);
                hi[k] = hi[k].max(accessor["max"][k].as_f64()? as f32 + shift);
                if chimney {
                    low[k] = low[k].min(accessor["min"][k].as_f64()? as f32 + shift);
                    high[k] = high[k].max(accessor["max"][k].as_f64()? as f32 + shift);
                }
            }
        }
    }
    let funnel = (low[0] <= high[0]).then(|| [(low[0] + high[0]) / 2., high[1], (low[2] + high[2]) / 2.]);
    (lo[0] <= hi[0]).then_some((lo, hi, funnel))
}

#[cfg(test)]
mod ship_tests {
    use super::*;

    fn glb(path: &Path, nodes: &str) {
        let json = format!(r#"{{"nodes":[{nodes}],"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}}}}]}}],"accessors":[{{"min":[-13,0,-4],"max":[13,10,4]}}]}}"#);
        let mut out = b"glTF\x02\0\0\0\0\0\0\0".to_vec();
        out.extend((json.len() as u32).to_le_bytes());
        out.extend(b"JSON");
        out.extend(json.as_bytes());
        std::fs::write(path, out).unwrap();
    }

    /// Her smoke comes out at the top middle of her funnel, where Let's Go's leaving scene stands its smoke's locator.
    #[test]
    fn the_ship_s_funnel_is_the_top_middle_of_her_chimney() {
        let dir = crate::TestPath::new(format!("zone-funnel-{}", crate::test_run_id()));
        std::fs::create_dir_all(dir.join("models")).unwrap();
        std::fs::create_dir_all(dir.join("pieces")).unwrap();
        glb(&dir.join("pieces").join("anne.glb"), r#"{"name":"h_00_ship_body_001","mesh":0},{"name":"h_00_ship_chimney_001","mesh":0,"translation":[7,2,0]}"#);
        std::fs::write(dir.join("models").join("h.json"), r#"{"pieces":[{"model":"pieces/anne.glb","at":[40,0,25]}]}"#).unwrap();
        assert_eq!(ship(&dir, "h", Cell::default()).expect("the ship").funnel, Some([7., 12., 0.]));
        let _ = std::fs::remove_dir_all(dir.to_path_buf());
    }

    /// The ground of the harbour is named `field_ship_...`: it is no ship.
    #[test]
    fn the_ship_is_the_piece_that_holds_her_hull() {
        let dir = crate::TestPath::new(format!("zone-ship-{}", crate::test_run_id()));
        std::fs::create_dir_all(dir.join("models")).unwrap();
        std::fs::create_dir_all(dir.join("pieces")).unwrap();
        glb(&dir.join("models").join("h.glb"), r#"{"name":"field_ship_005","mesh":0}"#);
        glb(&dir.join("pieces").join("crate.glb"), r#"{"name":"box","mesh":0}"#);
        glb(&dir.join("pieces").join("anne.glb"), r#"{"name":"h_00_ship_body_001","mesh":0}"#);
        std::fs::write(dir.join("models").join("h.json"), r#"{"pieces":[{"model":"pieces/crate.glb","at":[1,0,1]},{"model":"pieces/anne.glb","at":[40,-0.5,25]}]}"#).unwrap();
        let found = ship(&dir, "h", Cell(2, 3)).expect("the ship");
        assert_eq!((found.file.as_str(), found.at), ("pieces/anne.glb", placed([42., -0.5, 28.])));
        assert_eq!((found.lo, found.hi), ([-13., 0., -4.], [13., 10., 4.]));
        assert_eq!(ship(&dir, "none", Cell(0, 0)), None);
        let _ = std::fs::remove_dir_all(dir.to_path_buf());
    }
}

/// The zone and cell of the spot `id`: what a walk to a target is given.
pub fn target(zones: &[Zone], id: &str) -> Option<(String, Cell)> {
    zones.iter().find_map(|z| z.spots.iter().find(|s| s.id == id).map(|s| (z.zone.clone(), s.cell)))
}

/// FORM.md's `sea` of `models/<zone>.json`: the sides of the zone that end in water with nothing past them.
pub fn sea(folder: &Path, zone: &str) -> Vec<Side> {
    kept_json(&folder.join("models").join(format!("{zone}.json"))).ok().and_then(|json| serde_json::from_value(json.get("sea")?.clone()).ok()).unwrap_or_default()
}

/// The most a thing is lifted onto what stands in a cell, in tiles over the floor (FORM.md's own limit for `tops`): over it, it is a wall.
pub const FURNITURE_MOST: f32 = 1.5;
/// The most a thing on a walked cell is lifted onto what is drawn over the ground there: a stair's tread, not a table.
pub const STEP_MOST: f32 = 0.25;
/// A doll of the wall row also sits on a shelf or locker south of it that is taller than that (LORELEI's: 2.3).
const SHELF_MOST: f32 = 2.5;

/// The top of what a FireRed thing on the shut cell `cell` rests on, and the cell it is drawn on: what the made zone has on its own cell,
/// else, for a doll (D-1122: FireRed draws a piece's top in the wall row, where the doll sits), what stands on the cell south of it.
/// A top is `tops`' flat face, else the highest point of the piece (`solid`: a locker's top is not flat). `floor`: the ground there.
pub fn rest_top(folder: &Path, zone: &str, cell: Cell, floor: f32, doll: bool) -> Option<(f32, Cell)> {
    rest_where(folder, zone, cell, floor, doll, |_, top| Some(top))
}

/// `rest_top`, each cell that has a figure asked of `drawn` for the height there: None and the next cell is looked at.
fn rest_where(folder: &Path, zone: &str, cell: Cell, floor: f32, doll: bool, drawn: impl Fn(Cell, f32) -> Option<f32>) -> Option<(f32, Cell)> {
    let json = kept_json(&folder.join("models").join(format!("{zone}.json"))).ok();
    let said = |key: &str, at: Cell, most: f32| {
        let rows = json.as_ref()?[key].as_array()?;
        let row = rows.iter().find(|t| t[0].as_i64() == Some(at.0.into()) && t[1].as_i64() == Some(at.1.into()))?;
        Some(row[2].as_f64()? as f32 / 100.).filter(|h| *h - floor <= most)
    };
    let below = Cell(cell.0, cell.1 + 1);
    [(cell, FURNITURE_MOST), (below, SHELF_MOST)].into_iter().take(if doll { 2 } else { 1 }).find_map(|(at, most)| said("tops", at, most).or_else(|| said("solid", at, most)).and_then(|top| drawn(at, top)).map(|top| (top, at)))
}

/// Where a doll on `cell` rests, and the cell it is drawn on: `rest_top`, and `walked` is whether FireRed walks that cell. The height
/// is the highest face drawn under that cell's middle: a piece that only reaches into the cell holds no doll, which then stands on the
/// floor (BUG-5e1a7c31: a bed reaching 0.04 into three cells held three dolls in the air). A cell with no face read keeps its figure.
pub fn doll_top(folder: &Path, zone: &str, cell: Cell, floor: f32, walked: bool) -> Option<(f32, Cell)> {
    let faces = faces_of(folder, zone);
    rest_where(folder, zone, cell, floor, !walked, |at, top| match faces.0.get(&at) {
        Some(here) => here.iter().copied().filter(|h| *h > floor + 0.05 && *h <= top + 0.01).reduce(f32::max),
        None => Some(top),
    })
}

/// Reads `zone`'s faces for `face_under` now: asked on a task while the player walks to the zone, so that the frame that crosses
/// into it reads no file (BUG-24511ded).
pub fn warm_faces(folder: &Path, zone: &str) {
    faces_of(folder, zone);
}

type Faces = (std::collections::HashMap<Cell, Vec<f32>>, std::collections::HashMap<(i32, i32), [Vec<f32>; 9]>);

/// The faces drawn over each cell of `zone`, read once. (Read outside the lock: a task that reads ahead holds up no frame.)
fn faces_of(folder: &Path, zone: &str) -> std::sync::Arc<Faces> {
    static READ: std::sync::LazyLock<std::sync::Mutex<std::collections::HashMap<(PathBuf, String), std::sync::Arc<Faces>>>> = std::sync::LazyLock::new(Default::default);
    let key = (folder.to_path_buf(), zone.to_owned());
    if let Some(faces) = READ.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(&key) {
        return faces.clone();
    }
    let mut faces = Faces::default();
    let points = ball_points_of(folder, zone);
    for t in stood(folder, &drawing(folder, zone, Cell(0, 0)).unwrap_or_default()) {
        under(&t, 0., |cell, height| faces.0.entry(cell).or_default().push(height));
        for at in &points {
            for (n, by) in BALL_ROUND.iter().enumerate() {
                // (`t` stands in the game's frame, `at` in the file's)
                let here = placed([at[0] + by[0], 0., at[1] + by[1]]);
                let moved = t.map(|p| [p[0] - here[0], p[1], p[2] - here[2]]);
                let spans = |k: usize| moved.iter().any(|p| p[k] <= 0.) && moved.iter().any(|p| p[k] >= 0.);
                if !(spans(0) && spans(2)) {
                    continue;
                }
                under(&moved, 0., |cell, height| {
                    if cell == Cell(0, 0) {
                        faces.1.entry(ball_key(*at)).or_default()[n].push(height);
                    }
                });
            }
        }
    }
    READ.lock().unwrap_or_else(std::sync::PoisonError::into_inner).entry(key).or_insert_with(|| std::sync::Arc::new(faces)).clone()
}

/// The height of the highest face the made zone draws under the middle of `cell`, from the floor there up to `most` over it; None where
/// none is drawn there; where nothing at all is drawn under the point, the zone's own figure (`rest_top`), up to `most`. A thing with no shown point rests on it: the cell's `tops` and `solid` figures are the highest of anything that reaches
/// into the cell, and a piece at its corner held item balls in the air (BUG-5e1a7c41). A zone's faces are read once.
pub fn face_under(folder: &Path, zone: &str, cell: Cell, floor: f32, most: f32) -> Option<f32> {
    match faces_of(folder, zone).0.get(&cell) {
        Some(here) => here.iter().copied().filter(|h| *h >= floor - 0.01 && *h - floor <= most).reduce(f32::max),
        None => rest_top(folder, zone, cell, floor, false).map(|(top, _)| top).filter(|top| *top - floor <= most),
    }
}

/// Where an item ball's round is looked at: its middle, then eight points on it (cells, x and z from the ball's own point).
pub const BALL_ROUND: [[f32; 2]; 9] =
    [[0., 0.], [0.17, 0.], [-0.17, 0.], [0., 0.17], [0., -0.17], [0.12, 0.12], [-0.12, 0.12], [0.12, -0.12], [-0.12, -0.12]];
/// The most a ball is lifted onto what lies under part of it (a box of papers on a desk).
const BALL_LIFT: f32 = 0.3;

/// The heights drawn over each point of `BALL_ROUND` about `at` (the zone file's own frame): a cell a layer gives a thing, or its
/// shown point. None for another point. Read with the zone's faces, so a crossing reads no file for it (BUG-24511ded).
pub fn round_over(folder: &Path, zone: &str, at: [f32; 2]) -> Option<[Vec<f32>; 9]> {
    faces_of(folder, zone).1.get(&ball_key(at)).cloned()
}

fn ball_key(at: [f32; 2]) -> (i32, i32) {
    ((at[0] * 100.).round() as i32, (at[1] * 100.).round() as i32)
}

/// The points of `zone` a ball may lie at, in the file's own frame: its shown points and the middles of the cells its layers give.
fn ball_points_of(folder: &Path, zone: &str) -> Vec<[f32; 2]> {
    let Ok(layer) = kept_json(&folder.join("layers").join(format!("{zone}.json"))) else { return Vec::new() };
    let number = |v: &serde_json::Value| v.as_f64().map(|v| v as f32);
    let mut points = Vec::new();
    for row in std::iter::once(&*layer).chain(layer["also"].as_array().into_iter().flatten()) {
        let said = |key: &str| row[key].as_object().into_iter().flatten().filter(|(name, _)| name.starts_with("npc:"));
        points.extend(said("cells").filter_map(|(_, c)| Some([number(&c[0])? + 0.5, number(&c[1])? + 0.5])));
        points.extend(said("shown").filter_map(|(_, p)| Some([number(&p[0])?, number(&p[2])?])));
    }
    points
}

/// A ball resting at height `rest` with `round` drawn about it: how far it moves aside (x, z) and the height it rests at. It lies on what
/// is low under any part of it (BUG-5e1a7c41, the papers on a desk), and moves off what still stands in its round (a locker's corner).
pub fn ball_rest(round: &[Vec<f32>; 9], rest: f32) -> ([f32; 2], f32) {
    let top = round.iter().flatten().copied().filter(|h| *h >= rest - 0.01 && *h - rest <= BALL_LIFT).fold(rest, f32::max);
    let mut from = [0.; 2];
    for (at, over) in BALL_ROUND.iter().zip(round) {
        if over.iter().any(|h| *h - top > 0.1 && *h - top <= FURNITURE_MOST) {
            from = [from[0] + at[0], from[1] + at[1]];
        }
    }
    let long = f32::hypot(from[0], from[1]);
    let aside = if long > 0.01 { [-from[0] / long * 0.17, -from[1] / long * 0.17] } else { [0., 0.] };
    (aside, top)
}

/// FORM.md's `light_level` of `zones/<zone>.json`: the share of full daylight the place is drawn at.
pub fn light_level(folder: &Path, zone: &str) -> Option<f32> {
    kept_json(&folder.join("zones").join(format!("{zone}.json"))).ok()?["light_level"].as_f64().map(|level| level as f32)
}

/// Whether the zone is one Let's Go draws at full light though it is a cave: its own battle ground is the ice cave's (`arena` of
/// `zones/<zone>.json`; a rule read from pictures, no file of the game's says a place's amount).
pub fn lit_whole(folder: &Path, zone: &str) -> bool {
    kept_json(&folder.join("zones").join(format!("{zone}.json"))).is_ok_and(|json| json["arena"] == "btl_N_caveI")
}

/// FORM.md's `fog` of `zones/<zone>.json`: the colour, the distances from the eye it grows over, and the box it fills (zone cells and height).
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct Fog {
    pub colour: [f32; 3],
    pub near: f32,
    pub far: f32,
    #[serde(rename = "box")]
    pub space: FogBox,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct FogBox {
    pub at: [f32; 3],
    pub half: [f32; 3],
}

impl Fog {
    /// Whether the point of the zone's own grid (the game's numbers, a cell's middle whole) is inside the box.
    pub fn holds(&self, x: f32, z: f32) -> bool {
        let (at, half) = (self.space.at, self.space.half);
        (x + 0.5 - at[0]).abs() <= half[0] && (z + 0.5 - at[2]).abs() <= half[2]
    }
}

/// Whether FireRed's fog weather is drawn in a zone where its map's weather is fog: not where Let's Go's zone places a mist of its own.
pub fn firered_fog(folder: &Path, zone: &str, foggy: bool) -> bool {
    foggy && !kept_json(&folder.join("zones").join(format!("{zone}.json"))).ok()
        .is_some_and(|json| json["effects"].as_array().is_some_and(|list| list.iter().any(|e| e["name"].as_str().is_some_and(|n| n.contains("_mist")))))
}

/// The zone's fog, None where it says none.
pub fn fog(folder: &Path, zone: &str) -> Option<Fog> {
    serde_json::from_value(kept_json(&folder.join("zones").join(format!("{zone}.json"))).ok()?.get("fog")?.clone()).ok()
}

#[cfg(test)]
mod fog_tests {
    use super::*;

    /// The Tower's lower floors have Let's Go's own mist (an effect the zone places): FireRed's fog weather is not drawn over it. A floor
    /// with none (7F's two candle flames) keeps FireRed's, and clear weather stays clear.
    #[test]
    fn a_zone_with_lets_gos_own_mist_draws_no_firered_fog() {
        let dir = std::env::temp_dir().join(format!("fr3d-own-mist-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("zones")).unwrap();
        std::fs::write(dir.join("zones").join("misty.json"), r#"{"effects":[{"name":"ef_env_pokeTower_mist01"}]}"#).unwrap();
        std::fs::write(dir.join("zones").join("top.json"), r#"{"effects":[{"name":"ef_env_pokeTower_fire01"}],"fog":{"colour":[0.5,0.3,0.7]}}"#).unwrap();
        assert!(!firered_fog(&dir, "misty", true));
        assert!(firered_fog(&dir, "top", true));
        assert!(firered_fog(&dir, "none", true));
        assert!(!firered_fog(&dir, "top", false));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_zone_s_fog_fills_its_box() {
        let dir = crate::TestPath::new(format!("zone-fog-{}", crate::test_run_id()));
        std::fs::create_dir_all(dir.join("zones")).unwrap();
        std::fs::write(dir.join("zones").join("t.json"), r#"{"fog":{"colour":[0.5,0.25,0.75],"near":9.5,"far":100,"box":{"at":[12,0,10],"half":[12,10,10]}}}"#).unwrap();
        std::fs::write(dir.join("zones").join("n.json"), "{}").unwrap();
        let said = fog(&dir, "t").expect("a fog");
        assert_eq!((said.colour, said.near, said.far), ([0.5, 0.25, 0.75], 9.5, 100.));
        // (the form's cell c covers c to c + 1; the game's cell x is centred on x, half a cell before it)
        assert!(said.holds(0., 0.) && said.holds(23., 19.) && !said.holds(24., 0.) && !said.holds(0., 20.) && !said.holds(-1., 0.));
        assert_eq!((fog(&dir, "n"), fog(&dir, "none")), (None, None));
        let _ = std::fs::remove_dir_all(dir.to_path_buf());
    }
}

/// FORM.md's `toward.shadow` of `zones/<zone>.json`: the way the zone's light travels.
pub fn sun(folder: &Path, zone: &str) -> Option<[f32; 3]> {
    let json = kept_json(&folder.join("zones").join(format!("{zone}.json"))).ok()?;
    serde_json::from_value(json["toward"]["shadow"].clone()).ok()
}

/// A room that lies in a town's own area (`area09`, where a house or a gym has an area of its own): the harbour, open to the sky though
/// both games call it a room.
pub fn open_air(folder: &Path, zone: &str) -> bool {
    let Some(json) = kept_json(&folder.join("zones").join(format!("{zone}.json"))).ok() else { return false };
    json["kind"].as_str() == Some("room") && json["area"].as_str().is_some_and(|area| area.starts_with("area"))
}

/// A ship's deck: a room to both games whose stage is Let's Go's deck (`arena`). Nothing of it stands against the sky, so a camera low
/// enough to look past it (a battle on the spot) must find sky there.
pub fn on_deck(folder: &Path, zone: &str) -> bool {
    let Some(json) = kept_json(&folder.join("zones").join(format!("{zone}.json"))).ok() else { return false };
    json["kind"].as_str() == Some("room") && json["arena"].as_str() == Some("btl_N_deck")
}

/// Whether the zone's file says the sky is over it: every place out of doors, and a harbour's room, which is lit as a room.
pub fn says_sky(folder: &Path, zone: &str) -> bool {
    kept_json(&folder.join("zones").join(format!("{zone}.json"))).is_ok_and(|json| json["sky"] == true)
}

/// Which of the light sets `zones/<zone>.json` names: `default` under the open sky, `room` or `dungeon` under a roof.
pub fn light(folder: &Path, zone: &str) -> Option<String> {
    let json = kept_json(&folder.join("zones").join(format!("{zone}.json"))).ok()?;
    json["light"].as_str().map(str::to_owned)
}

/// A zone's `origin`: the cell of its area that the zone's own zero stands on; [0, 0] where the file gives none. All a zone file holds is in the
/// zone's cells already; what is read from Let's Go's own files is in the area's, and lies this far off.
pub fn origin(folder: &Path, zone: &str) -> [i32; 2] {
    let Ok(json) = kept_json(&folder.join("zones").join(format!("{zone}.json"))) else { return [0; 2] };
    std::array::from_fn(|a| json["origin"][a].as_i64().unwrap_or(0) as i32)
}

/// FORM.md's `sounds`: a sound heard in a zone, with its wave and how it carries (world/sounds.json).
#[derive(Clone, Debug, PartialEq)]
pub struct Heard {
    pub at: [f32; 3],
    /// Half the sides of the box it is heard whole in; none: a point.
    pub half: [f32; 3],
    pub wave: PathBuf,
    pub volume: f32,
    /// [[cells from it, gain]].
    pub curve: Vec<[f32; 2]>,
}

impl Heard {
    /// How loud it is (0 to 1) for one at (`x`, `z`), in the zone's own cells as the game counts them.
    pub fn gain(&self, x: f32, z: f32) -> f32 {
        let beyond = |p: f32, at: f32, half: f32| ((p - CELL_SHIFT - at).abs() - half).max(0.);
        let away = beyond(x, self.at[0], self.half[0]).hypot(beyond(z, self.at[2], self.half[2]));
        let after = self.curve.iter().position(|p| p[0] >= away);
        let heard = match after {
            Some(0) => self.curve[0][1],
            Some(i) => {
                let (a, b) = (self.curve[i - 1], self.curve[i]);
                a[1] + (b[1] - a[1]) * (away - a[0]) / (b[0] - a[0])
            }
            None => self.curve.last().map_or(0., |p| p[1]),
        };
        heard * self.volume
    }
}

/// The sounds of `zones/<zone>.json` that have a wave.
pub fn sounds(folder: &Path, zone: &str) -> Vec<Heard> {
    #[derive(Deserialize)]
    struct Point {
        event: String,
        at: [f32; 3],
        #[serde(default)]
        half: [f32; 3],
    }
    #[derive(Deserialize)]
    struct Wave {
        file: String,
        volume: f32,
        curve: Vec<[f32; 2]>,
    }
    let read = |path: PathBuf| kept_json(&path).ok();
    let points: Vec<Point> = read(folder.join("zones").join(format!("{zone}.json"))).and_then(|j| serde_json::from_value(j["sounds"].clone()).ok()).unwrap_or_default();
    if points.is_empty() {
        return Vec::new();
    }
    let waves: std::collections::HashMap<String, Wave> = read(folder.join("sounds.json")).and_then(|j| serde_json::from_value(j["sounds"].clone()).ok()).unwrap_or_default();
    points.into_iter().filter_map(|p| waves.get(&p.event).map(|w| Heard { at: p.at, half: p.half, wave: folder.join(&w.file), volume: w.volume, curve: w.curve.clone() })).collect()
}

/// Where the zone's healing machines stand (its spots that name Let's Go's `pc_machine`), as their pieces stand.
pub fn machines(folder: &Path, zone: &str, offset: Cell) -> Vec<[f32; 3]> {
    let spots = kept_json(&folder.join("zones").join(format!("{zone}.json"))).ok().and_then(|j| j["spots"].as_array().cloned()).unwrap_or_default();
    spots.iter().filter(|s| s["model"] == "pc_machine.gfbmdl").filter_map(|s| serde_json::from_value::<[f32; 3]>(s["at"].clone()).ok())
        .map(|at| placed([at[0] + offset.0 as f32, at[1], at[2] + offset.1 as f32])).collect()
}

/// What a healing machine's piece says of the heal (FORM.md `heal`), in the game's places: where the piece stands, the balls' places on the
/// machine, the places of the team's cards before the screen, and the screen's clip as its file's text (scene_anim.rs reads it).
#[derive(Clone, Debug, PartialEq)]
pub struct Heal {
    pub at: [f32; 3],
    pub balls: Vec<[f32; 3]>,
    pub cards: Vec<[f32; 3]>,
    pub screen: Option<String>,
}

pub fn heals(folder: &Path, zone: &str, offset: Cell) -> Result<Vec<Heal>, String> {
    #[derive(Deserialize)]
    struct Said {
        #[serde(default)]
        balls: Vec<[f32; 3]>,
        #[serde(default)]
        cards: Vec<[f32; 3]>,
        #[serde(default)]
        screen: Option<serde_json::Value>,
    }
    #[derive(Deserialize)]
    struct Row {
        at: [f32; 3],
        #[serde(default)]
        turn: f32,
        #[serde(default = "whole")]
        scale: [f32; 3],
        #[serde(default)]
        heal: Option<Said>,
    }
    #[derive(Deserialize)]
    struct Listed {
        pieces: Vec<Row>,
    }
    let list = folder.join("models").join(format!("{zone}.json"));
    if !list.is_file() {
        return Ok(Vec::new());
    }
    let listed: Listed = kept(&list)?;
    Ok(listed.pieces.into_iter().filter_map(|row| {
        let said = row.heal?;
        let at = [row.at[0] + offset.0 as f32, row.at[1], row.at[2] + offset.1 as f32];
        let (sin, cos) = row.turn.to_radians().sin_cos();
        let stood = |p: &[f32; 3]| {
            let (x, y, z) = (p[0] * row.scale[0], p[1] * row.scale[1], p[2] * row.scale[2]);
            placed([at[0] + x * cos + z * sin, at[1] + y, at[2] - x * sin + z * cos])
        };
        Some(Heal { at: placed(at), balls: said.balls.iter().map(stood).collect(), cards: said.cards.iter().map(stood).collect(), screen: said.screen.map(|s| s.to_string()) })
    }).collect())
}

/// What was read of each file, with the time and length it had then.
type Stamped<V> = std::sync::LazyLock<std::sync::Mutex<std::collections::HashMap<PathBuf, (std::time::SystemTime, u64, V)>>>;

/// `read` of `file`, kept while the file is unchanged. None for a file that is gone or that `read` cannot read.
fn by_stamp<V: Clone>(kept: &Stamped<V>, file: &Path, read: impl FnOnce() -> Option<V>) -> Option<V> {
    let now = std::fs::metadata(file).and_then(|m| Ok((m.modified()?, m.len()))).ok()?;
    let held = |kept: &Stamped<V>| kept.lock().unwrap_or_else(|e| e.into_inner()).get(file).filter(|k| (k.0, k.1) == now).map(|k| k.2.clone());
    if let Some(value) = held(kept) {
        return Some(value);
    }
    // (read with nothing locked: another thread's file does not wait for this one)
    let value = read()?;
    let mut kept = kept.lock().unwrap_or_else(|e| e.into_inner());
    // (as `kept_json`: what is far behind is let go rather than held for the whole play)
    if kept.len() >= KEPT_MODELS {
        kept.clear();
    }
    kept.insert(file.to_owned(), (now.0, now.1, value.clone()));
    Some(value)
}
const KEPT_MODELS: usize = 256;

/// A GLB's JSON chunk, read without the binary that follows it. Gates, healers, doors and the ship ask the same pieces at every crossing.
fn glb_json(file: &Path) -> Option<std::sync::Arc<serde_json::Value>> {
    by_stamp(&HEADS, file, || {
        use std::io::Read;
        let mut f = std::fs::File::open(file).ok()?;
        let mut head = [0u8; 20];
        f.read_exact(&mut head).ok()?;
        let long = u32::from_le_bytes(head[12..16].try_into().ok()?);
        let mut json = Vec::new();
        f.take(u64::from(long)).read_to_end(&mut json).ok()?;
        serde_json::from_slice(&json).ok().map(std::sync::Arc::new)
    })
}

/// A GLB's triangles (`model_triangles`), kept while the file is unchanged.
fn triangles_of(file: &Path) -> std::sync::Arc<Vec<(u64, [[f32; 3]; 3])>> {
    static KEPT: Stamped<std::sync::Arc<Vec<(u64, [[f32; 3]; 3])>>> = std::sync::LazyLock::new(Default::default);
    by_stamp(&KEPT, file, || model_triangles(&std::fs::read(file).ok()?).map(std::sync::Arc::new)).unwrap_or_default()
}

/// The heads of the models' files read so far.
static HEADS: Stamped<std::sync::Arc<serde_json::Value>> = std::sync::LazyLock::new(Default::default);

/// Whether `file`'s head (its motions) is read and kept, so that asking it opens no file.
pub fn head_kept(file: &Path) -> bool {
    HEADS.lock().unwrap_or_else(|e| e.into_inner()).contains_key(file)
}

/// The names of a GLB's motions, in the file's order.
pub fn motions(file: &Path) -> Vec<String> {
    glb_json(file).and_then(|j| j["animations"].as_array().map(|a| a.iter().map(|m| m["name"].as_str().unwrap_or("").to_owned()).collect())).unwrap_or_default()
}

/// The faces of a model's file that are solid (no water, foam, sky, fire or gas), as its nodes stand them; none for a file that cannot
/// be read. A battle's arena is asked for its walls.
pub fn model_faces(file: &Path) -> Vec<[[f32; 3]; 3]> {
    let triangles = std::fs::read(file).ok().and_then(|glb| model_triangles(&glb)).unwrap_or_default();
    triangles.into_iter().filter(|(kind, _)| !matches!(kind, 5 | 6 | 7 | 9 | 10)).map(|(_, t)| t).collect()
}

/// The triangles of a GLB's bytes, each with its material's Let's Go kind, where its nodes stand them; None where it is not one.
fn model_triangles(glb: &[u8]) -> Option<Vec<(u64, [[f32; 3]; 3])>> {
    let word = |at: usize| Some(u32::from_le_bytes(glb.get(at..at + 4)?.try_into().ok()?) as usize);
    let long = word(12)?;
    let json: serde_json::Value = serde_json::from_slice(glb.get(20..20 + long)?).ok()?;
    let bin = glb.get(28 + long..)?;
    // Where an accessor's values start, how far apart they stand and how many they are.
    let values = |accessor: &serde_json::Value, size: usize| {
        let a = &json["accessors"][accessor.as_u64()? as usize];
        let view = &json["bufferViews"][a["bufferView"].as_u64()? as usize];
        let from = view["byteOffset"].as_u64().unwrap_or(0) + a["byteOffset"].as_u64().unwrap_or(0);
        let apart = view["byteStride"].as_u64().map_or(size, |s| s as usize);
        Some((from as usize, apart, a["count"].as_u64()? as usize, a["componentType"].as_u64()?))
    };
    let float = |at: usize| Some(f32::from_le_bytes(bin.get(at..at + 4)?.try_into().ok()?));
    let nodes = json["nodes"].as_array()?;
    let child: std::collections::HashSet<u64> = nodes.iter().flat_map(|n| n["children"].as_array().into_iter().flatten().filter_map(serde_json::Value::as_u64)).collect();
    // Each node with what its parents did to a point, innermost first.
    let mut open: Vec<(usize, Vec<usize>)> = (0..nodes.len()).filter(|i| !child.contains(&(*i as u64))).map(|i| (i, Vec::new())).collect();
    let mut out = Vec::new();
    while let Some((i, above)) = open.pop() {
        let node = nodes.get(i)?;
        let mut chain = vec![i];
        chain.extend(&above);
        open.extend(node["children"].as_array().into_iter().flatten().filter_map(serde_json::Value::as_u64).map(|c| (c as usize, chain.clone())));
        let Some(mesh) = node["mesh"].as_u64() else { continue };
        let stood = |mut p: [f32; 3]| {
            for &n in &chain {
                let number = |key: &str, k: usize, or: f32| nodes[n][key][k].as_f64().map_or(or, |v| v as f32);
                let v: [f32; 3] = std::array::from_fn(|k| p[k] * number("scale", k, 1.));
                let q: [f32; 4] = std::array::from_fn(|k| number("rotation", k, if k == 3 { 1. } else { 0. }));
                let cross = |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
                let u = [q[0], q[1], q[2]];
                let t = cross(u, v).map(|c| 2. * c);
                let s = cross(u, t);
                p = std::array::from_fn(|k| v[k] + q[3] * t[k] + s[k] + number("translation", k, 0.));
            }
            p
        };
        for primitive in json["meshes"][mesh as usize]["primitives"].as_array().into_iter().flatten() {
            // (a room's fourth wall is no solid face: read by the resting camera it would raise it in every room, BUG-5e1a7c5d)
            if primitive["material"].as_u64().and_then(|m| json["materials"][m as usize]["name"].as_str()).is_some_and(|n| n.ends_with(crate::near_side::FOURTH)) {
                continue;
            }
            let kind = primitive["material"].as_u64().and_then(|m| json["materials"][m as usize]["extras"]["lg"]["kind"].as_u64()).unwrap_or(0);
            let (from, apart, count, _) = values(&primitive["attributes"]["POSITION"], 12)?;
            let points = (0..count).map(|i| Some(stood([float(from + i * apart)?, float(from + i * apart + 4)?, float(from + i * apart + 8)?]))).collect::<Option<Vec<_>>>()?;
            let order: Vec<usize> = match values(&primitive["indices"], 0) {
                Some((from, _, count, kind)) => {
                    let size = match kind { 5121 => 1, 5123 => 2, _ => 4 };
                    (0..count).map(|i| bin.get(from + i * size..from + (i + 1) * size).map(|b| b.iter().rev().fold(0, |n, b| n << 8 | usize::from(*b)))).collect::<Option<_>>()?
                }
                None => (0..count).collect(),
            };
            for t in order.chunks_exact(3) {
                out.push((kind, [*points.get(t[0])?, *points.get(t[1])?, *points.get(t[2])?]));
            }
        }
    }
    Some(out)
}

/// The cells whose middle (`middle` past the whole number) lies under the triangle, each with the triangle's height there.
fn under(t: &[[f32; 3]; 3], middle: f32, mut mark: impl FnMut(Cell, f32)) {
    let low = |k: usize| (t[0][k].min(t[1][k]).min(t[2][k]) - middle).ceil() as i32;
    let high = |k: usize| (t[0][k].max(t[1][k]).max(t[2][k]) - middle).floor() as i32;
    for z in low(2)..=high(2) {
        for x in low(0)..=high(0) {
            let (px, pz) = (x as f32 + middle, z as f32 + middle);
            let side = |p: &[f32; 3], q: &[f32; 3]| (q[0] - p[0]) * (pz - p[2]) - (q[2] - p[2]) * (px - p[0]);
            let sides = [side(&t[1], &t[2]), side(&t[2], &t[0]), side(&t[0], &t[1])];
            let whole: f32 = sides.iter().sum();
            if whole != 0. && (sides.iter().all(|s| *s >= 0.) || sides.iter().all(|s| *s <= 0.)) {
                mark(Cell(x, z), (0..3).map(|i| sides[i] * t[i][1]).sum::<f32>() / whole);
            }
        }
    }
}

/// How high each cell of the drawn zones is solid: what the maker says (FORM.md's `solid` of `models/<zone>.json`, or of the shown layout's
/// file: `[[x, z, h]]`, h in hundredths of a cell); measured from what is drawn (`solid_tops`) for a zone whose file says nothing yet.
pub fn solid(folder: &Path, drawn: &[(String, Cell)], form: Option<&str>) -> std::collections::HashMap<Cell, f32> {
    let mut tops = std::collections::HashMap::new();
    for (zone, by) in drawn {
        let said = |name: String| -> Option<Vec<(i32, i32, f32)>> {
            serde_json::from_value(kept_json(&folder.join("models").join(name)).ok()?.get("solid")?.clone()).ok()
        };
        let cells = match form.and_then(|form| said(format!("{zone}@{form}.json"))).or_else(|| said(format!("{zone}.json"))) {
            Some(said) => said.into_iter().map(|(x, z, h)| (Cell(x, z).offset(*by), h / 100.)).collect(),
            None => solid_tops(folder, &drawing(folder, zone, *by).unwrap_or_default()),
        };
        for (cell, height) in cells {
            let top = tops.entry(cell).or_insert(height);
            *top = f32::max(*top, height);
        }
    }
    tops
}

/// How far over its floor a thing starts that hangs: over RED's head and the low eyes of the camera.
pub const HANGS: f32 = 1.8;

/// Lowers `tops` (the highest of anything over each cell) to what STANDS there, where the rest hangs: a floor is drawn under the cell,
/// and what is higher starts HANGS or more over it with a gap under it (a ceiling light, a sign, a lintel). Nothing is inside the air
/// under a lamp: the camera and the sights read this figure as a column from the floor (BUG-5e1a7c47, the light behind BLAINE's stage).
pub fn unhang(tops: &mut std::collections::HashMap<Cell, f32>, triangles: &[[[f32; 3]; 3]], floor: impl Fn(Cell) -> Option<f32>) {
    let mut faces: std::collections::HashMap<Cell, Vec<(f32, f32)>> = Default::default();
    for t in triangles {
        let (u, v): ([f32; 3], [f32; 3]) = (std::array::from_fn(|k| t[1][k] - t[0][k]), std::array::from_fn(|k| t[2][k] - t[0][k]));
        let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        let length = n.iter().map(|k| k * k).sum::<f32>().sqrt().max(1e-9);
        // a face belongs to the cell on its solid side: its footprint stepped a tenth of a cell against its normal
        let span = |k: usize| {
            let at = t.map(|p| p[k] - n[k] / length * 0.1);
            (at[0].min(at[1]).min(at[2]), at[0].max(at[1]).max(at[2]))
        };
        let ((x0, x1), (z0, z1)) = (span(0), span(2));
        let high = (t[0][1].min(t[1][1]).min(t[2][1]), t[0][1].max(t[1][1]).max(t[2][1]));
        for x in (x0 - 0.48).floor() as i32 + 1..(x1 + 0.48).ceil() as i32 {
            for z in (z0 - 0.48).floor() as i32 + 1..(z1 + 0.48).ceil() as i32 {
                if tops.contains_key(&Cell(x, z)) {
                    faces.entry(Cell(x, z)).or_default().push(high);
                }
            }
        }
    }
    for (cell, mut over) in faces {
        let Some(floor) = floor(cell) else { continue };
        // (with no floor drawn under it, what is high over a cell may be the ground itself: left as it is)
        if !over.iter().any(|(_, top)| *top <= floor + 0.45) {
            continue;
        }
        // (only a figure a hanging thing made is lowered: what no drawn face accounts for stays as the zone says it)
        if !over.iter().any(|&(low, high)| low >= floor + HANGS && tops.get(&cell).is_some_and(|top| high >= *top - 0.1)) {
            continue;
        }
        over.sort_by(|a, b| a.0.total_cmp(&b.0));
        let stands = over.iter().fold(floor, |reach, &(low, top)| if low < floor + HANGS || low <= reach + 0.1 { reach.max(top) } else { reach });
        if let Some(top) = tops.get_mut(&cell).filter(|top| stands < **top - 0.1) {
            *top = stands;
        }
    }
}

/// The solid triangles of what the drawn zones stand, in the drawn place's frame (tiles).
pub fn solid_triangles(folder: &Path, drawn: &[(String, Cell)]) -> Vec<[[f32; 3]; 3]> {
    drawn.iter().flat_map(|(zone, by)| stood(folder, &drawing(folder, zone, *by).unwrap_or_default())).collect()
}

/// Each thing the drawn zones stand, with its solid faces: whether it is a zone's own model, where it stands, its triangles.
pub fn solid_pieces(folder: &Path, drawn: &[(String, Cell)]) -> Vec<(bool, [f32; 3], Vec<[[f32; 3]; 3]>)> {
    drawn
        .iter()
        .flat_map(|(zone, by)| {
            let model = format!("models/{zone}.glb");
            drawing(folder, zone, *by).unwrap_or_default().into_iter().map(move |p| (p.file == model, p))
        })
        .map(|(model, p)| (model, p.at, stood(folder, std::slice::from_ref(&p))))
        .collect()
}

/// `solid_triangles` in two lots: Let's Go's (the zone's model and what it placed) and ours (RED hidden, D-1848: whose piece hides him).
pub fn solid_lots(folder: &Path, drawn: &[(String, Cell)]) -> [Vec<[[f32; 3]; 3]>; 2] {
    let mut lots: [Vec<[[f32; 3]; 3]>; 2] = Default::default();
    for (zone, by) in drawn {
        let placed = drawing(folder, zone, *by).unwrap_or_default();
        let list = folder.join("models").join(format!("{zone}.json"));
        let pieces = list.is_file().then(|| kept::<Pieces>(&list).ok()).flatten();
        // (`drawing`'s order: the zone's model where it has one, then the pieces, then those that appear)
        let model = usize::from(folder.join("models").join(format!("{zone}.glb")).is_file());
        let ours: Vec<bool> = std::iter::repeat(false)
            .take(model)
            .chain(pieces.into_iter().flat_map(|p| p.pieces.into_iter().chain(p.shown)).map(|p| p.dress.is_some() || p.ours))
            .collect();
        for (p, ours) in placed.into_iter().zip(ours) {
            lots[usize::from(ours)].extend(stood(folder, std::slice::from_ref(&p)));
        }
    }
    lots
}

/// What `placed` stands that is solid: water, its foam, the sky, fire and gas are not.
fn stood(folder: &Path, placed: &[Placed]) -> Vec<[[f32; 3]; 3]> {
    let mut read: std::collections::HashMap<&str, std::sync::Arc<Vec<(u64, [[f32; 3]; 3])>>> = Default::default();
    let mut out = Vec::new();
    for p in placed {
        let triangles = read.entry(&p.file).or_insert_with(|| triangles_of(&folder.join(&p.file)));
        let (sin, cos) = p.turn.sin_cos();
        out.extend(triangles.iter().filter(|(kind, _)| !matches!(kind, 5 | 6 | 7 | 9 | 10)).map(|(_, t)| {
            t.map(|v| {
                let [x, y, z]: [f32; 3] = std::array::from_fn(|k| v[k] * p.scale[k]);
                [x * cos + z * sin + p.at[0], y + p.at[1], z * cos - x * sin + p.at[2]]
            })
        }));
    }
    out
}

/// The highest solid point over each cell of what `placed` stands (tiles, in the drawn place's frame).
pub fn solid_tops(folder: &Path, placed: &[Placed]) -> std::collections::HashMap<Cell, f32> {
    let mut tops = std::collections::HashMap::new();
    let mut mark = |cell: Cell, height: f32| {
        let top = tops.entry(cell).or_insert(height);
        *top = f32::max(*top, height);
    };
    for t in stood(folder, placed) {
        under(&t, 0., &mut mark);
        // What stands upright covers no cell's middle: its edges say where it is.
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            let steps = (((b[0] - a[0]).hypot(b[2] - a[2]) * 2.).ceil() as usize).max(1);
            for i in 0..=steps {
                let at: [f32; 3] = std::array::from_fn(|k| a[k] + (b[k] - a[k]) * i as f32 / steps as f32);
                mark(Cell(at[0].round() as i32, at[2].round() as i32), at[1]);
            }
        }
    }
    tops
}

/// FORM.md's `water` of `models/<zone>.json`: the zone's model holds a sheet over every one of its water cells.
pub fn holds_water(folder: &Path, zone: &str, form: Option<&str>) -> bool {
    // (a layout with a model of its own says for itself, as `solid` reads it)
    let path = |name: String| folder.join("models").join(name);
    let said = form.map(|form| path(format!("{zone}@{form}.json"))).filter(|p| p.is_file()).unwrap_or_else(|| path(format!("{zone}.json")));
    kept_json(&said).ok().is_some_and(|json| json["water"].as_u64() == Some(1))
}

/// Whether a GLB holds a motion of its own.
pub fn animated(file: &Path) -> bool {
    glb_json(file).is_some_and(|j| j["animations"].as_array().is_some_and(|a| !a.is_empty()))
}


/// The floor under the point `x`, `z` of a zone, in tiles: the heights stand at the cells' centres (the game's whole numbers), straight
/// between them, and past the edge the edge's own. None for a place with no heights of its own (world.json's).
pub fn height_at(map: &Map, x: f32, z: f32) -> Option<f32> {
    if map.heights.is_empty() {
        return None;
    }
    let (w, h) = (map.width(), map.height());
    let (x, z) = (x.clamp(0., (w - 1) as f32), z.clamp(0., (h - 1) as f32));
    let (x0, z0) = (x.floor() as usize, z.floor() as usize);
    let (x1, z1) = ((x0 + 1).min(w - 1), (z0 + 1).min(h - 1));
    let (fx, fz) = (x - x0 as f32, z - z0 as f32);
    let at = |x: usize, z: usize| map.heights[z * w + x];
    let row = |z: usize| at(x0, z) * (1. - fx) + at(x1, z) * fx;
    Some(row(z0) * (1. - fz) + row(z1) * fz)
}

/// How much higher than the floor a scripted walker is drawn at `x`, `z`: straight between cell middles, 0 on a cell the zone does not name.
pub fn over_at(map: &Map, x: f32, z: f32) -> f32 {
    if map.over.is_empty() {
        return 0.;
    }
    let (x0, z0) = (x.floor(), z.floor());
    let (fx, fz) = (x - x0, z - z0);
    let at = |x: f32, z: f32| map.over.iter().find(|(c, _)| *c == crate::Cell(x as i32, z as i32)).map_or(0., |(_, h)| *h);
    let row = |z: f32| at(x0, z) * (1. - fx) + at(x0 + 1., z) * fx;
    row(z0) * (1. - fz) + row(z0 + 1.) * fz
}

/// Where a boat floats at `x`, `z` of a zone: the water's own height on a water cell, else (past the zone's edge, where the boat of
/// Cinnabar lies) the sea's, the lowest water of the zone. None for a place with no heights or no water.
pub fn float_level(map: &Map, x: f32, z: f32) -> Option<f32> {
    if map.heights.is_empty() {
        return None;
    }
    let at = crate::Cell(x.round() as i32, z.round() as i32);
    if map.water(at) {
        return height_at(map, x, z);
    }
    let cells = (0..map.height() as i32).flat_map(|y| (0..map.width() as i32).map(move |x| crate::Cell(x, y)));
    cells.filter(|c| map.water(*c)).filter_map(|c| height_at(map, c.0 as f32, c.1 as f32)).reduce(f32::min)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_boat_past_the_zone_s_edge_floats_on_its_sea() {
        // Three cells: land at 0, the sea at -0.5, a pond at 1.
        let mut map = crate::Map::empty("z", vec!["...".into()], crate::Cell(0, 0));
        map.heights = vec![0., -0.5, 1.];
        map.behaviors = vec![0, 0x15, 0x10];
        assert_eq!(super::float_level(&map, 1., 0.), Some(-0.5), "on the water");
        assert_eq!(super::float_level(&map, 2., 0.), Some(1.), "on a pond");
        assert_eq!(super::float_level(&map, 7., 0.), Some(-0.5), "past the edge: the sea, not the edge's ground");
        assert_eq!(super::float_level(&map, 0., 0.), Some(-0.5), "a shore cell");
        map.heights = Vec::new();
        assert_eq!(super::float_level(&map, 1., 0.), None);
    }

    /// BUG (the A/B's row 10, 12-25): a battle on the spot on the S.S. ANNE's deck looked past the model into a room's black.
    #[test]
    fn a_deck_is_told_by_its_stage() {
        let dir = std::env::temp_dir().join(format!("fr3d-on-deck-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("zones")).unwrap();
        for (zone, kind, arena) in [("deck", "room", "btl_N_deck"), ("cabin", "room", "btl_N_room"), ("pier", "town", "btl_N_deck")] {
            std::fs::write(dir.join("zones").join(format!("{zone}.json")), format!(r#"{{"kind":"{kind}","arena":"{arena}"}}"#)).unwrap();
        }
        assert!(on_deck(&dir, "deck"));
        for zone in ["cabin", "pier", "none"] {
            assert!(!on_deck(&dir, zone), "{zone}");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A room to both games that lies in a town's own area is out of doors (Let's Go's harbour, the S.S. ANNE beside it): a gym with a
    /// pool, a cave and the town itself say nothing of the kind.
    #[test]
    fn a_room_in_a_towns_area_is_under_the_open_sky() {
        let dir = std::env::temp_dir().join(format!("fr3d-open-air-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("zones")).unwrap();
        for (zone, kind, area) in [("harbour", "room", "area09"), ("gym", "room", "t004gym"), ("cave", "cave", "area09"), ("town", "town", "area09")] {
            std::fs::write(dir.join("zones").join(format!("{zone}.json")), format!(r#"{{"kind":"{kind}","area":"{area}"}}"#)).unwrap();
        }
        assert!(open_air(&dir, "harbour"));
        for zone in ["gym", "cave", "town", "none"] {
            assert!(!open_air(&dir, zone), "{zone}");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The healing machine's row says where its balls and cards stand, from the piece's own origin: they stand where the piece does.
    #[test]
    fn the_healing_machines_places_stand_with_its_piece() {
        let dir = std::env::temp_dir().join(format!("fr3d-heals-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("models")).unwrap();
        std::fs::write(dir.join("models").join("c.json"), r#"{"pieces":[{"model":"pieces/pc.glb","at":[9.0,0,3.0],
            "heal":{"balls":[[-0.46,0.73,0.62],[0.0,0.73,0.62]],"cards":[[-0.93,2.37,1.17]],"screen":{"frames":60,"fps":30,"materials":{}}}},
            {"model":"pieces/pot.glb","at":[1,0,1]}]}"#).unwrap();
        let heals = heals(&dir, "c", Cell(2, 0)).unwrap();
        assert_eq!(heals.len(), 1);
        let h = &heals[0];
        assert_eq!(h.at, placed([11., 0., 3.]));
        let near = |a: [f32; 3], b: [f32; 3]| (0..3).all(|i| (a[i] - b[i]).abs() < 1e-4);
        assert!(near(h.balls[0], placed([10.54, 0.73, 3.62])) && near(h.balls[1], placed([11., 0.73, 3.62])), "{:?}", h.balls);
        assert!(near(h.cards[0], placed([10.07, 2.37, 4.17])), "{:?}", h.cards);
        assert!(h.screen.as_deref().is_some_and(|s| s.contains("\"frames\":60")));
        let _ = std::fs::remove_dir_all(dir);
    }

    use super::*;

    /// Two quads of four points each, one a material, the second's node moved by `moved` ({} leaves it).
    fn made_glb(points: &[[f32; 3]; 8], kinds: [u64; 2], moved: serde_json::Value) -> std::path::PathBuf {
        let order: [u16; 6] = [0, 1, 2, 0, 2, 3];
        let mut bin: Vec<u8> = points.iter().flatten().flat_map(|v| v.to_le_bytes()).collect();
        bin.extend(order.iter().flat_map(|v| v.to_le_bytes()));
        let prim = |from: usize, material: usize| serde_json::json!({"attributes": {"POSITION": from}, "indices": 2, "material": material});
        let mut second = serde_json::json!({"mesh": 1});
        second.as_object_mut().unwrap().extend(moved.as_object().unwrap().clone());
        let json = serde_json::json!({"meshes": [{"primitives": [prim(0, 0)]}, {"primitives": [prim(1, 1)]}], "nodes": [{"mesh": 0}, second],
            "materials": [{"extras": {"lg": {"kind": kinds[0]}}}, {"extras": {"lg": {"kind": kinds[1]}}}],
            "accessors": [{"bufferView": 0, "componentType": 5126, "count": 4, "type": "VEC3"}, {"bufferView": 0, "byteOffset": 48, "componentType": 5126, "count": 4, "type": "VEC3"},
                {"bufferView": 1, "componentType": 5123, "count": 6, "type": "SCALAR"}],
            "bufferViews": [{"buffer": 0, "byteOffset": 0, "byteLength": 96}, {"buffer": 0, "byteOffset": 96, "byteLength": 12}]});
        let mut text = serde_json::to_vec(&json).unwrap();
        while text.len() % 4 != 0 {
            text.push(b' ');
        }
        let mut glb = b"glTF".to_vec();
        for word in [2, (28 + text.len() + bin.len()) as u32, text.len() as u32, 0x4E4F_534A] {
            glb.extend(u32::to_le_bytes(word));
        }
        glb.extend(&text);
        glb.extend(u32::to_le_bytes(bin.len() as u32));
        glb.extend(u32::to_le_bytes(0x004E_4942));
        glb.extend(&bin);
        let file = std::env::temp_dir().join(format!("fr3d-glb-{}.glb", crate::test_run_id()));
        std::fs::write(&file, glb).unwrap();
        file
    }

    /// BUG-5e1a7c5d: the fourth wall is no solid face, so the resting camera reads a room as it did before it had one.
    #[test]
    fn the_fourth_wall_is_no_solid_face() {
        let points: [[f32; 3]; 8] = [[0., 0., 0.], [2., 0., 0.], [2., 0., 2.], [0., 0., 2.], [0., 0., 3.], [2., 0., 3.], [2., 3., 3.], [0., 3., 3.]];
        let with = |name: &str| {
            let file = made_glb(&points, [0, 0], serde_json::json!({}));
            let mut glb = std::fs::read(&file).unwrap();
            std::fs::remove_file(&file).unwrap();
            // the second material takes a name, the JSON chunk padded back to its length
            let long = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
            let mut json: serde_json::Value = serde_json::from_slice(&glb[20..20 + long]).unwrap();
            json["materials"][1]["name"] = name.into();
            let mut text = serde_json::to_vec(&json).unwrap();
            while text.len() % 4 != 0 {
                text.push(b' ');
            }
            let rest = glb.split_off(20 + long);
            glb.truncate(12);
            glb.extend((text.len() as u32).to_le_bytes());
            glb.extend(0x4E4F_534Au32.to_le_bytes());
            glb.extend(text);
            glb.extend(rest);
            super::model_triangles(&glb).expect("read").len()
        };
        assert_eq!(with("wall"), 4, "a wall's faces are solid");
        assert_eq!(with("wall_fourthwall"), 2, "the fourth wall's are not read");
    }

    #[test]
    fn a_doll_stands_on_the_made_piece_in_its_cell_whether_the_cell_is_walked_or_not() {
        let dir = std::env::temp_dir().join(format!("fr3d-doll-top-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("models")).unwrap();
        std::fs::write(dir.join("models").join("house.json"), r#"{"solid": [[0, 3, 74], [0, 2, 74], [9, 1, 230], [4, 5, 74]]}"#).unwrap();
        let doll = |x, y, walked| doll_top(&dir, "house", Cell(x, y), 0., walked);
        // BUG-5e1a7c31: JIGGLYPUFF stands on a cell FireRed walks, with a piece 0.74 high in it
        assert_eq!(doll(0, 3, true), Some((0.74, Cell(0, 3))), "walked, a piece in the cell: on its top");
        assert_eq!(doll(1, 5, true), None, "walked and bare: the floor");
        assert_eq!(doll(4, 4, true), None, "a walked cell takes nothing from the one south of it");
        assert_eq!(doll(9, 0, false), Some((2.3, Cell(9, 1))), "the wall row's doll on the tall shelf south of it");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// LORELEI's dolls stood on the floor behind the lockers: a doll of the wall row rests on the piece south of it, at its highest
    /// point where the maker gives it no flat top; a wall is no furniture, and only a doll is moved to a neighbour.
    #[test]
    fn a_thing_on_a_shut_cell_rests_on_the_made_piece_there_and_a_doll_in_the_wall_row_on_the_one_below() {
        let dir = std::env::temp_dir().join(format!("fr3d-rest-top-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("models")).unwrap();
        std::fs::write(dir.join("models").join("house.json"), r#"{"solid": [[9, 1, 146], [1, 0, 291], [1, 1, 291], [3, 3, 80], [5, 1, 230]], "tops": [[3, 3, 66]]}"#).unwrap();
        let rest = |x, y, doll| rest_top(&dir, "house", Cell(x, y), 0., doll);
        assert_eq!(rest(9, 0, true), Some((1.46, Cell(9, 1))), "on the lockers in front of its wall");
        assert_eq!(rest(9, 1, false), Some((1.46, Cell(9, 1))), "no flat top: the piece's highest point");
        assert_eq!(rest(3, 3, true), Some((0.66, Cell(3, 3))), "a flat top before the highest point");
        assert_eq!(rest(9, 0, false), None, "a ball is not moved");
        assert_eq!(rest(1, 0, true), None, "a wall is no furniture");
        // BUG-5e1a7c31: LORELEI's PIDGEOT and FEAROW stood unseen on the floor behind shelves 2.3 high
        assert_eq!(rest(5, 0, true), Some((2.3, Cell(5, 1))), "a doll sits on the tall shelf south of its wall row");
        assert_eq!(rest(5, 1, true), None, "on its own cell that is a wall");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// BUG-5e1a7c47: a ceiling light is nothing to be inside of from the floor up; a wall is.
    #[test]
    fn what_hangs_over_a_cell_is_no_column_from_its_floor() {
        // two faces of a level square at height `y` over the cells x0..=x1, seen from above; `side`: an upright face along x at `z`
        let level = |x0: f32, x1: f32, y: f32| [[[x0, y, -0.5], [x0, y, 0.5], [x1, y, 0.5]], [[x0, y, -0.5], [x1, y, 0.5], [x1, y, -0.5]]];
        let side = |x0: f32, x1: f32, z: f32, low: f32, high: f32| [[[x0, low, z], [x1, low, z], [x1, high, z]], [[x0, low, z], [x1, high, z], [x0, high, z]]];
        let mut faces = Vec::new();
        faces.extend(level(-0.5, 3.5, 0.)); // the floor
        faces.extend(level(-0.5, 0.5, 4.6)); // cell 0: a light
        faces.extend(side(-0.3, 0.3, 0.3, 2.6, 4.6));
        faces.extend(level(0.6, 1.4, 1.0)); // cell 1: a seat under a light
        faces.extend(side(0.6, 1.4, 0.4, 0., 1.0));
        faces.extend(level(0.6, 1.4, 4.6));
        faces.extend(level(1.5, 2.5, 4.6)); // cell 2: a wall's block, its side on the cell's edge
        faces.extend(side(1.5, 2.5, 0.5, 0., 4.6));
        let mut tops: std::collections::HashMap<Cell, f32> = [(Cell(0, 0), 4.6), (Cell(1, 0), 4.6), (Cell(2, 0), 4.6), (Cell(3, 0), 3.), (Cell(9, 9), 3.), (Cell(4, 0), 2.6)].into();
        faces.extend(level(3.6, 4.4, 0.)); // cell 4: a loft one walks on, a floor drawn under it too
        faces.extend(level(3.6, 4.4, 2.6));
        unhang(&mut tops, &faces, |c| Some(if c == Cell(4, 0) { 2.6 } else { 0. }));
        assert_eq!(tops[&Cell(4, 0)], 2.6, "the loft's own floor stands");
        assert_eq!((tops[&Cell(0, 0)], tops[&Cell(1, 0)], tops[&Cell(2, 0)]), (0., 1.0, 4.6), "the light, the seat under one, the wall");
        assert_eq!((tops[&Cell(3, 0)], tops[&Cell(9, 9)]), (3., 3.), "only a floor drawn, or nothing at all: as the zone says");
    }

    /// BUG-5e1a7c31: a bed reaching 0.04 into the cells beside it gave them its height, and LORELEI's dolls hung there in the air.
    #[test]
    fn a_doll_beside_a_piece_that_only_reaches_into_its_cell_stands_on_the_floor() {
        // a tall piece in the corner of cell (1, 0), a table over cell (2, 0), a floor under cell (1, 0)
        let points: [[f32; 3]; 8] = [[1.7, 1.25, 0.7], [1.95, 1.25, 0.7], [1.95, 1.25, 0.95], [1.7, 1.25, 0.95], [2., 0.65, 0.], [3., 0.65, 0.], [3., 0.65, 1.], [2., 0.65, 1.]];
        let under = [[1., 0., 0.], [2., 0., 0.], [2., 0., 1.], [1., 0., 1.], [1., 0., 0.], [2., 0., 0.], [2., 0., 1.], [1., 0., 1.]];
        let dir = std::env::temp_dir().join(format!("fr3d-doll-drawn-{}", crate::test_run_id()));
        std::fs::create_dir_all(dir.join("models")).unwrap();
        std::fs::create_dir_all(dir.join("pieces")).unwrap();
        std::fs::rename(made_glb(&points, [0, 0], serde_json::json!({})), dir.join("models").join("house.glb")).unwrap();
        std::fs::rename(made_glb(&under, [0, 0], serde_json::json!({})), dir.join("pieces").join("floor.glb")).unwrap();
        std::fs::write(dir.join("models").join("house.json"), r#"{"pieces": [{"model": "pieces/floor.glb", "at": [0, 0, 0]}], "solid": [[1, 0, 125], [2, 0, 65], [3, 0, 49]]}"#).unwrap();
        let doll = |x, walked| doll_top(&dir, "house", Cell(x, 0), 0., walked);
        assert_eq!(doll(1, true), None, "only a corner of a piece in the cell: the floor");
        assert_eq!(doll(1, false), None, "a shut cell too");
        assert_eq!(doll(2, true), Some((0.65, Cell(2, 0))), "the table under it");
        assert_eq!(doll(3, true), Some((0.49, Cell(3, 0))), "no face read there: the zone's figure");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// BUG-5e1a7c41: item balls hung in the air beside a machine, a box, a desk: the cell's figure is the highest of anything in it.
    #[test]
    fn a_thing_rests_on_what_is_drawn_under_its_own_point_and_not_on_a_piece_that_only_reaches_into_its_cell() {
        // Maker's frame (half a cell off the game's): a floor under cell (1, 0), a tall piece in the corner of cell (1, 0), a table over cell (2, 0).
        let points: [[f32; 3]; 8] = [[1.7, 1.25, 0.7], [1.95, 1.25, 0.7], [1.95, 1.25, 0.95], [1.7, 1.25, 0.95], [2., 0.65, 0.], [3., 0.65, 0.], [3., 0.65, 1.], [2., 0.65, 1.]];
        let file = made_glb(&points, [0, 0], serde_json::json!({}));
        let dir = std::env::temp_dir().join(format!("fr3d-face-under-{}", crate::test_run_id()));
        std::fs::create_dir_all(dir.join("models")).unwrap();
        std::fs::rename(&file, dir.join("models").join("house.glb")).unwrap();
        let under = [[1., 0., 0.], [2., 0., 0.], [2., 0., 1.], [1., 0., 1.], [1., 0., 0.], [2., 0., 0.], [2., 0., 1.], [1., 0., 1.]];
        std::fs::create_dir_all(dir.join("pieces")).unwrap();
        std::fs::rename(made_glb(&under, [0, 0], serde_json::json!({})), dir.join("pieces").join("floor.glb")).unwrap();
        std::fs::write(dir.join("models").join("house.json"), r#"{"pieces": [{"model": "pieces/floor.glb", "at": [0, 0, 0]}], "solid": [[1, 0, 125], [2, 0, 65], [3, 0, 49]]}"#).unwrap();
        let at = |x, most| face_under(&dir, "house", Cell(x, 0), 0., most);
        assert_eq!(at(1, 1.5), Some(0.), "only the floor is under its own point");
        assert_eq!((at(3, 1.5), at(3, 0.25)), (Some(0.49), None), "nothing drawn there at all: the zone's own figure");
        assert_eq!(at(2, 1.5), Some(0.65), "on the table");
        assert_eq!(at(2, 0.25), None, "a walked cell takes a step, not a table");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// BUG-5e1a7c41: a ball buried in the papers on a desk (Silph Co. 4F) and one a quarter inside a locker's corner (Power Plant).
    #[test]
    fn a_ball_lies_on_what_is_under_part_of_it_and_moves_away_from_what_stands_in_its_round() {
        // Maker's frame: a floor under cell (1, 0) with a locker over its east side; a desk under cell (3, 0) with a box on its west half.
        let quad = |x0: f32, x1: f32, h: f32| [[x0, h, 0.], [x1, h, 0.], [x1, h, 1.], [x0, h, 1.]];
        let file = |a: [[f32; 3]; 4], b: [[f32; 3]; 4]| made_glb(&std::array::from_fn(|i| if i < 4 { a[i] } else { b[i - 4] }), [0, 0], serde_json::json!({}));
        let dir = std::env::temp_dir().join(format!("fr3d-ball-round-{}", crate::test_run_id()));
        for sub in ["models", "pieces", "layers"] {
            std::fs::create_dir_all(dir.join(sub)).unwrap();
        }
        std::fs::rename(file(quad(1., 2., 0.), quad(1.6, 2., 1.25)), dir.join("models").join("plant.glb")).unwrap();
        std::fs::rename(file(quad(3., 4., 0.65), quad(3., 3.5, 0.9)), dir.join("pieces").join("desk.glb")).unwrap();
        std::fs::write(dir.join("models").join("plant.json"), r#"{"pieces": [{"model": "pieces/desk.glb", "at": [0, 0, 0]}]}"#).unwrap();
        std::fs::write(dir.join("layers").join("plant.json"), r#"{"cells": {"npc:2": [1, 0]}, "shown": {"npc:8": [3.5, 0.65, 0.5]}}"#).unwrap();
        let (aside, height) = ball_rest(&round_over(&dir, "plant", [1.5, 0.5]).expect("a ball's own cell"), 0.);
        assert!(aside[0] < -0.1 && height == 0., "away from the locker, on the floor: {aside:?} {height}");
        let (aside, height) = ball_rest(&round_over(&dir, "plant", [3.5, 0.5]).expect("a shown point"), 0.65);
        assert_eq!((aside, height), ([0., 0.], 0.9), "on the box, not in it");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// BUG-24511ded: a zone's faces read on the way to it leave the crossing's frame no file to read.
    #[test]
    fn a_zone_s_faces_warmed_ahead_are_answered_with_its_files_gone() {
        let table = [[1., 0.65, 0.], [2., 0.65, 0.], [2., 0.65, 1.], [1., 0.65, 1.], [1., 0.65, 0.], [2., 0.65, 0.], [2., 0.65, 1.], [1., 0.65, 1.]];
        let dir = std::env::temp_dir().join(format!("fr3d-warm-faces-{}", crate::test_run_id()));
        std::fs::create_dir_all(dir.join("models")).unwrap();
        std::fs::rename(made_glb(&table, [0, 0], serde_json::json!({})), dir.join("models").join("hall.glb")).unwrap();
        std::fs::write(dir.join("models").join("hall.json"), r#"{"pieces": []}"#).unwrap();
        warm_faces(&dir, "hall");
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(face_under(&dir, "hall", Cell(1, 0), 0., 1.5), Some(0.65));
    }

    /// BUG-e16e9cc9: the highest solid point over each cell, from what is drawn: ground, and what stands on a moved node.
    #[test]
    fn a_zone_s_pieces_say_how_high_they_are_solid() {
        // Ground over cells (0, 0) to (1, 1); a crown's quad written at height 0 over (1, 0), its node moved 5 up.
        let points: [[f32; 3]; 8] = [[-0.5, 0., -0.5], [1.5, 0., -0.5], [1.5, 0., 1.5], [-0.5, 0., 1.5], [0.6, 0., -0.4], [1.4, 0., -0.4], [1.4, 0., 0.4], [0.6, 0., 0.4]];
        let file = made_glb(&points, [0, 3], serde_json::json!({"translation": [0, 5, 0]}));
        let folder = file.parent().unwrap();
        let name = file.file_name().unwrap().to_str().unwrap().to_owned();
        let stood = Placed { file: name, at: [2., 1., 0.], turn: 0., scale: [1.; 3], shown_when: Vec::new() };
        let tops = solid_tops(folder, std::slice::from_ref(&stood));
        std::fs::remove_file(&file).unwrap();
        assert_eq!((tops.get(&Cell(2, 0)), tops.get(&Cell(3, 0)), tops.get(&Cell(3, 1))), (Some(&1.), Some(&6.), Some(&1.)));
    }

    #[test]
    fn the_maker_s_solid_heights_are_taken_where_the_zone_lies() {
        let folder = std::env::temp_dir().join(format!("fr3d-solid-{}", crate::test_run_id()));
        std::fs::create_dir_all(folder.join("models")).unwrap();
        std::fs::write(folder.join("models").join("cave.json"), r#"{"solid": [[2, 3, 450]]}"#).unwrap();
        std::fs::write(folder.join("models").join("cave@open.json"), r#"{"solid": [[2, 3, 80]]}"#).unwrap();
        let drawn = [("cave".to_string(), Cell(10, 0))];
        let (plain, open) = (solid(&folder, &drawn, None), solid(&folder, &drawn, Some("open")));
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!((plain, open), ([(Cell(12, 3), 4.5)].into(), [(Cell(12, 3), 0.8)].into()));
    }

    use crate::{Collision, Game, Input, collision, place_reads, route};

    #[test]
    fn a_zone_s_sound_is_heard_by_distance_from_it() {
        let dir = crate::TestPath::new(format!("zone-sound-{}", crate::test_run_id()));
        std::fs::create_dir_all(dir.join("zones")).unwrap();
        std::fs::write(dir.join("zones").join("town.json"), r#"{"sounds":[{"event":"00000064","at":[10,0,10]},{"event":"00000064","at":[30,0,10],"half":[4,1,2]},{"event":"000000ff","at":[0,0,0]}]}"#).unwrap();
        std::fs::write(dir.join("sounds.json"), r#"{"sounds":{"00000064":{"file":"sounds/7.wav","volume":0.5,"curve":[[0,1],[5,0.75],[10,0]]}}}"#).unwrap();
        let heard = sounds(&dir, "town");
        assert_eq!(heard.len(), 2, "one with no wave is silent");
        assert_eq!(heard[0].wave, dir.join("sounds/7.wav"));
        // The file's cell 10 is the game's 9.5.
        let at = |i: usize, x: f32, z: f32| heard[i].gain(x, z);
        assert_eq!([at(0, 9.5, 9.5), at(0, 14.5, 9.5), at(0, 17., 9.5), at(0, 19.5, 9.5), at(0, 40., 9.5)], [0.5, 0.375, 0.1875, 0., 0.]);
        // Anywhere in the box it is whole; outside, the distance is from the box's side.
        assert_eq!([at(1, 29.5, 9.5), at(1, 33., 11.), at(1, 38.5, 9.5)], [0.5, 0.5, 0.375]);
        assert!(sounds(&dir, "nowhere").is_empty());
    }

    /// The made-up world beside the form (tools/letsgo/world/example): a town and the room behind its door.
    fn example() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/letsgo/world/example")
    }

    fn walk(game: &mut Game, world: &World, d: Cell) {
        for _ in 0..12 {
            game.tick(world, Input { direction: Some(d), run: false, interact: false });
        }
        for _ in 0..200 {
            game.tick(world, Input::default());
        }
    }

    /// Walks from `from` the way the route search gives to `cell` of `zone`, step by step through the game's own rules.
    fn walk_to(world: &World, from: (&str, Cell), zone: &str, cell: Cell) -> Game {
        let mut game = Game::new(world, from.0);
        (game.position, game.previous) = (from.1, (from.0.into(), from.1));
        for _ in 0..200 {
            if (game.map.as_str(), game.position) == (zone, cell) {
                return game;
            }
            let at = route::At { map: game.map.clone(), cell: game.position, elevation: game.elevation };
            let way = route::route(world, &at, zone, Some(cell)).unwrap_or_else(|| panic!("no way from {at:?} to {zone} {cell:?}"));
            walk(&mut game, world, way[0]);
        }
        panic!("not arrived: {} {:?}", game.map, game.position);
    }

    #[test]
    fn with_the_setting_off_the_places_are_the_present_file_s() {
        assert_eq!((setting(None), setting(Some("".into()))), (None, None));
        let dir = crate::TestPath::new(format!("world-zone-{}", crate::test_run_id()));
        std::fs::create_dir_all(&*dir).unwrap();
        let path = dir.join("world.json");
        let text = r#"{"maps":[{"id":"a","name":"A","spawn":[0,0],"tiles":["."],"cells":[0],"behaviors":[0],"encounter_types":[0],"indoor":false,"allow_running":true,"props":[],"npcs":[],"signs":[],"warps":[],"connections":[],"source":"","bush_metatiles":[],"fence_metatiles":[],"stone_metatiles":[]}]}"#;
        std::fs::write(&path, text).unwrap();
        let before = place_reads().len();
        let through = places(None, &path, &|_, n| n.always_there()).unwrap();
        assert_eq!(&place_reads()[before..], [path.clone()], "the one file the present path opens");
        assert_eq!(format!("{through:?}"), format!("{:?}", World::load(&path).unwrap()), "the same world");
        assert!(through.maps[0].heights.is_empty() && through.maps[0].door_faces.is_empty(), "the present places have neither heights nor faces of their own");
    }

    /// Test 1 in small (design section 7): the made world alone, from its start through the door and back, and no file but its own is opened.
    #[test]
    fn the_made_up_world_is_walked_from_its_own_files_alone() {
        let before = place_reads().len();
        let folder = example();
        let made = read(&folder).unwrap();
        let world = places(Some(&folder), Path::new("never-opened/world.json"), &|_, _| true).unwrap();
        let (room, bed) = made.start.clone();
        let out = walk_to(&world, (&room, bed), "madeup_town", Cell(6, 1));
        assert_eq!((out.map.as_str(), out.position), ("madeup_town", Cell(6, 1)));
        let door = walk_to(&world, (&room, bed), "madeup_town", Cell(3, 4));
        assert_eq!(door.facing, SOUTH, "the way the door says one faces on arriving");
        let back = walk_to(&world, ("madeup_town", Cell(6, 1)), &room, Cell(2, 3));
        assert_eq!((back.map.as_str(), back.facing), (room.as_str(), NORTH));
        assert_eq!(world.map("madeup_town").encounter_type(Cell(1, 1)), 1, "tall grass");
        assert_eq!(collision(&world, "madeup_town", Cell(5, 5), 3, WEST), Collision::Impassable, "a ledge's cell is not walked into from the side");
        assert_eq!(target(&made.zones, "madeup_town:a:0"), Some(("madeup_town".into(), Cell(2, 3))));
        let opened = place_reads()[before..].to_vec();
        assert!(!opened.is_empty() && opened.iter().all(|p| p.starts_with(&folder)), "opened: {opened:?}");
    }

    /// D-2172: the zone's `over` cells lift a scripted walker, straight between cell middles as the floor is, and nothing else.
    #[test]
    fn over_lifts_between_cell_middles_and_nowhere_else() {
        let read: Zone = serde_json::from_str(r#"{"zone": "z", "kind": "route", "cells": ["....", "....", "....", "...."],
            "heights": [[0,0,0,0],[0,0,0,0],[0,0,0,0],[0,0,0,0]], "over": [[1, 0, 300]]}"#).unwrap();
        let map = read.map(&[]).unwrap();
        assert_eq!((over_at(&map, 1., 0.), over_at(&map, 1., 0.5), over_at(&map, 3., 3.)), (3., 1.5, 0.));
        let without = zone("z", &["..", ".."]).map(&[]).unwrap();
        assert_eq!(over_at(&without, 1., 0.), 0.);
    }

    /// The walk's rule on a made-up world: two zones joined and a room, from the room's mat to the far zone's north end.
    #[test]
    fn a_made_up_room_and_two_zones_are_walked_from_the_bed_to_the_far_end() {
        let mut house = zone("house", &["...", "...", ".#."]);
        let mut town = zone("town", &["..#..", ".....", "....."]);
        let mut road = zone("road", &["..#..", ".#...", "...#."]);
        house.kind = "room".into();
        house.doors = vec![Door { cells: vec![Cell(0, 2)], dir: Some(Side::South), to: "town".into(), arrive: Cell(2, 2), face: Side::South }];
        town.doors = vec![Door { cells: vec![Cell(2, 2)], dir: None, to: "house".into(), arrive: Cell(0, 1), face: Side::North }];
        town.joins = vec![Join { to: "road".into(), side: Side::North, offset: [0, -3] }];
        road.joins = vec![Join { to: "town".into(), side: Side::South, offset: [0, 3] }];
        let world = ZonePlaces(vec![house, town, road]).world(&|_, _| true).unwrap();
        let there = walk_to(&world, ("house", Cell(2, 0)), "road", Cell(4, 0));
        assert_eq!((there.map.as_str(), there.position), ("road", Cell(4, 0)));
    }

    /// Wave 0's test 1 (design 2.0.0, section 7): the made world alone, walked from where it starts (the bedroom) out of the house to the
    /// north end of Route 1 (road001). It runs where FR3D_WORLD_ZONES names a made world (a player's own files make one), and says so
    /// where none is named.
    #[test]
    fn the_made_world_is_walked_from_the_bedroom_to_route_1_s_north_end() {
        let Some(folder) = setting(std::env::var_os(SETTING)) else {
            eprintln!("skipped: {SETTING} names no made world");
            return;
        };
        let before = place_reads().len();
        let made = read(&folder).unwrap();
        let world = ZonePlaces(made.zones.clone()).world(&|_, _| true).unwrap();
        let (room, bed) = made.start.clone();
        let map = world.map("road001");
        let north = (0..map.height() as i32).find(|y| (0..map.width() as i32).any(|x| map.terrain_walkable(Cell(x, *y)))).unwrap();
        let mut game = Game::new(&world, &room);
        (game.position, game.previous) = (bed, (room.clone(), bed));
        let at = route::At { map: room.clone(), cell: bed, elevation: game.elevation };
        let end = (0..map.width() as i32)
            .map(|x| Cell(x, north))
            .find(|c| route::route(&world, &at, "road001", Some(*c)).is_some())
            .unwrap_or_else(|| panic!("no way from {room} {bed:?} to row {north} of road001"));
        let there = walk_to(&world, (&room, bed), "road001", end);
        eprintln!("walked: {room} {bed:?} to road001 {:?}", there.position);
        assert!(place_reads()[before..].iter().all(|p| p.starts_with(&folder)), "a file outside the made world was opened");
    }

    fn zone(id: &str, rows: &[&str]) -> Zone {
        Zone { zone: id.into(), kind: "route".into(), cells: rows.iter().map(|r| r.to_string()).collect(), heights: rows.iter().map(|r| vec![50; r.len()]).collect(), ..Default::default() }
    }

    /// FORM.md's `floor_kinds`, `floor`, `arenas` and `arena`: a battle's arena is the ground's under the player, the water's when he
    /// surfs, else the place's.
    #[test]
    fn a_zone_s_ground_names_the_arena_of_a_battle() {
        let file = r#"{"zone": "shore", "kind": "route", "cells": ["..~"], "heights": [[0, 0, 0]], "floor_kinds": {"g": "grass", "s": "sand"},
            "floor": ["gs "], "arenas": {"grass": "btl_N_grass", "~": "btl_N_sea"}, "arena": "btl_N_road"}"#;
        let world = ZonePlaces(vec![serde_json::from_str(file).unwrap()]).world(&|_, _| true).unwrap();
        let arenas = &world.maps[0].arenas;
        assert_eq!(arenas.at(0, false), Some("btl_N_grass"));
        assert_eq!(arenas.at(1, false), Some("btl_N_road"), "a ground with no arena of its own");
        assert_eq!(arenas.at(0, true), Some("btl_N_sea"));
    }

    /// A bank more than a metre over the water is none: no surfer gets on from it or off onto it (the Cycling Road's deck over the sea).
    #[test]
    fn surf_is_got_on_and_off_at_a_low_bank_only() {
        let who = crate::surf::Surfer { species: 131, slot: 0, pid: 0 };
        for (deck, low) in [(100, true), (103, false), (200, false)] {
            let mut shore = zone("shore", &[".~"]);
            shore.heights = vec![vec![deck, 0]];
            let world = ZonePlaces(vec![shore]).world(&|_, _| true).unwrap();
            let mut game = Game::new(&world, "shore");
            (game.position, game.facing) = (Cell(0, 0), EAST);
            game.elevation = world.map("shore").elevation(game.position);
            assert_eq!(game.start_surf(&world, who), low, "on from a bank {deck} cm up");
            (game.surf, game.motion, game.position, game.facing) = (Some(who), None, Cell(1, 0), WEST);
            game.elevation = world.map("shore").elevation(game.position);
            assert_eq!(game.stop_surfing(&world, WEST), low, "off onto a bank {deck} cm up");
        }
    }

    /// An added place (a zone with no Let's Go model) stands its people, things and the player on its own cells' heights.
    #[test]
    fn a_person_on_a_raised_cell_of_an_added_zone_stands_at_its_height() {
        let mut mesa = zone("mesa", &["...", "...", "..."]);
        mesa.heights = vec![vec![0, 0, 0], vec![0, 100, 100], vec![0, 100, 100]];
        let world = ZonePlaces(vec![mesa]).world(&|_, _| true).unwrap();
        let map = world.map("mesa");
        assert_eq!(height_at(map, 2., 2.), Some(1.), "on the raised cell");
        assert_eq!(height_at(map, 0., 0.), Some(0.), "on the ground");
    }

    /// Two levels of an added zone are walked between by stairs and left by a hop off a ledge.
    #[test]
    fn rock_stairs_join_two_levels_of_an_added_zone() {
        let mut slope = zone("slope", &["...", "...", "vv.", "..."]);
        slope.heights = vec![vec![100; 3], vec![100; 3], vec![50, 50, 50], vec![0; 3]];
        let world = ZonePlaces(vec![slope]).world(&|_, _| true).unwrap();
        let at = |x, y, way| collision(&world, "slope", Cell(x, y), 3, way);
        assert_eq!(at(2, 1, SOUTH), Collision::None, "down the stairs");
        assert_eq!(at(2, 2, SOUTH), Collision::None, "off their foot");
        assert_eq!(at(2, 2, NORTH), Collision::None, "up them");
        assert_eq!(at(0, 1, SOUTH), Collision::Ledge, "the hop off the upper level");
        assert_eq!(at(0, 3, NORTH), Collision::Impassable, "no way back up the ledge");
    }

    /// A ledge with no cell to land on is a wall: nobody is jumped into the rock behind it.
    #[test]
    fn a_ledge_with_nowhere_to_land_is_a_wall() {
        let world = ZonePlaces(vec![zone("drop", &["...", "vvv", ".#v", ".#."])]).world(&|_, _| true).unwrap();
        let at = |x, y| collision(&world, "drop", Cell(x, y), 3, SOUTH);
        assert_eq!(at(0, 0), Collision::Ledge);
        assert_eq!(at(1, 0), Collision::Impassable, "a blocked landing");
        assert_eq!(at(2, 0), Collision::Impassable, "a ledge under a ledge");
    }

    /// FORM.md's movers, the arrows' numbers as seen in Let's Go (0 north, 1 south, 2 west, 3 east, 4 stop): an arrow floor carries the one
    /// who steps on it its way until a stop tile, ice carries him on the way he stepped, and a current's numbers are not yet known.
    #[test]
    fn a_zone_s_moving_floors_carry_the_player() {
        let mover = |cell, way, floor| Spot { id: String::new(), kind: "mover".into(), cell, facing: None, way, floor };
        let after = |spots: Vec<Spot>, from: Cell, step: Cell| {
            let mut floor = zone("floor", &["......."; 7]);
            floor.spots = spots;
            let world = ZonePlaces(vec![floor]).world(&|_, _| true).unwrap();
            let mut game = Game::new(&world, "floor");
            (game.position, game.previous) = (from, ("floor".into(), from));
            walk(&mut game, &world, step);
            game.position
        };
        let middle = Cell(3, 3);
        for (way, carried) in [(0, NORTH), (1, SOUTH), (2, WEST), (3, EAST)] {
            // Stepped onto from the side, across the way the arrow points.
            let step = if carried.0 == 0 { EAST } else { SOUTH };
            let from = Cell(middle.0 - step.0, middle.1 - step.1);
            let stop = middle.offset(carried).offset(carried);
            assert_eq!(after(vec![mover(middle, way, 0), mover(stop, 4, 0)], from, step), stop, "way {way}");
        }
        let ice = [2, 3, 4].map(|x| mover(Cell(x, 3), 0, 2)).to_vec();
        assert_eq!(after(ice, Cell(1, 3), EAST), Cell(5, 3), "put down on the first cell past the ice");
        assert_eq!(after(vec![mover(middle, 0, 1)], Cell(2, 3), EAST), middle, "a current is no floor to be carried by");
    }

    #[test]
    fn a_join_is_walked_over_and_water_is_not() {
        let mut town = zone("town", &["..#..", "....."]);
        let mut road = zone("road", &[".....", "....~", "..#.."]);
        town.joins = vec![Join { to: "road".into(), side: Side::North, offset: [0, -3] }, Join { to: "not read".into(), side: Side::West, offset: [-9, 0] }];
        road.joins = vec![Join { to: "town".into(), side: Side::South, offset: [0, 3] }];
        let world = ZonePlaces(vec![town, road]).world(&|_, _| true).unwrap();
        let there = walk_to(&world, ("town", Cell(0, 1)), "road", Cell(1, 0));
        assert_eq!((there.map.as_str(), there.position), ("road", Cell(1, 0)));
        assert_eq!(world.map("road").heights[0], 0.5);
        assert_eq!(collision(&world, "road", Cell(3, 1), 3, EAST), Collision::Elevation, "water is surfed, not walked");
    }

    #[test]
    fn the_floor_is_the_cells_own_height_and_straight_between_them() {
        let mut slope = zone("slope", &["..", ".."]);
        slope.heights = vec![vec![0, 50], vec![100, 50]];
        let world = ZonePlaces(vec![slope]).world(&|_, _| true).unwrap();
        let map = world.map("slope");
        let at = |x, z| height_at(map, x, z).unwrap();
        assert_eq!((at(0., 0.), at(1., 0.), at(0., 1.), at(1., 1.)), (0., 0.5, 1., 0.5));
        assert_eq!((at(0.5, 0.), at(0.5, 0.5), at(-3., 9.)), (0.25, 0.5, 1.));
        assert_eq!(height_at(&Map::test_grid(2, 2, |_| false), 0., 0.), None);
    }

    /// Two grids lying over one another, each cell in one of them: the step off a zone's own cells, blank or past the grid, is the other's.
    #[test]
    fn a_join_of_grids_that_lie_over_one_another_is_crossed_at_a_blank() {
        let mut west = zone("west", &["..  ", "....", "..  "]);
        let mut east = zone("east", &["....", "  ..", "...."]);
        west.joins = vec![Join { to: "east".into(), side: Side::East, offset: [2, 0] }];
        east.joins = vec![Join { to: "west".into(), side: Side::West, offset: [-2, 0] }];
        let world = ZonePlaces(vec![west, east]).world(&|_, _| true).unwrap();
        assert_eq!(world.destination("west", Cell(2, 0)), Some(("east".into(), Cell(0, 0))), "a blank cell of this grid");
        assert_eq!(world.destination("west", Cell(4, 1)), Some(("east".into(), Cell(2, 1))), "past the grid");
        assert_eq!(world.destination("east", Cell(1, 1)), Some(("west".into(), Cell(3, 1))));
        let there = walk_to(&world, ("west", Cell(0, 0)), "east", Cell(3, 2));
        assert_eq!((there.map.as_str(), there.position), ("east", Cell(3, 2)));
    }

    /// D-1543: a door may lie on water (the way out of the Seafoam Islands' lowest floor): a surfer takes it, one on foot is stopped.
    #[test]
    fn a_door_on_water_is_taken_surfing_and_not_on_foot() {
        let mut cave = zone("cave", &[".~~", "..."]);
        let far = zone("far", &["..."]);
        cave.doors = vec![Door { cells: vec![Cell(2, 0)], dir: None, to: "far".into(), arrive: Cell(1, 0), face: Side::East }];
        let world = ZonePlaces(vec![cave, far]).world(&|_, _| true).unwrap();
        assert_eq!(collision(&world, "cave", Cell(2, 1), 3, crate::NORTH), Collision::Elevation, "not walked onto");
        assert!(world.map("cave").water_door(Cell(2, 0)) && !world.map("cave").water_door(Cell(1, 0)));
        let mut game = Game::new(&world, "cave");
        (game.position, game.previous, game.elevation) = (Cell(1, 0), ("cave".into(), Cell(1, 0)), 1);
        walk(&mut game, &world, EAST);
        assert_eq!(game.map, "far");
    }

    /// A made world's folder of `zones` (`index.json` lists them all, and starts in the first) and `layers`, each a file's name and text.
    fn folder(name: &str, zones: &[(&str, String)], layers: &[(&str, String)]) -> crate::TestPath {
        let dir = crate::TestPath::new(format!("world-{name}-{}", crate::test_run_id()));
        std::fs::create_dir_all(dir.join("zones")).unwrap();
        let index = serde_json::json!({"format": 1, "zones": zones.iter().map(|z| z.0).collect::<Vec<_>>(), "start": {"zone": zones[0].0, "cell": [0, 0]}});
        std::fs::write(dir.join("index.json"), index.to_string()).unwrap();
        for (id, text) in zones.iter().filter(|z| !z.1.is_empty()) {
            std::fs::write(dir.join("zones").join(format!("{id}.json")), text).unwrap();
        }
        std::fs::create_dir_all(dir.join("layers")).unwrap();
        for (id, text) in layers {
            std::fs::write(dir.join("layers").join(format!("{id}.json")), text).unwrap();
        }
        dir
    }

    /// The Safari's meadow is shut all over until its layer opens it (`shut`): a zone like that is taken.
    #[test]
    fn a_zone_that_is_shut_all_over_until_its_layer_opens_it_is_taken() {
        let meadow = r###"{"zone": "meadow", "kind": "route", "cells": ["##"], "heights": [[0, 0]], "shut": [[0, 0], [1, 0]]}"###;
        let made = read(&folder("shut-zone", &[("meadow", meadow.into())], &[])).unwrap();
        assert_eq!((made.zones.len(), made.left), (1, Vec::<String>::new()));
    }

    /// Such a zone, with no walked cell at all, is a place the game starts with (it stopped with "Blocked spawn"), and nothing of it
    /// is opened ahead of its layer.
    #[test]
    fn a_world_with_a_zone_shut_all_over_is_loaded() {
        let meadow = r###"{"zone": "meadow", "kind": "route", "cells": ["##"], "heights": [[0, 0]], "shut": [[0, 0], [1, 0]]}"###;
        let made = read(&folder("shut-zone-world", &[("meadow", meadow.into())], &[])).unwrap();
        let world = ZonePlaces(made.zones).world(&|_, _| true).expect("the world is loaded");
        let meadow = world.map("meadow");
        assert!(!meadow.terrain_walkable(Cell(0, 0)) && !meadow.terrain_walkable(Cell(1, 0)), "its layer opens it");
    }

    /// No fault in one zone's data ends the game at start: a zone with no walked cell (and none its layer opens) is left out as the
    /// world is read, with the ways to it, and the others are the world.
    #[test]
    fn a_zone_with_no_walked_cell_is_left_out_of_the_world_and_the_rest_loads() {
        let good = r###"{"zone": "good", "kind": "room", "cells": ["..", ".."], "heights": [[0, 0], [0, 0]], "doors": [{"id": "d", "cells": [[0, 0]], "to": "solid", "arrive": [0, 0], "face": "north"}]}"###;
        let solid = r###"{"zone": "solid", "kind": "room", "cells": ["##"], "heights": [[0, 0]]}"###;
        let made = read(&folder("solid-zone", &[("good", good.into()), ("solid", solid.into())], &[])).unwrap();
        assert!(made.left.iter().any(|line| line.contains("solid")), "{:?}", made.left);
        let world = ZonePlaces(made.zones).world(&|_, _| true).expect("the world is loaded");
        assert_eq!(world.maps.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["good"]);
        assert!(world.maps[0].warps.is_empty(), "no way leads to what is not there");
    }

    /// A start outside the zone's grid, or on a blocked cell of a zone that has walked ones, is moved to a walked cell.
    #[test]
    fn a_start_outside_the_grid_or_blocked_is_moved_to_a_walked_cell() {
        for spawn in [Cell(9, 9), Cell(-1, 0), Cell(0, 0)] {
            let mut map = zone("z", &["#."]).map(&[]).unwrap();
            map.spawn = spawn;
            assert!(started(&mut map).is_some_and(|said| said.contains("z")), "{spawn:?} is named");
            assert_eq!(map.spawn, Cell(1, 0));
        }
        let mut map = zone("z", &["#."]).map(&[]).unwrap();
        assert_eq!(started(&mut map), None);
    }

    #[test]
    fn a_fault_a_zone_can_be_drawn_with_is_logged_and_the_zone_stays() {
        let room = |id: &str, rest: &str| format!(r##"{{"zone": "{id}", "kind": "room", "cells": [".#"], "heights": [[0, 0]]{rest}}}"##);
        let door = |to: &str, x: i32| format!(r#", "doors": [{{"id": "d", "cells": [[1, 0]], "to": "{to}", "arrive": [{x}, 0], "face": "north"}}]"#);
        let zones = [("good", room("good", "")), ("walled", room("walled", &door("good", 0))), ("thrown", room("thrown", &door("good", 9))),
            ("weedy", room("weedy", r#", "grass": [[5, 0]]"#)), ("astray", room("astray", &door("celadon", 0)))];
        let made = read(&folder("drawn-anyway", &zones, &[])).unwrap();
        assert_eq!((made.zones.len(), made.left.len()), (5, 0), "{:#?}", made.left);
        assert_eq!(made.faults, [
            "zone walled drawn with a fault: a door on a blocked cell is opened, Cell(1, 0)",
            "zone thrown drawn with a fault: a door on a blocked cell is opened, Cell(1, 0)",
            "zone thrown drawn with a fault: a door arrives past good and is not taken, Cell(9, 0)",
            "zone weedy drawn with a fault: grass outside it is not taken, Cell(5, 0)",
            "zone astray drawn with a fault: a door to no zone is dropped, to celadon at Cell(1, 0)",
        ]);
        let world = ZonePlaces(made.zones).world(&|_, _| true).unwrap();
        assert!(world.map("walled").terrain_walkable(Cell(1, 0)) && world.map("walled").warps.len() == 1, "the door is walked");
        assert!(world.map("thrown").warps.is_empty(), "a door to nowhere is no door");
    }

    #[test]
    fn the_count_of_zones_drawn_names_the_others_by_cause() {
        let room = |id: &str, cells: &str| format!(r##"{{"zone": "{id}", "kind": "room", "cells": ["{cells}"], "heights": [[0, 0]]}}"##);
        let zones = [("good", room("good", "..")), ("one", room("one", ".?")), ("two", room("two", ".?")), ("sunk", room("sunk", "##"))];
        // (a zone with a layers file is one of FireRed's places: the two; `sunk` has none)
        let dir = folder("counted", &zones, &[("one", "{}".into()), ("two", "{}".into())]);
        assert_eq!(coverage(&read(&dir).unwrap(), &dir),
            "1 of 3 zones FireRed uses are drawn from the made world; 1 not used by FireRed (sunk); not drawn: 2 for no cell is written '?' (one, two); 2 faults to mend (2 zone not drawn)");
    }

    /// The one command for a whole made world (nothing is read without it):
    /// FR3D_WORLD_ZONES=<folder> cargo test --release --no-default-features --lib -- zones_drawn --nocapture
    #[test]
    fn the_zones_drawn_of_the_made_world_are_counted() {
        let Some(folder) = setting(std::env::var_os(SETTING)) else { return };
        let made = read(&folder).unwrap();
        made.left.iter().chain(&made.faults).for_each(|line| eprintln!("{line}"));
        eprintln!("{}", coverage(&made, &folder));
        assert!(!made.zones.is_empty());
    }

    /// D-1543: one zone the game cannot take never refuses the world: it is named with its cause and left out, and the rest loads.
    /// Each way a zone's file can be refused, one zone each. A door on a blocked cell, a door arriving past its zone and grass outside
    /// the zone refused it until 12-23; for 2.0.0 such a zone is drawn and its fault logged (the next test).
    #[test]
    fn a_zone_the_game_cannot_take_is_named_and_left_out() {
        let file = |id: &str, kind: &str, cells: &str, rest: &str| format!(r#"{{"zone": "{id}", "kind": "{kind}", "cells": [{cells}], "heights": [[0, 0]]{rest}}}"#);
        let room = |id: &str, rest: &str| file(id, "room", r#""..""#, rest);
        let bad: Vec<(&str, String, &str)> = vec![
            ("lost", String::new(), "lost.json"),
            ("torn", "{".into(), "torn.json"),
            ("misnamed", room("another", ""), "its file names"),
            ("ragged", file("ragged", "room", r#"".", "..""#, ""), "rows of one width"),
            ("flat", file("flat", "room", r#""..", "..""#, ""), "a height for every cell"),
            ("odd", file("odd", "room", r#"".?""#, ""), "no cell is written"),
            ("sunk", file("sunk", "room", r###""##""###, ""), "no cell of it is walked"),
            ("lonely", room("lonely", r#", "joins": [{"to": "good", "side": "east", "offset": [2, 0]}]"#), "both ways"),
            ("strange", file("strange", "moon", r#""..""#, ""), "no kind of zone"),
        ];
        let mut bad = bad;
        // Another layout of another size is its zone's fault too (the Trainer Tower's `forms`).
        bad.push(("shifted", room("shifted", r#", "forms": {"doubles": {"cells": ["."]}}"#), "a height for every cell"));
        // The first listed, where the index starts, is a bad one; the good zone has a door to a bad one.
        let mut zones: Vec<(&str, String)> = bad.iter().map(|b| (b.0, b.1.clone())).collect();
        zones.push(("good", room("good", r#", "doors": [{"id": "good:door:0", "cells": [[1, 0]], "to": "odd", "arrive": [0, 0], "face": "north"}]"#)));
        let again = zones[zones.len() - 1].1.clone();
        zones.push(("good", again));
        // Two grids joined over one another that both hold a cell: the first listed goes, and the other's join to it with it.
        let joined = |id: &str, to: &str, side: &str, x: i32| room(id, &format!(r#", "joins": [{{"to": "{to}", "side": "{side}", "offset": [{x}, 0]}}]"#));
        zones.push(("over", joined("over", "under", "east", 1)));
        zones.push(("under", joined("under", "over", "west", -1)));
        let dir = folder("bad-zones", &zones, &[]);
        let made = read(&dir).unwrap();
        assert_eq!(made.zones.iter().map(|z| z.zone.as_str()).collect::<Vec<_>>(), ["good", "under"]);
        for (id, cause) in [("good", "listed twice"), ("over", "both hold")] {
            assert!(made.left.iter().any(|line| line.starts_with(&format!("zone {id} left out: ")) && line.contains(cause)), "{id} ({cause}): {:#?}", made.left);
        }
        for (id, _, cause) in &bad {
            assert!(made.left.iter().any(|line| line.starts_with(&format!("zone {id} left out: ")) && line.contains(cause)), "{id} ({cause}): {:#?}", made.left);
        }
        assert_eq!(made.start, ("good".to_string(), Cell(0, 0)), "the start moves to a zone that is there");
        let world = places(Some(&dir), Path::new("never-opened/world.json"), &|_, _| true).unwrap();
        assert!(world.map("good").warps.is_empty(), "a door to a zone left out is left out");
    }

    /// The layer is on unless FR3D_WORLD_LAYER=0 says so: with it on and no layers folder, or none of its rows readable, the old places
    /// stand whole, and nobody lands in the bare world with no one in it.
    #[test]
    fn a_world_with_no_layers_leaves_the_old_places() {
        let room = |id: &str| format!(r#"{{"zone": "{id}", "kind": "room", "cells": [".."], "heights": [[0, 0]]}}"#);
        let present = crate::game_data("world.json");
        let ids = |world: &World| world.maps.iter().map(|m| m.id.clone()).collect::<Vec<_>>();
        let old = ids(&places(None, &present, &|_, n| n.always_there()).unwrap());
        let bare = folder("no-layers", &[("a", room("a"))], &[]);
        std::fs::remove_dir(bare.join("layers")).unwrap();
        let torn = folder("torn-layers", &[("a", room("a"))], &[("a", "{".into())]);
        for dir in [&bare, &torn] {
            assert_eq!(ids(&places(Some(dir), &present, &|_, n| n.always_there()).unwrap()), old, "{}", dir.display());
        }
    }

    /// No zone of the folder can be read (no index: Setup stopped before it): the old places stand, whole.
    #[test]
    fn a_world_folder_with_nothing_in_it_leaves_the_old_places() {
        let present = crate::game_data("world.json");
        let old = places(None, &present, &|_, n| n.always_there()).unwrap();
        let through = places(Some(Path::new("no-such-world")), &present, &|_, n| n.always_there()).unwrap();
        assert_eq!(through.maps.iter().map(|m| &m.id).collect::<Vec<_>>(), old.maps.iter().map(|m| &m.id).collect::<Vec<_>>());
    }

    /// One height a cell: the walk rules read none of it (a wall says where one cannot go), so a step up or down is walked.
    #[test]
    fn a_step_between_two_heights_is_walked_and_a_model_stands_half_a_cell_off() {
        let mut slope = zone("slope", &[".."]);
        slope.heights = vec![vec![0, 100]];
        let world = ZonePlaces(vec![slope]).world(&|_, _| true).unwrap();
        assert_eq!(collision(&world, "slope", Cell(0, 0), 3, EAST), Collision::None);
        assert_eq!((placed([0., 0., 0.]), placed([2.5, 1., 3.5])), ([-0.5, 0., -0.5], [2., 1., 3.]), "a cell's middle in the files is the game's whole cell");
    }

    #[test]
    fn a_zone_is_drawn_by_its_model_and_pieces_half_a_cell_off() {
        let dir = crate::TestPath::new(format!("zone-drawing-{}", crate::test_run_id()));
        std::fs::create_dir_all(dir.join("models")).unwrap();
        assert_eq!(drawing(&dir, "a", Cell(0, 0)).unwrap(), [], "a zone with neither file");
        std::fs::write(dir.join("models").join("a.glb"), "glb").unwrap();
        std::fs::write(dir.join("models").join("a.json"), r#"{"pieces":[{"model":"pieces/p.glb","at":[2.0,0.5,3.0],"turn":90,"scale":[2,1,1]}]}"#).unwrap();
        let drawn = drawing(&dir, "a", Cell(10, -4)).unwrap();
        assert_eq!(drawn[0], Placed { file: "models/a.glb".into(), at: [9.5, 0., -4.5], turn: 0., scale: [1.; 3], shown_when: Vec::new() });
        assert_eq!(drawn[1], Placed { file: "pieces/p.glb".into(), at: [11.5, 0.5, -1.5], turn: std::f32::consts::FRAC_PI_2, scale: [2., 1., 1.], shown_when: Vec::new() });
        std::fs::write(dir.join("models").join("a.json"), "{").unwrap();
        assert!(drawing(&dir, "a", Cell(0, 0)).unwrap_err().contains("a.json"));
    }

    #[test]
    fn a_zone_that_does_not_hold_together_is_named() {
        let mut short = zone("short", &["..", ".."]);
        short.heights.pop();
        assert!(ZonePlaces(vec![short]).world(&|_, _| true).unwrap_err().contains("short"));
        let mut one = zone("one way", &[".."]);
        one.joins = vec![Join { to: "other way".into(), side: Side::East, offset: [2, 0] }];
        let error = ZonePlaces(vec![one.clone(), zone("other way", &[".."])]).world(&|_, _| true).unwrap_err();
        assert!(error.contains("one way") && error.contains("other way") && error.contains("both ways"), "{error}");
        one.joins[0].offset = [1, 0];
        let mut other = zone("other way", &[".."]);
        other.joins = vec![Join { to: "one way".into(), side: Side::West, offset: [-1, 0] }];
        let error = ZonePlaces(vec![one, other]).world(&|_, _| true).unwrap_err();
        assert!(error.contains("one way") && error.contains("other way") && error.contains("both hold"), "{error}");
        assert!(read(Path::new("no-such-world")).unwrap_err().contains("index.json"));
    }
}

#[cfg(test)]
mod default_folder_tests {
    use super::*;

    #[test]
    fn with_no_setting_the_made_world_setup_made_is_read() {
        let dir = std::env::temp_dir().join(format!("fr3d-world-default-{}", std::process::id()));
        let world = dir.join("letsgo").join("world");
        std::fs::create_dir_all(&world).unwrap();
        assert_eq!(folder(None, &dir), None, "no world made: the old maps");
        std::fs::write(world.join("index.json"), "{}").unwrap();
        assert_eq!(folder(None, &dir), None, "Setup stopped before the models: the old maps");
        std::fs::write(world.join("whole"), "").unwrap();
        assert_eq!(folder(None, &dir), Some(world.clone()));
        for off in ["0", ""] {
            assert_eq!(folder(Some(off.into()), &dir), None, "{off:?}");
        }
        assert_eq!(folder(Some("elsewhere".into()), &dir), Some(PathBuf::from("elsewhere")));
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[cfg(test)]
mod kept_glb_tests {
    use super::{Placed, animated, motions, solid_lots, stood};
    use crate::Cell;
    use std::path::Path;

    /// A GLB of one triangle at height `y`, with one motion of the given name.
    fn glb(path: &Path, motion: &str, y: f32) {
        let mut json = serde_json::json!({"nodes": [{"mesh": 0}], "meshes": [{"primitives": [{"attributes": {"POSITION": 0}}]}],
            "accessors": [{"bufferView": 0, "componentType": 5126, "count": 3}], "bufferViews": [{"byteOffset": 0}],
            "animations": [{"name": motion}]})
        .to_string()
        .into_bytes();
        json.resize(json.len().next_multiple_of(4), b' ');
        let bin: Vec<u8> = [[0., y, 0.], [1., y, 0.], [0., y, 1.]].iter().flatten().flat_map(|v: &f32| v.to_le_bytes()).collect();
        let mut out = b"glTF".to_vec();
        for word in [2, 28 + json.len() as u32 + bin.len() as u32, json.len() as u32, 0x4E4F_534A] {
            out.extend(word.to_le_bytes());
        }
        out.extend(&json);
        for word in [bin.len() as u32, 0x004E_4942] {
            out.extend(word.to_le_bytes());
        }
        out.extend(&bin);
        std::fs::write(path, out).unwrap();
    }

    #[test]
    fn a_zone_s_solid_comes_in_two_lots() {
        let dir = crate::TestPath::new(format!("zone-lots-{}", crate::test_run_id()));
        std::fs::create_dir_all(dir.join("models")).unwrap();
        std::fs::create_dir_all(dir.join("pieces")).unwrap();
        glb(&dir.join("models").join("t.glb"), "m", 2.);
        glb(&dir.join("pieces").join("lamp.glb"), "m", 1.);
        glb(&dir.join("pieces").join("block.glb"), "m", 3.);
        std::fs::write(dir.join("models").join("t.json"), r#"{"pieces":[{"model":"pieces/lamp.glb","at":[1,0,1]},{"model":"pieces/block.glb","at":[2,0,1],"dress":true},{"model":"pieces/block.glb","at":[3,0,1],"ours":true}]}"#).unwrap();
        let [theirs, ours] = solid_lots(&dir, &[("t".into(), Cell(0, 0))]);
        assert_eq!((theirs.len(), ours.len()), (2, 2));
        assert_eq!(ours[0][0][1], 3.);
    }

    /// The crossing's pause: a piece's file is read once while it stays as it is (its time and length), and anew when it changes.
    #[test]
    fn a_piece_s_model_is_read_once_and_again_only_when_it_changes() {
        let dir = crate::TestPath::new(format!("kept-glb-{}", crate::test_run_id()));
        std::fs::create_dir_all(&*dir).unwrap();
        let file = dir.join("door.glb");
        let placed = [Placed { file: "door.glb".to_owned(), at: [0.; 3], turn: 0., scale: [1.; 3], shown_when: Vec::new() }];
        glb(&file, "start", 2.);
        let when = std::fs::metadata(&file).unwrap().modified().unwrap();
        assert_eq!(motions(&file), ["start"]);
        assert!(animated(&file));
        assert_eq!(stood(&dir, &placed)[0][0][1], 2.);
        // Other bytes under the same time and length: only a second reading would see them.
        glb(&file, "stops", 3.);
        std::fs::File::options().write(true).open(&file).unwrap().set_modified(when).unwrap();
        assert_eq!(motions(&file), ["start"], "the motions are not read again");
        assert_eq!(stood(&dir, &placed)[0][0][1], 2., "nor the triangles");
        glb(&file, "opening", 3.);
        assert_eq!(motions(&file), ["opening"], "a file written anew is read anew");
        assert_eq!(stood(&dir, &placed)[0][0][1], 3.);
        std::fs::remove_file(&file).unwrap();
        assert!(motions(&file).is_empty() && !animated(&file) && stood(&dir, &placed).is_empty(), "a file that is gone is not answered");
    }
}

#[cfg(test)]
mod camera_tests {
    use crate::riding::camera_in;
    use crate::Cell;

    /// BUG-5e1a7c6b: a door's leaf is read from its model: its joint, its box and what its motion does by the last key.
    #[test]
    fn a_door_s_leaf_is_read_from_its_model() {
        let dir = crate::TestPath::new(format!("leaf-shape-{}", crate::test_run_id()));
        std::fs::create_dir_all(&*dir).unwrap();
        let bin: Vec<u8> = [0f32, 0., 0., 1., 0., -0.6, 0., 0.8].iter().flat_map(|v| v.to_le_bytes()).collect();
        let mut json = serde_json::json!({
            "asset": {"version": "2.0"}, "nodes": [{"mesh": 0, "translation": [0.5, 0, 0]}],
            "meshes": [{"primitives": [{"attributes": {"POSITION": 0}}]}],
            "accessors": [{"min": [-1.0, 0.0, 0.0], "max": [0.0, 1.8, 0.2]}, {"bufferView": 0, "count": 2}],
            "bufferViews": [{"byteOffset": 0}],
            "animations": [{"samplers": [{"output": 1}], "channels": [{"sampler": 0, "target": {"node": 0, "path": "rotation"}}]}]}).to_string();
        while json.len() % 4 != 0 {
            json.push(' ');
        }
        let mut glb = b"glTF".to_vec();
        for n in [2, 28 + json.len() as u32 + bin.len() as u32, json.len() as u32, 0x4e4f534a] {
            glb.extend(u32::to_le_bytes(n));
        }
        glb.extend(json.as_bytes());
        glb.extend((bin.len() as u32).to_le_bytes());
        glb.extend(0x004e4942u32.to_le_bytes());
        glb.extend(&bin);
        std::fs::write(dir.join("leaf.glb"), glb).unwrap();
        let got = super::leaf_shapes(&dir.join("leaf.glb"), [5.0, 6.0], 1.);
        assert_eq!(got.len(), 1);
        assert_eq!((got[0].node, got[0].lo, got[0].hi, got[0].shift), ([5.5, 6.0], [-1.0, 0.0], [0.0, 0.2], [0.; 2]));
        assert!((got[0].turn - 2. * (-0.6f32).atan2(0.8)).abs() < 1e-5, "{}", got[0].turn);
        assert!(super::leaf_shapes(&dir.join("none.glb"), [0.; 2], 1.).is_empty());
    }

    /// How many ways in a made place has: `cells` its rows, one door on `at` to the place itself, `dir` and `face` as written.
    fn doors_of(kind: &str, cells: &[&str], at: (i32, i32), dir: Option<&str>, face: &str) -> usize {
        let heights = vec![vec![0; cells[0].len()]; cells.len()];
        let zone: super::Zone = serde_json::from_value(serde_json::json!({"zone": "made", "kind": kind, "cells": cells, "heights": heights,
            "doors": [{"cells": [[at.0, at.1]], "dir": dir, "to": "made", "arrive": [1, 1], "face": face}]})).unwrap();
        zone.map(std::slice::from_ref(&zone)).unwrap().warps.len()
    }

    const DOORWAY: [&str; 5] = [".....", ".....", ".....", "#...#", "....."];

    #[test]
    fn an_outdoor_step_on_door_takes_its_doorway() {
        assert_eq!(doors_of("route", &DOORWAY, (2, 3), None, "north"), 3);
    }

    #[test]
    fn a_door_in_a_wide_way_stays_one_cell() {
        assert_eq!(doors_of("route", &[".......", ".......", "#.....#", "......."], (3, 2), None, "north"), 1);
    }

    #[test]
    fn a_room_s_or_a_cave_s_step_on_door_stays_as_written() {
        assert_eq!((doors_of("room", &DOORWAY, (2, 3), None, "north"), doors_of("cave", &DOORWAY, (2, 3), None, "north")), (1, 1));
    }

    #[test]
    fn a_door_with_a_direction_stays_as_written() {
        assert_eq!(doors_of("route", &DOORWAY, (2, 3), Some("north"), "north"), 1);
    }

    #[test]
    fn a_door_entered_from_the_side_takes_its_column() {
        assert_eq!(doors_of("route", &["..#..", ".....", ".....", ".....", "..#.."], (2, 2), None, "east"), 3);
    }

    /// A zone file's own camera is in force on the cells whose middle its box holds, the smaller of two where they overlap, and on no other.
    #[test]
    fn a_zone_s_own_camera_is_in_force_inside_its_box_only() {
        let zone: super::Zone = serde_json::from_str(r#"{"zone":"made","kind":"town","cells":["....","....","....","...."],"heights":[[0,0,0,0],[0,0,0,0],[0,0,0,0],[0,0,0,0]],
            "cameras":[{"box":[0,0,3,3],"eye":[0,7,7],"look":[1,0],"fov":35},{"box":[0,0,2,2],"eye":[0,3,4],"look":[1,0],"fov":35}]}"#).unwrap();
        let map = zone.map(std::slice::from_ref(&zone)).unwrap();
        let boom = |x, z| camera_in(&map.cameras, Cell(x, z)).map(|c| c.view().boom.round());
        // (the eye is measured from the player's feet, so 1 nearer the point looked at in height than the file's figure)
        assert_eq!(boom(2, 2), Some(9.), "in the outer box");
        assert_eq!(boom(1, 1), Some(4.), "the smaller box where the two overlap");
        assert_eq!((boom(3, 0), boom(0, 3)), (None, None), "outside, the place's own view");
    }
}

#[cfg(test)]
mod camera_slide_tests {
    use crate::riding::{camera_in, PlaceCamera};

    /// Viridian Forest's entrance box: its own eye at the south end, the forest's wide one at the north, between them by the cell he is on.
    #[test]
    fn a_box_with_a_second_eye_slides_to_it_toward_the_north() {
        let held: PlaceCamera = serde_json::from_str(r#"{"box":[27.5,61.3,31.5,62.9],"eye":[0,4.36,5.97],"look":[1.01,0.015],"fov":35,
            "north":{"eye":[0,5.765,7.877],"look":[0.654,0.0]}}"#).unwrap();
        let near = |c: PlaceCamera, eye: [f32; 3], look: [f32; 2]| c.eye.iter().zip(eye).chain(c.look.iter().zip(look)).all(|(a, b)| (a - b).abs() < 0.001);
        assert!(near(held.seen(62.9), [0., 4.36, 5.97], [1.01, 0.015]), "{:?}", held.seen(62.9));
        assert!(near(held.seen(62.1), [0., 5.0625, 6.9235], [0.832, 0.0075]), "{:?}", held.seen(62.1));
        assert!(near(held.seen(61.3), [0., 5.765, 7.877], [0.654, 0.]), "{:?}", held.seen(61.3));
        assert_eq!((held.seen(70.).eye, held.seen(50.).eye), (held.seen(62.9).eye, held.seen(61.3).eye), "no further than its ends");
        let plain: PlaceCamera = serde_json::from_str(r#"{"box":[0,0,2,2],"eye":[0,3,4],"look":[1,0],"fov":35}"#).unwrap();
        assert_eq!(plain.seen(0.5), plain, "a box of one eye as before");
        assert!(camera_in(&[plain], crate::Cell(1, 1)).is_some());
    }
}
