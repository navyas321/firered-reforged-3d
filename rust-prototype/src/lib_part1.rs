//! A part of `lib.rs` moved out of it whole (tools/split_hot_files.py): nothing here changed but visibility.
use super::*;

pub const TICK_HZ: f64 = 16_777_216.0 / 280_896.0;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Cell(pub i32, pub i32);
impl Cell {
    pub fn offset(self, d: Cell) -> Self {
        Self(self.0 + d.0, self.1 + d.1)
    }
}
pub const SOUTH: Cell = Cell(0, 1);
pub const NORTH: Cell = Cell(0, -1);
pub const WEST: Cell = Cell(-1, 0);
pub const EAST: Cell = Cell(1, 0);
#[derive(Clone, Debug, Deserialize)]
pub struct Prop {
    pub kind: String,
    pub at: Cell,
    pub size: Cell,
    #[serde(default)]
    pub door: Option<Cell>,
    #[serde(default)]
    pub solid: bool,
    #[serde(default)]
    pub label: String,
}
#[derive(Clone, Debug, Deserialize)]
pub struct Npc {
    #[serde(default)]
    pub local_id: u16,
    /// While the person steps: the other cell it covers (the one it leaves, or the one a script walks it to).
    /// FireRed keeps both taken until the step ends (event_object_movement.c DoesObjectCollideWithObjectAt).
    #[serde(default)]
    pub leaving: Option<Cell>,
    #[serde(default)]
    pub invisible: bool,
    pub at: Cell,
    pub name: String,
    pub lines: Vec<String>,
    pub script: String,
    pub elevation: u8,
    pub movement: String,
    pub graphics: String,
    /// FireRed's flag that hides the object, by its name ("0", or none in an older import: always there). The
    /// world holds every object (BL-3017, SO-2); who is there is the game's rule (Npc::always_there, actors.rs).
    #[serde(default)]
    pub flag: String,
}
impl Npc {
    /// The cells this object claims: the one it stands on and, while it steps, the one it leaves or walks to (FireRed's
    /// DoesObjectCollideWithObjectAt: currentCoords and previousCoords). The one table every mover is asked.
    pub fn claims(&self, q: Cell) -> bool {
        self.at == q || self.leaving == Some(q)
    }
    /// A boulder that STRENGTH pushes (OBJ_EVENT_GFX_PUSHABLE_BOULDER: every one of FireRed's carries EventScript_StrengthBoulder).
    pub fn pushable(&self) -> bool {
        crate::mew_truck::is_pushable_script(&self.script)
    }
    /// An object FireRed shows whatever the story's flags (no hiding flag).
    pub fn always_there(&self) -> bool {
        self.flag.is_empty() || self.flag == "0"
    }
}
/// The Poke Dollar sign, the one money character every text of the game carries: a glyph of the project's own signs fonts
/// (fonts/fr3d-signs-*.ttf, made by tools/make_signs_font.py) at a private-use code point, so it is text like any other
/// (money_sign.rs, BL-3245). FireRed's own texts have its money character (U+00A5); `made` writes the sign for it as the
/// data is read, and `money` writes it.
pub const POKE_DOLLAR: char = '\u{E000}';
/// The male and female signs, drawn by the signs fonts (Poppins has neither), so NIDORAN keeps its sign.
pub const MALE_SIGN: char = '\u{E001}';
pub const FEMALE_SIGN: char = '\u{E002}';

/// FireRed's own money character, as the importers write it in the data's texts.
pub(crate) const FIRERED_MONEY: char = '\u{a5}';

/// The text of a data file as the game reads it: FireRed's money character is the sign, wherever a text holds it (a JSON
/// escape or the character itself). Every loader of a data file that holds texts goes through this.
pub fn made(raw: &str) -> String {
    raw.replace(FIRERED_MONEY, &POKE_DOLLAR.to_string()).replace("\\u00a5", "\\ue000")
}

/// 1240 -> "1,240": a number of money grouped by thousands, the one way (shop prices and totals, the pills, the cards).
pub fn thousands(n: u32) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// Money as the player reads it, everywhere: the Poke Dollar and the grouped number ("¥1,240"). The one function: the
/// pills, the trainer card, the shop, the battle's prize and pay-out lines all call it.
pub fn money(amount: u32) -> String {
    format!("{POKE_DOLLAR}{}", thousands(amount))
}

