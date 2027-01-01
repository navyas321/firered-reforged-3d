//! 2.0.0, FireRed's game laid on the made world (design 2.0.0 section 2; tools/letsgo/world/FORM.md "The layers' part"). A zone with a
//! `layers/<zone>.json` takes FireRed's place id: its grid, heights, doors and joins stay the zone's, and FireRed's place gives its
//! people, signs, hidden items, scripts, music and weather, each moved to the zone's cell the layer names. FireRed's warps are dropped:
//! the zone's doors are the warps. The world alone is what stands with no layer.
use crate::world_zone::Side;
use crate::{Cell, EAST, LANE, Map, NORTH, SOUTH, WEST, World, actors, route};
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

/// The setting that leaves the layers off where the made world holds them: "0".
pub const SETTING: &str = "FR3D_WORLD_LAYER";

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Trigger {
    pub events: Vec<String>,
    pub cells: Vec<Cell>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct WalkEnd {
    pub from: Cell,
    pub to: Cell,
}

/// The end written for the start nearest `from`. Where several of FireRed's starts lie on that one made cell (the three mats of OAK's
/// lab are one made door), the ends stand in FireRed's order and the middle one is meant: the end of the middle start (the first of two).
fn end_from(ends: &[WalkEnd], from: Cell) -> Option<Cell> {
    let near = ends.iter().min_by_key(|e| (e.from.0 - from.0).abs() + (e.from.1 - from.1).abs())?.from;
    let tied: Vec<&WalkEnd> = ends.iter().filter(|e| e.from == near).collect();
    Some(tied[(tied.len() - 1) / 2].to)
}

/// One scripted walk of FireRed's, with its ends on the zone (FORM.md "A walk").
#[derive(Clone, Debug, Deserialize)]
pub struct Walk {
    pub actor: u16,
    /// The movement list's offset in field.json: the address `applymovement` names.
    pub movement: u32,
    pub kind: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub steps: Vec<String>,
    #[serde(default)]
    pub ends: Vec<WalkEnd>,
    /// On a walk of somebody who comes to the player: it ends on his cell plus this.
    #[serde(default)]
    pub beside: Option<[i32; 2]>,
    /// On a list with no step: FireRed plays it with him right beside the player, turned to him.
    #[serde(default)]
    pub turned_beside: bool,
}

/// The Center's PC on a zone: the machine's cell (blocked) and where one stands to use it, facing north.
#[derive(Clone, Debug, Deserialize)]
pub struct Pc {
    pub cell: Cell,
    /// Where one stands to use it, facing north; none said: any side.
    #[serde(default)]
    pub from: Option<Cell>,
}

/// A FireRed way Let's Go has no door for: the door the maker stands on `cell`; the game takes FireRed's warp `event` there.
#[derive(Clone, Debug, Deserialize)]
pub struct DoorMade {
    pub cell: Cell,
    pub event: String,
    /// FireRed's place the way leads to.
    #[serde(default)]
    pub to: Option<String>,
}

/// A cell a row shuts with a thing the maker stands on it (`what` names it for the maker).
#[derive(Clone, Debug, Deserialize)]
pub struct Shut {
    pub cell: Cell,
}

/// A cell that answers A as FireRed's cell of `behavior` (its metatile behaviour's number) does: a shelf, a television, a bin (D-1540).
#[derive(Clone, Debug, Deserialize)]
pub struct Act {
    pub cell: Cell,
    pub behavior: u16,
}

/// What stands on cells a script shuts and opens (a gate, a barrier, a door after a switch): a model of the made world, stood while a
/// cell of it is shut.
#[derive(Clone, Debug, Deserialize)]
pub struct Gate {
    pub cells: Vec<Cell>,
    /// The zone object's model name; none where no object stands there (the gate is part of the zone's model, or has no look yet).
    #[serde(default)]
    pub model: Option<String>,
    /// Where the model stands; a gate with none has no place (the maker stands what its `make` names).
    #[serde(default)]
    pub at: [f32; 3],
    #[serde(default)]
    pub turn: f32,
    /// When it is open, where the layer says it (true of any one opens it).
    #[serde(default)]
    pub opens: Vec<Opens>,
}

/// One condition of a gate's `opens`.
#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
pub enum Opens {
    Flag { flag: u16, set: bool },
    Var { var: u16, op: String, value: u16 },
    Trainers { trainers: Vec<u16> },
}

impl Opens {
    pub(crate) fn holds(&self, events: &crate::core::Events) -> bool {
        match self {
            Opens::Flag { flag, set } => events.flag_get(*flag) == *set,
            Opens::Var { var, op, value } => events.var_get(*var).is_ok_and(|v| match op.as_str() {
                "==" => v == *value,
                "!=" => v != *value,
                "<" => v < *value,
                "<=" => v <= *value,
                ">" => v > *value,
                ">=" => v >= *value,
                _ => false,
            }),
            // (a trainer's flag: TRAINER_FLAGS_START + its number)
            Opens::Trainers { trainers } => trainers.iter().all(|t| events.flag_get(0x500 + t)),
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Current {
    North,
    South,
    East,
    West,
    Waterfall,
}

/// One who sits in a gym's stands (the layer's `audience`, audience.py): drawn and nothing else. No walk, no talk, no sight; the
/// seat's own shut cell is all that stops a walker.
#[derive(Clone, Debug, Deserialize)]
pub struct Seat {
    /// The seat's own place, in the zone's metres (its height the seat's, not the floor's).
    pub at: [f32; 3],
    #[serde(default)]
    pub facing: Option<Side>,
    /// Let's Go's model, by its pack's name.
    pub model: String,
}

/// What the game reads of `layers/<zone>.json`.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Layer {
    pub zone: String,
    pub firered: String,
    #[serde(default)]
    pub cells: HashMap<String, Cell>,
    #[serde(default)]
    pub triggers: Vec<Trigger>,
    /// `[FireRed x, y, zone x, z]`.
    #[serde(default)]
    pub named: Vec<[i32; 4]>,
    #[serde(default)]
    pub walks: Vec<Walk>,
    /// The zone's spot or door an event stands on.
    #[serde(default)]
    pub spots: HashMap<String, String>,
    /// A trainer turned this way whatever his spot says.
    #[serde(default)]
    pub faces: HashMap<String, Side>,
    /// A trainer who sees farther than FireRed's figure (`npc:<local id>`, in cells): the zone's way is wider than FireRed's, to the far rail.
    #[serde(default)]
    pub reach: HashMap<String, u8>,
    #[serde(default)]
    pub stands: Vec<Cell>,
    #[serde(default)]
    pub trees: Vec<Cell>,
    /// FireRed's tall grass laid on a zone where Let's Go has none (Route 21 north): met and rustling as the zone's own.
    #[serde(default)]
    pub grass: Vec<Cell>,
    #[serde(default)]
    pub blocked: Vec<Shut>,
    /// FireRed land with something on it where the zone has sea (FORM.md): walked ground, reached by surfing to it.
    #[serde(default)]
    pub land: Vec<Cell>,
    /// FORM.md's `currents`: the water cells FireRed forces a surfer on, `[x, z, way]`. The zone's first form only.
    #[serde(default)]
    pub currents: Vec<(i32, i32, Current)>,
    /// The currents the stopped form keeps (FireRed's `current_stopped` layout), as `currents`.
    #[serde(default)]
    pub currents_stopped: Vec<(i32, i32, Current)>,
    #[serde(default)]
    pub doors_made: Vec<DoorMade>,
    #[serde(default)]
    pub pc: Option<Pc>,
    /// FORM.md's `bed`: the made bed's cells, which A answers as FireRed's room's own do (`Laid::bed`).
    #[serde(default)]
    pub bed: Vec<Cell>,
    #[serde(default)]
    pub audience: Vec<Seat>,
    /// People who sit where they stand (`npc:<local id>`): FireRed seats them, on a seat of the zone's model.
    #[serde(default)]
    pub sits: Vec<String>,
    /// The zone's cells that are this place's, `[x0, z0, x1, z1]` (x1, z1 out), where the zone holds two places.
    #[serde(default)]
    pub part: Option<[i32; 4]>,
    /// The zone's other FireRed places.
    #[serde(default)]
    pub also: Vec<Layer>,
    #[serde(default)]
    pub gates: Vec<Gate>,
    #[serde(default)]
    pub acts: Vec<Act>,
    /// Cells of the zone that are shut as made and walked here (a place of the game's own, whose ground Let's Go walks freely).
    #[serde(default)]
    pub open: Vec<Cell>,
    /// False where the Safari game counts no step (D-1507: the meadow).
    #[serde(default)]
    pub steps: Option<bool>,
    /// Where a thing is drawn (`npc:<local id>`, a point of the zone) when its cell's middle is not the place; it is reached from its
    /// cell all the same (D-1539).
    #[serde(default)]
    pub shown: HashMap<String, [f32; 3]>,
    /// How far from its cell's middle a person is drawn (`npc:<local id>`, `[x, z]` in cells): a keeper stands where Let's Go's
    /// own does, on the line between two cells behind a counter. Talked to by the cell.
    #[serde(default)]
    pub off: HashMap<String, [f32; 2]>,
    /// How the cut tree on a cell stands (FORM.md `poses`, D-1743): Let's Go's own turn and place, or turned from a fence beside it.
    #[serde(default)]
    pub poses: Vec<Pose>,
}

/// A cut tree's turn (degrees about the upright) and how far from its cell's middle it is drawn (`[x, z]` in cells).
#[derive(Clone, Debug, Deserialize)]
pub struct Pose {
    pub cell: Cell,
    pub turn: f32,
    pub off: [f32; 2],
}

/// What a laid world keeps of its layers (`World::laid`).
#[derive(Clone, Debug, Default)]
pub struct Laid {
    /// What the laid world leaves out (D-1666): FireRed's places no zone holds, and the ways that led to them.
    left: Vec<String>,
    layers: Vec<Layer>,
    /// By FireRed place: the FireRed cells of its events that the layer put on a zone cell, each with that cell.
    known: HashMap<String, Vec<(Cell, Cell)>>,
    /// By FireRed place and local id: the way a person faces on the zone, and whether it holds for one who is not a standing trainer.
    turned: HashMap<String, HashMap<u16, (Side, bool)>>,
    /// A place Let's Go cuts in two: its zones and where each grid lies in the place's map (`join_cut`).
    parts: HashMap<String, Vec<(String, Cell)>>,
    /// Each of those zones' own width and height.
    sizes: HashMap<String, (i32, i32)>,
    /// Each of those zones' own cells (its grid's rows, ' ' not its own).
    own: HashMap<String, Vec<String>>,
    /// By FireRed place: its own map's width and height.
    fr: HashMap<String, (usize, usize)>,
    /// The places whose second grid stands under the first: their zones do not walk into each other.
    stacked: std::collections::HashSet<String>,
    /// Of two zones stood apart: where the other really lies beside each (Let's Go's own offset, from the zone that joins it).
    truly: HashMap<String, Vec<(String, Cell)>>,
    /// Of two zones stood apart: the neighbours each one's own joins name.
    reaches: HashMap<String, Vec<String>>,
    /// A zone that holds two places: the id each place's cells go by while they are laid, with those cells (`split_shared`).
    shared: HashMap<String, Vec<(String, [i32; 4])>>,
}

/// One grid the sea is laid about (`Laid::sea_grids`).
#[derive(Clone, Debug, PartialEq)]
pub struct SeaGrid {
    /// The laid place it belongs to.
    pub place: String,
    /// Where it lies, in the frame of the place stood on.
    pub at: Cell,
    /// A part of a cut place stood apart: its zone, where its grid begins in the place's map, its width and height. None: the whole map.
    pub part: Option<(String, Cell, (i32, i32))>,
}

/// `layers/*.json` under the made world's folder, in the files' name order; none where there is no such folder.
pub fn read(folder: &Path) -> Result<Vec<Layer>, String> {
    let dir = folder.join("layers");
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut files = std::fs::read_dir(&dir)
        .and_then(|d| d.map(|e| e.map(|e| e.path())).collect::<Result<Vec<_>, _>>())
        .map_err(|e| format!("{}: {e}", dir.display()))?;
    files.retain(|p| p.extension().is_some_and(|x| x == "json"));
    files.sort();
    files.iter().map(|p| {
        let text = crate::read_place_file(p).map_err(|e| format!("{}: {e}", p.display()))?;
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", p.display()))
    }).collect()
}

/// `read`, a file the game cannot read named and left out (D-1543).
pub fn read_what_holds(folder: &Path) -> Result<(Vec<Layer>, Vec<String>), String> {
    let dir = folder.join("layers");
    if !dir.is_dir() {
        return Ok(Default::default());
    }
    let mut files = std::fs::read_dir(&dir)
        .and_then(|d| d.map(|e| e.map(|e| e.path())).collect::<Result<Vec<_>, _>>())
        .map_err(|e| format!("{}: {e}", dir.display()))?;
    files.retain(|p| p.extension().is_some_and(|x| x == "json"));
    files.sort();
    let (mut layers, mut left) = (Vec::new(), Vec::new());
    for p in &files {
        match crate::read_place_file(p).map_err(|e| e.to_string()).and_then(|text| serde_json::from_str::<Layer>(&text).map_err(|e| e.to_string())) {
            Ok(layer) => layers.push(layer),
            Err(e) => left.push(format!("zone {} left out of the layers: {}: {e}", p.file_stem().unwrap_or_default().to_string_lossy(), p.display())),
        }
    }
    Ok((layers, left))
}

fn event(kind: &str, at: Cell) -> String {
    format!("{kind}:{},{}", at.0, at.1)
}

/// The cell of an event id that carries one (`warp:x,y`, `sign:x,y`, `hidden:x,y`, `trigger:x,y`).
fn cell_of(id: &str) -> Option<Cell> {
    let (x, y) = id.split_once(':')?.1.split_once(',')?;
    Some(Cell(x.parse().ok()?, y.parse().ok()?))
}

/// FORM.md "FireRed cell to plan cell": the nearest known pair by FireRed distance, moved by the same offset. `known` holds the events'
/// own cells first and `named` after them.
pub fn plan_cell(known: &[(Cell, Cell)], at: Cell) -> Option<Cell> {
    let far = |c: Cell| (c.0 - at.0).abs() + (c.1 - at.1).abs();
    known.iter().min_by_key(|(from, _)| far(*from)).map(|(from, to)| Cell(to.0 + at.0 - from.0, to.1 + at.1 - from.1))
}

/// Where a scene that begins by a step or a press starts: `found` when it is walked and short of `line` (the cell it steps onto or
/// faces), else the walked cell short of the line nearest `found`, the one straight behind first.
fn walked_before(map: &Map, found: Cell, line: Cell, facing: Cell) -> Option<Cell> {
    // How far short of the line a cell lies, along the way walked.
    let short = |c: Cell| (line.0 - c.0) * facing.0 + (line.1 - c.1) * facing.1;
    let cells = (0..map.height() as i32).flat_map(|y| (0..map.width() as i32).map(move |x| Cell(x, y)));
    let off = |c: Cell| ((c.0 - found.0) * facing.1 - (c.1 - found.1) * facing.0).abs();
    cells.filter(|c| map.terrain_walkable(*c) && short(*c) > 0)
        .min_by_key(|c| ((c.0 - found.0).abs() + (c.1 - found.1).abs(), off(*c), c.1, c.0))
        .or_else(|| walked_near(map, found))
}

/// The walked cell nearest `at`.
fn walked_near(map: &Map, at: Cell) -> Option<Cell> {
    let cells = (0..map.height() as i32).flat_map(|y| (0..map.width() as i32).map(move |x| Cell(x, y)));
    cells.filter(|c| map.terrain_walkable(*c)).min_by_key(|c| ((c.0 - at.0).abs() + (c.1 - at.1).abs(), c.1, c.0))
}

impl World {
    /// FireRed's cell `at` of `place` as a cell of this world: on a laid zone the zone's, by the layer's anchors.
    pub fn zone_cell(&self, place: &str, at: Cell) -> Cell {
        self.laid.as_ref().map_or(at, |laid| laid.exact(place, at))
    }

    /// The cell a script's `setmetatile` sets: on a laid place only a cell the layer names.
    pub fn script_cell(&self, place: &str, at: Cell) -> Option<Cell> {
        // The made Mansion's shutters are not FireRed's walls: its switch scripts (the statues' eyes too) write no cell the layer
        // does not name outright, though a statue's cell is known as its sign's.
        if let Some(laid) = self.laid.as_ref().filter(|laid| laid.switch_flag(place).is_some()) {
            let mut named = laid.layers.iter().filter(|l| l.firered == place).flat_map(|l| &l.named);
            return named.find(|n| Cell(n[0], n[1]) == at).map(|n| Cell(n[2], n[3]));
        }
        match self.laid.as_ref().and_then(|laid| laid.known.get(place)) {
            Some(known) => known.iter().find(|(from, _)| *from == at).map(|(_, to)| *to),
            None => Some(at),
        }
    }

    /// The cell a fall from `place` takes with it: FireRed's for the player's own, which the floor below lays on its zone (warphole lands
    /// on FireRed's same tile).
    pub fn falls_from(&self, place: &str, at: Cell) -> Cell {
        self.laid.as_ref().map_or(at, |laid| laid.firered_cell(place, at))
    }
}

/// FLAG_POKEMON_MANSION_SWITCH_STATE (flags.h): the one switch of FireRed's Mansion, and the 1F switch of the made one.
pub const MANSION_SWITCH: u16 = 0x26c;

/// The flag of the switch of a Mansion floor in the made house, where each floor's statues turn its own shutters.
pub fn mansion_switch_flag(place: &str) -> Option<u16> {
    let own = |name| Some(crate::game_flags::id(name));
    match place {
        "pokemon_mansion_1f" => Some(MANSION_SWITCH),
        "pokemon_mansion_2f" => own("FLAG_GAME_MANSION_2F"),
        "pokemon_mansion_3f" => own("FLAG_GAME_MANSION_3F"),
        "pokemon_mansion_b1f" => own("FLAG_GAME_MANSION_B1F"),
        _ => None,
    }
}

impl Laid {
    /// What FireRed's one switch flag means on `place`: the floor's own, on a laid Mansion floor.
    pub fn switch_flag(&self, place: &str) -> Option<u16> {
        mansion_switch_flag(place).filter(|_| self.holds(place))
    }

    /// Where one stands to use the PC at `cell` of `place`, where the layer says.
    pub fn pc_from(&self, place: &str, cell: Cell) -> Option<Cell> {
        self.layers.iter().filter(|l| l.firered == place).filter_map(|l| l.pc.as_ref()).find(|pc| pc.cell == cell).and_then(|pc| pc.from)
    }

    /// The bed's cells of `place` where its layers name one (`crate::beds`).
    pub fn bed(&self, place: &str) -> Option<Vec<Cell>> {
        let cells: Vec<Cell> = self.layers.iter().filter(|l| l.firered == place).flat_map(|l| l.bed.iter().copied()).collect();
        (!cells.is_empty()).then_some(cells)
    }

    /// Whether the Safari game counts a step taken on `place`.
    pub fn counts_steps(&self, place: &str) -> bool {
        !self.layers.iter().any(|l| l.firered == place && l.steps == Some(false))
    }

    /// Whether `place` is laid.
    pub fn holds(&self, place: &str) -> bool {
        self.layers.iter().any(|l| l.firered == place)
    }

    /// Those who sit in `place`'s stands.
    pub fn audience(&self, place: &str) -> impl Iterator<Item = &Seat> {
        self.layers.iter().filter(move |l| l.firered == place).flat_map(|l| l.audience.iter())
    }

    /// The gates of `place`'s layer.
    pub fn gates(&self, place: &str) -> impl Iterator<Item = &Gate> {
        self.layers.iter().filter(move |l| l.firered == place).flat_map(|l| l.gates.iter())
    }

    /// Of a place stood apart, the half that alone meets `other` (its first cell and the one past its last) and the other half: each half
    /// is crossed into its own neighbours only. None where the place is in one piece, or either half meets `other`.
    fn half(&self, place: &str, other: &str) -> Option<[(Cell, Cell); 2]> {
        if !self.stacked.contains(place) {
            return None;
        }
        // (a neighbour cut in two is named by either of its zones)
        let named = |zone: &str| {
            let cut = self.parts.iter().find(|(_, parts)| parts.iter().any(|(z, _)| z == zone));
            cut.map_or_else(|| self.place_of(zone).to_owned(), |(id, _)| id.clone())
        };
        let parts = self.parts.get(place).filter(|p| p.len() == 2)?;
        let met = |zone: &str| self.reaches.get(zone).is_some_and(|r| r.iter().any(|n| named(n) == other));
        let mine = match (met(&parts[0].0), met(&parts[1].0)) {
            (true, false) => 0,
            (false, true) => 1,
            _ => return None,
        };
        let cells = |(zone, at): &(String, Cell)| self.sizes.get(zone).map(|&(w, h)| (*at, Cell(at.0 + w, at.1 + h)));
        Some([cells(&parts[mine])?, cells(&parts[1 - mine])?])
    }

    /// Whether a step off `place`'s own cells onto `p` is one toward `other`: `p` lies no nearer the other half than the one that meets it.
    pub fn leaves_toward(&self, place: &str, other: &str, p: Cell) -> bool {
        let far = |(first, past): (Cell, Cell)| (first.0 - p.0).max(p.0 - past.0 + 1).max(0) + (first.1 - p.1).max(p.1 - past.1 + 1).max(0);
        self.half(place, other).is_none_or(|[mine, theirs]| far(mine) <= far(theirs))
    }

    /// Whether a way from `other` into `place` may end on `q`: inside the half that meets it.
    pub fn entered_from(&self, place: &str, other: &str, q: Cell) -> bool {
        self.half(place, other).is_none_or(|[(first, past), _]| q.0 >= first.0 && q.1 >= first.1 && q.0 < past.0 && q.1 < past.1)
    }

    /// A laid world's layers alone (a test of what draws them).
    pub fn of(layers: Vec<Layer>) -> Laid {
        Laid { layers, ..Default::default() }
    }

    /// The zone whose files draw `cell` of `place`, and the cell there.
    pub fn file_at<'a>(&'a self, place: &'a str, cell: Cell) -> (&'a str, Cell) {
        // A cut place's cell is drawn by the zone that owns it (off both grids: the lower one's); a zone that holds two places keeps one set of files.
        let part = self.parts.get(place).and_then(|parts| {
            let owns = |(zone, by): &&(String, Cell)| {
                let row = self.own.get(zone).and_then(|rows| rows.get(usize::try_from(cell.1 - by.1).ok()?));
                row.and_then(|r| r.as_bytes().get(usize::try_from(cell.0 - by.0).ok()?)).is_some_and(|c| *c != b' ')
            };
            parts.iter().find(owns).or_else(|| parts.iter().rev().find(|(_, by)| cell.1 >= by.1))
        });
        match part {
            Some((zone, by)) => (zone, Cell(cell.0 - by.0, cell.1 - by.1)),
            None => (self.zone_of(place).unwrap_or(place).split('/').next().unwrap_or(place), cell),
        }
    }

    /// Whether two cells of `place` lie on one ground: not so across two grids that stand apart (`join_cut`).
    pub fn one_ground(&self, place: &str, a: Cell, b: Cell) -> bool {
        !self.stacked.contains(place) || self.file_at(place, a).0 == self.file_at(place, b).0
    }

    /// The zone a laid place stands on: what its model and pieces are named by.
    pub fn zone_of(&self, place: &str) -> Option<&str> {
        self.layers.iter().find(|l| l.firered == place).map(|l| l.zone.as_str())
    }

    /// The zones a laid place is drawn by, each with where it lies in the place's map (`offset`: where the place itself lies from the
    /// one drawn). A place that is not laid is its own.
    pub fn drawn(&self, place: &str, offset: Cell) -> Vec<(String, Cell)> {
        match self.parts.get(place) {
            Some(parts) => {
                let grids: Vec<(String, Cell)> = parts.iter().map(|(z, by)| (z.clone(), Cell(offset.0 + by.0, offset.1 + by.1))).collect();
                self.with_their_others(grids)
            }
            // (a shared zone's two places are drawn by the zone's one model)
            None => vec![(self.zone_of(place).unwrap_or(place).split('/').next().unwrap_or(place).to_owned(), offset)],
        }
    }

    /// `grids`, and for each the other zone of its place drawn again where it really lies beside it (nothing where they stand so already).
    fn with_their_others(&self, mut grids: Vec<(String, Cell)>) -> Vec<(String, Cell)> {
        let others: Vec<(String, Cell)> = grids.iter()
            .flat_map(|(zone, at)| self.truly.get(zone).into_iter().flatten().map(|(other, by)| (other.clone(), Cell(at.0 + by.0, at.1 + by.1))))
            .collect();
        grids.extend(others);
        grids
    }

    /// What is drawn for a player standing on `at` of `place`, a map `own` cells wide and high that joins `joined`.
    pub fn about(&self, place: &str, at: Cell, joined: &[(String, Cell)], own: (i32, i32)) -> Vec<(String, Cell)> {
        // On one of two grids stood apart, the other grid and what only it meets are not there: its model reaches far past its grid.
        let part = self.part_on(place, at);
        let mut drawn = match &part {
            Some(part) => self.with_their_others(vec![part.clone()]),
            None => self.drawn(place, Cell(0, 0)),
        };
        let meets = |p: &str| part.as_ref().is_none_or(|(zone, _)| {
            self.drawn(p, Cell(0, 0)).iter().any(|(n, _)| self.reaches.get(zone).is_some_and(|r| r.contains(n)))
        });
        drawn.extend(joined.iter().filter(|(p, _)| meets(p)).flat_map(|(p, off)| self.beside(p, *off, own)));
        drawn
    }

    /// The grid `at` of `place` lies on, where the place's two zones stand apart.
    pub fn part_on(&self, place: &str, at: Cell) -> Option<(String, Cell)> {
        if !self.stacked.contains(place) {
            return None;
        }
        let zone = self.file_at(place, at).0;
        self.parts.get(place)?.iter().find(|(z, _)| z == zone).cloned()
    }

    /// What of `place` at `offset` is drawn from a map `own` cells wide and high that it joins.
    pub fn beside(&self, place: &str, offset: Cell, own: (i32, i32)) -> Vec<(String, Cell)> {
        // Two zones that do not walk into each other stand as two grids one under the other, which is not where the second one lies: only
        // the grid that meets the map (beside it, not over it) is drawn.
        if let (true, Some(parts)) = (self.stacked.contains(place), self.parts.get(place)) {
            let mut grids: Vec<(String, Cell)> = parts.iter().map(|(z, by)| (z.clone(), Cell(offset.0 + by.0, offset.1 + by.1))).collect();
            let meets = |(zone, at): &(String, Cell)| self.sizes.get(zone).is_some_and(|&(w, h)| {
                let reaches = at.0 <= own.0 && at.0 + w >= 0 && at.1 <= own.1 && at.1 + h >= 0;
                reaches && !(at.0 < own.0 && at.0 + w > 0 && at.1 < own.1 && at.1 + h > 0)
            });
            if grids.iter().any(meets) {
                grids.retain(meets);
                return self.with_their_others(grids);
            }
        }
        self.drawn(place, offset)
    }

    /// The grids the sea past the edges is laid about, for a player on `at` of `place`: those of the places that are drawn (`about`) and no
    /// other, each where it lies. A cut place stood apart is one grid for each part drawn, never its whole map: the other part, and what
    /// only it meets, cut a hole in the sea where nothing stands (Route 18, BUG-5e1a7c5e).
    pub fn sea_grids(&self, place: &str, at: Cell, joined: &[(String, Cell)], own: (i32, i32)) -> Vec<SeaGrid> {
        let drawn = self.about(place, at, joined, own);
        let mut grids = Vec::new();
        for (id, offset) in std::iter::once((place.to_owned(), Cell::default())).chain(joined.iter().cloned()) {
            if let (true, Some(parts)) = (self.stacked.contains(&id), self.parts.get(&id)) {
                grids.extend(drawn.iter().filter_map(|(zone, at)| {
                    let (_, by) = parts.iter().find(|(z, _)| z == zone)?;
                    Some(SeaGrid { place: id.clone(), at: *at, part: Some((zone.clone(), *by, *self.sizes.get(zone)?)) })
                }));
            } else if self.drawn(&id, offset).iter().any(|(zone, _)| drawn.iter().any(|(shown, _)| shown == zone)) {
                grids.push(SeaGrid { place: id, at: offset, part: None });
            }
        }
        grids
    }

    /// The point of the zone the thing `id` of `place` is drawn at, where its layer names one.
    pub fn shown(&self, place: &str, id: u16) -> Option<[f32; 3]> {
        self.layers.iter().filter(|l| l.firered == place).find_map(|l| l.shown.get(&format!("npc:{id}")).copied())
    }

    /// How far aside of his cell one is drawn who stands on `cell` facing `facing`, in cells: across his facing, onto the point the thing
    /// in front of him is drawn at (`shown`), a cell at most. So he stands before the thing that goes where things are closer than cells.
    pub fn aside(&self, place: &str, cell: Cell, facing: Cell) -> (f32, f32) {
        let front = Cell(cell.0 + facing.0, cell.1 + facing.1);
        let point = self.layers.iter().filter(|l| l.firered == place).find_map(|l| l.shown.iter().find(|(id, _)| l.cells.get(*id) == Some(&front)).map(|(_, p)| *p));
        point.map_or((0., 0.), |[x, _, z]| if facing.0 == 0 { ((x - 0.5 - front.0 as f32).clamp(-1., 1.), 0.) } else { (0., (z - 0.5 - front.1 as f32).clamp(-1., 1.)) })
    }

    /// How far from its cell's middle the person `id` of `place` is drawn: `[x, z]`, none where its layer names nothing.
    pub fn off(&self, place: &str, id: u16) -> [f32; 2] {
        self.layers.iter().filter(|l| l.firered == place).find_map(|l| l.off.get(&format!("npc:{id}")).copied()).unwrap_or_default()
    }

    /// Whether the person `id` of `place` sits where he stands.
    pub fn sits(&self, place: &str, id: u16) -> bool {
        let who = format!("npc:{id}");
        self.layers.iter().filter(|l| l.firered == place).any(|l| l.sits.contains(&who))
    }

    /// How the cut tree on `cell` of `place` is drawn: (`[x, z]` off the cell's middle, its turn in radians); nothing where no layer says.
    pub fn pose(&self, place: &str, cell: Cell) -> ([f32; 2], f32) {
        let row = self.layers.iter().filter(|l| l.firered == place).find_map(|l| l.poses.iter().find(|p| p.cell == cell));
        row.map_or(([0., 0.], 0.), |p| (p.off, p.turn.to_radians()))
    }

    /// The place a zone is in this world.
    pub fn place_of<'a>(&'a self, zone: &'a str) -> &'a str {
        self.layers.iter().find(|l| l.zone == zone).map_or(zone, |l| &l.firered)
    }

    /// The place the zone's cell `at` belongs to: a wake, a save or a walk to a cell of a zone that holds two goes there.
    pub fn place_at<'a>(&'a self, zone: &'a str, at: Cell) -> &'a str {
        let shared = self.shared.get(zone).and_then(|places| places.iter().find(|(_, part)| inside(*part, at)));
        self.place_of(shared.map_or(zone, |(id, _)| id))
    }

    /// FireRed's cell `at` of `place` on its zone as it is, walked or not (a floor change, a door); `at` for a place that is not laid.
    pub fn exact(&self, place: &str, at: Cell) -> Cell {
        // FireRed's warp that the maker stood a door for is that door: a lift's ride ends there, not where the nearest anchor would put it.
        let made = self.layers.iter().filter(|l| l.firered == place && !OWN_PLACES.iter().any(|p| p.0 == place));
        let door = made.flat_map(|l| &l.doors_made).find(|d| cell_of(&d.event) == Some(at)).map(|d| d.cell);
        door.or_else(|| self.known.get(place).and_then(|k| plan_cell(k, at))).unwrap_or(at)
    }

    /// The way back: FireRed's cell for the zone's cell `at` (what `getplayerxy` hands a script), by the nearest pair on the zone.
    pub fn firered_cell(&self, place: &str, at: Cell) -> Cell {
        let back: Option<Vec<(Cell, Cell)>> = self.known.get(place).map(|k| k.iter().map(|(from, to)| (*to, *from)).collect());
        back.and_then(|k| plan_cell(&k, at)).unwrap_or(at)
    }

    /// Where a script's warp to FireRed's cell `at` of `place` lands when a place of the game's own lies on that way (D-1507: the Safari's
    /// meadow stands before Center): that place, at its door for the other end, as the walked door leads.
    pub fn way_through(&self, place: &str, at: Cell) -> Option<(&str, Cell)> {
        self.layers.iter().filter(|l| OWN_PLACES.iter().any(|p| p.0 == l.firered)).find_map(|own| {
            own.doors_made.iter().any(|d| d.to.as_deref() == Some(place) && cell_of(&d.event) == Some(at)).then_some(())?;
            let door = own.doors_made.iter().find(|d| d.to.as_deref() != Some(place))?;
            Some((own.firered.as_str(), door.cell))
        })
    }

    /// The cell `at` of a laid `place` as FireRed's own cell, inside FireRed's map, with that map's size; None for a place not laid.
    pub fn firered_at(&self, place: &str, at: Cell) -> Option<(Cell, usize, usize)> {
        let &(w, h) = self.fr.get(place)?;
        let c = self.firered_cell(place, at);
        Some((Cell(c.0.clamp(0, w as i32 - 1), c.1.clamp(0, h as i32 - 1)), w, h))
    }

    /// Where FireRed's cell `at` of `place` lies on its zone; `at` itself for a place that is not laid.
    pub fn cell(&self, map: &Map, at: Cell) -> Cell {
        let Some(found) = self.known.get(&map.id).and_then(|k| plan_cell(k, at)) else { return at };
        walked_near(map, found).unwrap_or(found)
    }

    /// Where a script sets a person or a thing (`setobjectxy`, `setobjectxyperm`): a person on a walked cell (`cell`); a thing
    /// that is no walker where the layer lays it, walked or not (Cinnabar's boat on the sea east of the map).
    pub fn object_cell(&self, map: &Map, at: Cell, walker: bool) -> Cell {
        if walker { self.cell(map, at) } else { self.exact(&map.id, at) }
    }

    /// Where a scene starts that begins at FireRed's cell `at`, looking or walking `facing` (`walked_before`).
    pub fn cell_before(&self, map: &Map, at: Cell, facing: Cell) -> Cell {
        let Some(known) = self.known.get(&map.id) else { return at };
        let (Some(found), Some(line)) = (plan_cell(known, at), plan_cell(known, at.offset(facing))) else { return at };
        walked_before(map, found, line, facing).unwrap_or(found)
    }

    /// The way to walk in place of a script's movement list, or None to play the list as it is: `still` always; `short` while the
    /// cells its own steps cross are walked and they arrive at the end written for that start; else to the end written for the nearest start, by the path finder.
    pub fn walk(&self, world: &World, place: &str, actor: u16, movement: u32, from: Cell, elevation: u8) -> Option<Vec<Cell>> {
        self.path(world, place, actor, movement, from, elevation, None, &[])
    }

    #[allow(clippy::too_many_arguments)]
    fn path(&self, world: &World, place: &str, actor: u16, movement: u32, from: Cell, elevation: u8, him: Option<Cell>, others: &[Cell]) -> Option<Vec<Cell>> {
        let walk = self.layers.iter().find(|l| l.firered == place)?.walks.iter().find(|w| w.actor == actor && w.movement == movement)?;
        let map = world.map(place);
        if walk.kind == "still" {
            // He speaks from beside the player: laid with one cell between them (Viridian's tutorial man, whose triggers lie on both
            // sides of him), he steps onto it first.
            let him = him.filter(|_| walk.turned_beside && actor != 0xff)?;
            let apart = Cell(him.0 - from.0, him.1 - from.1);
            let step = Cell(apart.0 / 2, apart.1 / 2);
            let between = from.offset(step);
            let two = (apart.0.abs(), apart.1.abs()) == (2, 0) || (apart.0.abs(), apart.1.abs()) == (0, 2);
            return (two && map.terrain_walkable(between) && !others.contains(&between)).then(|| vec![step]);
        }
        // One who comes to the player ends beside him, on whichever cell of the line he stands (`beside`).
        let beside = him.zip(walk.beside).map(|(him, [x, z])| Cell(him.0 + x, him.1 + z));
        // Where that side of him is shut (S.S. ANNE: north of RED is the corridor's wall), the free side of him nearest the walker.
        let beside = beside.zip(him).map(|(to, him)| {
            if map.terrain_walkable(to) {
                return to;
            }
            let sides = [NORTH, SOUTH, WEST, EAST].map(|d| him.offset(d));
            sides.into_iter().filter(|c| map.terrain_walkable(*c) && !others.contains(c)).min_by_key(|c| (c.0 - from.0).abs() + (c.1 - from.1).abs()).unwrap_or(to)
        });
        if walk.kind == "short" && beside.is_none() {
            let mut at = from;
            let player = him.filter(|_| actor != 0xff);
            let free = walk.steps.iter().all(|s| {
                let step = match s.as_str() {
                    "up" => NORTH,
                    "down" => SOUTH,
                    "left" => WEST,
                    "right" => EAST,
                    _ => return false,
                };
                at = at.offset(step);
                // Nor through one who stands there now: on a made room the list's cells are not FireRed's.
                map.terrain_walkable(at) && !others.contains(&at) && player != Some(at)
            });
            // The list is stepped as written only where it arrives: an end written for this very start, on a walked cell the
            // steps do not reach, is walked to instead (Pewter Museum's counter).
            let own = walk.ends.iter().any(|e| e.from == from);
            let missed = end_from(&walk.ends, from).is_some_and(|to| own && to != at && map.terrain_walkable(to));
            if free && !missed {
                return None;
            }
        }
        let to = match beside {
            Some(to) => to,
            None => end_from(&walk.ends, from)?,
        };
        let at = route::At { map: place.to_owned(), cell: from, elevation };
        // Round those who stand there now (and him); where there is no way round them, the way there is. None ends on one of them or on him.
        let him = him.filter(|_| actor != 0xff);
        let people: Vec<Cell> = others.iter().copied().chain(him).collect();
        let go = |to: Cell| {
            if others.contains(&to) || him == Some(to) {
                return None;
            }
            route::route_round(world, &at, place, Some(to), &people).or_else(|| match him {
                Some(him) => route::route_past(world, &at, place, Some(to), him),
                None => route::route_round(world, &at, place, Some(to), &[]),
            })
        };
        // No way ends on a door's or a pad's cell (the step onto it leaves the map) nor on one somebody stands on: to a free cell
        // beside it, the nearest to where he is, and onto a door by the last step. Where there is none, the list's own steps are
        // played, but never onto the player: they stop short of him.
        // On a made place the list's own steps are never played through a cell that is not walked (a door or a pad is stepped onto):
        // they end ahead of the first such cell, as they end short of him.
        let cut_short = || {
            let (mut at, mut way) = (from, Vec::new());
            for s in &walk.steps {
                let step = match s.as_str() {
                    "up" => NORTH,
                    "down" => SOUTH,
                    "left" => WEST,
                    "right" => EAST,
                    _ => return None,
                };
                at = at.offset(step);
                if him == Some(at) || !(map.terrain_walkable(at) || map.warps.iter().any(|w| w.at == at)) {
                    return Some(way);
                }
                way.push(step);
            }
            None
        };
        // FireRed's list comes in by its last straight run (Pewter's guide stops walking east and the player, a step behind, walks in
        // behind him): the made way comes in by as much of that run as is walked, reached without crossing it, so that the walkers of
        // one scene follow each other as FireRed's do and neither walks through the other at rest.
        let by_the_run = || {
            let last = walk.steps.last().filter(|_| beside.is_none())?;
            let run = walk.steps.iter().rev().take_while(|s| *s == last).count() as i32;
            let d = match last.as_str() {
                "up" => NORTH,
                "down" => SOUTH,
                "left" => WEST,
                "right" => EAST,
                _ => return None,
            };
            let back = |k: i32| Cell(to.0 - d.0 * k, to.1 - d.1 * k);
            (2..=run).rev().find_map(|k| {
                if (0..=k).any(|i| !map.terrain_walkable(back(i)) || others.contains(&back(i)) || him == Some(back(i)) || map.warps.iter().any(|w| w.at == back(i))) {
                    return None;
                }
                let shut: Vec<Cell> = people.iter().copied().chain((0..k).map(back)).collect();
                let mut way = route::route_round(world, &at, place, Some(back(k)), &shut)?;
                way.extend(std::iter::repeat_n(d, k as usize));
                Some(way)
            })
        };
        // A walk into a door goes in by the list's last step, from the cell that step is taken on. One who stands there goes through the
        // door ahead of him (BILL, OAK): he is not gone round.
        let into_the_door = || {
            let d = match walk.steps.last().filter(|_| beside.is_none() && map.warps.iter().any(|w| w.at == to))?.as_str() {
                "up" => NORTH,
                "down" => SOUTH,
                "left" => WEST,
                "right" => EAST,
                _ => return None,
            };
            let side = Cell(to.0 - d.0, to.1 - d.1);
            if !map.terrain_walkable(side) || him == Some(side) {
                return None;
            }
            let mut way = Vec::new();
            if side != from {
                let shut: Vec<Cell> = people.iter().copied().filter(|c| *c != side).collect();
                way = route::route_round(world, &at, place, Some(side), &shut)?;
            }
            way.push(d);
            Some(way)
        };
        into_the_door().or_else(by_the_run).or_else(|| go(to)).or_else(|| {
            let door = map.warps.iter().any(|w| w.at == to);
            let mut sides = [NORTH, SOUTH, WEST, EAST].map(|d| (to.offset(d), d));
            // RED is walked off where he stands: "beside" that cell is no walk at all (the S.S. ANNE's SAILOR, who turns him back).
            sides.sort_by_key(|(c, _)| (actor == 0xff && *c == from, (c.0 - from.0).abs() + (c.1 - from.1).abs()));
            sides.into_iter().filter(|(c, _)| map.terrain_walkable(*c) && !others.contains(c) && him != Some(*c)).find_map(|(side, d)| {
                let mut way = if side == from { Vec::new() } else { go(side)? };
                if door {
                    way.push(Cell(-d.0, -d.1));
                }
                Some(way)
            })
        }).or_else(cut_short)
    }

    /// The way out of play's view for one a script takes away in sight of RED, on a made place (`way_out`).
    pub fn leaving(&self, world: &World, place: &str, from: Cell, him: Cell, others: &[Cell]) -> Option<Vec<Cell>> {
        if !self.holds(place) {
            return None;
        }
        let map = world.map(place);
        let doors: Vec<Cell> = map.warps.iter().map(|w| w.at).collect();
        way_out(|c| map.terrain_walkable(c), &doors, from, him, others)
    }

    /// Whether the list brings its walker up to the player (FireRed's Approach and Enter lists that end beside him).
    pub fn approaches(&self, place: &str, actor: u16, movement: u32) -> bool {
        let walk = self.layers.iter().find(|l| l.firered == place).and_then(|l| l.walks.iter().find(|w| w.actor == actor && w.movement == movement));
        walk.is_some_and(|w| w.beside.is_some() && (w.label.contains("Approach") || w.label.contains("Enter")))
    }

    /// `walk`, for one who comes to the player at `him`, among `others` standing on their cells.
    #[allow(clippy::too_many_arguments)]
    pub fn walk_to(&self, world: &World, place: &str, actor: u16, movement: u32, from: Cell, elevation: u8, him: Cell, others: &[Cell]) -> Option<Vec<Cell>> {
        self.path(world, place, actor, movement, from, elevation, Some(him), others)
    }

    /// Moves the actor data's people, triggers and hidden items of every laid place to the zone's cells (actors.rs keeps cells of its
    /// own). Run once on the data as its file has it.
    pub fn lay_actors(&self, data: &mut actors::Data) {
        // A place of the game's own has nobody in it.
        for (own, like) in OWN_PLACES.iter().filter(|p| self.holds(p.0)) {
            if let Some(mut map) = data.maps.get(*like).cloned() {
                map.script = String::new();
                (map.objects, map.coords, map.hidden, map.entry_flags, map.entry_objects) = Default::default();
                data.maps.entry((*own).to_owned()).or_insert(map);
            }
        }
        for layer in &self.layers {
            if let Some(map) = data.maps.get_mut(&layer.firered) {
                lay_actors(map, layer, self.known.get(&layer.firered).map_or(&[], Vec::as_slice));
                turn(map, self.turned.get(&layer.firered), &layer.reach, &layer.sits);
                // After the move: the trees stand on the zone's cells already.
                more_trees(map, &layer.trees);
            }
        }
    }
}

/// FireRed takes a person away only off its screen. This many cells from RED, either way, is out of play's view.
const OUT_OF_VIEW: i32 = 10;

/// The steps one who is about to be taken away walks from `from`: to the nearest walked cell out of play's view of RED at `him`, and
/// where the place has none, onto the nearest door. None: already out of view, or no way to either.
fn way_out(walkable: impl Fn(Cell) -> bool, doors: &[Cell], from: Cell, him: Cell, others: &[Cell]) -> Option<Vec<Cell>> {
    let out = |c: Cell| (c.0 - him.0).abs().max((c.1 - him.1).abs()) >= OUT_OF_VIEW;
    if out(from) || doors.contains(&from) {
        return None;
    }
    let mut came: Vec<(Cell, usize, Cell)> = vec![(from, 0, Cell(0, 0))];
    let (mut next, mut door) = (0, None);
    while next < came.len() {
        let at = came[next].0;
        if out(at) {
            door = Some(next);
            break;
        }
        for d in [NORTH, SOUTH, WEST, EAST] {
            let to = at.offset(d);
            let is_door = doors.contains(&to);
            if (!walkable(to) && !is_door) || to == him || others.contains(&to) || came.iter().any(|c| c.0 == to) {
                continue;
            }
            came.push((to, next, d));
            // A door is where a walk ends: none goes on through it.
            if is_door {
                door.get_or_insert(came.len() - 1);
            }
        }
        next += 1;
        while next < came.len() && doors.contains(&came[next].0) && !out(came[next].0) {
            next += 1;
        }
    }
    let mut end = door?;
    let mut way = Vec::new();
    while end != 0 {
        way.push(came[end].2);
        end = came[end].1;
    }
    way.reverse();
    Some(way)
}

/// A person FireRed keeps on a warp's own cell (`at`) is one a script brings out of that door (BLUE on the S.S. ANNE, BLUE and OAK at
/// the LEAGUE): they stand on the made door, where their walks are written from.
fn born_at_a_door(layer: &Layer, at: Cell) -> Option<Cell> {
    layer.cells.get(&event("warp", at)).copied()
}

/// The event cell `k` of a step line fires (lines.py `event_of` lays by the same). A line shorter than twice FireRed's gives each event its
/// own row in order and the rows beyond are the last's; a longer one shares its cells out evenly.
fn line_event(k: usize, events: usize, cells: usize) -> usize {
    if events < cells && cells < 2 * events { k.min(events - 1) } else { k * events / cells }
}

/// One place of the actor data; `events` are the known pairs of the place's warps, signs, hidden items and `named` cells.
fn lay_actors(map: &mut actors::Map, layer: &Layer, events: &[(Cell, Cell)]) {
    let person = |id: u16| layer.cells.get(&format!("npc:{id}")).copied();
    let mut known: Vec<(Cell, Cell)> = map.objects.iter().filter_map(|o| person(o.local_id).map(|to| (o.at, to))).collect();
    known.extend(map.coords.iter().filter_map(|c| layer.cells.get(&event("trigger", c.at)).map(|to| (c.at, *to))));
    known.extend_from_slice(events);
    for object in &mut map.objects {
        if let Some(to) = born_at_a_door(layer, object.at).or_else(|| person(object.local_id)).or_else(|| plan_cell(&known, object.at)) {
            object.at = to;
        }
    }
    for hidden in &mut map.hidden {
        if let Some(to) = layer.cells.get(&event("hidden", hidden.at)).copied().or_else(|| plan_cell(&known, hidden.at)) {
            hidden.at = to;
        }
    }
    let mut lines = Vec::new();
    for coord in &mut map.coords {
        let id = event("trigger", coord.at);
        // On a line each cell fires one script, the one `line_event` names.
        let mine: Vec<Cell> = layer.triggers.iter().find_map(|t| {
            let e = t.events.iter().position(|e| *e == id)?;
            Some(t.cells.iter().enumerate().filter(|(k, _)| line_event(*k, t.events.len(), t.cells.len()) == e).map(|(_, c)| *c).collect())
        }).unwrap_or_default();
        match mine.split_first() {
            Some((first, rest)) => {
                coord.at = *first;
                lines.extend(rest.iter().map(|&at| actors::Coord { at, ..coord.clone() }));
            }
            None => {
                if let Some(to) = layer.cells.get(&id).copied().or_else(|| plan_cell(&known, coord.at)) {
                    coord.at = to;
                }
            }
        }
    }
    map.coords.append(&mut lines);
}

/// MOVEMENT_TYPE_FACE_UP, _DOWN, _LEFT, _RIGHT (event_object_movement.h): the standing types.
fn facing_type(side: Side) -> u8 {
    match side {
        Side::North => 0x07,
        Side::South => 0x08,
        Side::West => 0x09,
        Side::East => 0x0a,
    }
}

/// A trainer on a Let's Go trainer's spot takes its facing (design 4 rule 4; `faces` over it). One who looks about keeps his own type.
/// His sight is FireRed's, or the layer's `reach` where that is farther; the game cuts it at the first blocked cell (field_screen.rs).
fn turn(map: &mut actors::Map, turned: Option<&HashMap<u16, (Side, bool)>>, reach: &HashMap<String, u8>, sits: &[String]) {
    for object in &mut map.objects {
        // One who sits stays on his seat, whatever FireRed has him do there (BUG-5e1a7c80: a wanderer walked off her stool).
        if sits.contains(&format!("npc:{}", object.local_id)) && !(0x07..=0x0a).contains(&object.movement) {
            let side = turned.and_then(|t| t.get(&object.local_id)).map_or(Side::South, |t| t.0);
            object.movement = facing_type(side);
        }
        if let Some(&far) = reach.get(&format!("npc:{}", object.local_id)) {
            object.trainer_sight = object.trainer_sight.max(far);
        }
        if let Some(&(side, forced)) = turned.and_then(|t| t.get(&object.local_id)) {
            if forced || (object.trainer_type != 0 && (0x07..=0x0a).contains(&object.movement)) {
                object.movement = facing_type(side);
            }
        }
    }
}

/// A cut tree's graphics: what `trees` stands more of.
const CUT_TREE: &str = "OBJ_EVENT_GFX_CUT_TREE";

/// More cut trees than FireRed has: each a copy of the nearest one (its script and hide flag, so CUT takes them all).
fn more_trees(map: &mut actors::Map, trees: &[Cell]) {
    for &at in trees {
        let near = map.objects.iter().filter(|o| o.graphics == CUT_TREE && crate::added_ids::FIRERED.contains(&o.local_id)).min_by_key(|o| (o.at.0 - at.0).abs() + (o.at.1 - at.1).abs());
        if let Some(tree) = near.cloned() {
            let local_id = crate::added_ids::TREES.into_iter().find(|id| map.objects.iter().all(|o| o.local_id != *id)).expect("a free number for a tree");
            map.objects.push(actors::Object { at, local_id, ..tree });
        }
    }
}

/// A cell's collision bit (bits 10 and 11 of its word).
pub(crate) const BLOCKED: u16 = 0x0400;
/// A cell no zone holds (world_zone.rs writes a blank the same).
const BLANK: u16 = ((crate::surf::LAND as u16) << 12) | BLOCKED;

/// The things the maker stands on a zone (FORM.md): blocked, and the PC answers to A.
fn stand_things(map: &mut Map, layer: &Layer) -> Result<(), String> {
    let width = map.width();
    let index = |m: &Map, c: Cell| m.in_bounds(c).then(|| c.1 as usize * width + c.0 as usize).ok_or_else(|| format!("Layer {}: a thing past the zone at {c:?}", layer.zone));
    for &at in &layer.open {
        let i = index(map, at)?;
        map.cells[i] &= !BLOCKED;
        map.tiles[at.1 as usize].replace_range(at.0 as usize..=at.0 as usize, ".");
    }
    for at in layer.stands.iter().copied().chain(layer.blocked.iter().map(|b| b.cell)) {
        let i = index(map, at)?;
        map.cells[i] |= BLOCKED;
    }
    for act in &layer.acts {
        let i = index(map, act.cell)?;
        map.behaviors[i] = act.behavior;
    }
    // FireRed's land that the maker stands up out of the zone's sea: dry ground, before the grass that may stand on it.
    for &at in &layer.land {
        let i = index(map, at)?;
        (map.cells[i], map.behaviors[i], map.encounter_types[i]) = ((u16::from(crate::surf::LAND)) << 12, 0, 0);
        map.tiles[at.1 as usize].replace_range(at.0 as usize..=at.0 as usize, ".");
    }
    // The water FireRed forces a surfer on: its own cell of that behaviour, whatever the zone wrote there.
    for &(x, z, way) in &layer.currents {
        let i = index(map, Cell(x, z))?;
        let behavior = match way {
            Current::East => 0x50,
            Current::West => 0x51,
            Current::North => 0x52,
            Current::South => 0x53,
            Current::Waterfall => crate::MB_WATERFALL,
        };
        (map.cells[i], map.behaviors[i], map.encounter_types[i]) = (1 << 12, behavior, 2);
        map.tiles[z as usize].replace_range(x as usize..=x as usize, "W");
    }
    // FireRed's tall grass where Let's Go's zone has none: on the walked cells it names, as the zone's own (and so met and rustled).
    // A door in the grass keeps its own behaviour: that is what makes it fire.
    for &at in &layer.grass {
        let i = index(map, at)?;
        if map.cells[i] & BLOCKED == 0 && !map.warps.iter().any(|w| w.at == at) {
            (map.behaviors[i], map.encounter_types[i]) = (MB_TALL_GRASS, 1);
        }
    }
    if let Some(pc) = &layer.pc {
        let i = index(map, pc.cell)?;
        map.cells[i] |= BLOCKED;
        map.behaviors[i] = crate::MB_PC;
    }
    Ok(())
}

/// A made cell holds one warp. A door of the zone's can be two cells wide with one of them the made door's cell (Silph Co.'s 10th
/// floor: the stairs' and the lift's), and the first warp of a cell is the one taken: the zone's door gives that cell up and keeps
/// its others. A way that stands on this cell alone is left.
fn yield_cell(map: &mut Map, at: Cell, to: &str) {
    let given: Vec<usize> = map.warps.iter().enumerate()
        .filter(|(_, w)| w.at == at && w.map != to && map.warps.iter().any(|o| o.map == w.map && o.at != at))
        .map(|(i, _)| i)
        .collect();
    for i in given.iter().rev() {
        map.warps.remove(*i);
        map.door_faces.remove(*i);
    }
    if !given.is_empty() {
        map.warps.iter_mut().enumerate().filter(|(_, w)| w.source_index != LANE).for_each(|(i, w)| w.source_index = i);
    }
}

/// A place of the game's own lies on a way of FireRed's: each of its doors names one of FireRed's warps (`to`'s `event`). That warp now
/// leads to this door, and this door back to the cell the warp stands on. The door on the place's near edge is left southward, any other
/// northward.
fn through_own_places(world: &mut World, laid: &Laid, present: &World) -> Result<(), String> {
    for layer in laid.layers.iter().filter(|l| OWN_PLACES.iter().any(|p| p.0 == l.firered)) {
        let near = layer.open.iter().map(|c| c.1).max();
        for door in &layer.doors_made {
            let fail = |what: &str| format!("Layer {}: {what} for {:?} {}", layer.zone, door.to, door.event);
            let to = door.to.as_deref().ok_or_else(|| fail("no place"))?;
            let from = cell_of(&door.event).filter(|at| present.maps.iter().any(|m| m.id == to && m.warps.iter().any(|w| w.at == *at))).ok_or_else(|| fail("FireRed has no warp"))?;
            let made = laid.layers.iter().filter(|l| l.firered == to).flat_map(|l| &l.doors_made).find(|d| d.event == door.event).map(|d| d.cell);
            let other = world.maps.iter_mut().find(|m| m.id == to).ok_or_else(|| fail("no map"))?;
            let at = made.unwrap_or_else(|| laid.cell(other, from));
            let warp = other.warps.iter_mut().find(|w| w.at == at).ok_or_else(|| fail("no way laid"))?;
            (warp.map, warp.to) = (layer.firered.clone(), door.cell);
            let Some(map) = world.maps.iter_mut().find(|m| m.id == layer.firered) else { continue };
            if !map.terrain_walkable(door.cell) {
                return Err(fail("a door on a cell that is not walked"));
            }
            let south = Some(door.cell.1) == near;
            let i = door.cell.1 as usize * map.width() + door.cell.0 as usize;
            map.behaviors[i] = if south { MB_SOUTH_ARROW_WARP } else { MB_NORTH_ARROW_WARP };
            map.warps.push(crate::Warp { at: door.cell, map: to.to_owned(), to: at, source_index: map.warps.len(), to_indoor: None });
            map.door_faces.push(if south { NORTH } else { SOUTH });
        }
    }
    Ok(())
}

/// FORM.md's `gates`: a gate's cell that FireRed's own layout draws shut is shut until its script opens it, whatever the zone's grid
/// says there (a script that only opens would else find the way open already). A cell of a gate that no script names (the path check's
/// wider cells, layers/close.py) goes with a named cell of its row, else with the layer's first named gate cell, which it was added to.
fn shut_gates(map: &mut Map, layer: &Layer, firered: &Map) {
    let width = map.width();
    let named = |c: Cell| layer.named.iter().find(|n| (n[2], n[3]) == (c.0, c.1)).map(|n| Cell(n[0], n[1]));
    let first = |g: &Gate| g.cells.iter().copied().find(|&c| named(c).is_some());
    for gate in &layer.gates {
        // A gate none of whose cells a script sets (a holder's own) is the save's to open: `Map::open_held`.
        if !gate.opens.is_empty() && first(gate).is_none() {
            for &cell in &gate.cells {
                if !map.in_bounds(cell) {
                    continue;
                }
                let i = cell.1 as usize * width + cell.0 as usize;
                map.held.push((i, gate.opens.clone()));
                map.cells[i] |= BLOCKED;
                for alt in &mut map.alt_layouts {
                    alt.cells[i] |= BLOCKED;
                }
            }
            continue;
        }
        let lead = first(gate).or_else(|| layer.gates.iter().find_map(first));
        for &cell in &gate.cells {
            if !map.in_bounds(cell) {
                continue;
            }
            let i = cell.1 as usize * width + cell.0 as usize;
            let from = match (named(cell), lead) {
                (Some(from), _) => from,
                (None, Some(lead)) if map.cells[i] & BLOCKED == 0 => {
                    map.followers.push((lead, cell));
                    named(lead).unwrap_or(lead)
                }
                _ => continue,
            };
            if !firered.terrain_walkable(from) {
                map.cells[i] |= BLOCKED;
                for alt in &mut map.alt_layouts {
                    alt.cells[i] |= BLOCKED;
                }
            }
        }
    }
}

/// FireRed's name for Seafoam's layouts with the current stopped.
const STOPPED: &str = "current_stopped";

/// What the layer stands stands in every form of the place.
fn stand_things_on_forms(map: &mut Map, layer: &Layer) -> Result<(), String> {
    fn swap(map: &mut Map, alt: &mut crate::AltLayout) {
        std::mem::swap(&mut map.tiles, &mut alt.tiles);
        std::mem::swap(&mut map.cells, &mut alt.cells);
        std::mem::swap(&mut map.behaviors, &mut alt.behaviors);
        std::mem::swap(&mut map.encounter_types, &mut alt.encounter_types);
    }
    let mut forms = std::mem::take(&mut map.alt_layouts);
    for alt in &mut forms {
        // A form's currents are stopped: all of them, or those FireRed's stopped layout keeps.
        let currents = if alt.name == STOPPED { layer.currents_stopped.clone() } else { Vec::new() };
        swap(map, alt);
        stand_things(map, &Layer { currents, ..layer.clone() })?;
        swap(map, alt);
    }
    map.alt_layouts = forms;
    Ok(())
}

/// FireRed's nurses and clerks talk across a counter (MB_COUNTER), and a zone's cells only say blocked: the blocked cell between such a
/// person and a walked cell two away is a counter.
fn counters(map: &mut Map) {
    let width = map.width();
    let served: Vec<Cell> = map.npcs.iter().filter(|n| matches!(n.graphics.as_str(), "OBJ_EVENT_GFX_NURSE" | "OBJ_EVENT_GFX_CLERK")).map(|n| n.at).collect();
    for at in served {
        for d in [NORTH, SOUTH, WEST, EAST] {
            let (between, far) = (at.offset(d), at.offset(d).offset(d));
            if map.in_bounds(far) && !map.terrain_walkable(between) && map.terrain_walkable(far) {
                map.behaviors[between.1 as usize * width + between.0 as usize] = crate::MB_COUNTER;
            }
        }
    }
}

/// The blank rows between the two grids of a place Let's Go cuts in two.
const APART: i32 = 2;

/// The places of the game's own, which are none of FireRed's, each with the FireRed place whose name, music and kind of place it takes
/// (D-1507: the Safari's first field, between the gate house and FireRed's four areas).
pub const OWN_PLACES: [(&str, &str); 1] = [("safari_meadow", "safari_zone_center")];
const MB_TALL_GRASS: u16 = 0x02;
const MB_NORTH_ARROW_WARP: u16 = 0x64;
const MB_SOUTH_ARROW_WARP: u16 = 0x65;

fn moved(c: &mut Cell, by: Cell) {
    *c = Cell(c.0 + by.0, c.1 + by.1);
}

/// `first` and `second` as one map, their grids at `at1` and `at2`, blank where neither has a cell of its own.
fn append(first: &mut Map, second: Map, at1: Cell, at2: Cell) {
    let width = (at1.0 as usize + first.width()).max(at2.0 as usize + second.width());
    let height = (at1.1 as usize + first.height()).max(at2.1 as usize + second.height());
    let mut tiles = vec![" ".repeat(width); height];
    let mut cells = vec![BLANK; width * height];
    let (mut behaviors, mut encounters, mut heights) = (vec![0; width * height], vec![0; width * height], vec![0.; width * height]);
    let mut arenas = crate::Arenas { names: vec![String::new()], cells: vec![0; width * height], water: first.arenas.water.clone().or_else(|| second.arenas.water.clone()), other: first.arenas.other.clone().or_else(|| second.arenas.other.clone()) };
    for (map, by) in [(&*first, at1), (&second, at2)] {
        let w = map.width();
        for y in 0..map.height() {
            for x in 0..w {
                if map.tiles[y].as_bytes()[x] == b' ' {
                    continue;
                }
                let (tx, ty, from) = (by.0 as usize + x, by.1 as usize + y, y * w + x);
                let to = ty * width + tx;
                tiles[ty].replace_range(tx..=tx, &map.tiles[y][x..=x]);
                cells[to] = map.cells[from];
                behaviors[to] = map.behaviors[from];
                encounters[to] = map.encounter_types[from];
                heights[to] = map.heights[from];
                let Some(name) = map.arenas.cells.get(from).and_then(|i| map.arenas.names.get(usize::from(*i))).filter(|n| !n.is_empty()) else { continue };
                let at = arenas.names.iter().position(|n| n == name).unwrap_or_else(|| {
                    arenas.names.push(name.clone());
                    arenas.names.len() - 1
                });
                arenas.cells[to] = u8::try_from(at).unwrap_or(0);
            }
        }
    }
    (first.tiles, first.cells, first.behaviors, first.encounter_types, first.heights) = (tiles, cells, behaviors, encounters, heights);
    first.arenas = arenas;
    // Each half's camera boxes go with its cells.
    let shifted = |c: crate::riding::PlaceCamera, by: Cell| {
        let [x0, z0, x1, z1] = c.area;
        crate::riding::PlaceCamera { area: [x0 + by.0 as f32, z0 + by.1 as f32, x1 + by.0 as f32, z1 + by.1 as f32], ..c }
    };
    first.cameras = first.cameras.iter().map(|c| shifted(*c, at1)).chain(second.cameras.iter().map(|c| shifted(*c, at2))).collect();
    let (one, two) = (first.id.clone(), second.id);
    moved(&mut first.spawn, at1);
    first.warps.iter_mut().for_each(|w| moved(&mut w.at, at1));
    first.warps.extend(second.warps.into_iter().map(|mut w| {
        moved(&mut w.at, at2);
        w
    }));
    for (i, warp) in first.warps.iter_mut().enumerate() {
        warp.source_index = i;
    }
    first.door_faces.extend(second.door_faces);
    first.joined.retain(|(to, _)| *to != two);
    first.joined.iter_mut().for_each(|(_, offset)| moved(offset, at1));
    first.joined.extend(second.joined.into_iter().filter(|(to, _)| *to != one).map(|(to, mut offset)| {
        moved(&mut offset, at2);
        (to, offset)
    }));
    first.connections.retain(|c| c.map != two);
    first.connections.extend(second.connections.into_iter().filter(|c| c.map != one));
}

/// Every cell and point a layer names, `by` cells further.
fn shift(layer: &mut Layer, by: Cell) {
    layer.cells.values_mut().for_each(|c| moved(c, by));
    layer.named.iter_mut().for_each(|n| (n[2], n[3]) = (n[2] + by.0, n[3] + by.1));
    layer.walks.iter_mut().flat_map(|w| w.ends.iter_mut()).for_each(|e| {
        moved(&mut e.from, by);
        moved(&mut e.to, by);
    });
    layer.triggers.iter_mut().flat_map(|t| t.cells.iter_mut()).chain(&mut layer.stands).chain(&mut layer.trees).chain(&mut layer.bed).chain(&mut layer.grass).chain(&mut layer.land).chain(&mut layer.open).for_each(|c| moved(c, by));
    layer.currents.iter_mut().chain(&mut layer.currents_stopped).for_each(|c| (c.0, c.1) = (c.0 + by.0, c.1 + by.1));
    layer.blocked.iter_mut().for_each(|b| moved(&mut b.cell, by));
    layer.poses.iter_mut().for_each(|p| moved(&mut p.cell, by));
    layer.acts.iter_mut().for_each(|a| moved(&mut a.cell, by));
    layer.doors_made.iter_mut().for_each(|d| moved(&mut d.cell, by));
    if let Some(pc) = &mut layer.pc {
        moved(&mut pc.cell, by);
        if let Some(from) = &mut pc.from {
            moved(from, by);
        }
    }
    for gate in &mut layer.gates {
        gate.cells.iter_mut().for_each(|c| moved(c, by));
        (gate.at[0], gate.at[2]) = (gate.at[0] + by.0 as f32, gate.at[2] + by.1 as f32);
    }
    layer.shown.values_mut().for_each(|at| (at[0], at[2]) = (at[0] + by.0 as f32, at[2] + by.1 as f32));
}

/// The layer of a second zone onto the first's: its cells stand `by` cells further.
fn absorb(layer: &mut Layer, mut other: Layer, by: Cell) {
    shift(&mut other, by);
    layer.gates.extend(other.gates);
    for (id, at) in other.shown {
        layer.shown.entry(id).or_insert(at);
    }
    for (id, cell) in other.cells {
        layer.cells.entry(id).or_insert(cell);
    }
    for walk in other.walks {
        match layer.walks.iter_mut().find(|w| w.actor == walk.actor && w.movement == walk.movement) {
            Some(w) => w.ends.extend(walk.ends),
            None => layer.walks.push(walk),
        }
    }
    layer.spots.extend(other.spots);
    layer.off.extend(other.off);
    layer.sits.extend(other.sits);
    layer.poses.extend(other.poses);
    layer.faces.extend(other.faces);
    layer.reach.extend(other.reach);
    layer.named.extend(other.named);
    layer.triggers.extend(other.triggers);
    layer.stands.extend(other.stands);
    layer.trees.extend(other.trees);
    layer.bed.extend(other.bed);
    layer.grass.extend(other.grass);
    layer.land.extend(other.land);
    layer.open.extend(other.open);
    layer.currents.extend(other.currents);
    layer.currents_stopped.extend(other.currents_stopped);
    layer.blocked.extend(other.blocked);
    layer.acts.extend(other.acts);
    layer.doors_made.extend(other.doors_made);
    layer.pc = layer.pc.take().or(other.pc);
}

/// A FireRed place Let's Go cuts in two (two layers name it) is one map holding both zones' grids, set apart by blank rows (D-1535): its
/// scripts, local ids, wild lists and saves stay FireRed's. Gives back each such place's zones and where each grid lies in it.
fn inside(part: [i32; 4], c: Cell) -> bool {
    c.0 >= part[0] && c.1 >= part[1] && c.0 < part[2] && c.1 < part[3]
}

/// A zone's map with only the cells of `part`: the rest blank, the coordinates unchanged, and the doors of its own cells.
fn cut_to(whole: &Map, id: &str, part: [i32; 4]) -> Map {
    let mut map = whole.clone();
    map.id = id.to_owned();
    let width = map.width();
    for (y, row) in map.tiles.iter_mut().enumerate() {
        *row = row.chars().enumerate().map(|(x, c)| if inside(part, Cell(x as i32, y as i32)) { c } else { ' ' }).collect();
    }
    for i in 0..map.cells.len() {
        if !inside(part, Cell((i % width) as i32, (i / width) as i32)) {
            (map.cells[i], map.behaviors[i], map.encounter_types[i]) = (BLANK, 0, 0);
        }
    }
    if let Some(i) = map.cells.iter().position(|c| *c & BLOCKED == 0) {
        map.spawn = Cell((i % width) as i32, (i / width) as i32);
    }
    (map.warps, map.door_faces) = whole.warps.iter().zip(&whole.door_faces).filter(|(w, _)| inside(part, w.at)).map(|(w, f)| (w.clone(), *f)).unzip();
    for (i, warp) in map.warps.iter_mut().enumerate() {
        warp.source_index = i;
    }
    map
}

/// The way from a place's cells to another's beside them, as a connection names it.
fn direction_of(from: [i32; 4], to: [i32; 4]) -> &'static str {
    if to[1] >= from[3] {
        "down"
    } else if to[3] <= from[1] {
        "up"
    } else if to[0] >= from[2] {
        "right"
    } else {
        "left"
    }
}

/// A zone that holds two FireRed places (FORM.md's `also`, D-1537): each place is a map of its own (both have a person numbered 1),
/// joined to the other where their cells meet; a join or a door of the zone is the map's whose cells it belongs to.
fn split_shared(world: &mut World, layers: &mut Vec<Layer>, heal: &mut HashMap<String, Cell>) -> Result<HashMap<String, Vec<(String, [i32; 4])>>, String> {
    let mut shared = HashMap::new();
    while let Some(i) = layers.iter().position(|l| !l.also.is_empty()) {
        let mut first = layers.remove(i);
        let zone = first.zone.clone();
        let mut each = std::mem::take(&mut first.also);
        each.insert(0, first);
        let Some(at) = world.maps.iter().position(|m| m.id == zone) else { continue };
        let whole = world.maps.remove(at);
        let mut places = Vec::new();
        for layer in &mut each {
            let part = layer.part.ok_or_else(|| format!("Layer {zone}: {} has no part of the zone", layer.firered))?;
            layer.zone = format!("{zone}/{}", layer.firered);
            places.push((layer.zone.clone(), part));
        }
        let place_of = |c: Cell| places.iter().find(|(_, part)| inside(*part, c)).unwrap_or(&places[0]).0.clone();
        let mut maps: Vec<Map> = places.iter().map(|(id, part)| cut_to(&whole, id, *part)).collect();
        for (k, map) in maps.iter_mut().enumerate() {
            // A join of the zone is this place's where one of its cells steps onto the neighbour's.
            let (mut connections, mut joined) = (Vec::new(), Vec::new());
            for (connection, (to, offset)) in whole.connections.iter().zip(&whole.joined) {
                let step = match connection.direction.as_str() {
                    "up" => NORTH,
                    "down" => SOUTH,
                    "left" => WEST,
                    _ => EAST,
                };
                let Some(other) = world.maps.iter().find(|m| m.id == *to) else { continue };
                let meets = (0..map.height() as i32).any(|y| (0..map.width() as i32).any(|x| {
                    let next = Cell(x, y).offset(step);
                    map.holds(Cell(x, y)) && other.holds(Cell(next.0 - offset.0, next.1 - offset.1))
                }));
                if meets {
                    connections.push(connection.clone());
                    joined.push((to.clone(), *offset));
                }
            }
            for (other, part) in places.iter().enumerate().filter(|(j, _)| *j != k).map(|(_, p)| p) {
                connections.push(crate::Connection { direction: direction_of(places[k].1, *part).into(), offset: 0, map: other.clone() });
                joined.push((other.clone(), Cell(0, 0)));
            }
            (map.connections, map.joined) = (connections, joined);
        }
        for map in &mut world.maps {
            let (mut connections, mut joined) = (Vec::new(), Vec::new());
            for (connection, (to, offset)) in map.connections.drain(..).zip(map.joined.drain(..)) {
                if to != zone {
                    connections.push(connection);
                    joined.push((to, offset));
                    continue;
                }
                for part in maps.iter().filter(|p| p.joined.iter().any(|(back, _)| *back == map.id)) {
                    connections.push(crate::Connection { map: part.id.clone(), ..connection.clone() });
                    joined.push((part.id.clone(), offset));
                }
            }
            (map.connections, map.joined) = (connections, joined);
        }
        for warp in world.maps.iter_mut().chain(&mut maps).flat_map(|m| m.warps.iter_mut()).filter(|w| w.map == zone) {
            warp.map = place_of(warp.to);
        }
        if let Some(cell) = heal.remove(&zone) {
            heal.insert(place_of(cell), cell);
        }
        world.maps.extend(maps);
        layers.extend(each);
        shared.insert(zone, places);
    }
    Ok(shared)
}

fn join_cut(world: &mut World, layers: &mut Vec<Layer>, heal: &mut HashMap<String, Cell>, sizes: &mut HashMap<String, (i32, i32)>,
    own: &mut HashMap<String, Vec<String>>, stacked: &mut std::collections::HashSet<String>,
    (truly, reaches): (&mut HashMap<String, Vec<(String, Cell)>>, &mut HashMap<String, Vec<String>>)) -> HashMap<String, Vec<(String, Cell)>> {
    let mut parts: HashMap<String, Vec<(String, Cell)>> = HashMap::new();
    layers.retain(|l| world.maps.iter().any(|m| m.id == l.zone));
    let mut i = 0;
    while i < layers.len() {
        while let Some(j) = (i + 1..layers.len()).find(|&j| layers[j].firered == layers[i].firered) {
            let other = layers.remove(j);
            let (one, two) = (layers[i].zone.clone(), other.zone.clone());
            let Some(at) = world.maps.iter().position(|m| m.id == two) else { continue };
            let second = world.maps.remove(at);
            let Some(first) = world.maps.iter_mut().find(|m| m.id == one) else { continue };
            // Where the zones walk into each other the second lies where the join says, and the two are one ground; else under the first.
            let joined = first.joined.iter().find(|(to, _)| *to == two).map(|&(_, at)| at).filter(|at| {
                let both = |p: Cell| first.holds(p) && second.holds(Cell(p.0 - at.0, p.1 - at.1));
                let shared = (0..first.height() as i32).any(|y| (0..first.width() as i32).any(|x| both(Cell(x, y))));
                if shared {
                    eprintln!("{two} is not laid where it joins {one}: both own a cell there");
                }
                !shared
            });
            let (at1, at2) = match joined {
                Some(at) => (Cell((-at.0).max(0), (-at.1).max(0)), Cell(at.0.max(0), at.1.max(0))),
                None => {
                    stacked.insert(layers[i].firered.clone());
                    // Kept before append drops them: where each really lies beside the other, and whom each one meets.
                    for (from, to, map) in [(&one, &two, &*first), (&two, &one, &second)] {
                        let others = map.joined.iter().filter(|(n, _)| n == to).cloned();
                        truly.entry(from.clone()).or_default().extend(others);
                        reaches.entry(from.clone()).or_default().extend(map.joined.iter().filter(|(n, _)| n != to).map(|(n, _)| n.clone()));
                    }
                    (Cell(0, 0), Cell(0, first.height() as i32 + APART))
                }
            };
            sizes.entry(one.clone()).or_insert((first.width() as i32, first.height() as i32));
            sizes.insert(two.clone(), (second.width() as i32, second.height() as i32));
            own.entry(one.clone()).or_insert_with(|| first.tiles.clone());
            own.insert(two.clone(), second.tiles.clone());
            append(first, second, at1, at2);
            for map in &mut world.maps {
                for (from, by) in [(&one, at1), (&two, at2)] {
                    for warp in map.warps.iter_mut().filter(|w| w.map == *from) {
                        moved(&mut warp.to, by);
                    }
                    for (_, offset) in map.joined.iter_mut().filter(|(to, _)| to == from) {
                        moved(offset, Cell(-by.0, -by.1));
                    }
                }
                map.warps.iter_mut().filter(|w| w.map == two).for_each(|w| w.map = one.clone());
                map.joined.iter_mut().filter(|(to, _)| *to == two).for_each(|(to, _)| *to = one.clone());
                for c in map.connections.iter_mut().filter(|c| c.map == two) {
                    c.map = one.clone();
                }
            }
            if let Some(cell) = heal.get_mut(&one) {
                moved(cell, at1);
            }
            if let Some(mut cell) = heal.get(&two).copied() {
                moved(&mut cell, at2);
                heal.entry(one.clone()).or_insert(cell);
            }
            let those = parts.entry(layers[i].firered.clone()).or_insert_with(|| vec![(one.clone(), Cell(0, 0))]);
            those.iter_mut().for_each(|(_, by)| moved(by, at1));
            those.push((two, at2));
            shift(&mut layers[i], at1);
            absorb(&mut layers[i], other, at2);
        }
        i += 1;
    }
    parts
}

/// `lay`, a row it cannot lay named and left out (D-1543): the row the fault names, else the first without which the rest is laid.
/// Where no row can be blamed the zones stand with no layer.
pub fn lay_what_holds(zones: World, mut layers: Vec<Layer>, present: &World, heal: &HashMap<String, Cell>, facing: &HashMap<String, Side>) -> (Result<World, String>, Vec<String>) {
    let mut left = Vec::new();
    while !layers.is_empty() {
        let error = match lay(zones.clone(), layers.clone(), present, heal, facing) {
            Ok(world) => return (Ok(world), left),
            Err(error) => error,
        };
        let named = |l: &Layer| error.split([' ', ':']).any(|w| w == l.zone || w == l.firered || w.strip_prefix(l.zone.as_str()).is_some_and(|rest| rest.starts_with('/')));
        let blamed = layers.iter().position(named).or_else(|| (0..layers.len()).find(|&i| {
            let mut rest = layers.clone();
            rest.remove(i);
            lay(zones.clone(), rest, present, heal, facing).is_ok()
        }));
        let Some(i) = blamed else {
            left.push(format!("no layer is laid: {error}"));
            break;
        };
        left.push(format!("zone {} left out of the layers: {error}", layers.remove(i).zone));
    }
    (Ok(zones), left)
}

/// A line for each place of FireRed's a laid world leaves out, and for each way of a laid place that led to one.
pub fn fallbacks(world: &World) -> Vec<String> {
    world.laid.as_deref().map_or_else(Vec::new, |l| l.left.clone())
}

/// FireRed's door (MB_WARP_DOOR).
fn door_in(place: &Map, at: Cell) -> bool {
    place.behavior(at) == crate::door_anim::MB_WARP_DOOR
}

/// FireRed meets a wild Pokemon on every cell of a cave's or a tower's floor, by the cell's own behaviour (MB_CAVE and its kin): a laid
/// place whose FireRed place does meets them on every walked cell that has none of its own and is no way out.
fn floors_meet(map: &mut Map, place: &Map) {
    let mut cells = place.behaviors.iter().zip(&place.encounter_types);
    let Some(floor) = cells.find(|(b, e)| matches!(**b, 0x08 | 0x0B | 0x0C) && **e == 1).map(|(b, _)| *b) else { return };
    let width = map.width();
    let meet = |map: &mut Map| {
        for i in 0..map.cells.len() {
            let at = Cell((i % width) as i32, (i / width) as i32);
            if !map.terrain_walkable(at) || map.encounter_types[i] != 0 || map.warps.iter().any(|w| w.at == at) {
                continue;
            }
            map.encounter_types[i] = 1;
            if map.behaviors[i] == 0 {
                map.behaviors[i] = floor;
            }
        }
    };
    meet(map);
    let mut forms = std::mem::take(&mut map.alt_layouts);
    for alt in &mut forms {
        let swap = |map: &mut Map, alt: &mut crate::AltLayout| {
            std::mem::swap(&mut map.tiles, &mut alt.tiles);
            std::mem::swap(&mut map.cells, &mut alt.cells);
            std::mem::swap(&mut map.behaviors, &mut alt.behaviors);
            std::mem::swap(&mut map.encounter_types, &mut alt.encounter_types);
        };
        swap(map, alt);
        meet(map);
        swap(map, alt);
    }
    map.alt_layouts = forms;
}

/// The Cycling Road's slope is every cell of FireRed's place (MB_CYCLING_ROAD_PULL_DOWN, and its grass), so of the zone's walked cells.
fn cycling_slope(map: &mut Map, place: &Map) {
    if !place.behaviors.contains(&crate::MB_CYCLING_ROAD_PULL_DOWN) {
        return;
    }
    let width = map.width();
    for i in 0..map.cells.len() {
        let at = Cell((i % width) as i32, (i / width) as i32);
        if !map.terrain_walkable(at) || map.warps.iter().any(|w| w.at == at) {
            continue;
        }
        match map.behaviors[i] {
            0 => map.behaviors[i] = crate::MB_CYCLING_ROAD_PULL_DOWN,
            0x02 => map.behaviors[i] = crate::MB_CYCLING_ROAD_PULL_DOWN_GRASS,
            _ => {}
        }
    }
}

/// Where FLY and TELEPORT set one down on the laid place `town`: where the way out of its Center does, else FireRed's own cell laid.
fn fly_spot(world: &World, laid: &Laid, center: Option<&str>, town: &str, at: Cell) -> Option<Cell> {
    let map = world.maps.iter().find(|m| m.id == town)?;
    let center = center.and_then(|c| world.maps.iter().find(|m| m.id == c));
    let out = center.and_then(|c| c.warps.iter().find(|w| w.map == town)).map(|w| w.to);
    let cell = out.unwrap_or_else(|| laid.cell(map, at));
    map.in_bounds(cell).then_some(cell)
}

/// The world of zones (`zones`) with `layers` on it, taking FireRed's places from `present`.
pub fn lay(zones: World, layers: Vec<Layer>, present: &World, heal: &HashMap<String, Cell>, facing: &HashMap<String, Side>) -> Result<World, String> {
    let (mut world, mut layers, mut heal) = (zones, layers, heal.clone());
    // Zones with no start to walk on as they are made: theirs is chosen after their layer has opened its cells.
    let shut_as_made: HashSet<String> = world.maps.iter().filter(|m| !m.terrain_walkable(m.spawn)).map(|m| m.id.clone()).collect();
    let shared = split_shared(&mut world, &mut layers, &mut heal)?;
    let mut sizes = HashMap::new();
    let (mut own, mut stacked) = (HashMap::new(), std::collections::HashSet::new());
    let (mut truly, mut reaches) = (HashMap::new(), HashMap::new());
    let parts = join_cut(&mut world, &mut layers, &mut heal, &mut sizes, &mut own, &mut stacked, (&mut truly, &mut reaches));
    let fr = layers.iter().filter_map(|l| present.maps.iter().find(|m| m.id == l.firered)).map(|m| (m.id.clone(), (m.width(), m.height()))).collect();
    let mut laid = Laid { layers, parts, sizes, own, stacked, shared, fr, truly, reaches, ..Default::default() };
    for map in &mut world.maps {
        let zone = map.id.clone();
        for warp in &mut map.warps {
            warp.map = laid.place_of(&warp.map).to_owned();
        }
        for connection in &mut map.connections {
            connection.map = laid.place_of(&connection.map).to_owned();
        }
        for (to, _) in &mut map.joined {
            *to = laid.place_of(to).to_owned();
        }
        let Some(layer) = laid.layers.iter().find(|l| l.zone == zone) else { continue };
        let own = OWN_PLACES.iter().find(|p| p.0 == layer.firered).map(|p| p.1);
        let like = own.unwrap_or(layer.firered.as_str());
        let template = present.maps.iter().find(|m| m.id == like).ok_or_else(|| format!("Layer {zone}: the game has no place {like}"))?;
        let mut place = template.clone();
        if own.is_some() {
            (place.id, place.npcs, place.signs) = (layer.firered.clone(), Vec::new(), Vec::new());
        }
        let place = &place;
        // The layer's own cells: people by their local id, the rest by the cell their id names.
        let mut known: Vec<(Cell, Cell)> = place.npcs.iter().filter_map(|n| layer.cells.get(&format!("npc:{}", n.local_id)).map(|to| (n.at, *to))).collect();
        let mut ids: Vec<(&String, &Cell)> = layer.cells.iter().collect();
        ids.sort_by_key(|(id, _)| id.as_str());
        known.extend(ids.into_iter().filter_map(|(id, to)| cell_of(id).map(|from| (from, *to))));
        known.extend(layer.named.iter().map(|n| (Cell(n[0], n[1]), Cell(n[2], n[3]))));
        let mut new = place.clone();
        new.laid_sky = Some(place.open_sky());      // (asked while the border and the tilesets that say it are still here)
        new.npcs = place.npcs.iter().filter_map(|n| {
            let at = born_at_a_door(layer, n.at).or_else(|| layer.cells.get(&format!("npc:{}", n.local_id)).copied()).or_else(|| plan_cell(&known, n.at))?;
            map.in_bounds(at).then(|| crate::Npc { at, ..n.clone() })
        }).collect();
        new.signs = place.signs.iter().filter_map(|s| {
            let at = layer.cells.get(&event("sign", s.at)).copied().or_else(|| plan_cell(&known, s.at))?;
            map.in_bounds(at).then(|| crate::Sign { at, ..s.clone() })
        }).collect();
        let shut_start = !map.terrain_walkable(map.spawn);
        // The grid, the ways and the heights are the zone's; nothing of FireRed's cells stays.
        (new.spawn, new.tiles, new.cells, new.behaviors, new.encounter_types) =
            (map.spawn, std::mem::take(&mut map.tiles), std::mem::take(&mut map.cells), std::mem::take(&mut map.behaviors), std::mem::take(&mut map.encounter_types));
        (new.warps, new.door_faces, new.connections, new.joined, new.heights) =
            (std::mem::take(&mut map.warps), std::mem::take(&mut map.door_faces), std::mem::take(&mut map.connections), std::mem::take(&mut map.joined), std::mem::take(&mut map.heights));
        new.arenas = std::mem::take(&mut map.arenas);
        // (and Let's Go's own cameras of its parts: their boxes are of the zone's cells)
        new.cameras = std::mem::take(&mut map.cameras);
        (new.terrains, new.border, new.tilesets, new.props, new.dynamic_warps) = Default::default();
        // The zone's forms are the place's other layouts, under FireRed's numbers (a script sets one by number or by name).
        new.alt_layouts = std::mem::take(&mut map.alt_layouts);
        for alt in &mut new.alt_layouts {
            alt.id = place.alt_layouts.iter().find(|a| a.name == alt.name).map_or(0, |a| a.id);
        }
        (new.tree_metatiles, new.shipped, new.on_layout, new.first_layout) = Default::default();
        (new.bush_metatiles, new.fence_metatiles, new.stone_metatiles) = Default::default();
        if !layer.currents.is_empty() {
            for a in place.alt_layouts.iter().filter(|a| a.name == STOPPED) {
                if !new.alt_layouts.iter().any(|made| made.name == a.name) {
                    new.alt_layouts.push(crate::AltLayout { name: a.name.clone(), id: a.id, tiles: new.tiles.clone(), cells: new.cells.clone(),
                        behaviors: new.behaviors.clone(), terrains: new.terrains.clone(), encounter_types: new.encounter_types.clone() });
                }
            }
        }
        stand_things(&mut new, layer)?;
        stand_things_on_forms(&mut new, layer)?;
        shut_gates(&mut new, layer, place);
        crate::teleporter_scene::lay_machines(&mut new, &layer.named, place);
        // Where a place is entered with no cell named stands on nothing that is shut (a gate, a rock FireRed needs there): the walked cell
        // nearest it (a world is refused for a blocked one, the whole floor with it).
        if shut_start {
            if let Some(line) = crate::world_zone::started(&mut new) {
                eprintln!("{line}");
            }
        } else if !new.terrain_walkable(new.spawn) {
            let (at, width) = (new.spawn, new.width() as i32);
            let open = (0..new.cells.len() as i32).map(|i| Cell(i % width, i / width)).filter(|c| new.terrain_walkable(*c));
            if let Some(near) = open.min_by_key(|c| (c.0 - at.0).abs() + (c.1 - at.1).abs()) {
                new.spawn = near;
            }
        }
        // A lift's doors lead where the ride says (`Map::dynamic_warps`, no warp of the zone's): they stay, on their cells of the zone,
        // with FireRed's own behaviour (the mat one walks out over).
        for at in &place.dynamic_warps {
            let to = plan_cell(&known, *at).unwrap_or(*at);
            if new.in_bounds(to) {
                let i = to.1 as usize * new.width() + to.0 as usize;
                new.behaviors[i] = place.behavior(*at);
                new.dynamic_warps.push(to);
            }
        }
        counters(&mut new);
        // The made room's own counters dress who stands behind them (actors.rs `counter_dress`): its people are drawn from the moment the
        // place is laid, ahead of any script's sync.
        let dressed: Vec<String> = new.npcs.iter().map(|n| crate::actors::counter_dress(&new, n.at, n.graphics.clone())).collect();
        new.npcs.iter_mut().zip(dressed).for_each(|(n, graphics)| n.graphics = graphics);
        floors_meet(&mut new, place);
        cycling_slope(&mut new, place);
        new.warp_doors = new.warps.iter().filter(|w| place.warps.iter().any(|f| f.map == w.map && door_in(place, f.at))).map(|w| w.at).collect();
        let turned = place.npcs.iter().map(|n| n.local_id).chain(layer.faces.keys().filter_map(|k| k.strip_prefix("npc:")?.parse().ok())).filter_map(|id| {
            let event = format!("npc:{id}");
            let forced = layer.faces.get(&event).map(|s| (*s, true));
            forced.or_else(|| layer.spots.get(&event).and_then(|s| facing.get(s)).map(|s| (*s, false))).map(|t| (id, t))
        }).collect();
        laid.turned.insert(new.id.clone(), turned);
        laid.known.insert(new.id.clone(), known);
        *map = new;
    }
    // D-1666: a place of FireRed's that no zone holds (the Centers' upper floors) is not in the game, and no way leads to it.
    let out: Vec<String> = present.maps.iter().filter(|m| !world.maps.iter().any(|w| w.id == m.id)).map(|m| m.id.clone()).collect();
    laid.left = out.iter().map(|id| format!("{id}: no zone of the made world holds it, it is left out")).collect();
    for layer in &laid.layers {
        let Some(place) = present.maps.iter().find(|m| m.id == layer.firered) else { continue };
        for warp in place.warps.iter().filter(|w| out.contains(&w.map)) {
            laid.left.push(format!("{}: its way to {} at {:?} is left out", layer.firered, warp.map, warp.at));
        }
    }
    // The ways the maker stands a door for: FireRed's own warp, to its cell on the zone it leads to.
    let mut made = Vec::new();
    for layer in &laid.layers {
        let Some(place) = present.maps.iter().find(|m| m.id == layer.firered) else { continue };
        for door in &layer.doors_made {
            let warp = cell_of(&door.event).and_then(|at| place.warps.iter().find(|w| w.at == at)).ok_or_else(|| format!("Layer {}: no warp {}", layer.zone, door.event))?;
            let Some(to) = world.maps.iter().find(|m| m.id == warp.map) else { continue };
            made.push((layer.firered.clone(), door.cell, warp.map.clone(), laid.cell(to, warp.to), door_in(place, warp.at)));
        }
    }
    for (place, at, to, cell, is_door) in made {
        let Some(map) = world.maps.iter_mut().find(|m| m.id == place) else { continue };
        let width = map.width();
        if !map.terrain_walkable(at) {
            return Err(format!("{place}: a made door on a cell that is not walked, {at:?}"));
        }
        map.behaviors[at.1 as usize * width + at.0 as usize] = 0x64; // MB_NORTH_ARROW_WARP: the door is in the wall north of the cell
        yield_cell(map, at, &to);
        map.warps.push(crate::Warp { at, map: to, to: cell, source_index: map.warps.len(), to_indoor: None });
        map.door_faces.push(crate::SOUTH);
        if is_door {
            map.warp_doors.push(at);
        }
    }
    through_own_places(&mut world, &laid, present)?;
    // Where one wakes after a heal: the laid zone's heal spot. A heal place that is not laid has none.
    world.respawns = present.respawns.iter().map(|r| {
        let mut r = r.clone();
        if let Some(town) = r.fly_map.clone() {
            match fly_spot(&world, &laid, r.map.as_deref(), &town, Cell(r.fly_x, r.fly_y)) {
                Some(cell) => (r.fly_x, r.fly_y) = (cell.0, cell.1),
                None => (r.fly_map, r.fly_x, r.fly_y) = (None, 0, 0),
            }
        }
        let zone = r.map.as_deref().and_then(|m| laid.zone_of(m));
        match zone.and_then(|z| heal.get(z)) {
            Some(cell) => (r.x, r.y) = (cell.0, cell.1),
            None => r.map = None,
        }
        r
    }).collect();
    let indoor: HashMap<String, bool> = world.maps.iter().map(|m| (m.id.clone(), m.indoor)).collect();
    for warp in world.maps.iter_mut().flat_map(|m| m.warps.iter_mut()) {
        warp.to_indoor = indoor.get(&warp.map).copied();
    }
    // The TOWN MAP and FLY are FireRed's own, by place id.
    world.town_map = present.town_map.clone();
    world.laid = Some(Arc::new(laid));
    // (a zone shut all over that no layer laid still has to start somewhere, or the check refuses the whole world)
    world.maps.iter_mut().filter(|m| shut_as_made.contains(&m.id)).filter_map(crate::world_zone::started).for_each(|line| eprintln!("{line}"));
    world.validate()?;
    Ok(world)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A place cut in two zones keeps each half's arenas on its own cells.
    #[test]
    fn two_zones_laid_as_one_keep_their_arenas() {
        let half = |name: &str| {
            let mut map = Map::empty("half", vec![".".into()], Cell(0, 0));
            map.heights = vec![0.];
            map.arenas = crate::Arenas { names: vec![String::new(), name.into()], cells: vec![1], water: None, other: None };
            map
        };
        let mut whole = half("btl_N_grass");
        append(&mut whole, half("btl_N_cave"), Cell(0, 0), Cell(0, 3));
        assert_eq!((whole.arenas.at(0, false), whole.arenas.at(3, false), whole.arenas.at(1, false)), (Some("btl_N_grass"), Some("btl_N_cave"), None));
    }
    use crate::world_zone::{Door, Join, PlaceSource, Zone, ZonePlaces};
    use serde_json::json;

    /// A scene's start on a shut cell is never taken past the line it walks into: the story's walk comes from behind.
    #[test]
    fn a_scene_s_shut_start_is_the_walked_cell_short_of_its_line() {
        let world = World::load(&crate::game_data("world.json")).unwrap();
        let mut map = world.map("pallet").clone();
        map.cells.iter_mut().for_each(|c| *c = 0);
        let (found, line, north) = (Cell(10, 12), Cell(10, 11), Cell(0, -1));
        assert_eq!(walked_before(&map, found, line, north), Some(found), "walked: as it is");
        let width = map.width();
        map.cells[12 * width + 10] = 1 << 10;
        assert_eq!(walked_before(&map, found, line, north), Some(Cell(10, 13)), "behind, not the line nor past it");
        map.cells[13 * width + 10] = 1 << 10;
        assert_eq!(walked_before(&map, found, line, north), Some(Cell(9, 12)), "beside, still short of the line");
        // Walking south, behind is north.
        assert_eq!(walked_before(&map, found, Cell(10, 13), Cell(0, 1)), Some(Cell(10, 11)));
    }

    fn zone(id: &str, rows: &[&str]) -> Zone {
        Zone { zone: id.into(), kind: "room".into(), cells: rows.iter().map(|r| r.to_string()).collect(), heights: rows.iter().map(|r| vec![0; r.len()]).collect(), ..Default::default() }
    }

    fn place(id: &str, npcs: serde_json::Value, signs: serde_json::Value) -> serde_json::Value {
        json!({"id": id, "name": id.to_uppercase(), "spawn": [0, 0], "tiles": [".........."], "cells": [0,0,0,0,0,0,0,0,0,0], "behaviors": [0,0,0,0,0,0,0,0,0,0],
            "encounter_types": [0,0,0,0,0,0,0,0,0,0], "indoor": true, "allow_running": false, "music": 7, "props": [], "npcs": npcs, "signs": signs,
            "warps": [{"at": [9, 0], "map": "elsewhere", "to": [0, 0], "source_index": 0}], "connections": [], "source": format!("MAP_{id}"),
            "bush_metatiles": [], "fence_metatiles": [], "stone_metatiles": []})
    }

    fn npc(id: u16, x: i32, y: i32) -> serde_json::Value {
        json!({"local_id": id, "at": [x, y], "name": "", "lines": [], "script": format!("Script{id}"), "elevation": 3, "movement": "", "graphics": "OBJ_EVENT_GFX_BOY"})
    }

    /// A made-up town and its house: the town's zone `mt` is FireRed's "town", the house's `mh` its "house"; `mr` has no layer.
    fn made() -> (World, Vec<Layer>, World) {
        let mut town = zone("mt", &["....#", ".....", ".....", "....."]);
        let mut house = zone("mh", &["....", "....", "...."]);
        let road = zone("mr", &[".."]);
        town.doors = vec![Door { cells: vec![Cell(2, 0)], dir: None, to: "mh".into(), arrive: Cell(1, 2), face: Side::North }];
        house.doors = vec![Door { cells: vec![Cell(1, 2)], dir: Some(Side::South), to: "mt".into(), arrive: Cell(2, 1), face: Side::South }];
        let zones = ZonePlaces(vec![town, house, road]).world(&|_, _| true).unwrap();
        let layers: Vec<Layer> = serde_json::from_value(json!([
            {"zone": "mt", "firered": "town", "cells": {"npc:1": [4, 2], "sign:5,0": [0, 3]}, "named": [[8, 0, 3, 3]]},
            {"zone": "mh", "firered": "house", "cells": {"warp:9,0": [1, 2]}}
        ])).unwrap();
        let present: World = serde_json::from_value(json!({
            "maps": [place("town", json!([npc(1, 2, 0), npc(2, 3, 0)]), json!([{"at": [5, 0], "lines": ["A"], "script": "Sign"}])), place("house", json!([]), json!([]))],
            "respawns": [{"map": "house", "x": 3, "y": 0}, {"map": "town", "x": 1, "y": 0}, {"map": "far", "x": 1, "y": 1}]
        })).unwrap();
        (zones, layers, present)
    }

    /// Let's Go's own camera boxes (a zone's `cameras`) go with its grid into the place that is played.
    #[test]
    fn a_laid_place_keeps_its_zone_s_cameras() {
        let (_, layers, present) = made();
        let mut town = zone("mt", &["....#", ".....", ".....", "....."]);
        let held = crate::riding::PlaceCamera { area: [1., 1., 3., 3.], eye: [0., 3., 4.], look: [1., 0.], fov: 35., north: None };
        town.cameras = vec![held];
        let zones = ZonePlaces(vec![town, zone("mh", &["....", "....", "...."])]).world(&|_, _| true).unwrap();
        let world = lay(zones, layers, &present, &HashMap::new(), &HashMap::new()).unwrap();
        assert_eq!(world.map("town").cameras, vec![held]);
    }

    /// A place cut in two zones: each half's boxes move with its cells.
    #[test]
    fn two_zones_laid_as_one_move_their_cameras_with_their_cells() {
        let half = |x: f32| {
            let mut map = Map::empty("half", vec![".".into()], Cell(0, 0));
            map.heights = vec![0.];
            map.cameras = vec![crate::riding::PlaceCamera { area: [x, 0., x + 1., 1.], eye: [0., 3., 4.], look: [1., 0.], fov: 35., north: None }];
            map
        };
        let mut whole = half(0.);
        append(&mut whole, half(5.), Cell(2, 0), Cell(0, 3));
        assert_eq!(whole.cameras.iter().map(|c| c.area).collect::<Vec<_>>(), [[2., 0., 3., 1.], [5., 3., 6., 4.]]);
    }

    #[test]
    fn the_switch_scripts_write_no_cell_on_a_laid_floor() {
        let (zones, _, mut present) = made();
        let floor = "pokemon_mansion_2f";
        // The statue's sign is on the cell the script turns its eyes on.
        let layers: Vec<Layer> = serde_json::from_value(json!([
            {"zone": "mt", "firered": floor, "cells": {"sign:2,15": [0, 3]}, "named": [[8, 0, 3, 3]]}
        ])).unwrap();
        present.maps = serde_json::from_value(json!([place(floor, json!([]), json!([]))])).unwrap();
        present.respawns.clear();
        let world = lay(zones, layers, &present, &HashMap::new(), &HashMap::new()).unwrap();
        let data = crate::field::Data::source();
        let mut state = crate::core::State::new(&crate::core::Data::source(), 42, 1234);
        for _ in 0..2 {
            let cells = crate::field::tests::press_statue(&data, &mut state, "PokemonMansion_2F_EventScript_Statue", None);
            assert!(cells.len() > 8, "FireRed's script ran: {cells:?}");
            assert_eq!(cells.iter().filter(|&&c| world.script_cell(floor, c).is_some()).collect::<Vec<_>>(), Vec::<&Cell>::new(), "no cell of the switch");
        }
        assert_eq!(world.script_cell(floor, Cell(8, 0)), Some(Cell(3, 3)), "a cell the layer names is still set");
    }

    fn laid_world() -> World {
        let (zones, layers, present) = made();
        lay(zones, layers, &present, &HashMap::from([("mh".to_owned(), Cell(3, 1))]), &HashMap::new()).unwrap()
    }

    /// D-1666 (the Centers' upper floors): a place no zone holds is not in the game, no way leads to it, and the log names both.
    #[test]
    fn a_place_no_zone_holds_is_left_out_and_its_ways_are_named() {
        let (zones, layers, mut present) = made();
        present.maps[0].warps[0] = crate::Warp { at: Cell(8, 0), map: "house".into(), to: Cell(1, 0), source_index: 0, to_indoor: None };
        let town = layers.into_iter().filter(|l| l.firered == "town").collect();
        let world = lay(zones, town, &present, &HashMap::new(), &HashMap::new()).unwrap();
        assert!(world.maps.iter().all(|m| m.id != "house"), "no old map stands");
        assert!(world.maps.iter().all(|m| m.warps.iter().all(|w| w.map != "house")), "no way leads to it");
        assert_eq!(fallbacks(&world), ["house: no zone of the made world holds it, it is left out", "town: its way to house at Cell(8, 0) is left out"]);
    }

    /// BUG (Silph Co. 10F, 12-25): one press up from before the lift took the player down the stairs to 11F: the zone's two-cell stair
    /// door held the lift door's cell, and the first warp of a cell is taken.
    #[test]
    fn a_made_door_takes_its_cell_from_the_zone_s_wider_door() {
        let mut town = zone("mt", &["....#", ".....", ".....", "....."]);
        town.doors = vec![Door { cells: vec![Cell(2, 0), Cell(3, 0)], dir: None, to: "mh".into(), arrive: Cell(1, 2), face: Side::North }];
        let zones = ZonePlaces(vec![town, zone("mh", &["....", "....", "...."]), zone("mr", &[".."])]).world(&|_, _| true).unwrap();
        let (_, _, mut present) = made();
        present.maps[0].warps = vec![crate::Warp { at: Cell(7, 7), map: "mr".into(), to: Cell(0, 0), source_index: 0, to_indoor: None }];
        let layers: Vec<Layer> = serde_json::from_value(json!([
            {"zone": "mt", "firered": "town", "doors_made": [{"cell": [3, 0], "event": "warp:7,7"}]},
            {"zone": "mh", "firered": "house"}
        ])).unwrap();
        let world = lay(zones, layers, &present, &HashMap::new(), &HashMap::new()).unwrap();
        let town = world.map("town");
        let at = |c: Cell| town.warps.iter().filter(|w| w.at == c).map(|w| w.map.as_str()).collect::<Vec<_>>();
        assert_eq!((at(Cell(2, 0)), at(Cell(3, 0))), (vec!["house"], vec!["mr"]), "one warp a cell, the made door's on its own");
        assert_eq!(town.door_faces.len(), town.warps.len());
    }

    /// BUG (Silph Co. 8F, 12-25): the lift put the player out where the nearest anchor moved FireRed's door cell, a stair door's cell,
    /// while the made lift door stood elsewhere on the floor.
    #[test]
    fn a_ride_to_a_made_door_s_warp_ends_on_that_door() {
        let mut town = zone("mt", &["....#", ".....", ".....", "....."]);
        town.doors = vec![Door { cells: vec![Cell(2, 0)], dir: None, to: "mh".into(), arrive: Cell(1, 2), face: Side::North }];
        let zones = ZonePlaces(vec![town, zone("mh", &["....", "....", "...."]), zone("mr", &[".."])]).world(&|_, _| true).unwrap();
        let (_, _, mut present) = made();
        present.maps[0].warps = vec![crate::Warp { at: Cell(7, 7), map: "mr".into(), to: Cell(0, 0), source_index: 0, to_indoor: None }];
        let layers: Vec<Layer> = serde_json::from_value(json!([
            {"zone": "mt", "firered": "town", "doors_made": [{"cell": [3, 2], "event": "warp:7,7"}]},
            {"zone": "mh", "firered": "house"}
        ])).unwrap();
        let world = lay(zones, layers, &present, &HashMap::new(), &HashMap::new()).unwrap();
        assert_eq!(world.zone_cell("town", Cell(7, 7)), Cell(3, 2));
    }

    /// Navel Rock's summit, made: FireRed says it lies under the open sky by its border block and its tileset, and laying takes both away
    /// with FireRed's cells. The place as it is played keeps the answer.
    #[test]
    fn a_made_place_is_under_the_open_sky_where_firered_s_is() {
        for (border, open) in [([0x2B7u16; 4], true), ([0x30E; 4], false)] {
            let (mut zones, layers, mut present) = made();
            zones.maps[0].map_type = "MAP_TYPE_UNDERGROUND".into();
            let town = &mut present.maps[0];
            town.map_type = "MAP_TYPE_UNDERGROUND".into();
            town.tilesets = vec!["primary/general".into(), "secondary/navel_rock".into()];
            town.border = border.to_vec();
            assert_eq!(town.open_sky(), open, "FireRed's own map");
            let world = lay(zones, layers, &present, &HashMap::new(), &HashMap::new()).unwrap();
            assert!(world.map("town").border.is_empty() && !world.map("town").heights.is_empty(), "the made place");
            assert_eq!(world.map("town").open_sky(), open);
        }
    }

    #[test]
    fn a_laid_zone_is_firered_s_place_on_the_zone_s_ground() {
        let world = laid_world();
        let ids: Vec<&str> = world.maps.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, ["town", "house", "mr"], "the laid zones take FireRed's ids, the rest keep their own");
        let town = world.map("town");
        assert_eq!((town.name.as_str(), town.music, town.source.as_str(), town.allow_running), ("TOWN", 7, "MAP_town", false), "FireRed's place");
        assert_eq!((town.width(), town.height(), town.heights.len()), (5, 4, 20), "the zone's ground");
        let warps: Vec<(Cell, &str, Cell)> = town.warps.iter().map(|w| (w.at, w.map.as_str(), w.to)).collect();
        assert_eq!(warps, [(Cell(2, 0), "house", Cell(1, 2))], "the zone's doors are the warps, FireRed's are gone");
        assert_eq!(world.map("house").warps[0].map, "town");
    }

    /// The template town's one way leads to the house, on a cell of behaviour `b`; the zone's door cell is stepped into from below.
    fn sounds_out(b: u16) -> (World, Vec<&'static str>) {
        let (zones, layers, mut present) = made();
        present.maps[0].warps[0].map = "house".into();
        present.maps[0].behaviors[9] = b;
        let world = lay(zones, layers, &present, &HashMap::new(), &HashMap::new()).unwrap();
        let mut game = crate::Game::new(&world, "town");
        (game.position, game.previous) = (Cell(2, 1), ("town".into(), Cell(2, 1)));
        let mut heard = Vec::new();
        for i in 0..200 {
            game.tick(&world, crate::Input { direction: (i < 12).then_some(crate::NORTH), run: false, interact: false });
            heard.extend(game.step_sounds.drain(..));
        }
        assert_eq!(game.map, "house", "the way was taken");
        (world, heard)
    }

    #[test]
    fn a_way_that_is_firered_s_door_sounds_as_one() {
        let (world, heard) = sounds_out(0x69);
        assert_eq!(world.map("town").warp_doors, [Cell(2, 0)]);
        assert!(heard.contains(&"door") && !heard.contains(&"exit"), "{heard:?}");
        assert!(world.map("house").warp_doors.is_empty(), "the way back out is a mat");
        let (world, heard) = sounds_out(0x60);
        assert!(world.map("town").warp_doors.is_empty());
        assert!(heard.contains(&"exit") && !heard.contains(&"door"), "{heard:?}");
    }

    #[test]
    fn a_cave_s_floor_meets_wild_pokemon_on_the_zone_s() {
        let cave = |b: u16| {
            let (mut zones, layers, mut present) = made();
            let house = zones.maps.iter_mut().find(|m| m.id == "mh").unwrap();
            // One cell of water, one blocked.
            (house.cells[4], house.behaviors[4], house.encounter_types[4]) = (1 << 12, 0x12, 2);
            house.cells[5] |= BLOCKED;
            (present.maps[1].behaviors[3], present.maps[1].encounter_types[3]) = (b, 1);
            lay(zones, layers, &present, &HashMap::new(), &HashMap::new()).unwrap()
        };
        let world = cave(0x08);
        let house = world.map("house");
        let at = |x, y| (house.encounter_type(Cell(x, y)), house.behavior(Cell(x, y)));
        assert_eq!(at(0, 0), (1, 0x08), "a walked cell");
        assert_eq!((at(0, 1), at(1, 1).0), ((2, 0x12), 0), "water keeps its own, a blocked cell has none");
        assert_eq!(at(1, 2).0, 0, "no wild on a way out");
        let world = cave(0x02);
        assert_eq!(world.map("house").encounter_type(Cell(0, 0)), 0, "tall grass is the zone's own to say");
    }

    /// FORM.md's `land`: what the maker stands up out of the sea is walked, and grass on it is met on foot.
    #[test]
    fn a_layer_s_land_in_the_sea_is_walked_ground() {
        let (mut zones, mut layers, present) = made();
        let house = zones.maps.iter_mut().find(|m| m.id == "mh").unwrap();
        for i in [0, 4] {
            (house.cells[i], house.behaviors[i], house.encounter_types[i]) = (1 << 12, 0x15, 2);
        }
        layers[1].land = vec![Cell(0, 0), Cell(0, 1)];
        layers[1].grass = vec![Cell(0, 0)];
        let world = lay(zones, layers, &present, &HashMap::new(), &HashMap::new()).unwrap();
        let house = world.map("house");
        let at = |c: Cell| (house.elevation(c), house.behavior(c), house.encounter_type(c));
        assert_eq!((at(Cell(0, 0)), at(Cell(0, 1))), ((3, 0x02, 1), (3, 0, 0)));
    }

    /// FORM.md's `currents`: each cell answers as FireRed's cell of that behaviour, and the other form (the currents stopped) has none.
    #[test]
    fn a_layer_s_currents_carry_a_surfer_in_the_first_form_only() {
        let mut floor = zone("mt", &["~~~~~#", "......"]);
        floor.forms.insert("doubles".into(), crate::world_zone::Form { cells: vec!["~~~~~#".into(), "......".into()] });
        let zones = ZonePlaces(vec![floor]).world(&|_, _| true).unwrap();
        let layers: Vec<Layer> = serde_json::from_value(json!([{"zone": "mt", "firered": "tower",
            "currents": [[0, 0, "north"], [1, 0, "south"], [2, 0, "east"], [3, 0, "west"], [4, 0, "waterfall"], [5, 0, "south"]]}])).unwrap();
        let mut tower = place("tower", json!([]), json!([]));
        tower["warps"] = json!([]);
        tower["alt_layouts"] = json!([{"name": "doubles", "id": 366, "tiles": [], "cells": [], "behaviors": [], "encounter_types": []}]);
        let present: World = serde_json::from_value(json!({"maps": [tower], "respawns": []})).unwrap();
        let world = lay(zones, layers, &present, &HashMap::new(), &HashMap::new()).unwrap();
        let mut map = world.map("tower").clone();
        let pushed = |m: &Map| (0..6).map(|x| (m.behavior(Cell(x, 0)), m.elevation(Cell(x, 0)), m.terrain_walkable(Cell(x, 0)))).collect::<Vec<_>>();
        let water = |b: u16| (b, 1, true);
        assert_eq!(pushed(&map), [water(0x52), water(0x53), water(0x50), water(0x51), water(crate::MB_WATERFALL), water(0x53)]);
        assert_eq!(map.encounter_type(Cell(5, 0)), 2, "the water's own Pokemon, also where the zone had it shut");
        map.set_layout_named(Some("doubles"));
        assert!(pushed(&map).iter().all(|c| crate::surf::current_direction(c.0).is_none()), "{:?}", pushed(&map));
    }

    /// Seafoam's boulders: the script sets the stopped layout, which keeps only FireRed's own remaining currents; with no form of the
    /// zone's own the game makes it.
    #[test]
    fn the_stopped_current_s_layout_is_made_where_the_zone_has_none() {
        let floor = zone("mt", &["~~", ".."]);
        let zones = ZonePlaces(vec![floor]).world(&|_, _| true).unwrap();
        let layers: Vec<Layer> = serde_json::from_value(json!([{"zone": "mt", "firered": "tower",
            "currents": [[0, 0, "north"], [1, 0, "north"]], "currents_stopped": [[1, 0, "north"]]}])).unwrap();
        let mut tower = place("tower", json!([]), json!([]));
        tower["warps"] = json!([]);
        tower["alt_layouts"] = json!([{"name": "current_stopped", "id": 279, "tiles": [], "cells": [], "behaviors": [], "encounter_types": []}]);
        let present: World = serde_json::from_value(json!({"maps": [tower], "respawns": []})).unwrap();
        let world = lay(zones, layers, &present, &HashMap::new(), &HashMap::new()).unwrap();
        let mut map = world.map("tower").clone();
        let pushed = |m: &Map| [0, 1].map(|x| crate::surf::current_direction(m.behavior(Cell(x, 0))).is_some());
        assert_eq!(pushed(&map), [true, true]);
        assert!(map.set_layout(279), "the script's layout is there");
        assert_eq!(pushed(&map), [false, true]);
        assert_eq!((map.elevation(Cell(0, 0)), map.encounter_type(Cell(0, 0))), (1, 2), "still water");
    }

    /// Seafoam's channel as the layers lay it (D-1727 step 6): a surfer set on the head cell is on the end cell when the carrying is
    /// over; with the current stopped he stays; a script's named cell stays on water.
    #[test]
    fn a_surfer_on_a_laid_channel_is_carried_to_its_end() {
        let floor = zone("mt", &["#~#", "#~#", "#~#", "#~#", "#.#"]);
        let zones = ZonePlaces(vec![floor]).world(&|_, _| true).unwrap();
        let layers: Vec<Layer> = serde_json::from_value(json!([{"zone": "mt", "firered": "tower", "named": [[8, 0, 1, 3]],
            "currents": [[1, 0, "south"], [1, 1, "south"], [1, 2, "south"]]}])).unwrap();
        let mut tower = place("tower", json!([]), json!([]));
        tower["warps"] = json!([]);
        tower["alt_layouts"] = json!([{"name": "current_stopped", "id": 279, "tiles": [], "cells": [], "behaviors": [], "encounter_types": []}]);
        let present: World = serde_json::from_value(json!({"maps": [tower], "respawns": []})).unwrap();
        let mut world = lay(zones, layers, &present, &HashMap::new(), &HashMap::new()).unwrap();
        let rides = |world: &World| {
            let mut g = crate::Game::new(world, "tower");
            (g.position, g.elevation) = (Cell(1, 0), world.map("tower").elevation(Cell(1, 0)));
            g.surf = Some(crate::surf::Surfer { species: 131, slot: 0, pid: 1 });
            for _ in 0..80 {
                g.tick(world, crate::Input::default());
            }
            g.position
        };
        assert_eq!(rides(&world), Cell(1, 3));
        let named = world.script_cell("tower", Cell(8, 0)).unwrap();
        assert!(world.map("tower").water(named), "{named:?}");
        world.maps.iter_mut().find(|m| m.id == "tower").unwrap().set_layout(279);
        assert_eq!(rides(&world), Cell(1, 0), "the current is stopped");
    }

    /// A script's cell that the layer does not name is not set: its place is not known.
    #[test]
    fn a_script_s_cell_with_no_name_is_nowhere() {
        let (zones, layers, present) = made();
        let mut layers = layers;
        layers[0].named = vec![[8, 0, 3, 3]];
        let world = lay(zones, layers, &present, &HashMap::new(), &HashMap::new()).unwrap();
        assert_eq!(world.script_cell("town", Cell(8, 0)), Some(Cell(3, 3)));
        assert_eq!(world.script_cell("town", Cell(9, 0)), None);
        assert_eq!(world.script_cell("elsewhere", Cell(9, 0)), Some(Cell(9, 0)), "a place that is not laid keeps FireRed's own");
    }

    #[test]
    fn a_layer_s_tall_grass_is_met_as_the_zone_s_own() {
        let (zones, mut layers, present) = made();
        layers[1].grass = vec![Cell(0, 0)];
        let world = lay(zones, layers, &present, &HashMap::new(), &HashMap::new()).unwrap();
        let house = world.map("house");
        let at = |c: Cell| (house.behavior(c), house.encounter_type(c));
        assert_eq!((at(Cell(0, 0)), at(Cell(1, 0))), ((0x02, 1), (0, 0)));
    }

    #[test]
    fn the_cycling_road_slopes_on_the_zone_s_ground() {
        let road = |b: u16| {
            let (mut zones, layers, mut present) = made();
            let house = zones.maps.iter_mut().find(|m| m.id == "mh").unwrap();
            (house.behaviors[1], house.encounter_types[1]) = (0x02, 1);
            present.maps[1].behaviors[3] = b;
            lay(zones, layers, &present, &HashMap::new(), &HashMap::new()).unwrap()
        };
        let world = road(crate::MB_CYCLING_ROAD_PULL_DOWN);
        let house = world.map("house");
        assert_eq!(house.behavior(Cell(0, 0)), crate::MB_CYCLING_ROAD_PULL_DOWN, "a walked cell");
        assert_eq!(house.behavior(Cell(1, 0)), crate::MB_CYCLING_ROAD_PULL_DOWN_GRASS, "its grass");
        assert_eq!(house.behavior(Cell(1, 2)), 0x65, "a way out keeps its arrow");
        assert_eq!(road(0).map("house").behavior(Cell(0, 0)), 0, "no slope where FireRed has none");
    }

    #[test]
    fn fly_and_teleport_land_outside_the_center_s_door() {
        let (zones, layers, mut present) = made();
        (present.respawns[0].fly_map, present.respawns[0].fly_x, present.respawns[0].fly_y) = (Some("town".into()), 9, 1);
        present.respawns[1].fly_map = Some("far".into());
        let world = lay(zones, layers, &present, &HashMap::from([("mh".to_owned(), Cell(3, 1))]), &HashMap::new()).unwrap();
        let out = world.map("house").warps.iter().find(|w| w.map == "town").unwrap().to;
        let spot = &world.respawns[0];
        assert_eq!((spot.fly_map.as_deref(), Cell(spot.fly_x, spot.fly_y)), (Some("town"), out));
        assert_eq!(world.respawns[1].fly_map, None, "a place that is not in this world");
    }

    #[test]
    fn a_door_in_the_layer_s_grass_stays_a_door() {
        // Six caves' mouths stand in FireRed's tall grass (Rock Tunnel's from Route 10 among them): the grass took the door's own
        // behaviour, and no way led in.
        let mut map = laid_world().map("town").clone();
        let at = (0..map.height() as i32).flat_map(|y| (0..map.width() as i32).map(move |x| Cell(x, y))).find(|c| map.terrain_walkable(*c)).unwrap();
        let i = at.1 as usize * map.width() + at.0 as usize;
        map.behaviors[i] = MB_NORTH_ARROW_WARP;
        map.warps.push(crate::Warp { at, map: "town".into(), to: at, source_index: 0, to_indoor: None });
        stand_things(&mut map, &Layer { grass: vec![at], ..Default::default() }).unwrap();
        assert_eq!(map.behaviors[i], MB_NORTH_ARROW_WARP);
    }

    #[test]
    fn people_and_signs_stand_on_the_layer_s_cells() {
        let world = laid_world();
        let town = world.map("town");
        let people: Vec<(u16, Cell)> = town.npcs.iter().map(|n| (n.local_id, n.at)).collect();
        // Person 2 has no cell of its own: the nearest known pair is person 1's (FireRed (2, 0) on (4, 2)), moved by the same offset,
        // and (5, 2) is past the zone, so he is not there.
        assert_eq!(people, [(1, Cell(4, 2))]);
        assert_eq!(town.signs.iter().map(|s| s.at).collect::<Vec<_>>(), [Cell(0, 3)]);
    }

    #[test]
    fn a_firered_cell_and_a_heal_place_are_found_on_the_zone() {
        let world = laid_world();
        let laid = world.laid.as_deref().unwrap();
        assert_eq!(laid.cell(world.map("town"), Cell(8, 1)), Cell(3, 3), "beside a named cell: (3, 4) is past the zone, the nearest walked cell");
        assert_eq!(laid.cell(world.map("house"), Cell(9, 0)), Cell(1, 2), "the warp's own cell");
        assert_eq!(laid.cell(world.map("mr"), Cell(1, 0)), Cell(1, 0), "a place that is not laid");
        assert_eq!((laid.zone_of("house"), laid.zone_of("mr"), laid.place_of("mt")), (Some("mh"), None, "town"));
        assert_eq!(world.respawn(1).unwrap(), ("house".into(), Cell(3, 1)));
        assert!(world.respawn(2).is_err(), "a laid zone with no heal spot");
        assert!(world.respawn(3).is_err(), "a place that is not in this world");
    }

    #[test]
    fn a_cell_goes_to_the_zone_and_back() {
        let world = laid_world();
        let laid = world.laid.as_deref().unwrap();
        assert_eq!(laid.exact("town", Cell(8, 1)), Cell(3, 4), "as it is, walked or not");
        assert_eq!(laid.firered_cell("town", Cell(4, 2)), Cell(2, 0), "person 1's cell is FireRed's (2, 0)");
        assert_eq!(laid.firered_cell("town", Cell(3, 2)), Cell(1, 0), "beside it, the same step over");
        assert_eq!((laid.exact("mr", Cell(1, 0)), laid.firered_cell("mr", Cell(1, 0))), (Cell(1, 0), Cell(1, 0)));
    }

    #[test]
    fn a_fall_takes_firereds_cell_with_it() {
        let world = laid_world();
        assert_eq!(world.falls_from("town", Cell(4, 2)), Cell(2, 0), "where person 1 stands is FireRed's (2, 0)");
        assert_eq!(world.falls_from("town", Cell(3, 2)), Cell(1, 0), "beside it, the same step over");
        assert_eq!(world.falls_from("mr", Cell(1, 0)), Cell(1, 0), "a place that is not laid");
    }

    #[test]
    fn icefalls_ice_cracks_on_the_zone_s_cells() {
        use crate::specials_rest::{ICEFALL_1F, IceStep, cracked_ice_in, ice_step_in};
        let (zones, mut layers, mut present) = made();
        // FireRed's ice at (8, 3) and (10, 5) lies on the town zone's (1, 1) and (3, 2) by the layer's rows.
        layers[0].named.extend([[8, 3, 1, 1], [10, 5, 3, 2]]);
        present.maps[0].source = ICEFALL_1F.to_owned();
        let world = lay(zones, layers, &present, &HashMap::new(), &HashMap::new()).unwrap();
        let mut state = crate::core::State::new(&crate::core::Data::source(), 42, 1234);
        assert_eq!(ice_step_in(&world, "town", Cell(2, 1), &mut state).unwrap(), IceStep::Nothing, "not ice");
        assert_eq!(ice_step_in(&world, "town", Cell(1, 1), &mut state).unwrap(), IceStep::Cracks(Cell(1, 1)), "thin ice, on the zone");
        assert_eq!(cracked_ice_in(&world, "town", &state), [Cell(1, 1)], "cracked again on the zone at the next load");
        assert_eq!(ice_step_in(&world, "town", Cell(1, 1), &mut state).unwrap(), IceStep::Breaks(Cell(1, 1)), "it breaks");
        assert_eq!(ice_step_in(&world, "town", Cell(3, 2), &mut state).unwrap(), IceStep::Cracks(Cell(3, 2)), "another one");
    }

    #[test]
    fn a_nurse_is_talked_to_across_the_blocked_cell_before_her() {
        let (zones, mut layers, mut present) = made();
        // The house's zone is "....": two blocked cells are stood so that (1, 1) lies between the nurse at (1, 0) and the walked (1, 2).
        layers[1].stands = vec![Cell(1, 0), Cell(1, 1)];
        layers[1].cells.insert("npc:1".into(), Cell(1, 0));
        let nurse = serde_json::from_value(json!({"local_id": 1, "at": [1, 0], "name": "", "lines": [], "script": "Nurse", "elevation": 3, "movement": "", "graphics": "OBJ_EVENT_GFX_NURSE"})).unwrap();
        present.maps[1].npcs.push(nurse);
        let world = lay(zones, layers, &present, &HashMap::new(), &HashMap::new()).unwrap();
        let house = world.map("house");
        assert_eq!((house.behavior(Cell(1, 1)), house.behavior(Cell(0, 0))), (crate::MB_COUNTER, 0));
    }

    /// D-1535 (this took the place of the refusal of two layers for one place).
    #[test]
    fn a_place_cut_in_two_is_one_map_walked_through_its_doors() {
        let (zones, mut layers, mut present) = made();
        // The town's zone and the lone zone `mr` are both FireRed's "town"; `mr` has person 2 and a door to the house.
        let mut zones = zones;
        let lone = zones.maps.iter_mut().find(|m| m.id == "mr").unwrap();
        lone.warps.push(crate::Warp { at: Cell(1, 0), map: "mh".into(), to: Cell(1, 2), source_index: 0, to_indoor: None });
        lone.door_faces.push(crate::NORTH);
        layers.push(serde_json::from_value(json!({"zone": "mr", "firered": "town", "cells": {"npc:2": [0, 0]}})).unwrap());
        present.maps[0].npcs[1].at = Cell(3, 0);
        let world = lay(zones, layers, &present, &HashMap::new(), &HashMap::new()).unwrap();
        assert_eq!(world.maps.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["town", "house"]);
        let town = world.map("town");
        // Four rows of the first, two blank, one of the second.
        assert_eq!((town.width(), town.height()), (5, 7));
        assert!(!town.holds(Cell(0, 4)) && !town.holds(Cell(2, 6)) && town.holds(Cell(1, 6)));
        assert_eq!(town.npcs.iter().map(|n| (n.local_id, n.at)).collect::<Vec<_>>(), [(1, Cell(4, 2)), (2, Cell(0, 6))]);
        assert_eq!(town.warps.iter().map(|w| (w.at, w.map.as_str())).collect::<Vec<_>>(), [(Cell(2, 0), "house"), (Cell(1, 6), "house")]);
        let laid = world.laid.as_deref().unwrap();
        assert_eq!(laid.drawn("town", Cell(10, 0)), [("mt".to_owned(), Cell(10, 0)), ("mr".to_owned(), Cell(10, 6))]);
        assert_eq!(laid.drawn("house", Cell(0, 0)), [("mh".to_owned(), Cell(0, 0))]);
        // What a cell of the place is drawn by: the zone it lies in, and the cell there.
        assert_eq!((laid.file_at("town", Cell(3, 2)), laid.file_at("town", Cell(1, 6))), (("mt", Cell(3, 2)), ("mr", Cell(1, 0))));
    }

    #[test]
    fn the_two_zones_of_a_place_that_walk_into_each_other_are_one_ground() {
        // Route 23 and Route 20: the walk joins between a place's two zones were dropped, and nobody could cross.
        for (at, first, second) in [(Cell(5, 1), Cell(0, 0), Cell(5, 1)), (Cell(-2, 1), Cell(2, 0), Cell(0, 1))] {
            let (mut zones, mut layers, mut present) = made();
            zones.maps.iter_mut().find(|m| m.id == "mt").unwrap().joined.push(("mr".into(), at));
            zones.maps.iter_mut().find(|m| m.id == "mr").unwrap().joined.push(("mt".into(), Cell(-at.0, -at.1)));
            layers.push(serde_json::from_value(json!({"zone": "mr", "firered": "town", "cells": {"npc:2": [0, 0]}})).unwrap());
            present.maps[0].npcs[1].at = Cell(3, 0);
            let world = lay(zones, layers, &present, &HashMap::new(), &HashMap::new()).unwrap();
            let town = world.map("town");
            assert_eq!((town.width(), town.height()), (7, 4));
            assert!(town.joined.is_empty(), "nothing is left to cross to: {:?}", town.joined);
            // The step across the seam, both ways.
            let (near, far) = if at.0 > 0 { (Cell(4, 1), Cell(5, 1)) } else { (Cell(2, 1), Cell(1, 1)) };
            assert_eq!(world.destination("town", far), Some(("town".into(), far)));
            assert!(town.terrain_walkable(near) && town.terrain_walkable(far));
            assert_eq!(town.npcs.iter().map(|n| (n.local_id, n.at)).collect::<Vec<_>>(), [(1, Cell(4 + first.0, 2)), (2, second)]);
            assert_eq!(world.map("house").warps[0].to, Cell(2 + first.0, 1));
            let laid = world.laid.as_deref().unwrap();
            assert_eq!(laid.drawn("town", Cell(10, 0)), [("mt".to_owned(), Cell(10 + first.0, first.1)), ("mr".to_owned(), Cell(10 + second.0, second.1))]);
            assert_eq!(laid.file_at("town", second), ("mr", Cell(0, 0)));
            assert_eq!(laid.file_at("town", near), ("mt", Cell(near.0 - first.0, near.1)));
            assert_eq!(laid.beside("town", Cell(0, 20), (5, 3)), laid.drawn("town", Cell(0, 20)), "a neighbour draws both: they lie where they are");
        }
    }

    #[test]
    fn a_neighbour_of_a_place_cut_in_two_draws_the_zone_it_meets() {
        // From Pewter, Route 2's other zone (the one by Viridian) was drawn over the city and hid RED.
        let (zones, mut layers, present) = made();
        layers.push(serde_json::from_value(json!({"zone": "mr", "firered": "town"})).unwrap());
        let world = lay(zones, layers, &present, &HashMap::new(), &HashMap::new()).unwrap();
        let laid = world.laid.as_deref().unwrap();
        // A map three rows high above the second zone (the place's own row 6 is its row 3), and one below the first.
        assert_eq!(laid.beside("town", Cell(0, -3), (5, 3)), [("mr".to_owned(), Cell(0, 3))]);
        assert_eq!(laid.beside("town", Cell(0, 3), (5, 3)), [("mt".to_owned(), Cell(0, 3))]);
        assert_eq!(laid.beside("house", Cell(9, 9), (5, 3)), laid.drawn("house", Cell(9, 9)), "a place of one zone, wherever it is");
    }

    #[test]
    fn on_one_of_two_grids_that_stand_apart_the_other_is_not_drawn() {
        // Route 16 and Route 4: two zones that do not walk into each other stand as two grids a few rows apart, and each model reaches
        // far past its own grid: the other one's lawn, or that of a route only the other one meets, lay over RED to his knees.
        let (mut zones, mut layers, present) = made();
        zones.maps.iter_mut().find(|m| m.id == "mt").unwrap().joined.push(("mh".into(), Cell(0, -3)));
        layers.push(serde_json::from_value(json!({"zone": "mr", "firered": "town"})).unwrap());
        let world = lay(zones, layers, &present, &HashMap::new(), &HashMap::new()).unwrap();
        let (laid, town) = (world.laid.as_deref().unwrap(), world.map("town"));
        let zones = |at: Cell| laid.about("town", at, &town.joined, (town.width() as i32, town.height() as i32)).into_iter().map(|(z, _)| z).collect::<Vec<_>>();
        assert_eq!(zones(Cell(3, 2)), ["mt", "mh"], "the first grid and what it meets");
        assert_eq!(zones(Cell(1, 6)), ["mr"], "the second grid alone: the first's neighbour is not its own");
        let house = world.map("house");
        assert_eq!(laid.about("house", Cell(1, 1), &house.joined, (house.width() as i32, house.height() as i32))[0].0, "mh", "a place of one zone, as ever");
    }

    #[test]
    fn the_itemfinder_does_not_point_across_two_grids_that_stand_apart() {
        // Two zones that do not walk into each other stand a few rows apart in one map: an item in the other one is nowhere near.
        let (zones, mut layers, present) = made();
        layers.push(serde_json::from_value(json!({"zone": "mr", "firered": "town"})).unwrap());
        let world = lay(zones, layers, &present, &HashMap::new(), &HashMap::new()).unwrap();
        let mut actors = crate::actors::Data::source();
        let forest = actors.maps["viridian_forest"].clone();
        let hidden = |at: Cell| {
            let mut item = forest.hidden.iter().find(|h| !h.underfoot).cloned().unwrap();
            item.at = at;
            item
        };
        let (near, apart) = (hidden(Cell(1, 2)), hidden(Cell(0, 6)));
        let town = actors.maps.entry("town".into()).or_insert_with(|| forest.clone());
        town.hidden = vec![apart];
        assert_eq!(crate::itemfinder::search(&world, &actors, "town", Cell(0, 3), &|_| false), crate::itemfinder::Response::None);
        actors.maps.get_mut("town").unwrap().hidden.push(near);
        assert_eq!(crate::itemfinder::search(&world, &actors, "town", Cell(0, 2), &|_| false), crate::itemfinder::Response::Near { dx: 1, dy: 0, dings: 4 });
    }

    #[test]
    fn the_vs_seeker_does_not_reach_across_two_grids_that_stand_apart() {
        let (zones, mut layers, present) = made();
        layers.push(serde_json::from_value(json!({"zone": "mr", "firered": "town"})).unwrap());
        let world = lay(zones, layers, &present, &HashMap::new(), &HashMap::new()).unwrap();
        let at = |local_id, x, y| crate::vs_seeker::Seen { local_id, trainer: 1, at: Cell(x, y), active: true, wave: crate::vs_seeker::wave_of("OBJ_EVENT_GFX_BOY") };
        let near = crate::vs_seeker::on_ground(vec![at(1, 1, 2), at(2, 0, 6)], &world, "town", Cell(0, 3));
        assert_eq!(near.iter().map(|s| s.local_id).collect::<Vec<_>>(), [1]);
        // A place in one piece keeps them all.
        assert_eq!(crate::vs_seeker::on_ground(vec![at(1, 1, 2)], &world, "house", Cell(0, 0)).len(), 1);
    }

    #[test]
    fn a_script_turns_an_arrow_on_a_made_zone() {
        // The Rocket Warehouse's two arrows are turned by its own script once the admin is beaten; a zone only took the blocking.
        let (zones, layers, mut present) = made();
        present.maps[0].metatile_attributes = Some([std::sync::Arc::from(vec![0u32, 0x56, 0x69]), std::sync::Arc::from(Vec::new())]);
        let world = lay(zones, layers, &present, &HashMap::new(), &HashMap::new()).unwrap();
        let mut town = world.map("town").clone();
        town.set_metatile(Cell(3, 2), 1, false);
        assert_eq!(town.behavior(Cell(3, 2)), 0x56, "the arrow is the new one");
        town.set_metatile(Cell(3, 2), 2, false);
        assert_eq!(town.behavior(Cell(3, 2)), 0x56, "any other behaviour of FireRed's tiles stays off a zone");
    }

    /// The two zones of a place Let's Go cuts in two lie over each other in part, and each draws only its own land there: with their grids
    /// stood apart, each is still drawn beside the other where it really lies (Route 23 (11, 166): grass and rocks over the sky).
    #[test]
    fn each_part_of_a_cut_place_still_draws_the_other_where_it_really_lies() {
        let (mut zones, mut layers, present) = made();
        for (one, other, by) in [("mt", "mr", Cell(0, 1)), ("mr", "mt", Cell(0, -1))] {
            zones.maps.iter_mut().find(|m| m.id == one).unwrap().joined.push((other.into(), by));
        }
        layers.push(serde_json::from_value(json!({"zone": "mr", "firered": "town"})).unwrap());
        let world = lay(zones, layers, &present, &HashMap::new(), &HashMap::new()).unwrap();
        let laid = world.laid.as_deref().unwrap();
        // Both own a cell, so the second grid begins six rows down; the lone zone lies one row below the town's, the town's one row above it.
        let drawn: Vec<_> = laid.drawn("town", Cell(10, 0)).into_iter().map(|(zone, at)| (zone, at.0, at.1)).collect();
        assert_eq!(drawn, [("mt", 10, 0), ("mr", 10, 6), ("mr", 10, 1), ("mt", 10, 5)].map(|(z, x, y)| (z.to_owned(), x, y)));
        assert!(world.map("town").joined.is_empty(), "nothing to walk into: the parts are one map");
        // Stood on one part: that part, and the other where it really lies beside it; never the grid stood apart.
        let stood = |at: Cell| laid.about("town", at, &[], (5, 11)).into_iter().map(|(zone, at)| (zone, at.0, at.1)).collect::<Vec<_>>();
        assert_eq!(stood(Cell(1, 1)), [("mt", 0, 0), ("mr", 0, 1)].map(|(z, x, y)| (z.to_owned(), x, y)));
        assert_eq!(stood(Cell(1, 6)), [("mr", 0, 6), ("mt", 0, 5)].map(|(z, x, y)| (z.to_owned(), x, y)));
    }

    /// Route 18 (BUG-5e1a7c5e): the sea past the edges read the whole map of a place stood apart, and the places only its other part meets:
    /// none of them is drawn, and the sheet was left out over their grids.
    #[test]
    fn the_sea_is_laid_about_the_grids_that_are_drawn_and_no_other() {
        let (mut zones, mut layers, present) = made();
        let more = ZonePlaces(vec![zone("mv", &["...", "...", "..."]), zone("mn", &["...", "...", "..."])]).world(&|_, _| true).unwrap();
        zones.maps.extend(more.maps);
        let join = |zones: &mut World, from: &str, to: &str, at: Cell| zones.maps.iter_mut().find(|m| m.id == from).unwrap().joined.push((to.into(), at));
        join(&mut zones, "mt", "mv", Cell(0, 3));
        join(&mut zones, "mv", "mt", Cell(0, -3));
        join(&mut zones, "mr", "mn", Cell(0, -3));
        join(&mut zones, "mn", "mr", Cell(0, 3));
        layers.push(serde_json::from_value(json!({"zone": "mr", "firered": "town"})).unwrap());
        let world = lay(zones, layers, &present, &HashMap::new(), &HashMap::new()).unwrap();
        let laid = world.laid.as_deref().unwrap();
        let town = world.map("town");
        let own = (town.width() as i32, town.height() as i32);
        let grids = |on: Cell| laid.sea_grids("town", on, &town.joined, own);
        // on the upper part: its own grid alone, and the neighbour it meets; the lower part's neighbour cuts no sea
        let upper = grids(Cell(1, 1));
        assert_eq!(upper.iter().map(|g| (g.place.as_str(), g.at.1)).collect::<Vec<_>>(), [("town", 0), ("mv", town.joined.iter().find(|(p, _)| p == "mv").unwrap().1 .1)]);
        let (zone, by, size) = upper[0].part.clone().unwrap();
        assert_eq!((zone.as_str(), by, size), ("mt", Cell(0, 0), (own.0.min(size.0), size.1)));
        assert!(size.1 < own.1, "the part is not the whole stood-apart map");
        assert_eq!(grids(Cell(1, 6)).iter().map(|g| g.place.as_str()).collect::<Vec<_>>(), ["town", "mn"]);
        // a place in one piece is one grid with its whole map
        let house = world.map("house");
        assert_eq!(laid.sea_grids("house", Cell(0, 0), &[], (house.width() as i32, house.height() as i32)), [SeaGrid { place: "house".into(), at: Cell(0, 0), part: None }]);
    }

    /// Route 2 into Pewter: each half of a place stood apart meets its own neighbours, and both neighbours may lie over the rows between
    /// the halves. A step across a half's edge leads to that half's neighbour, and one from a neighbour into that half alone.
    #[test]
    fn a_stacked_half_is_crossed_into_its_own_neighbour_only() {
        let (mut zones, mut layers, present) = made();
        let more = ZonePlaces(vec![zone("mv", &["...", "...", "..."]), zone("mn", &["...", "...", "..."])]).world(&|_, _| true).unwrap();
        zones.maps.extend(more.maps);
        let join = |zones: &mut World, from: &str, to: &str, at: Cell| zones.maps.iter_mut().find(|m| m.id == from).unwrap().joined.push((to.into(), at));
        // The upper half's neighbour lies under it, the lower half's over it: both cover the rows 4 and 5 between them.
        join(&mut zones, "mt", "mv", Cell(0, 3));
        join(&mut zones, "mv", "mt", Cell(0, -3));
        join(&mut zones, "mr", "mn", Cell(0, -3));
        join(&mut zones, "mn", "mr", Cell(0, 3));
        layers.push(serde_json::from_value(json!({"zone": "mr", "firered": "town"})).unwrap());
        let world = lay(zones, layers, &present, &HashMap::new(), &HashMap::new()).unwrap();
        let goes = |from: &str, at: Cell| world.destination(from, at).map(|(to, cell)| (to, cell.0, cell.1));
        assert_eq!(goes("town", Cell(1, 5)), Some(("mn".into(), 1, 2)), "north out of the lower half");
        assert_eq!(goes("town", Cell(1, 4)), Some(("mv".into(), 1, 1)), "south out of the upper half");
        assert_eq!(goes("mn", Cell(1, 3)), Some(("town".into(), 1, 6)), "back into the lower half");
        assert_eq!(goes("mv", Cell(1, -1)), Some(("town".into(), 1, 2)), "back into the upper half");
        assert_eq!(goes("mn", Cell(3, -2)), None, "the lower half's neighbour never leads into the upper half");
    }

    /// D-1543 for the layers: a row the game cannot lay is named and left out; the other rows are laid.
    #[test]
    fn a_layer_the_game_cannot_lay_is_named_and_left_out() {
        let (zones, layers, present) = made();
        let mut all = layers.clone();
        all.push(serde_json::from_value(json!({"zone": "mr", "firered": "nowhere"})).unwrap());
        let (world, left) = lay_what_holds(zones, all, &present, &HashMap::new(), &HashMap::new());
        assert!(left.len() == 1 && left[0].contains("nowhere"), "{left:?}");
        assert!(world.unwrap().laid.is_some_and(|l| layers.iter().all(|row| l.layers.iter().any(|x| x.firered == row.firered))));
    }

    /// Each way a layer's row can be refused (D-1543): one row, one line, and the other rows are laid.
    #[test]
    fn every_kind_of_refused_row_is_left_out_alone() {
        let kinds = [
            (json!({"zone": "mr", "firered": "house2", "doors_made": []}), "no place"),
            (json!({"zone": "mr", "firered": "cellar", "cells": {}, "doors_made": [{"cell": [0, 0], "event": "warp:7,7"}]}), "no warp"),
            (json!({"zone": "mr", "firered": "cellar", "stands": [[9, 9]]}), "past the zone"),
            (json!({"zone": "mr", "firered": "cellar", "also": [{"zone": "mr", "firered": "attic"}]}), "no part"),
            (json!({"zone": "mr", "firered": "cellar", "stands": [[0, 0], [1, 0]]}), "Blocked spawn"),
        ];
        for (row, cause) in kinds {
            let (zones, layers, mut present) = made();
            let mut cellar = present.maps[1].clone();
            cellar.id = "cellar".into();
            present.maps.push(cellar);
            let mut all = layers.clone();
            all.push(serde_json::from_value(row).unwrap());
            let (world, left) = lay_what_holds(zones, all, &present, &HashMap::new(), &HashMap::new());
            assert!(left.len() == 1 && left[0].contains(cause), "{cause}: {left:?}");
            assert!(world.unwrap().laid.is_some_and(|l| l.layers.len() == layers.len()), "{cause}");
        }
    }

    /// CELADON GAME CORNER (BUG-5e1a7c49): the doorway before the stair behind the poster. FireRed's load script lays floor on the
    /// stair's cells and its switch lays the stair's sides there; a gate cell named for one of them was the scripts' to set, so the
    /// doorway stood open until the switch and shut with it. No cell of the gate is named: the save's flag holds and opens it.
    #[test]
    fn the_game_corner_s_doorway_is_shut_until_the_switch_and_open_after_it() {
        let (_, mut layers, present) = made();
        let zones = ZonePlaces(vec![zone("mt", &["#####", "##..#", "#...#", "....."])]).world(&|_, _| true).unwrap();
        layers.truncate(1);
        layers[0] = serde_json::from_value(json!({"zone": "mt", "firered": "town", "named": [[8, 0, 3, 1]], "gates": [
            {"cells": [[1, 2], [2, 2], [3, 2]], "model": null, "make": "barrier", "opens": [{"flag": 621, "set": true}]}]})).unwrap();
        let mut world = lay(zones, layers, &present, &HashMap::new(), &HashMap::new()).expect("laid");
        // FireRed's cells under the gate (8, 0 is the stair's own): the scripts' setmetatile finds none of them, on load or at the switch
        for theirs in [Cell(7, 0), Cell(6, 0)] {
            assert_eq!(world.script_cell("town", theirs), None, "{theirs:?}");
        }
        let town = world.maps.iter_mut().find(|m| m.id == "town").unwrap();
        let doorway = |m: &Map| [Cell(1, 2), Cell(2, 2), Cell(3, 2)].map(|c| m.terrain_walkable(c));
        let mut events = crate::core::Events::default();
        town.open_held(&events);
        assert_eq!(doorway(town), [false; 3], "shut before the switch");
        events.flag_set(621);
        town.open_held(&events);
        assert_eq!(doorway(town), [true; 3], "open after it, and the stair is reached");
        town.open_held(&events);
        assert_eq!(doorway(town), [true; 3], "and on entering again");
    }

    /// FORM.md's `gates` with no model: the maker stands what `make` names and says no `at`; the layer is read all the same.
    #[test]
    fn a_gate_with_no_model_is_read_without_a_place_to_stand_it() {
        let row: Layer = serde_json::from_value(json!({"zone": "mt", "firered": "town", "gates": [{"cells": [[1, 1]], "model": null, "make": "rock_barrier"}]})).unwrap();
        assert_eq!(row.gates.len(), 1);
    }

    /// D-1670: a gate laid for a person's flag has no script of FireRed's to open it; the save's flags and variables do.
    #[test]
    fn a_gate_cell_laid_for_a_holder_opens_with_his_flag() {
        let (_, mut layers, present) = made();
        let zones = ZonePlaces(vec![zone("mt", &["..", ".."])]).world(&|_, _| true).unwrap();
        layers.truncate(1);
        layers[0] = serde_json::from_value(json!({"zone": "mt", "firered": "town", "gates": [
            {"cells": [[1, 1]], "model": null, "make": "barrier", "opens": [{"flag": 17, "set": true}]},
            {"cells": [[0, 1]], "model": null, "make": "barrier", "opens": [{"var": 16433, "op": ">=", "value": 2}]},
            {"cells": [[1, 0]], "model": null, "make": "barrier", "opens": [{"trainers": [5]}]}]})).unwrap();
        let mut world = lay(zones, layers, &present, &HashMap::new(), &HashMap::new()).expect("laid");
        let town = world.maps.iter_mut().find(|m| m.id == "town").unwrap();
        let mut events = crate::core::Events::default();
        let walked = |m: &Map| [Cell(1, 1), Cell(0, 1), Cell(1, 0)].map(|c| m.terrain_walkable(c));
        town.open_held(&events);
        assert_eq!(walked(town), [false; 3], "shut while he stands");
        events.flag_set(17);
        events.var_set(16433, 2).unwrap();
        events.flag_set(0x500 + 5);
        town.open_held(&events);
        assert_eq!(walked(town), [true; 3], "open with the flag, the variable and the beaten trainer");
        events.flag_clear(17);
        town.open_held(&events);
        assert_eq!(walked(town), [false, true, true], "and shut again where the flag is cleared");
    }

    /// A zone shut all over until its layer opens it (the Safari's meadow): its start is a cell the layer opened.
    #[test]
    fn a_zone_its_layer_opens_starts_on_an_opened_cell() {
        let (_, mut layers, present) = made();
        let mut town = zone("mt", &["##"]);
        town.shut = vec![Cell(0, 0), Cell(1, 0)];
        let zones = ZonePlaces(vec![town]).world(&|_, _| true).unwrap();
        layers.truncate(1);
        layers[0] = serde_json::from_value(json!({"zone": "mt", "firered": "town", "open": [[1, 0]]})).unwrap();
        let world = lay(zones, layers, &present, &HashMap::new(), &HashMap::new()).expect("laid");
        let town = world.map("town");
        assert_eq!(town.spawn, Cell(1, 0));
        assert!(town.terrain_walkable(town.spawn) && !town.terrain_walkable(Cell(0, 0)), "nothing but what the layer opens");
    }

    /// Cerulean Cave 2F (t004d0102): a ring rock FireRed stands on the zone's first walked cell, where the place starts, left the whole floor out.
    #[test]
    fn a_start_a_layer_s_rock_shuts_moves_to_the_nearest_walked_cell() {
        let (_, mut layers, present) = made();
        let zones = ZonePlaces(vec![zone("mt", &["..."])]).world(&|_, _| true).unwrap();
        layers.truncate(1);
        layers[0] = serde_json::from_value(json!({"zone": "mt", "firered": "town", "blocked": [{"cell": [0, 0], "what": "rock"}]})).unwrap();
        let world = lay(zones, layers, &present, &HashMap::new(), &HashMap::new()).expect("laid");
        let town = world.map("town");
        assert_eq!(town.spawn, Cell(1, 0));
        assert!(!town.terrain_walkable(Cell(0, 0)), "the rock stands");
    }

    /// FORM.md's `blocked`: a way FireRed shuts with one thing and Let's Go leaves open is shut, in a cut place's second grid too.
    #[test]
    fn a_cell_a_row_shuts_is_not_walked() {
        let (zones, mut layers, present) = made();
        let shut: Layer = serde_json::from_value(json!({"zone": "mt", "firered": "town", "blocked": [{"cell": [1, 1], "what": "boulder"}]})).unwrap();
        layers[0].blocked = shut.blocked.clone();
        let world = lay(zones, layers, &present, &HashMap::new(), &HashMap::new()).unwrap();
        assert!(!world.map("town").terrain_walkable(Cell(1, 1)) && world.map("town").terrain_walkable(Cell(1, 2)));
        let mut first = Layer::default();
        absorb(&mut first, shut, Cell(0, 5));
        assert_eq!(first.blocked.iter().map(|b| b.cell).collect::<Vec<_>>(), [Cell(1, 6)]);
        // A second grid's gate and the points its things are drawn at move with it.
        let second: Layer = serde_json::from_value(json!({"zone": "mr", "firered": "town", "shown": {"npc:2": [1.5, 0.25, 1.5]},
            "gates": [{"cells": [[1, 1]], "model": "pieces/gate.glb", "at": [1.5, 0, 1.5]}]})).unwrap();
        absorb(&mut first, second, Cell(0, 5));
        assert_eq!(first.shown.get("npc:2"), Some(&[1.5, 0.25, 6.5]));
        assert_eq!(first.gates.iter().map(|g| (g.cells.clone(), g.at)).collect::<Vec<_>>(), [(vec![Cell(1, 6)], [1.5, 0., 6.5])]);
    }

    /// D-1540: a cell the layer names in `acts` answers A as FireRed's cell of that behaviour does (a Mart's shelf, a television), by the
    /// same table and the same facing rule; in a cut place's second grid too.
    #[test]
    fn a_cell_that_acts_answers_as_firereds_cell_of_that_behaviour() {
        let (zones, mut layers, present) = made();
        let row: Layer = serde_json::from_value(json!({"zone": "mt", "firered": "town", "acts": [{"cell": [4, 0], "behavior": 130}, {"cell": [1, 1], "behavior": 134}]})).unwrap();
        layers[0].acts = row.acts.clone();
        let world = lay(zones, layers, &present, &HashMap::new(), &HashMap::new()).unwrap();
        let pressed = |at: Cell, facing: Cell| {
            let mut game = crate::Game::new(&world, "town");
            (game.position, game.facing, game.field_scripts) = (at, facing, true);
            game.interact(&world);
            game.pending_script.map(|s| s.0)
        };
        assert_eq!(pressed(Cell(4, 1), NORTH).as_deref(), Some("EventScript_PokeMartShelf"));
        assert_eq!(pressed(Cell(1, 2), NORTH).as_deref(), Some("EventScript_PlayerFacingTVScreen"));
        assert_eq!(pressed(Cell(0, 1), EAST), None, "the television from its side says nothing, as FireRed's");
        let mut first = Layer::default();
        absorb(&mut first, row, Cell(0, 5));
        assert_eq!(first.acts.iter().map(|a| (a.cell, a.behavior)).collect::<Vec<_>>(), [(Cell(4, 5), 130), (Cell(1, 6), 134)]);
    }

    /// FORM.md's `pc`: storage opens for one standing on `from` and facing north, as before FireRed's own, whose other sides are walls.
    #[test]
    fn a_made_pc_answers_from_its_front_only() {
        let (zones, mut layers, present) = made();
        let row: Layer = serde_json::from_value(json!({"zone": "mt", "firered": "town", "pc": {"cell": [1, 1], "from": [1, 2]}})).unwrap();
        layers[0].pc = row.pc.clone();
        let world = lay(zones, layers, &present, &HashMap::new(), &HashMap::new()).unwrap();
        let pressed = |at: Cell, facing: Cell| {
            let mut game = crate::Game::new(&world, "town");
            (game.position, game.facing, game.field_scripts) = (at, facing, true);
            game.interact(&world);
            game.pending_script.map(|s| s.0)
        };
        assert_eq!(pressed(Cell(1, 2), NORTH).as_deref(), Some("EventScript_PC"));
        assert_eq!((pressed(Cell(0, 1), EAST), pressed(Cell(2, 1), WEST)), (None, None), "from its sides it says nothing");
        let mut first = Layer::default();
        absorb(&mut first, row, Cell(0, 5));
        assert_eq!(first.pc.map(|pc| (pc.cell, pc.from)), Some((Cell(1, 6), Some(Cell(1, 7)))), "a cut place's second grid moves both");
    }

    /// The bed of a made room is where its layer says, not on FireRed's cells.
    #[test]
    fn a_made_bed_answers_on_its_layer_s_cells() {
        let (zones, mut layers, present) = made();
        let row: Layer = serde_json::from_value(json!({"zone": "mt", "firered": "town", "bed": [[1, 1]]})).unwrap();
        layers[0].bed = row.bed.clone();
        let world = lay(zones, layers, &present, &HashMap::new(), &HashMap::new()).unwrap();
        let mut game = crate::Game::new(&world, "town");
        (game.position, game.facing, game.field_scripts) = (Cell(1, 2), NORTH, true);
        game.interact(&world);
        assert_eq!(game.pending_script.map(|s| s.0).as_deref(), Some(crate::BED_SCRIPT), "A on the made bed");
        assert_eq!(crate::beds(&world, "town"), [Cell(1, 1)]);
        let mut first = Layer::default();
        absorb(&mut first, row, Cell(0, 5));
        assert_eq!(first.bed, [Cell(1, 6)], "a cut place's second grid moves it");
        // A made room whose layer names no bed keeps FireRed's cells: it never answers nowhere.
        let (zones, layers, present) = made();
        let bare = lay(zones, layers, &present, &HashMap::new(), &HashMap::new()).unwrap();
        assert_eq!(crate::beds(&bare, "bedroom"), crate::bed_cells("bedroom"));
        assert!(crate::beds(&bare, "town").is_empty(), "no bed where FireRed has none");
    }

    /// FORM.md's `also` (D-1537): a zone that holds two FireRed places is one map for each, with its own cells and its own person 1.
    #[test]
    fn a_zone_that_holds_two_places_is_a_map_for_each() {
        let (mut top, mut both, mut house) = (zone("mu", &["...."]), zone("mr", &["....", "....", "....", "...."]), zone("mh", &["..."]));
        top.joins = vec![Join { to: "mr".into(), side: Side::South, offset: [0, 1] }];
        both.joins = vec![Join { to: "mu".into(), side: Side::North, offset: [0, -1] }];
        house.doors = vec![Door { cells: vec![Cell(0, 0)], dir: None, to: "mr".into(), arrive: Cell(1, 3), face: Side::North }];
        both.doors = vec![Door { cells: vec![Cell(3, 3)], dir: None, to: "mh".into(), arrive: Cell(1, 0), face: Side::North }];
        let zones = ZonePlaces(vec![top, both, house]).world(&|_, _| true).unwrap();
        let layers: Vec<Layer> = serde_json::from_value(json!([
            {"zone": "mu", "firered": "top"},
            {"zone": "mh", "firered": "house"},
            {"zone": "mr", "firered": "north", "part": [0, 0, 4, 2], "cells": {"npc:1": [1, 1]},
             "also": [{"zone": "mr", "firered": "south", "part": [0, 2, 4, 4], "cells": {"npc:1": [2, 2]}}]}
        ])).unwrap();
        let present: World = serde_json::from_value(json!({
            "maps": [place("top", json!([]), json!([])), place("house", json!([]), json!([])), place("north", json!([npc(1, 2, 0)]), json!([])),
                     place("south", json!([npc(1, 3, 0)]), json!([]))],
            "respawns": [{"map": "south", "x": 0, "y": 0}]
        })).unwrap();
        let world = lay(zones, layers, &present, &HashMap::from([("mr".to_owned(), Cell(2, 3))]), &HashMap::new()).unwrap();
        let (north, south) = (world.map("north"), world.map("south"));
        let people = |m: &Map| m.npcs.iter().map(|n| (n.local_id, n.at)).collect::<Vec<_>>();
        assert_eq!((people(north), people(south)), (vec![(1, Cell(1, 1))], vec![(1, Cell(2, 2))]));
        assert!(north.holds(Cell(0, 1)) && !north.holds(Cell(0, 2)) && south.holds(Cell(0, 2)) && !south.holds(Cell(0, 1)));
        assert_eq!(world.destination("north", Cell(1, 2)), Some(("south".into(), Cell(1, 2))), "over the line between them");
        assert_eq!(world.laid.as_deref().unwrap().file_at("south", Cell(2, 2)), ("mr", Cell(2, 2)), "both are drawn by the zone's files");
        assert_eq!(world.destination("south", Cell(1, 1)), Some(("north".into(), Cell(1, 1))));
        assert_eq!(world.destination("north", Cell(1, -1)), Some(("top".into(), Cell(1, 0))), "the zone's join is the north place's");
        assert_eq!(world.destination("top", Cell(1, 1)), Some(("north".into(), Cell(1, 0))));
        assert_eq!(world.map("house").warps[0].map, "south", "a door arrives in the place whose cells it lands on");
        assert!(north.warps.is_empty() && south.warps.len() == 1, "a door is its own cells' place's");
        assert_eq!(world.respawns[0].map.as_deref(), Some("south"));
        assert_eq!((world.respawns[0].x, world.respawns[0].y), (2, 3));
        let laid = world.laid.as_ref().unwrap();
        assert_eq!((laid.place_at("mr", Cell(1, 0)), laid.place_at("mr", Cell(1, 3)), laid.place_at("mu", Cell(0, 0))), ("north", "south", "top"));
        assert_eq!(laid.drawn("south", Cell(0, 0)), [("mr".to_owned(), Cell(0, 0))], "the one model");
    }

    #[test]
    fn the_things_the_maker_stands_are_blocked_the_pc_answers_and_a_made_door_leads_on() {
        let (zones, mut layers, present) = made();
        layers[0].stands = vec![Cell(1, 1)];
        layers[0].pc = Some(Pc { cell: Cell(3, 1), from: None });
        layers[0].doors_made = vec![DoorMade { cell: Cell(0, 2), event: "warp:9,0".into(), to: None }];
        let mut present = present;
        present.maps[0].warps[0].map = "house".into();
        present.maps[0].warps[0].to = Cell(9, 0);
        let world = lay(zones, layers, &present, &HashMap::new(), &HashMap::new()).unwrap();
        let town = world.map("town");
        assert!(!town.terrain_walkable(Cell(1, 1)) && !town.terrain_walkable(Cell(3, 1)));
        assert_eq!((town.behavior(Cell(3, 1)), town.behavior(Cell(1, 1))), (crate::MB_PC, 0));
        let door = town.warps.last().unwrap();
        assert_eq!((door.at, door.map.as_str(), door.to, town.behavior(door.at)), (Cell(0, 2), "house", Cell(1, 2), 0x64), "the house's own warp cell on its zone");
        assert_eq!(town.door_faces.len(), town.warps.len());
    }

    /// S.S. ANNE 12-25: BLUE vanished in full view three cells past RED. A made-up corridor of the same shape: it turns, and runs west.
    #[test]
    fn one_a_script_takes_away_walks_out_of_view_first() {
        let corridor = |c: Cell| (c.1 >= 11 && c.1 <= 14 && c.0 >= 3 && c.0 <= 36) || (c.0 >= 34 && c.0 <= 36 && c.1 >= 3 && c.1 < 11);
        let ends = |from: Cell, way: &[Cell]| way.iter().fold(from, |at, d| at.offset(*d));
        let (red, blue) = (Cell(28, 11), Cell(28, 14));
        let way = way_out(corridor, &[Cell(35, 3)], blue, red, &[]).unwrap();
        let mut at = blue;
        assert!(way.iter().all(|d| { at = at.offset(*d); corridor(at) && at != red }), "walked cells, never through RED");
        assert_eq!((ends(blue, &way).0 - red.0).abs().max((ends(blue, &way).1 - red.1).abs()), OUT_OF_VIEW);
        assert_eq!(way_out(corridor, &[], Cell(10, 12), red, &[]), None, "out of view already");
        // A room too small to get out of view in: through its door.
        let room = |c: Cell| c.0 >= 0 && c.0 < 6 && c.1 >= 0 && c.1 < 6;
        let way = way_out(room, &[Cell(2, 6)], Cell(2, 2), Cell(4, 2), &[]).unwrap();
        assert_eq!(ends(Cell(2, 2), &way), Cell(2, 6));
        assert_eq!(way_out(room, &[], Cell(2, 2), Cell(4, 2), &[]), None, "nowhere to go: taken away where it stands");
    }

    /// Story proof 12-25: BLUE came out of nowhere in the middle of the S.S. ANNE's corridor, four cells from his cabin's door.
    #[test]
    fn one_firered_keeps_on_a_door_stands_on_the_made_door() {
        let person = |id: u16, x: i32| json!({"local_id": id, "at": [x, 0], "elevation": 3, "flag": 0, "movement": 8, "graphics": "", "script": "S", "trainer_type": 0, "trainer_sight": 0});
        let mut data: actors::Data = serde_json::from_value(json!({"revision": "", "inanimate": [], "maps": {"town": {"number": [0, 0], "script": "", "coords": [], "hidden": [],
            "objects": [person(1, 2), person(2, 3)]}}})).unwrap();
        let mut laid = Laid::default();
        laid.layers = serde_json::from_value(json!([{"zone": "mt", "firered": "town", "cells": {"warp:2,0": [3, 3], "npc:1": [1, 1], "npc:2": [4, 2]}}])).unwrap();
        laid.lay_actors(&mut data);
        let at: Vec<Cell> = data.maps["town"].objects.iter().map(|o| o.at).collect();
        assert_eq!(at, [Cell(3, 3), Cell(4, 2)], "the one born at the door, on it; the other where the layer lays him");
    }

    #[test]
    fn a_trainer_takes_his_spot_s_facing_and_more_trees_are_cut_together() {
        let object = |id: u16, x: i32, movement: u8, trainer: u8, graphics: &str, flag: u16| json!({"local_id": id, "at": [x, 0], "elevation": 3, "flag": flag, "movement": movement, "graphics": graphics, "script": "S", "trainer_type": trainer, "trainer_sight": 3});
        let mut data: actors::Data = serde_json::from_value(json!({"revision": "", "inanimate": [], "maps": {"town": {"number": [0, 0], "script": "", "coords": [], "hidden": [],
            "objects": [object(1, 0, 8, 1, "", 0), object(2, 1, 1, 1, "", 0), object(3, 2, 8, 0, "", 0), object(4, 3, 8, 1, "", 0), object(5, 4, 1, 0, "OBJ_EVENT_GFX_CUT_TREE", 17), object(200, 5, 8, 0, "OBJ_EVENT_GFX_LASS", 0)]}}})).unwrap();
        let mut laid = Laid::default();
        laid.layers = serde_json::from_value(json!([{"zone": "mt", "firered": "town", "trees": [[2, 2]]}])).unwrap();
        laid.turned.insert("town".into(), HashMap::from([(1, (Side::West, false)), (2, (Side::West, false)), (3, (Side::West, false)), (4, (Side::North, true))]));
        laid.lay_actors(&mut data);
        let town = &data.maps["town"];
        assert_eq!(town.objects.iter().take(4).map(|o| o.movement).collect::<Vec<_>>(), [0x09, 1, 8, 0x07], "standing trainer turned; one who looks about and one who is none keep theirs; faces holds");
        // The lass of the game's own holds 200, the number the trees took before they had a row of their own (BUG-5e1a7b4b).
        let added = town.objects.iter().find(|o| o.graphics == CUT_TREE && crate::added_ids::TREES.contains(&o.local_id)).unwrap();
        assert_eq!(town.objects.iter().filter(|o| o.local_id == added.local_id).count(), 1, "one id, one object");
        assert_eq!((added.at, added.flag, added.graphics.as_str()), (Cell(2, 2), 17, CUT_TREE));
        let core = crate::core::Data::source();
        let mut state = crate::core::State::new(&core, 42, 1234);
        let mut shown = actors::Actors::default();
        shown.load(&data, "town", &state, &[]).unwrap();
        shown.remove(5, &mut state);
        assert!(!shown.object(added.local_id).unwrap().present, "CUT on the one takes them all");
        // And the added tree itself, as CUT's script does it (removeobject of the one in front).
        let mut state = crate::core::State::new(&core, 42, 1234);
        let mut cut = actors::Actors::default();
        cut.load(&data, "town", &state, &[]).unwrap();
        cut.command(&mut state, "removeobject", added.local_id, &[]).unwrap();
        assert!(!cut.object(added.local_id).unwrap().present, "the tree the script cuts is gone");
    }

    #[test]
    fn a_scripted_walk_goes_to_its_end_on_the_zone() {
        let mut world = laid_world();
        let walks: Vec<Walk> = serde_json::from_value(json!([
            {"actor": 1, "movement": 10, "kind": "still", "steps": [], "ends": []},
            // (its end is where its one step goes: an end the step does not reach is walked to, the next test)
            {"actor": 1, "movement": 20, "kind": "short", "steps": ["right"], "ends": [{"from": [0, 1], "to": [1, 1]}, {"from": [4, 1], "to": [0, 3]}]},
            {"actor": 1, "movement": 30, "kind": "turn", "steps": ["up", "left"], "ends": [{"from": [0, 1], "to": [2, 3]}, {"from": [3, 3], "to": [3, 1]}]}
        ])).unwrap();
        let mut laid = (**world.laid.as_ref().unwrap()).clone();
        laid.layers[0].walks = walks;
        world.laid = Some(Arc::new(laid.clone()));
        let walk = |movement: u32, from: Cell| laid.walk(&world, "town", 1, movement, from, 3);
        assert_eq!(walk(10, Cell(0, 1)), None, "a list with no step plays as it is");
        assert_eq!(walk(20, Cell(0, 1)), None, "a short one whose cells are free");
        let around = walk(20, Cell(4, 1)).unwrap();
        assert_eq!(around.iter().fold(Cell(4, 1), |at, d| at.offset(*d)), Cell(0, 3), "its step would leave the zone: walked to the end instead");
        let turn = walk(30, Cell(3, 3)).unwrap();
        assert_eq!(turn.iter().fold(Cell(3, 3), |at, d| at.offset(*d)), Cell(3, 1), "the end written for the nearest start");
        assert_eq!(turn.len(), 2);
        assert_eq!(walk(99, Cell(0, 1)), None, "a list the layer does not name");
    }

    /// Pewter Museum (12-26): RED's two free steps to the counter ended one cell short of it on the made room.
    #[test]
    fn a_short_walk_whose_free_steps_miss_its_end_goes_the_layer_s_way() {
        let mut world = laid_world();
        let walks: Vec<Walk> = serde_json::from_value(json!([
            {"actor": 1, "movement": 25, "kind": "short", "steps": ["right", "right"], "ends": [{"from": [0, 1], "to": [3, 1]}]},
            {"actor": 1, "movement": 26, "kind": "short", "steps": ["right", "right"], "ends": [{"from": [0, 1], "to": [2, 1]}]}
        ])).unwrap();
        let mut laid = (**world.laid.as_ref().unwrap()).clone();
        laid.layers[0].walks = walks;
        world.laid = Some(Arc::new(laid.clone()));
        let way = laid.walk(&world, "town", 1, 25, Cell(0, 1), 3).expect("the layer's way");
        assert_eq!(way.iter().fold(Cell(0, 1), |at, d| at.offset(*d)), Cell(3, 1), "it ends at the counter");
        assert_eq!(laid.walk(&world, "town", 1, 26, Cell(0, 1), 3), None, "steps that meet its end are stepped as before");
    }

    /// Cinnabar's boat (12-26): the layer lays FireRed's sea cell past the zone's east edge; moved to the nearest walked cell it
    /// started on the shore and its five steps west ran over the lawn into the Poke Mart.
    #[test]
    fn a_script_sets_the_boat_on_the_sea_the_layer_names_past_the_edge() {
        let world = laid_world();
        let mut laid = (**world.laid.as_ref().unwrap()).clone();
        laid.known.get_mut("town").unwrap().push((Cell(30, 8), Cell(34, 1)));
        let map = world.map("town");
        assert_eq!(laid.object_cell(map, Cell(30, 8), false), Cell(34, 1), "the boat: the sea the layer names");
        assert!(map.terrain_walkable(laid.object_cell(map, Cell(30, 8), true)), "a person is set on a walked cell");
    }

    /// Viridian's tutorial man (12-25): FireRed turns him beside RED; laid one cell further off, he spoke across the gap.
    #[test]
    fn one_who_is_turned_to_the_player_from_two_cells_off_steps_up_to_him() {
        let mut world = laid_world();
        let walks: Vec<Walk> = serde_json::from_value(json!([
            {"actor": 1, "movement": 11, "kind": "still", "steps": [], "ends": [], "turned_beside": true},
            {"actor": 1, "movement": 12, "kind": "still", "steps": [], "ends": []}
        ])).unwrap();
        let mut laid = (**world.laid.as_ref().unwrap()).clone();
        laid.layers[0].walks = walks;
        world.laid = Some(Arc::new(laid.clone()));
        let goes = |movement: u32, him: Cell, others: &[Cell]| laid.walk_to(&world, "town", 1, movement, Cell(0, 1), 3, him, others);
        assert_eq!(goes(11, Cell(2, 1), &[]), Some(vec![Cell(1, 0)]), "one step to him");
        assert_eq!(goes(11, Cell(0, 3), &[]), Some(vec![Cell(0, 1)]), "up and down too");
        assert_eq!((goes(11, Cell(1, 1), &[]), goes(11, Cell(3, 1), &[]), goes(11, Cell(1, 2), &[])), (None, None, None), "beside him, further off or aslant: the list as it is");
        assert_eq!(goes(11, Cell(2, 1), &[Cell(1, 1)]), None, "somebody stands between them");
        assert_eq!(goes(12, Cell(2, 1), &[]), None, "a list FireRed plays from anywhere stays where it is");
    }

    /// The new game's first scene (story proof 12-25): RED walks up to OAK from one made door that stands for FireRed's three mats, and
    /// took the left mat's end, four cells short of OAK.
    #[test]
    fn several_of_firered_s_starts_on_one_cell_end_where_the_middle_one_does() {
        let world = laid_world();
        let walks: Vec<Walk> = serde_json::from_value(json!([
            {"actor": 255, "movement": 90, "kind": "straight", "steps": ["up", "up"], "ends": [
                {"from": [0, 3], "to": [0, 1]}, {"from": [0, 3], "to": [2, 1]}, {"from": [0, 3], "to": [3, 1]}]},
            {"actor": 255, "movement": 91, "kind": "straight", "steps": ["up", "up"], "ends": [
                {"from": [0, 3], "to": [0, 1]}, {"from": [0, 3], "to": [2, 1]}]}
        ])).unwrap();
        let mut laid = (**world.laid.as_ref().unwrap()).clone();
        laid.layers[0].walks = walks;
        let end = |movement: u32| laid.walk(&world, "town", 255, movement, Cell(0, 3), 3).unwrap().iter().fold(Cell(0, 3), |at, d| at.offset(*d));
        assert_eq!((end(90), end(91)), (Cell(2, 1), Cell(0, 1)), "the middle of three; the first of two");
    }

    /// The story proof of 12-24: an exit ends on the door's cell, which no way ends on, and the list was replayed off the floor.
    #[test]
    fn a_scripted_walk_ends_on_a_door_or_beside_who_stands_there() {
        let mut world = laid_world();
        let walks: Vec<Walk> = serde_json::from_value(json!([
            {"actor": 1, "movement": 60, "kind": "turn", "steps": ["up"], "ends": [{"from": [0, 1], "to": [2, 0]}]},
            {"actor": 1, "movement": 70, "kind": "turn", "steps": ["up"], "ends": [{"from": [0, 1], "to": [2, 3]}]}
        ])).unwrap();
        let mut laid = (**world.laid.as_ref().unwrap()).clone();
        laid.layers[0].walks = walks;
        world.laid = Some(Arc::new(laid.clone()));
        let end = |world: &World, movement: u32| laid.walk(world, "town", 1, movement, Cell(0, 1), 3).map(|way| way.iter().fold(Cell(0, 1), |at, d| at.offset(*d)));
        assert_eq!(end(&world, 60), Some(Cell(2, 0)), "onto the door's cell");
        let stands: crate::Npc = serde_json::from_value(json!({"at": [2, 3], "name": "x", "lines": [], "script": "", "elevation": 3, "movement": "", "graphics": ""})).unwrap();
        world.maps.iter_mut().find(|m| m.id == "town").unwrap().npcs.push(stands);
        // (two cells beside her are as near to him: either will do)
        let beside = end(&world, 70);
        assert!(beside == Some(Cell(2, 2)) || beside == Some(Cell(1, 3)), "beside the one who stands there, on his own side: {beside:?}");
    }

    /// The S.S. ANNE's SAILOR stood on the cell RED is walked back to, so "beside it" was RED's own cell and he stayed past the line.
    #[test]
    fn the_player_is_walked_away_when_one_stands_where_his_walk_ends() {
        let mut world = laid_world();
        let walks: Vec<Walk> = serde_json::from_value(json!([
            {"actor": 255, "movement": 31, "kind": "short", "steps": ["down"], "ends": [{"from": [2, 2], "to": [2, 3]}]}
        ])).unwrap();
        let mut laid = (**world.laid.as_ref().unwrap()).clone();
        laid.layers[0].walks = walks;
        world.laid = Some(Arc::new(laid.clone()));
        let stands: crate::Npc = serde_json::from_value(json!({"at": [2, 3], "name": "x", "lines": [], "script": "", "elevation": 3, "movement": "", "graphics": ""})).unwrap();
        world.maps.iter_mut().find(|m| m.id == "town").unwrap().npcs.push(stands);
        // (as the field asks: the player's own cell, and those who stand there now)
        let way = laid.walk_to(&world, "town", 255, 31, Cell(2, 2), 3, Cell(2, 2), &[Cell(2, 3)]).expect("a way of the layer's");
        let end = way.iter().fold(Cell(2, 2), |at, d| at.offset(*d));
        assert!(end != Cell(2, 2) && end != Cell(2, 3) && (end.0 - 2).abs() + (end.1 - 3).abs() == 1, "beside the one who stands there, and away from where he was: {end:?}");
    }

    /// A walk into a door ends by FireRed's own last step into it, and the one who goes in ahead of him holds the cell below only
    /// until the two walk (12-26): RED turned into Pallet's lab from the side; One Island's Center is the same scene.
    #[test]
    fn a_walk_into_a_door_goes_in_by_its_list_s_last_step() {
        let mut world = laid_world();
        let walks: Vec<Walk> = serde_json::from_value(json!([
            {"actor": 255, "movement": 23, "kind": "turn", "steps": ["right", "up"], "ends": [{"from": [1, 1], "to": [2, 0]}]},
            {"actor": 255, "movement": 27, "kind": "turn", "steps": ["up", "up"], "ends": [{"from": [2, 2], "to": [2, 0]}]}
        ])).unwrap();
        let mut laid = (**world.laid.as_ref().unwrap()).clone();
        laid.layers[0].walks = walks;
        world.laid = Some(Arc::new(laid.clone()));
        let goes = |movement: u32, from: Cell, others: &[Cell]| laid.walk_to(&world, "town", 255, movement, from, 3, from, others);
        for others in [&[][..], &[Cell(2, 1)][..]] {
            assert_eq!(goes(23, Cell(1, 1), others), Some(vec![EAST, NORTH]), "the lab's door, {others:?}");
            assert_eq!(goes(27, Cell(2, 2), others), Some(vec![NORTH, NORTH]), "the Center's door, {others:?}");
        }
    }

    /// The story proof of 12-24 (Three Island's bikers): a short list was replayed through one who stood on its cells.
    #[test]
    fn a_scripted_walk_goes_round_one_who_stands_in_its_way() {
        let mut world = laid_world();
        let walks: Vec<Walk> = serde_json::from_value(json!([
            {"actor": 1, "movement": 80, "kind": "short", "steps": ["right", "right"], "ends": [{"from": [0, 1], "to": [2, 1]}]}
        ])).unwrap();
        let mut laid = (**world.laid.as_ref().unwrap()).clone();
        laid.layers[0].walks = walks;
        world.laid = Some(Arc::new(laid.clone()));
        let cells = |others: &[Cell]| {
            laid.walk_to(&world, "town", 1, 80, Cell(0, 1), 3, Cell(4, 3), others).map(|way| way.iter().scan(Cell(0, 1), |at, d| { *at = at.offset(*d); Some(*at) }).collect::<Vec<_>>())
        };
        assert_eq!(cells(&[]), None, "nobody in the way: the list as it is");
        let round = cells(&[Cell(1, 1)]).expect("a way round");
        assert!(!round.contains(&Cell(1, 1)) && round.last() == Some(&Cell(2, 1)), "{round:?}");
        let beside = cells(&[Cell(2, 1)]).expect("a way beside");
        assert!(!beside.contains(&Cell(2, 1)), "{beside:?}");
        // Cinnabar Gym's quiz: the player stands on a cell the list crosses, which is not free either.
        let past = laid.walk_to(&world, "town", 1, 80, Cell(0, 1), 3, Cell(1, 1), &[]).expect("round the player");
        assert!(!past.iter().scan(Cell(0, 1), |at, d| { *at = at.offset(*d); Some(*at) }).any(|c| c == Cell(1, 1)), "{past:?}");
    }

    /// The story proof of 12-24 (the lab, Silph Co., the Sapphire room): the way went into a door and back out, and the walker,
    /// who takes no door, replayed its steps onto people and off the floor.
    #[test]
    fn a_scripted_walker_s_way_takes_no_door() {
        let mut world = laid_world();
        // the house's way back sets one down far from its door: in by the town's door and out again is the short way for a player
        world.maps.iter_mut().find(|m| m.id == "house").unwrap().warps[0].to = Cell(4, 3);
        let floor: Vec<Cell> = (0..4).flat_map(|z| (0..5).map(move |x| Cell(x, z))).filter(|c| world.map("town").terrain_walkable(*c)).collect();
        for &from in &floor {
            for &to in &floor {
                let at = route::At { map: "town".into(), cell: from, elevation: 3 };
                let Some(way) = route::route_round(&world, &at, "town", Some(to), &[]) else { continue };
                let mut on = from;
                for d in &way {
                    on = on.offset(*d);
                    assert!(world.map("town").terrain_walkable(on), "from {from:?} to {to:?} by {way:?} leaves the floor at {on:?}");
                }
                assert_eq!(on, to, "from {from:?} by {way:?}");
            }
        }
    }

    /// FORM.md's `walks[].beside`: the line has more cells than the written ends are for, so one who comes to the player ends beside
    /// him wherever on it he stands.
    #[test]
    fn a_walk_to_the_player_ends_beside_him() {
        let mut world = laid_world();
        let walks: Vec<Walk> = serde_json::from_value(json!([
            {"actor": 1, "movement": 40, "kind": "short", "steps": ["right"], "ends": [{"from": [0, 1], "to": [2, 3]}], "beside": [0, 1]},
            {"actor": 1, "movement": 50, "kind": "turn", "steps": ["up"], "ends": [{"from": [0, 1], "to": [2, 3]}]}
        ])).unwrap();
        let mut laid = (**world.laid.as_ref().unwrap()).clone();
        laid.layers[0].walks = walks;
        world.laid = Some(Arc::new(laid.clone()));
        let goes = |movement: u32, him: Cell| laid.walk_to(&world, "town", 1, movement, Cell(0, 1), 3, him, &[]).unwrap_or_default().iter().fold(Cell(0, 1), |at, d| at.offset(*d));
        assert_eq!((goes(40, Cell(3, 1)), goes(40, Cell(4, 2))), (Cell(3, 2), Cell(4, 3)), "beside him, on whichever cell");
        assert_eq!(goes(50, Cell(3, 1)), Cell(2, 3), "a walk that says none goes to its written end");
    }

    /// S.S. ANNE 2F: BLUE comes to RED from the north on FireRed's maps, where ours has the corridor's wall: the walk played FireRed's
    /// three steps down from his door, through a wall and seven cells short. He comes to another side of RED.
    #[test]
    fn a_walk_to_a_shut_side_of_the_player_ends_on_a_free_side_of_him() {
        let mut world = laid_world();
        let walks: Vec<Walk> = serde_json::from_value(json!([
            {"actor": 1, "movement": 60, "kind": "straight", "steps": ["down"], "ends": [{"from": [0, 1], "to": [2, 3]}], "beside": [0, -9]}
        ])).unwrap();
        let mut laid = (**world.laid.as_ref().unwrap()).clone();
        laid.layers[0].walks = walks;
        world.laid = Some(Arc::new(laid.clone()));
        // (not Cell(4, 3): the town's first person stands north of it in the map's own data, and a way goes round him)
        let him = Cell(1, 3);
        let way = laid.walk_to(&world, "town", 1, 60, Cell(0, 1), 3, him, &[]).expect("a way to him");
        let end = way.iter().fold(Cell(0, 1), |at, d| at.offset(*d));
        assert_eq!((end.0 - him.0).abs() + (end.1 - him.1).abs(), 1, "{way:?}");
    }

    /// Where no way is found on a made place, FireRed's list is played only as far as it is walked: never through a wall.
    #[test]
    fn a_raw_list_with_no_way_ends_ahead_of_a_cell_that_is_not_walked() {
        let mut world = laid_world();
        let walks: Vec<Walk> = serde_json::from_value(json!([
            {"actor": 1, "movement": 90, "kind": "turn", "steps": ["left", "left"], "ends": [{"from": [0, 1], "to": [9, 9]}]}
        ])).unwrap();
        let mut laid = (**world.laid.as_ref().unwrap()).clone();
        laid.layers[0].walks = walks;
        world.laid = Some(Arc::new(laid.clone()));
        let way = |from: Cell| laid.walk_to(&world, "town", 1, 90, from, 3, Cell(4, 3), &[]);
        assert_eq!(way(Cell(0, 1)), Some(vec![]), "its first step leaves the walked cells");
        assert_eq!(way(Cell(1, 1)), Some(vec![WEST]), "one step, then the wall");
    }

    /// pewter-2 and -9: FireRed's list ends walking east, and the walker behind comes in behind; cut straight to its end, the way of
    /// one walked through the other. The made way comes in by the list's last straight run.
    #[test]
    fn a_scripted_walk_comes_in_by_its_list_s_last_straight_run() {
        let mut world = laid_world();
        let walks: Vec<Walk> = serde_json::from_value(json!([
            {"actor": 1, "movement": 95, "kind": "turn", "steps": ["up", "right", "right"], "ends": [{"from": [3, 3], "to": [3, 1]}]},
            {"actor": 1, "movement": 96, "kind": "turn", "steps": ["up"], "ends": [{"from": [3, 3], "to": [3, 1]}]}
        ])).unwrap();
        let mut laid = (**world.laid.as_ref().unwrap()).clone();
        laid.layers[0].walks = walks;
        world.laid = Some(Arc::new(laid.clone()));
        let way = |movement: u32| laid.walk(&world, "town", 1, movement, Cell(3, 3), 3).expect("a way");
        let run = way(95);
        assert_eq!(run.iter().fold(Cell(3, 3), |at, d| at.offset(*d)), Cell(3, 1), "{run:?}");
        assert!(run.ends_with(&[EAST, EAST]), "in from the west, as the list comes: {run:?}");
        assert_eq!(way(96), vec![NORTH, NORTH], "a list with no run is walked as before");
        // (somebody stands on the run: two cinnabar lists and any blocked run are walked by the shortest way, as before)
        let held = laid.walk_to(&world, "town", 1, 95, Cell(3, 3), 3, Cell(4, 3), &[Cell(1, 1)]);
        assert_eq!(held, Some(vec![NORTH, NORTH]), "no way in by the run: the shortest");
    }

    /// Cinnabar Gym's quiz 6: where no way is found, FireRed's own list is not played onto the player: it stops short of him, as his
    /// trainer does on FireRed's map.
    #[test]
    fn a_scripted_walk_with_no_way_stops_short_of_the_player() {
        let mut world = laid_world();
        let walks: Vec<Walk> = serde_json::from_value(json!([
            {"actor": 1, "movement": 90, "kind": "short", "steps": ["right", "right"], "ends": [{"from": [0, 1], "to": [9, 9]}]}
        ])).unwrap();
        let mut laid = (**world.laid.as_ref().unwrap()).clone();
        laid.layers[0].walks = walks;
        world.laid = Some(Arc::new(laid.clone()));
        let way = |him: Cell| laid.walk_to(&world, "town", 1, 90, Cell(0, 1), 3, him, &[]);
        assert_eq!(way(Cell(2, 1)), Some(vec![Cell(1, 0)]), "one step, short of him");
        assert_eq!(way(Cell(1, 1)), Some(vec![]), "he stands where its first step goes");
        assert_eq!(way(Cell(4, 3)), None, "nobody on its cells: the list as it is");
    }

    /// BUG-57e9ab0a: a person a script walks goes round the player, never through his cell (FireRed's RivalExit lists step aside first).
    #[test]
    fn a_scripted_walk_goes_round_the_player() {
        let mut world = laid_world();
        let walks: Vec<Walk> = serde_json::from_value(json!([
            {"actor": 1, "movement": 50, "kind": "turn", "steps": ["up"], "ends": [{"from": [0, 1], "to": [0, 3]}]}
        ])).unwrap();
        let mut laid = (**world.laid.as_ref().unwrap()).clone();
        laid.layers[0].walks = walks;
        world.laid = Some(Arc::new(laid.clone()));
        let him = Cell(0, 2);
        // The story proof of 12-24 (Cinnabar's quiz): a walk whose written end is where he stands ends beside him, never on him.
        let onto = laid.walk_to(&world, "town", 1, 50, Cell(0, 1), 3, Cell(0, 3), &[]).expect("a way beside him");
        assert_ne!(onto.iter().fold(Cell(0, 1), |at, d| at.offset(*d)), Cell(0, 3), "{onto:?}");
        let way = laid.walk_to(&world, "town", 1, 50, Cell(0, 1), 3, him, &[]).expect("a way");
        let mut at = Cell(0, 1);
        for d in way {
            at = at.offset(d);
            assert_ne!(at, him, "through the player");
        }
        assert_eq!(at, Cell(0, 3), "and still to its end");
    }

    /// Wave 0 with the layer on, as far as a library test goes: the real six zones take FireRed's ids and are walked from the bedroom to
    /// Route 1's north end.
    #[test]
    fn the_made_world_with_the_layer_on_is_walked_to_route_1() {
        let folder = made_folder();
        let made = crate::world_zone::read(&folder).unwrap();
        let world = crate::world_zone::places(Some(&folder), &crate::game_data("world.json"), &|_, n| n.always_there()).unwrap();
        let laid = world.laid.as_deref().expect("the folder holds layers");
        let (room, bed) = (laid.place_of(&made.start.0).to_owned(), made.start.1);
        let map = world.map("route1");
        let north = (0..map.height() as i32).find(|y| (0..map.width() as i32).any(|x| map.terrain_walkable(Cell(x, *y)))).unwrap();
        let at = route::At { map: room.clone(), cell: bed, elevation: world.map(&room).elevation(bed) };
        assert!((0..map.width() as i32).any(|x| route::route(&world, &at, "route1", Some(Cell(x, north))).is_some()), "no way from {room} {bed:?} to route1");
        let mut actors = actors::Data::source();
        laid.lay_actors(&mut actors);
        for place in ["pallet", "route1", "home", "bedroom", "rival_home", "lab"] {
            let zone = world.map(place);
            for object in &actors.maps[place].objects {
                assert!(zone.in_bounds(object.at), "{place}: person {} stands past the zone, at {:?}", object.local_id, object.at);
            }
            for coord in &actors.maps[place].coords {
                assert!(zone.terrain_walkable(coord.at), "{place}: the trigger of {} is on a cell nobody walks, {:?}", coord.script, coord.at);
            }
        }
    }

    /// Wave 0's second test as the rules see it, on the made world the setting names with its layers: the ways the story's first six beats
    /// take (names, downstairs, out into Pallet, Oak to the lab, the first Pokemon, the rival) are all there, and every scripted walk's end
    /// is reached from its start. Every way that is missing is listed at once.
    #[test]
    fn the_made_world_with_the_layer_on_has_a_way_through_the_first_six_beats() {
        // Only on a made world of the real files (as before the small world): the walks' ends are read from Let's Go's floor; made floors give none in the lab.
        if crate::world_zone::setting(std::env::var_os(crate::world_zone::SETTING)).is_none() {
            return;
        }
        let folder = made_folder();
        let made = crate::world_zone::read(&folder).unwrap();
        let world = crate::world_zone::places(Some(&folder), &crate::game_data("world.json"), &|_, n| n.always_there()).unwrap();
        let laid = world.laid.as_deref().expect("the folder holds layers");
        let mut actors = actors::Data::source();
        laid.lay_actors(&mut actors);
        let mut missing: Vec<String> = Vec::new();
        let mut way = |what: &str, from: (&str, Cell), to: &str, cell: Option<Cell>| {
            let at = route::At { map: from.0.to_owned(), cell: from.1, elevation: world.map(from.0).elevation(from.1) };
            if !(from.0 == to && cell == Some(from.1)) && route::route(&world, &at, to, cell).is_none() {
                missing.push(format!("{what}: no way from {} {:?} to {to} {cell:?}", from.0, from.1));
            }
        };
        // Where a way from `place` into `other` sets one down.
        let arrival = |place: &str, other: &str| world.map(place).warps.iter().find(|w| w.map == other).map(|w| w.to).unwrap_or_else(|| panic!("{place} has no way into {other}"));
        let bed = (laid.place_at(&made.start.0, made.start.1).to_owned(), made.start.1);
        way("beat 2 downstairs", (&bed.0, bed.1), "home", None);
        way("beat 2 upstairs again", ("home", arrival(&bed.0, "home")), &bed.0, None);
        way("beat 3 out into Pallet", ("home", arrival(&bed.0, "home")), "pallet", None);
        let outside = arrival("home", "pallet");
        for coord in &actors.maps["pallet"].coords {
            way("beat 4 Oak's line", ("pallet", outside), "pallet", Some(coord.at));
        }
        way("beat 4 into the lab", ("pallet", outside), "lab", None);
        let inside = arrival("pallet", "lab");
        for object in actors.maps["lab"].objects.iter().filter(|o| (5..=7).contains(&o.local_id)) {
            way("beat 5 a first Pokemon", ("lab", inside), "lab", Some(object.at.offset(SOUTH)));
        }
        for coord in &actors.maps["lab"].coords {
            way("beat 6 the rival's line", ("lab", inside), "lab", Some(coord.at));
        }
        way("beat 6 out again", ("lab", inside), "pallet", None);
        // (`way` holds `missing` to the end: what is found without it is kept apart.)
        let mut oak_missing: Vec<String> = Vec::new();
        // Oak cannot be walked around: with his two scripts' cells shut there is no way from the door to Pallet's north edge (a
        // neighbouring trigger of another script in his line leaves a gap in it).
        let pallet = world.map("pallet");
        let oaks: Vec<&actors::Coord> = actors.maps["pallet"].coords.iter().filter(|c| c.script.contains("OakTrigger")).collect();
        let shut: std::collections::HashSet<Cell> = oaks.iter().map(|c| c.at).collect();
        let cells = (0..pallet.height() as i32).flat_map(|y| (0..pallet.width() as i32).map(move |x| Cell(x, y)));
        let north = cells.filter(|c| pallet.terrain_walkable(*c)).map(|c| c.1).min().expect("Pallet is walked");
        let (mut seen, mut next) = (std::collections::HashSet::from([outside]), vec![outside]);
        while let Some(at) = next.pop() {
            for step in [crate::NORTH, SOUTH, crate::EAST, crate::WEST] {
                let to = at.offset(step);
                if pallet.terrain_walkable(to) && !shut.contains(&to) && seen.insert(to) {
                    next.push(to);
                }
            }
        }
        if let Some(gap) = seen.iter().filter(|c| c.1 == north).min_by_key(|c| c.0) {
            oak_missing.push(format!("beat 4 Oak's line: walked around, out north at {gap:?}"));
        }
        // And on every cell of it he comes to stand beside the player (FireRed's own two approaches, by their offsets in field.json).
        let oak = actors.maps["pallet"].objects.iter().find(|o| o.local_id == 3).expect("Oak").at;
        for coord in &oaks {
            let approach = if coord.script.contains("Left") { 23870 } else { 23879 };
            let end = laid.walk_to(&world, "pallet", 3, approach, oak, pallet.elevation(oak), coord.at, &[]).map(|way| end_of(oak, &way));
            if end.is_none_or(|e| (e.0 - coord.at.0).abs() + (e.1 - coord.at.1).abs() != 1) {
                oak_missing.push(format!("beat 4 Oak's approach for the cell {:?}: he stops at {end:?}", coord.at));
            }
        }
        for place in ["pallet", "lab", "home", "rival_home"] {
            for walk in laid.layers.iter().filter(|l| l.firered == place).flat_map(|l| &l.walks).filter(|w| w.kind != "still") {
                for end in &walk.ends {
                    way(&format!("walk {} of actor {}", walk.movement, walk.actor), (place, end.from), place, Some(end.to));
                }
            }
        }
        // Seat 3's list (reports/w0-beats-1223.md): who stands turned which way, by FireRed's movement type (7 north, 8 south, 9 west).
        for (place, id, way) in [("home", 1, 0x09), ("pallet", 3, 0x07), ("rival_home", 2, 0x08), ("lab", 4, 0x08), ("lab", 5, 0x08), ("lab", 6, 0x08),
            ("lab", 7, 0x08), ("lab", 8, 0x08), ("lab", 9, 0x08), ("lab", 10, 0x08)] {
            let turned = actors.maps[place].objects.iter().find(|o| o.local_id == id).map(|o| o.movement);
            if turned != Some(way) {
                oak_missing.push(format!("{place}: person {id} is turned by {turned:?}, the list says {way}"));
            }
        }
        // Each of the three balls lies on something: the table, or the stand the maker makes under the third.
        for ball in actors.maps["lab"].objects.iter().filter(|o| (5..=7).contains(&o.local_id)) {
            if world.map("lab").terrain_walkable(ball.at) {
                oak_missing.push(format!("beat 5: the ball {} at {:?} lies on open floor, with no stand", ball.local_id, ball.at));
            }
        }
        missing.extend(oak_missing);
        assert!(missing.is_empty(), "{}", missing.join("\n"));
    }

    /// Pewter's two guides take the player along: each pair of walks its script starts together, as the layer's ends have them. Both are
    /// found, neither ends on the other, they are never on one cell at one step nor pass through each other, and they arrive within two
    /// steps of each other. It runs where FR3D_WORLD_ZONES names a made world that holds Pewter.
    /// Where a walk ends: `way` is its steps' directions (route::route), not cells.
    fn end_of(from: Cell, way: &[Cell]) -> Cell {
        way.iter().fold(from, |at, step| at.offset(*step))
    }

    #[test]
    fn the_made_worlds_guides_walk_beside_the_player() {
        // Only on a made world of the real files (as before the small world): the walks' ends are read from Let's Go's floor; on made floors the guides meet.
        if crate::world_zone::setting(std::env::var_os(crate::world_zone::SETTING)).is_none() {
            return;
        }
        let folder = made_folder();
        let world = crate::world_zone::places(Some(&folder), &crate::game_data("world.json"), &|_, n| n.always_there()).unwrap();
        let laid = world.laid.as_deref().expect("the folder holds layers");
        let Some(layer) = laid.layers.iter().find(|l| l.firered == "pewter") else {
            eprintln!("skipped: this made world has no Pewter");
            return;
        };
        // (the player's movement, the guide's local id, its movement: FireRed's own offsets in field.json)
        const PAIRS: [(u32, u16, u32); 11] = [(25229, 5, 25391), (25294, 5, 25457), (25341, 5, 25505), (25798, 5, 26059), (25861, 5, 26123), (25925, 5, 26188), (25990, 5, 26254), (26508, 2, 26536), (26563, 2, 26591), (26618, 2, 26646), (26673, 2, 26701)];
        let map = world.map("pewter");
        let ends = |actor: u16, movement: u32| layer.walks.iter().find(|w| w.actor == actor && w.movement == movement).map_or_else(Vec::new, |w| w.ends.clone());
        let path = |actor: u16, movement: u32, from: Cell| laid.walk(&world, "pewter", actor, movement, from, map.elevation(from));
        let mut wrong: Vec<String> = Vec::new();
        for (mine, guide, theirs) in PAIRS {
            for end in ends(255, mine) {
                let Some(beside) = ends(guide, theirs).into_iter().min_by_key(|e| (e.from.0 - end.from.0).abs() + (e.from.1 - end.from.1).abs()) else {
                    wrong.push(format!("{mine}/{theirs}: the guide's walk has no end"));
                    continue;
                };
                let (Some(me), Some(them)) = (path(255, mine, end.from), path(guide, theirs, beside.from)) else {
                    wrong.push(format!("{mine}/{theirs}: a walk is not found from {:?} and {:?}", end.from, beside.from));
                    continue;
                };
                if me.len().abs_diff(them.len()) > 2 {
                    wrong.push(format!("{mine}/{theirs}: {} steps beside {}", me.len(), them.len()));
                }
                if end_of(end.from, &me) == end_of(beside.from, &them) {
                    wrong.push(format!("{mine}/{theirs}: both end on {:?}", end_of(end.from, &me)));
                }
                let (mut a, mut b) = (end.from, beside.from);
                for i in 0..me.len().max(them.len()) {
                    let (next_a, next_b) = (me.get(i).map_or(a, |s| a.offset(*s)), them.get(i).map_or(b, |s| b.offset(*s)));
                    if next_a == next_b || (next_a, next_b) == (b, a) {
                        wrong.push(format!("{mine}/{theirs}: they meet at step {i}, {next_a:?}"));
                        break;
                    }
                    (a, b) = (next_a, next_b);
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    /// Oak stops the player at Pallet's north way and walks him to the lab. On each cell of that line: it is one of Oak's two events (not a
    /// neighbouring trigger of another script), Oak's approach ends beside the player, and the two walks to the lab never put them on one
    /// cell or through each other.
    #[test]
    fn the_made_worlds_oak_comes_beside_the_player_and_leads_him() {
        let folder = made_folder();
        let world = crate::world_zone::places(Some(&folder), &crate::game_data("world.json"), &|_, n| n.always_there()).unwrap();
        let laid = world.laid.as_deref().expect("the folder holds layers");
        let layer = laid.layers.iter().find(|l| l.firered == "pallet").expect("Pallet is laid");
        let line = layer.triggers.iter().find(|t| t.events.iter().any(|e| e == "trigger:12,1")).expect("Oak's line");
        let map = world.map("pallet");
        let oak = layer.cells["npc:3"];
        let path = |actor: u16, movement: u32, from: Cell| laid.walk(&world, "pallet", actor, movement, from, map.elevation(from)).unwrap_or_default();
        let near = |a: Cell, b: Cell| (a.0 - b.0).abs() + (a.1 - b.1).abs();
        let mut wrong: Vec<String> = Vec::new();
        for (k, &player) in line.cells.iter().enumerate() {
            let event = line.events[super::line_event(k, line.events.len(), line.cells.len())].as_str();
            // (Oak's approach, his walk to the lab and the player's: FireRed's own offsets in field.json)
            let (approach, lead, follow) = match event {
                "trigger:12,1" => (23870, 23889, 23933),
                "trigger:13,1" => (23879, 23909, 23952),
                other => {
                    wrong.push(format!("{player:?}: the line's cell is {other}'s, not Oak's"));
                    continue;
                }
            };
            let approached = laid.walk_to(&world, "pallet", 3, approach, oak, map.elevation(oak), player, &[]).unwrap_or_default();
            if approached.is_empty() {
                wrong.push(format!("{player:?}: Oak's approach is not found"));
                continue;
            }
            let beside = end_of(oak, &approached);
            if near(beside, player) != 1 {
                wrong.push(format!("{player:?}: Oak stops at {beside:?}, not beside the player"));
                continue;
            }
            let (them, me) = (path(3, lead, beside), path(255, follow, player));
            if them.is_empty() || me.is_empty() {
                wrong.push(format!("{player:?}: a walk to the lab is not found"));
                continue;
            }
            let (mut a, mut b) = (player, beside);
            for i in 0..me.len().max(them.len()) {
                let (next_a, next_b) = (me.get(i).map_or(a, |s| a.offset(*s)), them.get(i).map_or(b, |s| b.offset(*s)));
                if next_a == next_b || (next_a, next_b) == (b, a) {
                    wrong.push(format!("{player:?}: they meet at step {i}, {next_a:?}"));
                    break;
                }
                (a, b) = (next_a, next_b);
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    /// After the first battle: one wakes before Mom in the made home, and Route 1 lets one through to its north end with the parcel not yet
    /// fetched (FireRed stops nobody there: no step script of Route 1's).
    #[test]
    fn the_made_world_wakes_before_mom_and_route_1_is_open() {
        let folder = made_folder();
        let world = crate::world_zone::places(Some(&folder), &crate::game_data("world.json"), &|_, n| n.always_there()).unwrap();
        let laid = world.laid.as_deref().expect("the folder holds layers");
        let (place, wake) = world.respawn(1).expect("Pallet's heal place");
        let home = world.map("home");
        assert_eq!(place, "home");
        let mut actors = actors::Data::source();
        laid.lay_actors(&mut actors);
        let mom = actors.maps["home"].objects.iter().find(|o| o.local_id == 1).expect("Mom").at;
        assert!(home.terrain_walkable(wake), "one wakes on the floor: {wake:?}");
        assert_eq!(mom, wake.offset(crate::NORTH), "before Mom, she to the north");
        assert!(actors.maps["route1"].coords.is_empty(), "nothing fires on a step on Route 1");
        let lab_door = world.map("lab").warps.iter().find(|w| w.map == "pallet").expect("the lab's way out").to;
        let route = world.map("route1");
        let north = (0..route.height() as i32).find(|y| (0..route.width() as i32).any(|x| route.terrain_walkable(Cell(x, *y)))).unwrap();
        let at = route::At { map: "pallet".to_owned(), cell: lab_door, elevation: world.map("pallet").elevation(lab_door) };
        assert!((0..route.width() as i32).any(|x| route::route(&world, &at, "route1", Some(Cell(x, north))).is_some()), "from the lab's door to Route 1's north end");
    }

    /// Wave 2's first places beyond the six, on a made world that holds them: from Route 1's north end into Viridian City, into its Center
    /// to the nurse across her counter, and on into Route 2 (one map though Let's Go cuts it in two, D-1535).
    #[test]
    fn the_made_world_is_walked_from_route_1_into_viridian_to_the_nurse_and_on_to_route_2() {
        let folder = made_folder();
        let world = crate::world_zone::places(Some(&folder), &crate::game_data("world.json"), &|_, n| n.always_there()).unwrap();
        let has = |id: &str| world.maps.iter().any(|m| m.id == id);
        if !["route1", "viridian", "viridian_center", "route2"].iter().all(|id| has(id)) {
            eprintln!("skipped: {} holds no Viridian City", folder.display());
            return;
        }
        let map = world.map("route1");
        let start = (0..map.height() as i32).flat_map(|y| (0..map.width() as i32).map(move |x| Cell(x, y))).find(|c| map.terrain_walkable(*c)).unwrap();
        let way = |from: (&str, Cell), to: &str, cell: Option<Cell>| {
            let at = route::At { map: from.0.to_owned(), cell: from.1, elevation: world.map(from.0).elevation(from.1) };
            assert!(route::route(&world, &at, to, cell).is_some(), "no way from {} {:?} to {to} {cell:?}", from.0, from.1);
        };
        way(("route1", start), "viridian", None);
        let door = world.map("viridian").warps.iter().find(|w| w.map == "viridian_center").expect("Viridian City has no door to its Center");
        let inside = door.to;
        let nurse = world.map("viridian_center").npcs.iter().find(|n| n.graphics == "OBJ_EVENT_GFX_NURSE").expect("the Center has its nurse");
        let (counter, stand) = (nurse.at.offset(SOUTH), nurse.at.offset(SOUTH).offset(SOUTH));
        assert_eq!(world.map("viridian_center").behavior(counter), crate::MB_COUNTER, "she is talked to across the counter");
        way(("viridian_center", inside), "viridian_center", Some(stand));
        way(("viridian_center", inside), "viridian", None);
        way(("viridian", door.at), "route2", None);
    }

    #[test]
    fn each_cell_of_a_trigger_line_fires_its_own_event_s_script() {
        let coord = |x: i32, script: &str| json!({"at": [x, 1], "elevation": 3, "variable": 0, "value": 0, "script": script});
        let mut data: actors::Data = serde_json::from_value(json!({"revision": "", "inanimate": [], "maps": {"town": {
            "number": [0, 0], "script": "", "objects": [], "coords": [coord(2, "Left"), coord(3, "Right")], "hidden": []}}})).unwrap();
        let mut laid = Laid::default();
        laid.layers = serde_json::from_value(json!([{"zone": "mt", "firered": "town", "triggers": [{"events": ["trigger:2,1", "trigger:3,1"], "cells": [[1, 0], [2, 0], [3, 0]]}]}])).unwrap();
        laid.lay_actors(&mut data);
        let mut cells: Vec<(i32, &str)> = data.maps["town"].coords.iter().map(|c| (c.at.0, c.script.as_str())).collect();
        cells.sort();
        assert_eq!(cells, [(1, "Left"), (2, "Right"), (3, "Right")], "a line shorter than twice FireRed's: each event its own row in order, the rest the last's");
    }

    /// A place of our own (OWN_PLACES: the Safari Zone's meadow) has no script of FireRed's: the entry asks find none, instead of an
    /// error every frame that held the player on arrival for good.
    #[test]
    fn a_place_of_our_own_has_no_entry_script_to_miss() {
        let mut laid = Laid::default();
        laid.layers = serde_json::from_value(serde_json::Value::Array(OWN_PLACES.iter().map(|p| json!({"zone": "mm", "firered": p.0})).collect())).unwrap();
        let mut data = actors::Data::source();
        laid.lay_actors(&mut data);
        let state = crate::core::State::new(&crate::core::Data::source(), 1, 2);
        let scripts = crate::field::Data::source();
        for (own, _) in OWN_PLACES {
            for tag in 1..=5 {
                assert_eq!(data.table(&scripts, own, tag, &state), Ok(None), "{own}: table {tag}");
            }
            assert_eq!(data.frame_scenes(&scripts, own), Ok(Vec::new()), "{own}: its frame table");
        }
    }

    #[test]
    fn the_actor_data_moves_by_the_same_table() {
        let object = |id: u16, x: i32| json!({"local_id": id, "at": [x, 0], "elevation": 3, "flag": 0, "movement": 0, "graphics": "", "script": "", "trainer_type": 0, "trainer_sight": 0});
        let coord = |x: i32, y: i32| json!({"at": [x, y], "elevation": 3, "variable": 0, "value": 0, "script": "Line"});
        let mut data: actors::Data = serde_json::from_value(json!({"revision": "", "inanimate": [], "maps": {"town": {
            "number": [0, 0], "script": "", "objects": [object(1, 2), object(2, 3)], "coords": [coord(2, 1), coord(3, 1)],
            "hidden": [{"at": [6, 0], "elevation": 3, "item": "POTION", "flag": 1, "quantity": 1, "underfoot": false}]}}})).unwrap();
        let mut laid = Laid::default();
        laid.layers = serde_json::from_value(json!([{"zone": "mt", "firered": "town", "cells": {"npc:1": [4, 2], "trigger:2,1": [1, 0]},
            "triggers": [{"events": ["trigger:2,1", "trigger:3,1"], "cells": [[1, 0], [2, 0], [3, 0]]}]}])).unwrap();
        laid.known.insert("town".into(), vec![(Cell(8, 0), Cell(3, 3))]);
        laid.lay_actors(&mut data);
        let town = &data.maps["town"];
        assert_eq!(town.objects.iter().map(|o| o.at).collect::<Vec<_>>(), [Cell(4, 2), Cell(5, 2)], "person 2 by person 1's offset");
        assert_eq!(town.hidden[0].at, Cell(1, 3), "by the nearest event, the named one");
        let mut cells: Vec<Cell> = town.coords.iter().map(|c| c.at).collect();
        cells.sort_by_key(|c| (c.1, c.0));
        assert_eq!(cells, [Cell(1, 0), Cell(2, 0), Cell(3, 0)], "each cell of the line once, and none of FireRed's");
        assert!(town.coords.iter().all(|c| c.script == "Line"));
    }

    /// A place of two grids keeps how far its second grid's keeper stands off her cell.
    #[test]
    fn a_keeper_s_offset_is_read_and_kept_from_a_second_grid() {
        let mut first: Layer = serde_json::from_str(r#"{"zone": "mt", "firered": "town"}"#).unwrap();
        let second: Layer = serde_json::from_str(r#"{"zone": "mr", "firered": "town", "off": {"npc:1": [-0.5, 0]}}"#).unwrap();
        absorb(&mut first, second, Cell(0, 5));
        let laid = Laid { layers: vec![first], ..Default::default() };
        assert_eq!((laid.off("town", 1), laid.off("town", 2), laid.off("mr", 1)), ([-0.5, 0.], [0., 0.], [0., 0.]));
    }

    /// BUG-5e1a7c3d: a layer says who sits, from a place's second grid as from its first.
    #[test]
    fn who_sits_is_read_and_kept_from_a_second_grid() {
        let mut first: Layer = serde_json::from_str(r#"{"zone": "mt", "firered": "town", "sits": ["npc:2"]}"#).unwrap();
        let second: Layer = serde_json::from_str(r#"{"zone": "mr", "firered": "town", "sits": ["npc:3"]}"#).unwrap();
        absorb(&mut first, second, Cell(0, 5));
        let laid = Laid { layers: vec![first], ..Default::default() };
        assert_eq!([1, 2, 3].map(|id| laid.sits("town", id)), [false, true, true]);
        assert!(!laid.sits("mr", 2));
    }

    /// D-1743: a cut tree stands as Let's Go's does, turned and off its cell's middle, also from a place's second grid.
    #[test]
    fn a_cut_tree_s_turn_and_place_are_read_and_move_with_its_grid() {
        let mut first: Layer = serde_json::from_str(r#"{"zone": "mt", "firered": "town"}"#).unwrap();
        let second: Layer = serde_json::from_str(r#"{"zone": "mr", "firered": "town", "poses": [{"cell": [20, 15], "turn": 90, "off": [-0.25, -0.5]}]}"#).unwrap();
        absorb(&mut first, second, Cell(0, 5));
        let laid = Laid { layers: vec![first], ..Default::default() };
        assert_eq!(laid.pose("town", Cell(20, 20)), ([-0.25, -0.5], std::f32::consts::FRAC_PI_2));
        assert_eq!((laid.pose("town", Cell(20, 15)), laid.pose("mr", Cell(20, 20))), (([0., 0.], 0.), ([0., 0.], 0.)), "a tree with no row stands as it did");
    }

    #[test]
    fn a_layer_names_where_a_thing_is_drawn() {
        let layer: Layer = serde_json::from_str(r#"{"zone": "mr", "firered": "lab", "shown": {"npc:7": [16.8, 0.49, 11.5]}}"#).unwrap();
        let laid = Laid { layers: vec![layer], ..Default::default() };
        assert_eq!(laid.shown("lab", 7), Some([16.8, 0.49, 11.5]));
        assert_eq!((laid.shown("lab", 6), laid.shown("mr", 7)), (None, None));
    }

    /// The made world a test walks: the one FR3D_WORLD_ZONES names, else the small one kept with the tests (twelve places on made-up
    /// floors, tools/letsgo/layers/small_world.py), so these are never skipped.
    fn made_folder() -> std::path::PathBuf {
        crate::world_zone::setting(std::env::var_os(crate::world_zone::SETTING))
            .unwrap_or_else(|| std::path::Path::new(crate::PROJECT_ROOT).join("tests").join("fixtures").join("made-world"))
    }

    /// Things drawn closer together than their cells (three balls on one table): whoever faces one stands in front of the one drawn there.
    #[test]
    fn one_facing_a_thing_drawn_off_its_cell_stands_in_front_of_it() {
        let layer: Layer = serde_json::from_str(r#"{"zone": "mr", "firered": "lab", "cells": {"npc:5": [15, 11], "npc:6": [16, 11], "npc:7": [17, 11]},
            "shown": {"npc:5": [15.19, 0.5, 11.51], "npc:6": [15.84, 0.5, 11.51], "npc:7": [19.5, 0.5, 11.51]}}"#).unwrap();
        let laid = Laid { layers: vec![layer], ..Default::default() };
        let near = |a: (f32, f32), b: (f32, f32)| assert!((a.0 - b.0).abs() < 0.001 && (a.1 - b.1).abs() < 0.001, "{a:?} is not {b:?}");
        near(laid.aside("lab", Cell(15, 12), Cell(0, -1)), (-0.31, 0.));
        near(laid.aside("lab", Cell(16, 12), Cell(0, -1)), (-0.66, 0.));
        // Never more than a cell aside.
        near(laid.aside("lab", Cell(17, 12), Cell(0, -1)), (1., 0.));
        // Across his facing only: from the table's end he stands where the thing is, or stays.
        near(laid.aside("lab", Cell(14, 11), Cell(1, 0)), (0., 0.01));
        // Facing nothing of this, or in another place.
        near(laid.aside("lab", Cell(16, 12), Cell(0, 1)), (0., 0.));
        near(laid.aside("mr", Cell(16, 12), Cell(0, -1)), (0., 0.));
    }

    /// The checks that only a made world of the real files can hold: its Centers' healing machines and Let's Go's own lab floor. Where none
    /// is named they return at once, and this one line says how many did.
    #[test]
    fn the_made_world_checks_that_need_the_real_files_are_counted() {
        const REAL_ONLY: [&str; 6] = ["the Centers' nurse, PC and healing machine", "the lab's rival battle", "the clerks' counters",
            "the guides' walks", "the first six beats' ways",
            "every lift's landing"];
        if crate::world_zone::setting(std::env::var_os(crate::world_zone::SETTING)).is_none() {
            // (written to the stream itself: a passing test's eprintln is not shown)
            use std::io::Write;
            let _ = writeln!(std::io::stderr(), "\n{} made-world checks were NOT run, {} names no made world of the real files: {}",
                REAL_ONLY.len(), crate::world_zone::SETTING, REAL_ONLY.join(", "));
        }
    }

    /// The made world a test walks (made_folder), laid as the game lays it: its folder, its places and FireRed's people moved onto them.
    fn made_laid() -> (std::path::PathBuf, World, actors::Data) {
        let folder = made_folder();
        let world = crate::world_zone::places(Some(&folder), &crate::game_data("world.json"), &|_, n| n.always_there()).unwrap();
        let mut actors = actors::Data::source();
        world.laid.as_deref().expect("the folder holds layers").lay_actors(&mut actors);
        (folder, world, actors)
    }

    /// Every floor each of the four lifts rides to: the player comes out on that floor's own door into the lift (`setdynamicwarp`'s
    /// cell, moved as the field moves it). It runs where FR3D_WORLD_ZONES names a made world of the real files.
    #[test]
    fn every_lift_lands_at_its_own_door_on_every_floor() {
        if crate::world_zone::setting(std::env::var_os(crate::world_zone::SETTING)).is_none() {
            return;
        }
        let world = crate::world_zone::places(Some(&made_folder()), &crate::game_data("world.json"), &|_, n| n.always_there()).unwrap();
        // (the floor and the cell pokefirered's lift script names for it)
        const STORE: [(&str, i32, i32); 5] = [("celadon_dept_store_1f", 6, 1), ("celadon_dept_store_2f", 6, 1), ("celadon_dept_store_3f", 6, 1),
            ("celadon_dept_store_4f", 6, 1), ("celadon_dept_store_5f", 6, 1)];
        const HIDEOUT: [(&str, i32, i32); 3] = [("rocket_hideout_b1f", 24, 25), ("rocket_hideout_b2f", 28, 16), ("rocket_hideout_b4f", 20, 23)];
        const SILPH: [(&str, i32, i32); 11] = [("silph_co_1f", 22, 3), ("silph_co_2f", 22, 3), ("silph_co_3f", 22, 3), ("silph_co_4f", 22, 3),
            ("silph_co_5f", 22, 3), ("silph_co_6f", 20, 3), ("silph_co_7f", 23, 3), ("silph_co_8f", 22, 3), ("silph_co_9f", 24, 3),
            ("silph_co_10f", 13, 3), ("silph_co_11f", 13, 3)];
        const TOWER: [(&str, i32, i32); 2] = [("trainer_tower_lobby", 17, 8), ("trainer_tower_roof", 13, 5)];
        let lifts: [(&str, &[(&str, i32, i32)]); 4] = [("celadon_dept_store_elevator", &STORE), ("rocket_hideout_elevator", &HIDEOUT),
            ("silph_co_elevator", &SILPH), ("trainer_tower_elevator", &TOWER)];
        let wrong: Vec<String> = lifts.iter().flat_map(|(lift, floors)| floors.iter().filter_map(|&(floor, x, y)| {
            let at = world.zone_cell(floor, Cell(x, y));
            let doors: Vec<Cell> = world.maps.iter().filter(|m| m.id == floor).flat_map(|m| &m.warps).filter(|w| w.map == *lift).map(|w| w.at).collect();
            (!doors.contains(&at)).then(|| format!("{floor}: the ride ends at {at:?}, the floor's door into the lift is at {doors:?}"))
        }).collect::<Vec<_>>()).collect();
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    /// The laid places, in order.
    fn laid_places(world: &World) -> std::collections::BTreeSet<&str> {
        world.laid.as_deref().map(|l| l.layers.iter().map(|l| l.firered.as_str()).collect()).unwrap_or_default()
    }

    /// The arrival hold ends only when the entry asks answer (field_screen.rs): an error there held the player where he came in,
    /// for good. So every place the world lays answers them, one that has no script of FireRed's with none.
    #[test]
    fn every_made_place_answers_its_entry_asks() {
        let world = crate::world_zone::places(Some(&made_folder()), &crate::game_data("world.json"), &|_, n| n.always_there()).unwrap();
        let mut data = actors::Data::source();
        world.laid.as_deref().expect("the folder holds layers").lay_actors(&mut data);
        let (state, scripts) = (crate::core::State::new(&crate::core::Data::source(), 1, 2), crate::field::Data::source());
        let held: Vec<String> = laid_places(&world).into_iter()
            .flat_map(|place| (1..=5).filter_map(|tag| data.table(&scripts, place, tag, &state).err().map(|e| format!("{place}, table {tag}: {e}"))).collect::<Vec<_>>())
            .collect();
        assert!(held.is_empty(), "{}", held.join("\n"));
    }

    /// Every place loads: each zone alone, then each layer alone on the whole world (so one run names every place that fails, where the
    /// game's loader stops at the first), then all together; and every way's far side is a walked cell.
    #[test]
    fn the_made_world_loads_every_place_and_every_way_has_its_far_side() {
        let folder = made_folder();
        let made = crate::world_zone::read(&folder).unwrap();
        let layers = read(&folder).unwrap();
        let present = crate::world_zone::PresentPlaces(crate::game_data("world.json"));
        let present = PlaceSource::world(&present, &|_, n| n.always_there()).unwrap();
        let heal: HashMap<String, Cell> = made.zones.iter().filter_map(|z| z.spots.iter().find(|s| s.kind == "heal").map(|s| (z.zone.clone(), s.cell))).collect();
        let facing: HashMap<String, Side> = made.zones.iter().flat_map(|z| z.spots.iter().filter_map(|s| s.facing.map(|f| (s.id.clone(), f)))).collect();
        let zones = PlaceSource::world(&ZonePlaces(made.zones), &|_, n| n.always_there()).unwrap_or_else(|e| panic!("the zones alone do not load: {e}"));
        let mut faults: Vec<String> = layers.iter()
            .filter_map(|layer| lay(zones.clone(), vec![layer.clone()], &present, &heal, &facing).err().map(|e| format!("{} ({}): {e}", layer.firered, layer.zone)))
            .collect();
        match lay(zones, layers, &present, &heal, &facing) {
            Err(e) => faults.push(format!("all together: {e}")),
            Ok(world) => {
                for place in laid_places(&world) {
                    let Some(map) = world.maps.iter().find(|m| m.id == place) else {
                        faults.push(format!("{place}: laid, and no map has its id"));
                        continue;
                    };
                    for warp in &map.warps {
                        match world.maps.iter().find(|m| m.id == warp.map) {
                            None => faults.push(format!("{place}: the way at {:?} leads to {}, which is no map", warp.at, warp.map)),
                            Some(to) if !to.terrain_walkable(warp.to) => faults.push(format!("{place}: the way at {:?} sets one on {} {:?}, not walked", warp.at, warp.map, warp.to)),
                            Some(_) => {}
                        }
                    }
                }
                // A heal place on a laid place wakes him on that zone (D-1538); one on a place with no layer is only said.
                for (index, heal) in present.respawns.iter().enumerate() {
                    match heal.map.as_deref().filter(|m| laid_places(&world).contains(m)) {
                        Some(place) => faults.extend(world.respawn(index as u16 + 1).err().map(|e| format!("{place}: {e}"))),
                        None => eprintln!("heal place {} on {:?}: no layer", index + 1, heal.map),
                    }
                }
                eprintln!("{} places laid", laid_places(&world).len());
            }
        }
        assert!(faults.is_empty(), "{} fault(s):\n{}", faults.len(), faults.join("\n"));
    }

    /// `faces` turns the person it names; a standing trainer takes its spot's facing; one who looks about keeps his own way.
    #[test]
    fn faces_and_a_trainers_spot_turn_the_people_they_name() {
        let object = |id: u16, trainer: u8, movement: u8| json!({"local_id": id, "at": [id, 0], "elevation": 3, "flag": 0, "movement": movement, "graphics": "", "script": "", "trainer_type": trainer, "trainer_sight": 3});
        let mut data: actors::Data = serde_json::from_value(json!({"revision": "", "inanimate": [], "maps": {"town": {
            "number": [0, 0], "script": "", "objects": [object(1, 0, 0x08), object(2, 1, 0x08), object(3, 1, 0x01)], "coords": [], "hidden": []}}})).unwrap();
        let turned = HashMap::from([(1, (Side::North, true)), (2, (Side::West, false)), (3, (Side::East, false))]);
        turn(data.maps.get_mut("town").unwrap(), Some(&turned), &HashMap::from([("npc:2".to_owned(), 4u8)]), &[]);
        let sight: Vec<u8> = data.maps["town"].objects.iter().take(3).map(|o| o.trainer_sight).collect();
        assert_eq!(sight[1], 4, "the layer's reach: he sees to the far rail");
        assert_eq!(sight[0], sight[2], "the others keep FireRed's");
        assert_eq!(data.maps["town"].objects.iter().map(|o| o.movement).collect::<Vec<_>>(), [0x07, 0x09, 0x01]);
    }

    /// A standing trainer of a made map sees at least the cell before him: one who faces a shut cell never challenges. Names every one.
    #[test]
    fn the_made_worlds_standing_trainers_face_a_walked_cell() {
        let (_, world, actors) = made_laid();
        let mut faults = Vec::new();
        for place in laid_places(&world) {
            let (Some(map), Some(people)) = (world.maps.iter().find(|m| m.id == place), actors.maps.get(place)) else { continue };
            for o in people.objects.iter().filter(|o| o.trainer_type != 0 && o.trainer_sight > 0) {
                let side = match o.movement {
                    0x07 => NORTH,
                    0x08 => SOUTH,
                    0x09 => WEST,
                    0x0a => EAST,
                    _ => continue,
                };
                if !map.terrain_walkable(o.at.offset(side)) {
                    faults.push(format!("{place}: trainer {} at {:?} faces the shut cell {:?}", o.local_id, o.at, o.at.offset(side)));
                }
            }
        }
        assert!(faults.is_empty(), "{}", faults.join("\n"));
    }

    /// Where one stands to be served by a person behind a counter: two cells from him, the counter between, and there is a way there from
    /// where the place's first door sets one down.
    fn served(world: &World, place: &str, at: Cell) -> bool {
        let map = world.map(place);
        let Some(door) = map.warps.first() else { return false };
        // One comes in on the door's own cell.
        let inside = door.at;
        let from = route::At { map: place.to_owned(), cell: inside, elevation: map.elevation(inside) };
        [NORTH, SOUTH, WEST, EAST].into_iter().any(|d| {
            let (between, stand) = (at.offset(d), at.offset(d).offset(d));
            map.in_bounds(stand) && map.behavior(between) == crate::MB_COUNTER && map.terrain_walkable(stand) && route::route(world, &from, place, Some(stand)).is_some()
        })
    }

    /// Every made Center: the nurse across her counter; the PC where the layer's `pc` says, used from the cell south of it; the healing
    /// machine's piece with its three steps, `l`, `r`, `s`. Names every Center that lacks one.
    #[test]
    fn the_made_worlds_centers_have_their_nurse_their_pc_and_their_healing_machine() {
        // (a healing machine is a made model: only the real files hold one)
        if crate::world_zone::setting(std::env::var_os(crate::world_zone::SETTING)).is_none() {
            return;
        }
        let (folder, world, _) = made_laid();
        let laid = world.laid.as_deref().unwrap();
        let (mut faults, mut centers) = (Vec::new(), 0);
        for place in laid_places(&world) {
            let Some(map) = world.maps.iter().find(|m| m.id == place) else { continue };
            let Some(nurse) = map.npcs.iter().find(|n| n.graphics == "OBJ_EVENT_GFX_NURSE") else { continue };
            centers += 1;
            if !served(&world, place, nurse.at) {
                faults.push(format!("{place}: the nurse at {:?} is not reached across a counter", nurse.at));
            }
            let pc = (0..map.height() as i32).flat_map(|y| (0..map.width() as i32).map(move |x| Cell(x, y))).find(|c| map.behavior(*c) == crate::MB_PC);
            match pc {
                None => faults.push(format!("{place}: no PC (the layer says no `pc`)")),
                Some(c) if !map.terrain_walkable(c.offset(SOUTH)) => faults.push(format!("{place}: the PC at {c:?} has no cell south of it")),
                Some(_) => {}
            }
            let steps: Vec<Vec<String>> = laid.drawn(place, Cell(0, 0)).iter().flat_map(|(zone, offset)| {
                let machines = crate::world_zone::machines(&folder, zone, *offset);
                let pieces = crate::world_zone::drawing(&folder, zone, *offset).unwrap();
                machines.iter().flat_map(|at| pieces.iter().filter(move |p| p.at == *at).map(|p| {
                    let mut names = crate::world_zone::motions(&folder.join(&p.file));
                    names.sort();
                    names
                })).collect::<Vec<_>>()
            }).collect();
            if steps != [["l", "r", "s"]] {
                faults.push(format!("{place}: its healing machine's steps are {steps:?}"));
            }
        }
        assert!(centers > 0, "the made world has no Center");
        assert!(faults.is_empty(), "{}", faults.join("\n"));
    }

    /// Every clerk of a made place is reached across a counter.
    #[test]
    fn the_made_worlds_clerks_serve_across_their_counters() {
        // Only on a made world of the real files (as before the small world): Route 1's clerk is moved behind a counter by the maker, which made floors have none of.
        if crate::world_zone::setting(std::env::var_os(crate::world_zone::SETTING)).is_none() {
            return;
        }
        let (_, world, _) = made_laid();
        let (mut faults, mut clerks) = (Vec::new(), 0);
        for place in laid_places(&world) {
            let Some(map) = world.maps.iter().find(|m| m.id == place) else { continue };
            for clerk in map.npcs.iter().filter(|n| n.graphics == "OBJ_EVENT_GFX_CLERK") {
                clerks += 1;
                if !served(&world, place, clerk.at) {
                    faults.push(format!("{place}: the clerk at {:?} is not reached across a counter", clerk.at));
                }
            }
        }
        assert!(clerks > 0, "the made world has no clerk");
        assert!(faults.is_empty(), "{}", faults.join("\n"));
    }

    /// The counter clerks FireRed draws as workmen (12-25: three helmets behind the Prize Room's counter), in the four made rooms, as the
    /// place holds them when it is laid, so that the first frame the room is drawn has them: no script run.
    #[test]
    fn the_made_worlds_counter_workers_are_dressed_as_clerks() {
        if crate::world_zone::setting(std::env::var_os(crate::world_zone::SETTING)).is_none() {
            return;
        }
        let (_, world, _) = made_laid();
        let table = crate::people_models::table();
        let clerk = table.row("OBJ_EVENT_GFX_CLERK").and_then(|r| r.key());
        let mut faults = Vec::new();
        for (place, ids) in [("celadon_prize_room", &[3, 4, 5][..]), ("celadon_game_corner", &[2]), ("safari_zone_entrance", &[1, 2]), ("pewter_museum", &[1])] {
            let map = world.maps.iter().find(|m| m.id == place).expect("the room is made");
            let behind: Vec<&crate::Npc> = map.npcs.iter().filter(|n| n.graphics.starts_with("OBJ_EVENT_GFX_WORKER_M")).collect();
            if behind.len() < ids.len() {
                faults.push(format!("{place}: {} of its {} counter workers stand in it", behind.len(), ids.len()));
            }
            for n in behind {
                if table.row(&n.graphics).and_then(|r| r.key()) != clerk {
                    faults.push(format!("{place}: the worker {} at {:?} is not dressed as a clerk", n.local_id, n.at));
                }
            }
        }
        assert!(faults.is_empty(), "{}", faults.join("\n"));
    }

    /// Every ball on the ground and hidden item of a made map lies inside it, on a floor with a height, with a walked cell beside it (a
    /// hidden one may be walked onto) to take it from. Names every one that cannot be taken.
    #[test]
    fn the_made_worlds_items_can_be_taken_where_they_lie() {
        let (_, world, actors) = made_laid();
        let mut faults = Vec::new();
        for place in laid_places(&world) {
            let (Some(map), Some(data)) = (world.maps.iter().find(|m| m.id == place), actors.maps.get(place)) else { continue };
            let balls = data.objects.iter().filter(|o| o.graphics == "OBJ_EVENT_GFX_ITEM_BALL").map(|o| ("ball", o.at, false));
            let hidden = data.hidden.iter().map(|h| ("hidden item", h.at, true));
            for (what, at, onto) in balls.chain(hidden) {
                let beside = [NORTH, SOUTH, WEST, EAST].into_iter().any(|d| map.in_bounds(at.offset(d)) && map.terrain_walkable(at.offset(d)));
                if !map.in_bounds(at) || !(beside || onto && map.terrain_walkable(at)) {
                    faults.push(format!("{place}: the {what} at {at:?} cannot be taken"));
                } else if crate::world_zone::height_at(map, at.0 as f32, at.1 as f32).is_none() {
                    faults.push(format!("{place}: the {what} at {at:?} has no height under it"));
                }
            }
        }
        assert!(faults.is_empty(), "{}", faults.join("\n"));
    }

    /// D-1507: the meadow is a place of the game's own on FireRed's way from the Safari's gate house to its first area.
    #[test]
    fn a_place_of_the_games_own_lies_on_firereds_way() {
        let gate = zone("mg", &["....", "....", "....", "...."]);
        let meadow = zone("mm", &[".###", "####", "####", "####"]);
        let center = zone("mc", &["....", "....", "....", "...."]);
        let zones = ZonePlaces(vec![gate, meadow, center]).world(&|_, _| true).unwrap();
        let layers: Vec<Layer> = serde_json::from_value(json!([
            {"zone": "mg", "firered": "safari_zone_entrance", "doors_made": [{"cell": [2, 1], "to": "safari_zone_center", "event": "warp:4,0"}]},
            {"zone": "mm", "firered": "safari_meadow", "steps": false, "open": [[1, 0], [1, 1], [1, 2], [1, 3]],
             "doors_made": [{"cell": [1, 3], "to": "safari_zone_entrance", "event": "warp:4,0"}, {"cell": [1, 0], "to": "safari_zone_center", "event": "warp:6,0"}]},
            {"zone": "mc", "firered": "safari_zone_center", "cells": {"warp:6,0": [3, 2]}, "doors_made": [{"cell": [3, 2], "to": "safari_zone_entrance", "event": "warp:6,0"}]}
        ])).unwrap();
        let firered = |id: &str, at: i32, to: &str, lands: i32| {
            let mut p = place(id, json!([]), json!([]));
            p["warps"] = json!([{"at": [at, 0], "map": to, "to": [lands, 0], "source_index": 0}]);
            p
        };
        let present: World = serde_json::from_value(json!({"maps": [firered("safari_zone_entrance", 4, "safari_zone_center", 6),
            firered("safari_zone_center", 6, "safari_zone_entrance", 4)], "respawns": []})).unwrap();
        let world = lay(zones, layers, &present, &HashMap::new(), &HashMap::new()).unwrap();
        let ways = |id: &str| world.map(id).warps.iter().map(|w| (w.at, w.map.clone(), w.to)).collect::<Vec<_>>();
        let way = |at: Cell, to: &str, lands: Cell| (at, to.to_owned(), lands);
        assert_eq!(ways("safari_zone_entrance"), [way(Cell(2, 1), "safari_meadow", Cell(1, 3))]);
        assert_eq!(ways("safari_meadow"), [way(Cell(1, 3), "safari_zone_entrance", Cell(2, 1)), way(Cell(1, 0), "safari_zone_center", Cell(3, 2))]);
        assert_eq!(ways("safari_zone_center"), [way(Cell(3, 2), "safari_meadow", Cell(1, 0))]);
        let meadow = world.map("safari_meadow");
        assert_eq!((meadow.behavior(Cell(1, 3)), meadow.behavior(Cell(1, 0))), (0x65, 0x64), "left southward and northward");
        assert!((0..4).all(|z| meadow.terrain_walkable(Cell(1, z))) && !meadow.terrain_walkable(Cell(2, 1)), "the open cells alone");
        let laid = world.laid.as_deref().unwrap();
        assert_eq!((laid.counts_steps("safari_meadow"), laid.counts_steps("safari_zone_center")), (false, true));
        let mut data = actors::Data::source();
        laid.lay_actors(&mut data);
        assert!(data.maps["safari_meadow"].objects.is_empty() && data.maps["safari_meadow"].script.is_empty());
        // The story proof of 12-25: the meadow carries Center's map number, and a script's warp took whichever the table listed first.
        for _ in 0..32 {
            let mut data = actors::Data::source();
            laid.lay_actors(&mut data);
            assert_eq!(data.map_id(data.maps["safari_zone_center"].number).unwrap(), "safari_zone_center");
        }
        // The gate house's script sends the player to Center's cell: he goes by the meadow, as through the walked door.
        assert_eq!(laid.way_through("safari_zone_center", Cell(6, 0)), Some(("safari_meadow", Cell(1, 3))));
        assert_eq!(laid.way_through("safari_zone_center", Cell(1, 0)), None);
    }

    /// FORM.md's `forms`: the Trainer Tower's floors take another layout by the script; the zone's form is that layout, by FireRed's name
    /// and number, with what the layer stands on it, and the first layout comes back.
    #[test]
    fn a_zones_form_is_the_places_other_layout() {
        let mut floor = zone("mt", &["....", "....", "...."]);
        floor.forms.insert("doubles".into(), crate::world_zone::Form { cells: vec!["....".into(), ".##.".into(), "....".into()] });
        let zones = ZonePlaces(vec![floor]).world(&|_, _| true).unwrap();
        let layers: Vec<Layer> = serde_json::from_value(json!([{"zone": "mt", "firered": "tower", "stands": [[3, 0]]}])).unwrap();
        let mut tower = place("tower", json!([]), json!([]));
        tower["warps"] = json!([]);
        tower["alt_layouts"] = json!([{"name": "doubles", "id": 366, "tiles": [], "cells": [], "behaviors": [], "encounter_types": []}]);
        let present: World = serde_json::from_value(json!({"maps": [tower], "respawns": []})).unwrap();
        let world = lay(zones, layers, &present, &HashMap::new(), &HashMap::new()).unwrap();
        let mut map = world.map("tower").clone();
        let walked = |m: &Map| [Cell(1, 1), Cell(3, 0)].map(|c| m.terrain_walkable(c));
        assert_eq!(walked(&map), [true, false]);
        assert!(map.set_layout_named(Some("doubles")));
        assert_eq!((walked(&map), map.layout_showing()), ([false, false], Some("doubles")));
        assert!(map.set_layout_named(None));
        assert_eq!(walked(&map), [true, false]);
        assert!(map.set_layout(366), "by FireRed's number too");
        assert_eq!(walked(&map), [false, false]);
    }
}

#[cfg(test)]
#[path = "sitters_still_test.rs"]
mod sitters_still_test;