/// A counter tile (metatile_behaviors.h MB_COUNTER): the person behind it is talked to across it.
pub const MB_COUNTER: u16 = 0x80;
/// MB_CYCLING_ROAD_PULL_DOWN and MB_CYCLING_ROAD_PULL_DOWN_GRASS (metatile_behaviors.h 128-129): the Cycling Road's slope.
pub const MB_CYCLING_ROAD_PULL_DOWN: u16 = 0xD0;
pub const MB_CYCLING_ROAD_PULL_DOWN_GRASS: u16 = 0xD1;
/// MOVE_SPEED_FASTER (event_object_movement.c 162, "going down cycling road on bicycle"): four ticks a tile.
pub const SLOPE_TICKS: u8 = 4;
/// MetatileBehavior_IsCyclingRoadPullDownTile.
pub fn is_pull_down(behavior: u16) -> bool {
    behavior == MB_CYCLING_ROAD_PULL_DOWN || behavior == MB_CYCLING_ROAD_PULL_DOWN_GRASS
}
/// A PC (metatile_behaviors.h MB_PC): A in front of it boots it up (BL-3011).
pub const MB_PC: u16 = 0x83;
/// A signpost (metatile_behaviors.h MB_SIGNPOST): a blocked cell that shows a sign (BL-3264, `world_fill::bare_signposts`).
pub const MB_SIGNPOST: u16 = 0x84;
/// The Rocket Hideout's spinner floor (metatile_behaviors.h MB_SPIN_RIGHT .. MB_SPIN_DOWN, MB_STOP_SPINNING).
pub const MB_SPIN_RIGHT: u16 = 0x54;
pub const MB_STOP_SPINNING: u16 = 0x58;
/// The way a spinner tile pushes the player (MetatileBehavior_IsSpinRight, _Left, _Up, _Down); None for any other tile.
pub fn spin_direction(behavior: u16) -> Option<Cell> {
    match behavior {
        0x54 => Some(EAST),
        0x55 => Some(WEST),
        0x56 => Some(NORTH),
        0x57 => Some(SOUTH),
        _ => None,
    }
}
/// The four poses of RED's spin, in the order the spin animation turns him (sAnim_SpinSouth: south, east, north, west).
pub(crate) const SPIN_POSES: [Cell; 4] = [SOUTH, EAST, NORTH, WEST];

/// How a way through inside a building is marked (BL-3015, design BL-2859 V-2): FireRed's own warp tiles
/// (metatile_behaviors.h), drawn by the game because today's rooms only paint them on the floor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Marker {
    /// An exit mat: the side the way out lies (MB_EAST/WEST/NORTH/SOUTH_ARROW_WARP).
    Exit(Cell),
    /// A stair (MB_UP_RIGHT .. MB_DOWN_LEFT_STAIR_WARP): up or down.
    Stairs { up: bool },
    /// Every other kind (doors, ladders, holes, plain warp tiles): a soft pad.
    Pad,
}

/// The marker of every way through on an indoor map, one per warp; none outdoors (doors there are drawn
/// on the buildings). A plain tile beside an exit mat (the second half of a wide mat) takes its side. A map FireRed marks indoor keeps its
/// markers when the game draws it outdoors (the S.S. ANNE's dock: no building has a door there).
pub fn markers(map: &Map) -> Vec<(Cell, Marker)> {
    if !map.indoor && map.map_type != "MAP_TYPE_INDOOR" {
        return Vec::new();
    }
    let behavior = |c: Cell| if map.in_bounds(c) { map.behaviors[c.1 as usize * map.width() + c.0 as usize] } else { 0 };
    let own = |b: u16| match b {
        0x62 => Some(Marker::Exit(Cell(1, 0))),
        0x63 => Some(Marker::Exit(Cell(-1, 0))),
        0x64 => Some(Marker::Exit(Cell(0, -1))),
        0x65 => Some(Marker::Exit(Cell(0, 1))),
        0x6C | 0x6D => Some(Marker::Stairs { up: true }),
        0x6E | 0x6F => Some(Marker::Stairs { up: false }),
        _ => None,
    };
    map.warps
        .iter()
        .map(|w| {
            // BL-3256: a cell added beside a stairs' warp is the same way through, marked as its neighbour is.
            let lane = if w.source_index == LANE { map.warps.iter().filter(|v| v.source_index != LANE && (v.at.0 - w.at.0).abs() + (v.at.1 - w.at.1).abs() == 1).find_map(|v| own(behavior(v.at))) } else { None };
            let mark = lane.or_else(|| own(behavior(w.at))).unwrap_or_else(|| {
                [Cell(-1, 0), Cell(1, 0), Cell(0, -1), Cell(0, 1)]
                    .into_iter()
                    .filter_map(|d| own(behavior(Cell(w.at.0 + d.0, w.at.1 + d.1))))
                    .find(|m| matches!(m, Marker::Exit(_)))
                    .unwrap_or(Marker::Pad)
            });
            (w.at, mark)
        })
        .collect()
}

/// A doormat on an indoor way out (BL-3056, design BL-2859 V-2a): one per way out, across all its cells.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mat {
    /// The warp cells it covers, in the order of the map's warps.
    pub cells: Vec<Cell>,
    /// An exit mat's side towards the wall (where the mat reaches); none for stairs, ladders and the rest.
    pub out: Option<Cell>,
}

/// The doormats of an indoor map: warp cells side by side with the same marker are one way out, so one
/// mat (a wide exit is one mat, not two). None outdoors.
pub fn mats(map: &Map) -> Vec<Mat> {
    let mut mats: Vec<(Marker, Mat)> = Vec::new();
    for (at, mark) in markers(map) {
        let near = |c: &Cell| (c.0 - at.0).abs() + (c.1 - at.1).abs() == 1;
        let joined: Vec<usize> = (0..mats.len()).filter(|i| mats[*i].0 == mark && mats[*i].1.cells.iter().any(near)).collect();
        match joined.as_slice() {
            [] => mats.push((mark, Mat { cells: vec![at], out: if let Marker::Exit(d) = mark { Some(d) } else { None } })),
            [first, rest @ ..] => {
                let first = *first;
                mats[first].1.cells.push(at);
                // A cell that joins two mats makes them one.
                for i in rest.iter().rev() {
                    let (_, other) = mats.remove(*i);
                    mats[first].1.cells.extend(other.cells);
                }
            }
        }
    }
    mats.into_iter().map(|(_, m)| m).collect()
}

/// What a person does for the player without the story scripts (BL-2861 T6, decision D-41).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Service {
    /// A Pokémon Center nurse or Mom: their original script heals the team.
    Heal,
    /// A clerk behind a shop counter: Poké Balls topped up to 10, free, until the shop arrives.
    Balls,
}

impl Map {
    /// Whether a counter tile is next to `at` (the person stands behind a counter).
    pub(crate) fn behind_counter(&self, at: Cell) -> bool {
        [Cell(0, 1), Cell(0, -1), Cell(1, 0), Cell(-1, 0)].iter().any(|d| self.behavior(at.offset(*d)) == MB_COUNTER)
    }
    /// The service a person gives, decided by what they are (their sprite, a counter in front of them),
    /// not by a list of towns, so every nurse and every shop clerk counts (D-41).
    pub fn service(&self, npc: &Npc) -> Option<Service> {
        match npc.graphics.as_str() {
            "OBJ_EVENT_GFX_NURSE" if self.behind_counter(npc.at) => Some(Service::Heal),
            "OBJ_EVENT_GFX_MOM" => Some(Service::Heal),
            "OBJ_EVENT_GFX_CLERK" if self.behind_counter(npc.at) => Some(Service::Balls),
            _ => None,
        }
    }
}

/// The bed in the player's room (TD-5): the cells of its Let's Go model's piece (room-plans.json, PalletTown_PlayersHouse_2F "bed"),
/// which the player faces from the east; A on it runs the own script that offers a rest until night or morning.
pub const BED_SCRIPT: &str = "OwnScene_PlayersHouse_Bed";
pub fn bed_cells(map: &str) -> &'static [Cell] {
    const BEDROOM: [Cell; 3] = [Cell(2, 4), Cell(2, 5), Cell(2, 6)];
    if map == "bedroom" { &BEDROOM } else { &[] }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Sign {
    pub at: Cell,
    pub lines: Vec<String>,
    pub script: String,
    /// The side the player must face to use it (FireRed's bg_event player_facing_dir), when FireRed gives one.
    #[serde(default)]
    pub facing: Option<String>,
}
/// The `source_index` of a warp the game adds beside FireRed's own (BL-3256: the other cells of a stairs' landing).
pub const LANE: usize = usize::MAX;
#[derive(Clone, Debug, Deserialize)]
pub struct Warp {
    pub at: Cell,
    pub map: String,
    pub to: Cell,
    pub source_index: usize,
}
#[derive(Clone, Debug, Deserialize)]
pub struct Connection {
    pub direction: String,
    pub offset: i32,
    pub map: String,
}
/// A hidden item (SO-8): FireRed's bg_event of type hidden_item, its flag by number (data/actors.json).
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct HiddenItem {
    pub at: Cell,
    pub elevation: u8,
    pub item: String,
    pub flag: u16,
    pub quantity: u16,
    pub underfoot: bool,
}
/// A second layout of a map (FireRed's `setmaplayoutindex`: the Seafoam Islands' B3F and B4F once their currents are stopped): the
/// same size and tilesets as the first, its own cells. `name` is the layout's id after the map's own, lower case ("current_stopped").
#[derive(Clone, Debug, Deserialize)]
pub struct AltLayout {
    pub name: String,
    /// FireRed's LAYOUT_ number (the table counted from 1): what a script's `setmaplayoutindex` carries. 0 in an import from before it.
    #[serde(default)]
    pub id: u16,
    pub tiles: Vec<String>,
    pub cells: Vec<u16>,
    pub behaviors: Vec<u16>,
    #[serde(default)]
    pub terrains: Vec<u8>,
    pub encounter_types: Vec<u8>,
}
#[derive(Clone, Debug, Deserialize)]
pub struct Map {
    pub id: String,
    pub name: String,
    pub spawn: Cell,
    pub tiles: Vec<String>,
    pub cells: Vec<u16>,
    pub behaviors: Vec<u16>,
    /// Each cell's terrain from its metatile's attributes (0 normal, 1 grass, 2 water, 3 waterfall); empty in an import from
    /// before the terrain was kept (then [`Map::water`] reads the behaviours).
    #[serde(default)]
    pub terrains: Vec<u8>,
    pub encounter_types: Vec<u8>,
    pub indoor: bool,
    /// FireRed's map type (MAP_TYPE_TOWN, ROUTE, UNDERGROUND, INDOOR...): the battle's rule ground reads it
    /// (BattleSetup_GetTerrainId). Empty for an import from before 0.8.0.
    #[serde(default)]
    pub map_type: String,
    pub allow_running: bool,
    /// FireRed's `allow_escaping` (the map header's allowEscaping bit: "Escape Rope and Dig"): the ESCAPE ROPE and DIG work
    /// here. Read from each map's own data by the import; an import from before it has false everywhere.
    #[serde(default)]
    pub allow_escaping: bool,
    /// FireRed's `allow_cycling` (the map header's bikingAllowed, Overworld_IsBikingAllowed): the BICYCLE and a ridden Pokemon
    /// are allowed here. False for an import from before riding.
    #[serde(default)]
    pub allow_cycling: bool,
    /// FireRed's `requires_flash` (the map header's `cave` byte, gMapHeader.cave): the map is dark, a pool of light round the player
    /// until FLASH lights it (flash.rs), and FLASH can be used here (SetUpFieldMove_Flash). False for an import from before darkness.
    #[serde(default)]
    pub requires_flash: bool,
    /// FireRed's `region_map_section` (MAPSEC_ROUTE_23...): the bike song's exclusions read it (Overworld_MusicCanOverrideMapMusic).
    #[serde(default)]
    pub region_section: String,
    /// The map's own song, by its number in FireRed's song table (U1); 0 when the data has none.
    #[serde(default)]
    pub music: u16,
    pub props: Vec<Prop>,
    pub npcs: Vec<Npc>,
    pub signs: Vec<Sign>,
    /// The hidden items that can be found now (SO-8): filled by the presence rule (actors::Actors::sync) with the
    /// story's scripts on, those whose flag is clear and that are not underfoot (the ITEMFINDER's); none otherwise.
    #[serde(skip)]
    pub hidden: Vec<HiddenItem>,
    pub warps: Vec<Warp>,
    pub connections: Vec<Connection>,
    /// A cell's word as the import shipped it, kept the first time a script changes it (`set_metatile`): the Let's Go room is matched on the
    /// map as shipped, so a gate a script opens or shuts (SURGE's beams, BLAINE's doors) never makes the room fall back to plain blocks.
    #[serde(skip)]
    pub shipped: std::collections::HashMap<usize, u16>,
    /// The cells of this map's warp events that FireRed sends to its DYNAMIC warp (MAP_DYNAMIC: a lift's doors), by cell. The
    /// destination is whatever `setdynamicwarp`, or the way into the lift, last set ([`Game::dynamic_warp`]). An import from
    /// before them has none.
    #[serde(default)]
    pub dynamic_warps: Vec<Cell>,
    pub source: String,
    /// FireRed's border pattern, 2x2 metatiles in row order, drawn outside the map (S2, SW-5). Empty for an
    /// import from before 0.7.1.
    #[serde(default)]
    pub border: Vec<u16>,
    /// The map's two tilesets (pret's folder names, primary then secondary): a metatile number above 639 is the
    /// second one's own (W2). Empty for an import made before they were named.
    #[serde(default)]
    pub tilesets: Vec<String>,
    /// The metatile numbers of this map that draw FireRed's tree, worked out by the import from the tile data
    /// (tools/import_world.py tree_metatiles). None for an import made before it did.
    #[serde(default)]
    pub tree_metatiles: Option<Vec<u16>>,
    /// The layouts this map's own scripts switch to (see [`AltLayout`]); none for most maps and for an import from before them.
    #[serde(default)]
    pub alt_layouts: Vec<AltLayout>,
    /// The name of the second layout showing now (`set_layout_named`); None while the first one shows.
    #[serde(skip)]
    pub on_layout: Option<String>,
    /// The first layout, kept while a second one shows so it can come back (the Trainer Tower's floors change with each run).
    #[serde(skip)]
    pub first_layout: Option<Box<AltLayout>>,
}
#[derive(Clone, Debug, Deserialize)]
pub struct World {
    pub maps: Vec<Map>,
    /// Whiteout wake-up places in heal-location order (the save's respawn index, 1-based); `map` is
    /// None where this game does not have that map yet.
    #[serde(default)]
    pub respawns: Vec<Respawn>,
    /// The Kanto town map and what FLY needs of it (town_map.rs).
    #[serde(default)]
    pub town_map: Option<town_map::TownMap>,
}
#[derive(Clone, Debug, Deserialize)]
pub struct Respawn {
    pub map: Option<String>,
    pub x: i32,
    pub y: i32,
    /// The heal location itself, where FLY lands (heal_locations.json "map", "x", "y").
    #[serde(default)]
    pub fly_map: Option<String>,
    #[serde(default)]
    pub fly_x: i32,
    #[serde(default)]
    pub fly_y: i32,
}
impl World {
    pub fn load(path: &std::path::Path) -> Result<Self, String> {
        let mut w: Self =
            serde_json::from_str(&std::fs::read_to_string(path).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
        // Free play's rule for who is there (SO-7, D-273): with no story flags, an object FireRed hides behind a
        // flag is not placed, as before the import kept them. A Story game's people are the actors (actors.rs), the
        // same objects by local id, present when their flag is clear.
        for m in &mut w.maps {
            m.npcs.retain(Npc::always_there);
        }
        for m in &mut w.maps {
            rooms::complete_stair_warps(m);
        }
        // BL-3282: the cells of a doorway beside a warp warp too (doors.rs).
        doors::complete_door_warps(&mut w.maps);
        w.validate()?;
        Ok(w)
    }
    /// Where a whiteout wakes the player for heal-location `index` (1-based, as saved). Never fails:
    /// an unknown index, or a place whose map is not in the game yet, wakes them at home (BL-2926).
    pub fn respawn(&self, index: u16) -> (String, Cell) {
        let found = usize::from(index)
            .checked_sub(1)
            .and_then(|i| self.respawns.get(i))
            .and_then(|r| r.map.clone().filter(|m| self.maps.iter().any(|x| &x.id == m)).map(|m| (m, Cell(r.x, r.y))));
        found.unwrap_or_else(|| ("home".into(), Cell(8, 5)))
    }
    pub fn map(&self, id: &str) -> &Map {
        self.maps
            .iter()
            .find(|m| m.id == id)
            .expect("validated map")
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.maps.is_empty() {
            return Err("No maps".into());
        }
        let mut ids = HashSet::new();
        for m in &self.maps {
            if !ids.insert(&m.id)
                || m.tiles.is_empty()
                || m.tiles[0].is_empty()
                || m.tiles
                    .iter()
                    .any(|r| r.len() != m.tiles[0].len() || !r.is_ascii())
                || m.cells.len() != m.width() * m.height()
                || m.behaviors.len() != m.cells.len()
                || m.encounter_types.len() != m.cells.len()
                || m.encounter_types.iter().any(|&kind| kind > 2)
            {
                return Err(format!("Invalid map {}", m.id));
            }
            if !m.terrain_walkable(m.spawn) {
                return Err(format!("Blocked spawn {} {:?}", m.id, m.spawn));
            }
            for n in &m.npcs {
                if !m.in_bounds(n.at) {
                    return Err("NPC out of bounds".into());
                }
            }
        }
        for m in &self.maps {
            for w in &m.warps {
                let target = self
                    .maps
                    .iter()
                    .find(|v| v.id == w.map)
                    .ok_or("Missing warp map")?;
                if !m.in_bounds(w.at) || !target.in_bounds(w.to) {
                    return Err("Invalid warp".into());
                }
            }
            for c in &m.connections {
                if !ids.contains(&c.map)
                    || !["up", "down", "left", "right"].contains(&c.direction.as_str())
                {
                    return Err("Invalid connection".into());
                }
            }
        }
        Ok(())
    }
    pub fn destination(&self, id: &str, p: Cell) -> Option<(String, Cell)> {
        let m = self.map(id);
        if m.in_bounds(p) {
            return Some((id.into(), p));
        }
        let direction = if p.1 < 0 {
            "up"
        } else if p.1 >= m.height() as i32 {
            "down"
        } else if p.0 < 0 {
            "left"
        } else {
            "right"
        };
        let c = m.connections.iter().find(|c| c.direction == direction)?;
        let target = self.map(&c.map);
        let p = match direction {
            "up" => Cell(p.0 - c.offset, target.height() as i32 + p.1),
            "down" => Cell(p.0 - c.offset, p.1 - m.height() as i32),
            "left" => Cell(target.width() as i32 + p.0, p.1 - c.offset),
            _ => Cell(p.0 - m.width() as i32, p.1 - c.offset),
        };
        target.in_bounds(p).then_some((c.map.clone(), p))
    }
}
/// sBehaviorSurfable (metatile_behavior.c 5-17): POND, FAST, DEEP water, WATERFALL, OCEAN, UNUSED, CYCLING ROAD water and the
/// four currents. The one list of what a player may surf on (and the battle's ground reads).
pub fn surfable_behavior(b: u16) -> bool {
    matches!(b, 0x10 | 0x11 | 0x12 | 0x13 | 0x15 | 0x1A | 0x1B | 0x50..=0x53)
}
/// MB_FALL_WARP (metatile_behaviors.h): a hole. A player who steps on it falls to the map its warp leads to (EventScript_DoFallWarp), and a
/// boulder pushed onto it falls through (HandleBoulderFallThroughHole).
pub const MB_FALL_WARP: u16 = 0x66;
/// MB_STRENGTH_BUTTON (metatile_behaviors.h 27): Victory Road's floor switch. A boulder pushed onto it runs the coord event on its cell
/// (HandleBoulderActivateVictoryRoadSwitch).
pub const MB_STRENGTH_BUTTON: u16 = 0x20;
/// MB_WATERFALL: surfable, but never fished (CanFish refuses it first).
pub const MB_WATERFALL: u16 = 0x13;

impl Map {
    /// IsMapTypeOutdoors (overworld.c 1228): a route, a town, a city, the sea route and underwater. An import with no map
    /// types reads its indoor flag.
    pub fn outdoors(&self) -> bool {
        if self.map_type.is_empty() {
            return !self.indoor;
        }
        matches!(self.map_type.as_str(), "MAP_TYPE_ROUTE" | "MAP_TYPE_TOWN" | "MAP_TYPE_UNDERWATER" | "MAP_TYPE_CITY" | "MAP_TYPE_OCEAN_ROUTE")
    }
    /// Inside a building: a room a doorway leads into (an indoor map, a secret base). A cave and the open air are not (FP-6: only a
    /// doorway keeps a tall Pokemon out).
    pub fn inside_building(&self) -> bool {
        !self.outdoors() && self.map_type != "MAP_TYPE_UNDERGROUND"
    }
    /// Water the cell holds that a rod may be cast on (FireRed: the metatile's terrain is water, MetatileAtCoordsIsWaterTile,
    /// and it is not the waterfall). An import with no terrains reads the surfable behaviours. SURF reads the same.
    pub fn water(&self, p: Cell) -> bool {
        if !self.in_bounds(p) || self.behavior(p) == MB_WATERFALL {
            return false;
        }
        match self.terrains.get(self.index(p)) {
            Some(t) => t & 2 != 0,
            None => surfable_behavior(self.behavior(p)),
        }
    }
    pub fn encounter_type(&self, p: Cell) -> u8 {
        if self.in_bounds(p) {
            self.encounter_types[self.index(p)]
        } else {
            0
        }
    }
    pub fn width(&self) -> usize {
        self.tiles[0].len()
    }
    pub fn height(&self) -> usize {
        self.tiles.len()
    }
    pub fn in_bounds(&self, p: Cell) -> bool {
        p.0 >= 0 && p.1 >= 0 && (p.0 as usize) < self.width() && (p.1 as usize) < self.height()
    }
    pub(crate) fn index(&self, p: Cell) -> usize {
        p.1 as usize * self.width() + p.0 as usize
    }
    pub fn cell(&self, p: Cell) -> u16 {
        if self.in_bounds(p) {
            self.cells[self.index(p)]
        } else {
            0xffff
        }
    }
    /// The cell as the import shipped it (before any `setmetatile`): what the room's match reads.
    pub fn shipped_cell(&self, p: Cell) -> u16 {
        if self.in_bounds(p) {
            let i = self.index(p);
            self.shipped.get(&i).copied().unwrap_or(self.cells[i])
        } else {
            0xffff
        }
    }
    pub fn behavior(&self, p: Cell) -> u16 {
        if self.in_bounds(p) {
            self.behaviors[self.index(p)]
        } else {
            0
        }
    }
    /// The battle's rule ground for a battle that starts with the player on `p` (BattleSetup_GetTerrainId,
    /// battle_setup.c 466-515; design BATTLE-B0 section 1): CAMOUFLAGE, NATURE POWER and SECRET POWER read it.
    /// The tile first (tall grass, sand or shallow water), then the map's type; FireRed's long-grass and bridge
    /// questions always say no, and no FireRed map is underwater or an ocean route. An import without map types
    /// (before 0.8.0) is read as indoor or a route.
    pub fn battle_ground(&self, p: Cell) -> u8 {
        use ground::*;
        let b = self.behavior(p);
        const MB_TALL_GRASS: u16 = 0x02;
        const MB_INDOOR_ENCOUNTER: u16 = 0x0B;
        const MB_MOUNTAIN_TOP: u16 = 0x0C;
        const MB_FAST_WATER: u16 = 0x11;
        const MB_DEEP_WATER: u16 = 0x12;
        const MB_OCEAN_WATER: u16 = 0x15;
        const MB_SHALLOW_WATER: u16 = 0x17;
        const MB_SAND: u16 = 0x21;
        const MB_CYCLING_ROAD_PULL_DOWN_GRASS: u16 = 0xD1;
        // sBehaviorSurfable (metatile_behavior.c 5-17): POND, FAST, DEEP water, WATERFALL, OCEAN, UNUSED, CYCLING
        // ROAD water and the four currents.
        let surfable = surfable_behavior(b);
        if b == MB_TALL_GRASS || b == MB_CYCLING_ROAD_PULL_DOWN_GRASS {
            return GRASS;
        }
        if b == MB_SAND || b == MB_SHALLOW_WATER {
            return SAND;
        }
        let map_type = if self.map_type.is_empty() && self.indoor { "MAP_TYPE_INDOOR" } else { self.map_type.as_str() };
        match map_type {
            "MAP_TYPE_UNDERGROUND" => {
                return if b == MB_INDOOR_ENCOUNTER {
                    BUILDING
                } else if surfable {
                    POND
                } else {
                    CAVE
                };
            }
            "MAP_TYPE_INDOOR" | "MAP_TYPE_SECRET_BASE" => return BUILDING,
            "MAP_TYPE_UNDERWATER" => return UNDERWATER,
            "MAP_TYPE_OCEAN_ROUTE" => return if surfable { WATER } else { PLAIN },
            _ => {}
        }
        if (MB_FAST_WATER..=MB_DEEP_WATER).contains(&b) || b == MB_OCEAN_WATER {
            WATER
        } else if surfable {
            POND
        } else if b == MB_MOUNTAIN_TOP {
            MOUNTAIN
        } else {
            PLAIN
        }
    }
    pub fn elevation(&self, p: Cell) -> u8 {
        (self.cell(p) >> 12) as u8
    }
    /// setmetatile (scrcmd.c ScrCmd_setmetatile, fieldmap.c MapGridSetMetatileIdAt): the cell's metatile and its
    /// collision bits replaced, its elevation kept. Its behavior stays the imported one (the world carries no tileset
    /// table); its letter follows tools/import_world.py's rule. A cell outside the map is left as it is.
    pub fn set_metatile(&mut self, p: Cell, metatile: u16, impassable: bool) {
        if !self.in_bounds(p) {
            return;
        }
        let i = self.index(p);
        self.shipped.entry(i).or_insert(self.cells[i]);
        let word = (self.cells[i] & 0xf000) | (metatile & 0x3ff) | if impassable { 0x0c00 } else { 0 };
        self.cells[i] = word;
        let b = self.behaviors.get(i).copied().unwrap_or(0);
        let letter = match b {
            0x10 | 0x11 | 0x12 | 0x15 => 'W',
            2 => 'g',
            0x38..=0x3b => 'L',
            _ if (word >> 10) & 3 != 0 => 'X',
            _ if [1, 4, 0x20, 0x21, 0x28, 0x29].contains(&(word & 0x3ff)) => 'p',
            _ => '.',
        };
        if let Some(row) = self.tiles.get_mut(p.1 as usize) {
            if let Some((at, old)) = row.char_indices().nth(p.0 as usize) {
                row.replace_range(at..at + old.len_utf8(), &letter.to_string());
            }
        }
    }
    /// setmaplayoutindex (scrcmd.c ScrCmd_setmaplayoutindex, overworld.c SetCurrentMapLayout): the map's cells, behaviours, terrains and
    /// letters are the layout of that number's (the Seafoam Islands' stopped currents); the people, warps and signs stay. False, and
    /// nothing changes, when the map has no second layout of that number.
    pub fn set_layout(&mut self, layout_id: u16) -> bool {
        let Some(alt) = self.alt_layouts.iter().find(|a| a.id == layout_id).cloned() else { return false };
        self.shipped.clear();
        self.cells = alt.cells;
        self.behaviors = alt.behaviors;
        self.terrains = alt.terrains;
        self.encounter_types = alt.encounter_types;
        self.tiles = alt.tiles;
        true
    }
    /// SetCurrentMapLayout by the layout's name (`Some("doubles")`) or back to the map's first layout (`None`): the Trainer Tower's floors
    /// take the layout of the run's mode each time the script runs (trainer_tower.c sFloorLayouts), so a floor shown as a double floor
    /// must come back as a single one. False, and nothing changes, when the map has no second layout of that name.
    pub fn set_layout_named(&mut self, name: Option<&str>) -> bool {
        if self.on_layout.as_deref() == name {
            return true;
        }
        if let Some(name) = name {
            if !self.alt_layouts.iter().any(|a| a.name == name) {
                return false;
            }
        }
        if let Some(first) = self.first_layout.take() {
            let first = *first;
            self.shipped.clear();
            self.cells = first.cells;
            self.behaviors = first.behaviors;
            self.terrains = first.terrains;
            self.encounter_types = first.encounter_types;
            self.tiles = first.tiles;
            self.on_layout = None;
        }
        let Some(name) = name else { return true };
        let Some(alt) = self.alt_layouts.iter().find(|a| a.name == name).cloned() else { return false };
        self.first_layout = Some(Box::new(AltLayout {
            name: String::new(),
            id: 0,
            tiles: std::mem::replace(&mut self.tiles, alt.tiles),
            cells: std::mem::replace(&mut self.cells, alt.cells),
            behaviors: std::mem::replace(&mut self.behaviors, alt.behaviors),
            terrains: std::mem::replace(&mut self.terrains, alt.terrains),
            encounter_types: std::mem::replace(&mut self.encounter_types, alt.encounter_types),
        }));
        self.on_layout = Some(name.to_string());
        true
    }
    pub fn terrain_walkable(&self, p: Cell) -> bool {
        self.in_bounds(p) && ((self.cell(p) >> 10) & 3) == 0
    }
    /// Whether the cell has no collision as the map SHIPPED (a script's setmetatile does not change it): what the room's plan reads, so a
    /// gate a script opens or shuts is still the room's same piece.
    pub fn shipped_walkable(&self, p: Cell) -> bool {
        self.in_bounds(p) && ((self.shipped_cell(p) >> 10) & 3) == 0
    }
    pub fn walkable(&self, p: Cell) -> bool {
        self.terrain_walkable(p) && !self.npcs.iter().any(|n| n.at == p)
    }
}
#[cfg(test)]
impl Map {
    /// A width x height test map: every tile walkable, tall grass where `grass` says so.
    pub(crate) fn test_grid(width: usize, height: usize, grass: impl Fn(Cell) -> bool) -> Self {
        let encounter_types = (0..height)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .map(|(x, y)| u8::from(grass(Cell(x as i32, y as i32))))
            .collect();
        Map {
            id: "test".into(),
            name: "Test".into(),
            spawn: Cell(0, 0),
            tiles: vec![".".repeat(width); height],
            cells: vec![0; width * height],
            shipped: Default::default(),
            behaviors: vec![0; width * height],
            terrains: vec![],
            encounter_types,
            indoor: false,
            map_type: String::new(),
            allow_running: true,
            allow_escaping: false,
            allow_cycling: false,
            requires_flash: false,
            region_section: String::new(),
            music: 0,
            props: vec![],
            npcs: vec![],
            signs: vec![],
            hidden: vec![],
            warps: vec![],
            connections: vec![],
            source: String::new(),
            border: vec![],
            tilesets: vec![],
            tree_metatiles: None,
            alt_layouts: vec![],
            on_layout: None,
            first_layout: None,
            dynamic_warps: Vec::new(),
        }
    }
}
