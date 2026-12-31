//! Native simulation derived from pinned pret/pokefirered; no renderer or guest runtime.
use serde::{Deserialize, Serialize};

/// Every line the simulation prints goes through the game's log writer (`log_out`): in the game it is written off the frame, so no system
/// waits for the disk; in every other program and test it is written at once, as std's `eprintln!` does. Stands in for std's in every
/// module of this package (declared before them).
macro_rules! eprintln {
    () => {
        $crate::log_out::line(::std::string::String::new())
    };
    ($($t:tt)*) => {
        $crate::log_out::line(::std::format!($($t)*))
    };
}
pub mod log_out;

/// T3: a file of the imported game data, from the ONE data set the build was made with (`FR3D_GAME_DATA`, see build.rs; the tree's own `data`
/// folder when it was not set). The tests read the imported data through this and nowhere else, so what they read is what the build compiled in.
pub fn game_data(name: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("FR3D_DATA_DIR")).join(name)
}
/// A script that starts with no speaker named: its speaker is the person its own commands move or turn (field_screen.rs `person_name`).
pub const SPEAKER_FROM_SCRIPT: &str = "\u{1}";
/// The project's folder (rust-prototype: reference/, tools/, src/, Cargo.lock): the folder of this package's Cargo.toml. The game's own program lives in
/// the package one folder below (app/), so its code and tests read the folder from here and never from their own CARGO_MANIFEST_DIR.
pub const PROJECT_ROOT: &str = env!("CARGO_MANIFEST_DIR");
/// The repository's folder, one above the project's (.github/, installer/, captures/): the one place that steps up from PROJECT_ROOT.
pub const REPO_ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
/// The commit this build was made from, with "-dirty-" and a hash of the changes if the game's files differed from it (build.rs; the game's smoke
/// reports and crash log carry it).
pub const COMMIT: &str = env!("FR3D_COMMIT");
/// Setup's recipe table (D-1039): the row files of installer/recipes, joined by build.rs into the build's own output folder; in no commit.
pub use fr3d_import_lines::RECIPES;
/// The stamp as the exe's own bytes carry it, between a fixed opening and a closing bracket (smoke_report.rs keeps it in the exe).
pub const BUILD_STAMP: &str = concat!("FR3D-BUILD-STAMP[", env!("FR3D_COMMIT"), "]");
/// The data file the RUNNING game reads (world.json, art.json, battle_all.json): from the one data set (`FR3D_GAME_DATA`, the folder
/// tools/make_data.ps1 made) whenever it is set, so a smoke or a dev run reads what the build compiled in and no copy in the tree can go
/// stale; a player's game has none set and reads the `data` folder Setup made beside its exe (`base`), else the working folder's.
pub fn data_file(base: &std::path::Path, name: &str) -> std::path::PathBuf {
    data_file_from(std::env::var_os("FR3D_GAME_DATA").as_deref(), base, name)
}
/// `data_file` with the setting given (so a test need not set the process's).
pub fn data_file_from(setting: Option<&std::ffi::OsStr>, base: &std::path::Path, name: &str) -> std::path::PathBuf {
    if let Some(dir) = setting.filter(|d| !d.is_empty()) {
        return std::path::Path::new(dir).join(name);
    }
    let beside = base.join("data").join(name);
    if beside.is_file() { beside } else { std::path::Path::new("data").join(name) }
}
use std::collections::{HashMap, HashSet};
pub mod actors;
pub mod added_ids;
pub mod warp_fx;
pub mod swim;
pub mod battle_sea;
pub mod escape;
pub mod photo;
pub mod town_map;
pub mod pokedex_area;
pub mod pokedex_area_tables;
pub mod legend;
pub mod mew_truck;
pub mod lift;
pub mod seagallop;
pub mod easy_chat;
pub mod easy_chat_flow;
pub mod braille;
pub mod teachy_tv_art;
pub mod teachy_tv_host;
pub mod easy_chat_gfx;
pub mod joypad;
pub mod palette_fade;
pub mod link_answers;
pub mod tower_sets;
pub mod trainer_tower;
pub mod spin_marks;
pub mod fishing;
pub mod added_items;
pub mod added_species;
pub mod master_trainers;
pub mod added_moves;
pub mod ally_switch;
pub mod mega;
pub mod mega_teams;
pub mod shiny;
pub mod crash_log;
pub mod size;
pub mod ai_smart;
pub mod foe_ai;
pub mod near_side;
pub mod sleep_look;
pub mod league;
pub mod battle;
pub mod battle_data;
pub mod choice_list;
pub mod door_anim;
pub mod doors;
pub mod engine;
pub mod engine_items;
/// A test's own folder or file in the temp folder, deleted when the test ends (when the guard is dropped; kept when the test panics, so a failure
/// can be looked at). `new` takes the whole name, which carries `test_run_id()`: the pid and a counter, one name per call, so tests run side by
/// side in one process, and suites run at once on one PC, never share a path. It reads as the path (`Deref`), so `dir.join(..)`, `&dir` and
/// `dir.display()` work as they did; a place that wants an owned `PathBuf` takes `dir.to_path_buf()`.
pub struct TestPath(std::path::PathBuf);

impl TestPath {
    pub fn new(name: impl AsRef<str>) -> Self {
        Self(std::env::temp_dir().join(name.as_ref()))
    }
}

impl std::ops::Deref for TestPath {
    type Target = std::path::PathBuf;
    fn deref(&self) -> &std::path::PathBuf {
        &self.0
    }
}

impl AsRef<std::path::Path> for TestPath {
    fn as_ref(&self) -> &std::path::Path {
        &self.0
    }
}

impl Drop for TestPath {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            let _ = std::fs::remove_dir_all(&self.0);
            let _ = std::fs::remove_file(&self.0);
        }
    }
}

/// A name part for a test's own folder or file in the temp folder: the process id and a number that counts up in the process. Tests run side
/// by side in one process, so a name made from the pid alone is one folder for every test that picks it (two tests of one map made one, and
/// create_dir_all failed now and then); this is one per call. Call it once per test and keep the path.
pub fn test_run_id() -> String {
    static RUNS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    format!("{}-{}", std::process::id(), RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
}

#[cfg(test)]
mod test_run_id_tests {
    /// Two calls (two tests of one process) never name the same folder, and each name still carries the pid (a leftover is traced to its run).
    #[test]
    fn every_call_names_its_own_folder() {
        let (a, b) = (super::test_run_id(), super::test_run_id());
        assert_ne!(a, b);
        assert!(a.starts_with(&format!("{}-", std::process::id())) && b.starts_with(&format!("{}-", std::process::id())));
    }
}

#[cfg(test)]
mod hm_census;
#[cfg(test)]
mod engine_sweep;
pub mod controls_guide;
pub mod breeding;
pub mod sevii_story;
pub mod hatch;
pub mod core;
pub mod evolution_rules;
pub mod day_care;
pub mod day_care_walk;
pub mod daynight;
pub mod encounter;
pub mod field;
pub mod field_fx;
pub mod field_move;
pub mod flash;
pub mod flight;
pub mod strength;
pub mod surf;
pub mod waterfall;
pub mod forms;
pub mod fr_forms;
pub mod free;
pub mod gait;
pub mod fame_checker;
pub mod fan_club;
pub mod specials_rest;
pub mod game_flags;
pub mod gym_beams;
pub mod gym_gates;
pub mod held_items;
pub mod mail;
pub mod intro_film;
pub mod item_picture;
pub mod intro;
pub mod item_use;
pub mod itemfinder;
pub mod judge;
pub mod learn;
pub mod list_move;
pub mod own_scenes;
pub mod own_words;
pub mod people_models;
pub mod pokerus;
pub mod quest_log;
pub mod quest_log_record;
pub mod quest_log_text;
pub mod quest_log_sentences;
pub mod quest_log_more;
pub mod quest_log_recap;
pub mod quest_log_book;
pub mod quest_log_snapshot;
pub mod quest_log_tap;
pub mod quest_log_hook;
pub mod quest_log_continue;
pub mod quest_log_screen;
pub mod quest_log_events;
pub mod quest_log_stage;
pub mod quest_log_mapsec;
pub mod quest_log_uses;
pub mod quest_log_play;
pub mod rules_rows;
pub mod ma0;
pub mod answers;
pub mod letsgo_dress;
pub mod battle_camera;
pub mod camera_measure;
pub mod battle_waiting;
pub mod battle_seen;
pub mod made_move;
pub mod big_moments;
pub mod surface_guard;
pub mod move_looks;
pub mod status_looks;
pub mod move_sounds;
pub mod move_tasks;
pub mod roam;
pub mod cutaway;
pub mod follower;
pub mod roamer;
pub mod shops;
pub mod size_record;
pub mod slot_art;
pub mod slots;
pub mod talk;
pub mod tm_case;
pub mod visitors;
pub mod vs_seeker;
pub mod riding;
pub mod route;
#[cfg(test)]
mod story_walk_made;
pub mod show;
pub mod sound;
pub mod sound_hooks;
pub mod sound_names;
pub mod heal_scene;
pub mod item_pc;
pub mod pc_menu;
pub mod teleporter_scene;
pub mod ss_anne_scene;
pub mod people_spacing;
pub mod floor_geom;
pub mod cell_kinds;
pub mod stair_lanes;
pub mod furniture_plan;
pub mod reach;
pub mod diploma;
pub mod weather;
pub mod card_stars;
pub mod cell_scene;
pub mod safari;
#[cfg(test)]
mod water_rule;
pub mod starter;
pub mod metatile_scripts;
pub mod made_grids;
pub mod world_layer;
pub mod world_effects;
pub mod world_zone;
pub const TICK_HZ: f64 = 16_777_216.0 / 280_896.0;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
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
    /// A doll (D-1122): an object FireRed gives its maps' doll script (`<map>_EventScript_Doll`: LORELEI's house on Four Island, COPYCAT's
    /// room). It is drawn as the toy it is, a Pokemon's model at a doll's size (people_models::doll_scale) resting on the furniture of its
    /// cell as an item ball does, never a Pokemon standing on the floor or inside a table.
    pub fn is_doll(&self) -> bool {
        self.script.ends_with("_EventScript_Doll")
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
const FIRERED_MONEY: char = '\u{a5}';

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
/// MB_ICE and MB_TRICK_HOUSE_PUZZLE_8_FLOOR (metatile_behaviors.h): the floors FireRed's ForcedMovement_Slip keeps the player moving on
/// (sForcedMovementFuncs rows MetatileBehavior_IsTrickHouseSlipperyFloor and _IsIce_2: IsIce_2 is exactly MB_ICE).
pub const MB_ICE: u16 = 0x23;
pub const MB_TRICK_HOUSE_SLIPPERY: u16 = 0x48;
/// Whether the floor is one the player slips on.
pub fn is_slippery(behavior: u16) -> bool {
    behavior == MB_ICE || behavior == MB_TRICK_HOUSE_SLIPPERY
}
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
const SPIN_POSES: [Cell; 4] = [SOUTH, EAST, NORTH, WEST];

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

/// The marker of every way through on an indoor map, one per warp that fires (D-1106, `Map::fires`); none outdoors (doors there are drawn
/// on the buildings). A warp event that does not fire is drawn as plain floor in FireRed (where a hole lands, the Game Corner's (11, 13),
/// Lance's room's way in, the Hall of Fame's) and has none. A plain tile beside an exit mat (the second half of a wide mat) takes its side.
/// A map FireRed marks indoor keeps its markers when the game draws it outdoors (the S.S. ANNE's dock: no building has a door there).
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
        .filter(|w| map.fires(w))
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
}

impl Map {
    /// Whether a counter tile is next to `at` (the person stands behind a counter).
    fn behind_counter(&self, at: Cell) -> bool {
        [Cell(0, 1), Cell(0, -1), Cell(1, 0), Cell(-1, 0)].iter().any(|d| self.behavior(at.offset(*d)) == MB_COUNTER)
    }
    /// Whether a counter stands between the person on `at` and a cell a player can talk to them from.
    pub(crate) fn served_across_a_counter(&self, at: Cell) -> bool {
        [Cell(0, 1), Cell(0, -1), Cell(1, 0), Cell(-1, 0)].iter().any(|&d| self.behavior(at.offset(d)) == MB_COUNTER && self.terrain_walkable(at.offset(d).offset(d)))
    }
    /// The service a person gives, decided by what they are (their sprite, a counter in front of them),
    /// not by a list of towns, so every nurse and every shop clerk counts (D-41).
    pub fn service(&self, npc: &Npc) -> Option<Service> {
        match npc.graphics.as_str() {
            "OBJ_EVENT_GFX_NURSE" if self.behind_counter(npc.at) => Some(Service::Heal),
            "OBJ_EVENT_GFX_MOM" => Some(Service::Heal),
            _ => None,
        }
    }
}

/// The bed in the player's room (TD-5): the cells of its Let's Go model's piece (room-plans.json, PalletTown_PlayersHouse_2F "bed"),
/// which the player faces from the east; A on it runs the own script that offers a rest until night or morning.
pub const BED_SCRIPT: &str = "OwnScene_PlayersHouse_Bed";
/// The bed's cells of `map` in `world`: the made room's layer's where it names them, else `bed_cells`.
pub fn beds(world: &World, map: &str) -> Vec<Cell> {
    world.laid.as_ref().and_then(|l| l.bed(map)).unwrap_or_else(|| bed_cells(map).to_vec())
}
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
    /// Whether the map this warp leads to is an indoor map in FireRed's data (`Map::indoor`): Some(true) a way to another room, Some(false) a
    /// way out to the open, None a destination that is not in the game. Set by `World::load` (the file does not carry it).
    #[serde(default, skip_deserializing)]
    pub to_indoor: Option<bool>,
}
#[derive(Clone, Debug, Deserialize)]
pub struct Connection {
    pub direction: String,
    pub offset: i32,
    pub map: String,
}
/// FireRed's battle terrain values as the rule ground (BATTLE_TERRAIN_*, include/constants/battle.h 287-296).
pub mod ground {
    pub const GRASS: u8 = 0;
    pub const LONG_GRASS: u8 = 1;
    pub const SAND: u8 = 2;
    pub const UNDERWATER: u8 = 3;
    pub const WATER: u8 = 4;
    pub const POND: u8 = 5;
    pub const MOUNTAIN: u8 = 6;
    pub const CAVE: u8 = 7;
    pub const BUILDING: u8 = 8;
    pub const PLAIN: u8 = 9;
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
/// A made place's arenas, Let's Go's by the ground: by cell (an index into `names`, whose first is no arena), on its water, and the
/// place's own for a ground that names none. Empty for a place of world.json.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Arenas {
    pub names: Vec<String>,
    pub cells: Vec<u8>,
    pub water: Option<String>,
    pub other: Option<String>,
}
impl Arenas {
    /// The arena of a battle at the cell of this index, by one who surfs or not.
    pub fn at(&self, cell: usize, surfing: bool) -> Option<&str> {
        let ground = if surfing { self.water.as_deref() } else { self.cells.get(cell).and_then(|i| self.names.get(usize::from(*i))).map(String::as_str).filter(|n| !n.is_empty()) };
        ground.or(self.other.as_deref())
    }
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
    /// FireRed's map header weather (WEATHER_NONE, SUNNY, SHADE, FOG_HORIZONTAL...): weather.rs reads it. Empty in an import from before it.
    #[serde(default)]
    pub weather: String,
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
    /// FireRed's `floor_number` (the map header's floorNum, data/maps/<Map>/map.json): the floor this map is on, 0 for the ground floor, below 0 for
    /// a basement (-1 for Rocket Hideout B1F). The rooms import reads it to tell the way down of an undirected stairs warp (the destination's
    /// number against this map's). 0 in an import from before it.
    #[serde(default)]
    pub floor_number: i32,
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
    /// A cell's word and behaviour as the import shipped them, kept the first time a script changes it (`set_metatile`): the Let's Go room is
    /// matched on the map as shipped, so a gate a script opens or shuts (SURGE's beams, BLAINE's doors, the Mansion's switches) never makes the
    /// room fall back to plain blocks.
    #[serde(skip)]
    pub shipped: std::collections::HashMap<usize, (u16, u16)>,
    /// The cells of gates no script opens (by index), shut or open as the save says: `open_held`.
    #[serde(skip)]
    pub held: Vec<(usize, Vec<world_layer::Opens>)>,
    /// The attribute words of this map's two tilesets (FireRed's metatile_attributes.bin of `tilesets`, primary then secondary): `World::load`
    /// gives each map those of world.json's `metatile_attributes`. `set_metatile` reads the new metatile's behaviour, terrain and encounter
    /// type from them, as FireRed reads them at every look at the cell. None for an import from before they were kept.
    #[serde(skip)]
    pub metatile_attributes: Option<[std::sync::Arc<[u32]>; 2]>,
    /// The cells of this map's warp events that FireRed sends to its DYNAMIC warp (MAP_DYNAMIC: a lift's doors), by cell. The
    /// destination is whatever `setdynamicwarp`, or the way into the lift, last set ([`Game::dynamic_warp`]). An import from
    /// before them has none.
    #[serde(default)]
    pub dynamic_warps: Vec<Cell>,
    /// A laid zone's cells whose way out is one of FireRed's doors (MB_WARP_DOOR): the zone's door cell keeps its arrow, and the way
    /// taken sounds as a door (world_layer.rs).
    #[serde(skip)]
    pub warp_doors: Vec<Cell>,
    /// A laid place keeps FireRed's answer to [`Map::open_sky`]: nothing of the border and tilesets that say it is left on the made ground.
    #[serde(skip)]
    pub laid_sky: Option<bool>,
    pub source: String,
    /// One height a cell, row by row, in tiles: a zone of the world (world_zone.rs). Empty for a place of world.json.
    #[serde(default)]
    pub heights: Vec<f32>,
    /// A zone's `over`: the cells a script walks somebody across under a tree's crown, and how much higher he is drawn there (D-2172).
    #[serde(default)]
    pub over: Vec<(Cell, f32)>,
    /// A zone's own cameras of its parts (riding::PlaceCamera).
    #[serde(default)]
    pub cameras: Vec<riding::PlaceCamera>,
    #[serde(skip)]
    pub arenas: Arenas,
    /// A zone's doors say the way one faces on arriving, by the warp's place in `warps`. Empty for a place of world.json.
    #[serde(default)]
    pub door_faces: Vec<Cell>,
    /// A zone's neighbours, each with where it lies: cell `c` here is cell `c - offset` there. A cell written blank is not this zone's.
    /// Empty for a place of world.json, which crosses by `connections`.
    #[serde(default)]
    pub joined: Vec<(String, Cell)>,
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
    /// The metatile numbers of this map that draw a round bush or a hedge (tools/import_world.py kind_metatiles 'bush'): a blocked cell of
    /// one nothing shows draws the kit's bush on its own cell, full size (`world_fill::Filler::RoundBush`, D-716). Required: world.json is made
    /// with the game (make_data), so a file without the kinds is a broken build, never read as "no kinds".
    pub bush_metatiles: Vec<u16>,
    /// The metatile numbers of this map that draw a post or a railing (kind_metatiles 'fence'): the place's fence (D-716). Required.
    pub fence_metatiles: Vec<u16>,
    /// The metatile numbers of this map that draw a wall, window or roof panel, a pillar or a rock face (kind_metatiles 'stone'): FireRed's
    /// own block, so a blocked cell of one nothing shows draws the kit's stone, at any size (D-716). Required.
    pub stone_metatiles: Vec<u16>,
    /// The layouts this map's own scripts switch to (see [`AltLayout`]); none for most maps and for an import from before them.
    #[serde(default)]
    pub alt_layouts: Vec<AltLayout>,
    /// The name of the second layout showing now (`set_layout_named`); None while the first one shows.
    #[serde(skip)]
    pub on_layout: Option<String>,
    /// A made zone's gate cells no script names, each with the named cell of the gate it shuts and opens with (world_layer.rs).
    #[serde(skip)]
    pub followers: Vec<(Cell, Cell)>,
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
    /// Every tileset the maps draw with, by its folder (as `Map::tilesets` names it): the attribute word of each of its metatiles, in order
    /// (FireRed's metatile_attributes.bin). `World::load` hands each map its two (`Map::metatile_attributes`) and empties this. Empty in an
    /// import from before it kept them.
    #[serde(default)]
    pub metatile_attributes: HashMap<String, Vec<u32>>,
    /// 2.0.0: what is laid on the made world's zones (world_layer.rs); None without a layer.
    #[serde(skip)]
    pub laid: Option<std::sync::Arc<world_layer::Laid>>,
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
thread_local! {
    static PLACE_READS: std::cell::RefCell<Vec<std::path::PathBuf>> = const { std::cell::RefCell::new(Vec::new()) };
}
/// The one opening of a file that holds places (their grid, doors and joins): every one is noted, so a test can hold that none was opened.
pub fn read_place_file(path: &std::path::Path) -> std::io::Result<String> {
    PLACE_READS.with(|r| r.borrow_mut().push(path.to_owned()));
    std::fs::read_to_string(path)
}
/// The place files this thread has opened, in order.
pub fn place_reads() -> Vec<std::path::PathBuf> {
    PLACE_READS.with(|r| r.borrow().clone())
}
impl World {
    pub fn load(path: &std::path::Path) -> Result<Self, String> {
        Self::load_keeping(path, &|_, n| n.always_there())
    }
    /// `load`, keeping on each map (its id first) the people `keep` says are there.
    pub fn load_keeping(path: &std::path::Path, keep: &dyn Fn(&str, &Npc) -> bool) -> Result<Self, String> {
        let mut w: Self =
            serde_json::from_str(&read_place_file(path).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
        // Free play's rule for who is there (SO-7, D-273): with no story flags, an object FireRed hides behind a
        // flag is not placed, as before the import kept them. A Story game's people are the actors (actors.rs), the
        // same objects by local id, present when their flag is clear.
        for m in &mut w.maps {
            m.npcs.retain(|n| keep(&m.id, n));
            for n in &mut m.npcs {
                // A person drawn by a variable has no name of his own (the import named him after it): no speaker's tag.
                if n.graphics.starts_with("OBJ_EVENT_GFX_VAR_") {
                    n.name.clear();
                }
                n.name = tag_of(&m.id, n.local_id, &n.name, &n.script);
                n.graphics = actors::own_class_graphics(&m.id, n.local_id, people_models::table().on_map(&m.id, &n.graphics));
            }
        }
        // BUG-4ad0d9d7: each map gets its two tilesets' attribute tables, shared, for `set_metatile` (FireRed reads a cell's behaviour from the
        // metatile on it). An import that kept the tables keeps one for every tileset a map names: a map without is a broken import.
        let tables: HashMap<String, std::sync::Arc<[u32]>> =
            std::mem::take(&mut w.metatile_attributes).into_iter().map(|(k, v)| (k, std::sync::Arc::from(v))).collect();
        if !tables.is_empty() {
            for m in &mut w.maps {
                let [primary, secondary] = m.tilesets.as_slice() else {
                    return Err(format!("Invalid map {}: {} tilesets named, not a primary and a secondary", m.id, m.tilesets.len()));
                };
                let table = |t: &String| tables.get(t).cloned().ok_or_else(|| format!("Invalid map {}: no metatile attributes for its tileset {t}", m.id));
                m.metatile_attributes = Some([table(primary)?, table(secondary)?]);
            }
        }
        // D-1024: the cell another map's warp puts the player on, and the floor at the foot of a down-left stairs he lands on, is plain
        // floor, never a stairs' lane warp (`landing_floor`).
        let arrivals = w.landing_floor();
        for m in &mut w.maps {
            crate::stair_lanes::complete_stair_warps(m, arrivals.get(&m.id));
        }
        // BL-3282: the cells of a doorway beside a warp warp too (doors.rs).
        doors::complete_door_warps(&mut w.maps);
        // Each warp knows whether it leads to a room or to the open, from the destination map's own FireRed data (rooms.rs `ship_doors`).
        let indoor: HashMap<String, bool> = w.maps.iter().map(|m| (m.id.clone(), m.indoor)).collect();
        for m in &mut w.maps {
            for warp in &mut m.warps {
                warp.to_indoor = indoor.get(&warp.map).copied();
            }
        }
        w.validate()?;
        Ok(w)
    }
    /// Where a whiteout wakes the player for heal-location `index` (1-based, as saved). An unknown index,
    /// a heal location the data gives no map, or a map that is not loaded is an error naming it: the
    /// player is never woken somewhere they did not heal (no home fallback).
    pub fn respawn(&self, index: u16) -> Result<(String, Cell), String> {
        let r = usize::from(index)
            .checked_sub(1)
            .and_then(|i| self.respawns.get(i))
            .ok_or_else(|| format!("Whiteout: heal location {index} is not one of the game's {} heal locations", self.respawns.len()))?;
        let map = r.map.clone().ok_or_else(|| format!("Whiteout: heal location {index} has no map in the game data"))?;
        if !self.maps.iter().any(|x| x.id == map) {
            return Err(format!("Whiteout: heal location {index} wakes the player in map {map}, which is not loaded"));
        }
        Ok((map, Cell(r.x, r.y)))
    }
    /// The cells other maps' warps put the player on, by the map they arrive in (`arrival_cell`: where the walk ends, not the warp's own
    /// cell when the warp moves him off it), read from the maps' own FireRed warp records (a `LANE` warp leads where its neighbour does).
    /// A warp to a map the world does not have is left out here: `validate` names it.
    pub fn arrival_cells(&self) -> HashMap<String, HashSet<Cell>> {
        let mut out: HashMap<String, HashSet<Cell>> = HashMap::new();
        for w in self.maps.iter().flat_map(|m| m.warps.iter()).filter(|w| w.source_index != LANE) {
            if self.maps.iter().any(|d| d.id == w.map) {
                out.entry(w.map.clone()).or_default().insert(arrival_cell(self, &w.map, w.to).0);
            }
        }
        out
    }
    /// The cells a stairs' lanes leave as plain floor (rooms.rs `complete_stair_warps`, D-1024), by map: each cell a warp puts the player
    /// on (`arrival_cells`), and, below a down-left stairs (MB_DOWN_LEFT_STAIR_WARP 0x6F) a warp lands him on, the open cell south of it:
    /// FireRed's own floor (MB_NORMAL, no warp) at the foot of the drawn stairs. He was once set down there (BUG-d65a974e: he now lands on
    /// the stairs, `arrival_cell`); it stays floor, so no stairs gains a lane and no room's plan changes.
    pub fn landing_floor(&self) -> HashMap<String, HashSet<Cell>> {
        let mut out = self.arrival_cells();
        for w in self.maps.iter().flat_map(|m| m.warps.iter()).filter(|w| w.source_index != LANE) {
            let Some(m) = self.maps.iter().find(|d| d.id == w.map) else { continue };
            let below = w.to.offset(SOUTH);
            if m.behavior(w.to) == 0x6F && m.terrain_walkable(below) {
                out.entry(w.map.clone()).or_default().insert(below);
            }
        }
        out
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
        if !m.joined.is_empty() {
            // A zone: off its grid, or on a cell that is not its own, lies the neighbour that holds that cell.
            if !m.holds(p) {
                // (a place stood apart in two halves: each half's neighbours may lie over the other's rows)
                let laid = self.laid.as_deref();
                let there = m.joined.iter().filter(|(to, _)| laid.is_none_or(|l| l.leaves_toward(id, to, p))).map(|(to, offset)| (to, Cell(p.0 - offset.0, p.1 - offset.1)))
                    .find(|(to, q)| self.map(to).holds(*q) && laid.is_none_or(|l| l.entered_from(to, id, *q)));
                if let Some((to, q)) = there {
                    return Some((to.clone(), q));
                }
            }
            return m.in_bounds(p).then(|| (id.into(), p));
        }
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
        // A side may hold several connections (Water Path's west edge meets Green Path, Six Island and Ruin Valley, each along its own rows):
        // the one whose map the cell falls on in is the way across.
        m.connections.iter().filter(|c| c.direction == direction).find_map(|c| {
            let target = self.map(&c.map);
            let p = match direction {
                "up" => Cell(p.0 - c.offset, target.height() as i32 + p.1),
                "down" => Cell(p.0 - c.offset, p.1 - m.height() as i32),
                "left" => Cell(target.width() as i32 + p.0, p.1 - c.offset),
                _ => Cell(p.0 - m.width() as i32, p.1 - c.offset),
            };
            target.in_bounds(p).then_some((c.map.clone(), p))
        })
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
/// FireRed's warp tiles (metatile_behaviors.h 72-89): MB_CAVE_DOOR 0x60 to MB_DOWN_LEFT_STAIR_WARP 0x6F, and MB_UNION_ROOM_WARP 0x71. A warp
/// event takes the player only from one of them: the step onto it needs IsWarpMetatileBehavior (field_control_avatar.c 856-860, 901-922: a
/// cave door, a ladder, a hole, a warp pad, a Lavaridge warp, a door, an escalator, the union room's), and TryArrowWarp (825-854) needs an
/// arrow warp 0x62..0x65 (IsArrowWarpMetatileBehavior 944-958) or a directional stairs 0x6C..0x6F (IsDirectionalStairWarpMetatileBehavior
/// 924-942) under the key he holds, which the game takes on the step onto it its way and from on it by the key its way, and no other way
/// (`stair_way`, `arrow_way`). `Map::warp_taken_by` is the rule (D-1106, BUG-d65a974e, BUG-04b7f29b).
pub fn warp_tile(behavior: u16) -> bool {
    matches!(behavior, 0x60..=0x6F | 0x71)
}
/// The way a directional stairs is taken (BUG-d65a974e): IsDirectionalStairWarpMetatileBehavior (field_control_avatar.c 924-942) takes the
/// left stairs (MB_UP_LEFT_STAIR_WARP 0x6D, MB_DOWN_LEFT_STAIR_WARP 0x6F) only while the player walks west, the right ones (0x6C, 0x6E) only
/// east. A directional stairs is not in IsWarpMetatileBehavior (901-922): a step onto it any other way is a step onto floor, and he lands on
/// it coming up or down (`arrival_cell`). None for any other tile.
pub fn stair_way(behavior: u16) -> Option<Cell> {
    match behavior {
        0x6C | 0x6E => Some(EAST),
        0x6D | 0x6F => Some(WEST),
        _ => None,
    }
}
/// The way an arrow warp (an exit mat) is taken (BUG-04b7f29b): TryArrowWarp (field_control_avatar.c 825-838) takes it only while the
/// player stands on it with the key of its arrow held, facing that way (IsArrowWarpMetatileBehavior 944-958: MB_EAST_ARROW_WARP 0x62 east,
/// MB_WEST_ARROW_WARP 0x63 west, MB_NORTH_ARROW_WARP 0x64 north, MB_SOUTH_ARROW_WARP 0x65 south). An arrow warp is not in
/// IsWarpMetatileBehavior (901-922): a step onto it any other way is a step onto floor, and he lands on it (`arrival_cell`). None for any
/// other tile.
pub fn arrow_way(behavior: u16) -> Option<Cell> {
    match behavior {
        0x62 => Some(EAST),
        0x63 => Some(WEST),
        0x64 => Some(NORTH),
        0x65 => Some(SOUTH),
        _ => None,
    }
}
/// MB_STRENGTH_BUTTON (metatile_behaviors.h 27): Victory Road's floor switch. A boulder pushed onto it runs the coord event on its cell
/// (HandleBoulderActivateVictoryRoadSwitch).
pub const MB_STRENGTH_BUTTON: u16 = 0x20;
/// MB_WATERFALL: surfable, but never fished (CanFish refuses it first).
pub const MB_WATERFALL: u16 = 0x13;

/// The one table of the open sky, the maker's too (tools/letsgo/open_sky.py): the secondary tilesets drawn out of doors whatever the
/// map type, and the tiles of FireRed's that are sky.
#[derive(serde::Deserialize)]
struct SkyTable {
    tilesets: Vec<String>,
    tiles: Vec<(String, u16)>,
}
fn sky_table() -> &'static SkyTable {
    static TABLE: std::sync::OnceLock<SkyTable> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| serde_json::from_str(include_str!("../tools/letsgo/open_sky.json")).expect("open_sky.json"))
}

impl Map {
    /// A place with nothing on it: the grid `tiles` with every cell open, no doors, joins or people.
    pub fn empty(id: &str, tiles: Vec<String>, spawn: Cell) -> Self {
        let count = tiles.iter().map(String::len).sum();
        Map {
            id: id.into(),
            name: id.into(),
            spawn,
            tiles,
            cells: vec![0; count],
            behaviors: vec![0; count],
            terrains: Vec::new(),
            encounter_types: vec![0; count],
            indoor: false,
            map_type: String::new(),
            weather: String::new(),
            allow_running: true,
            allow_escaping: false,
            allow_cycling: false,
            requires_flash: false,
            region_section: String::new(),
            floor_number: 0,
            music: 0,
            props: Vec::new(),
            npcs: Vec::new(),
            signs: Vec::new(),
            hidden: Vec::new(),
            warps: Vec::new(),
            connections: Vec::new(),
            shipped: Default::default(),
            metatile_attributes: None,
            dynamic_warps: Vec::new(),
            warp_doors: Vec::new(),
            laid_sky: None,
            source: String::new(),
            heights: Vec::new(),
            over: Vec::new(),
            cameras: Vec::new(),
            arenas: Arenas::default(),
            door_faces: Vec::new(),
            joined: Vec::new(),
            border: Vec::new(),
            tilesets: Vec::new(),
            tree_metatiles: None,
            bush_metatiles: Vec::new(),
            fence_metatiles: Vec::new(),
            stone_metatiles: Vec::new(),
            alt_layouts: Vec::new(),
            followers: Vec::new(),
            held: Vec::new(),
            on_layout: None,
            first_layout: None,
        }
    }
    /// IsMapTypeOutdoors (overworld.c 1228): a route, a town, a city, the sea route and underwater. An import with no map
    /// types reads its indoor flag.
    pub fn outdoors(&self) -> bool {
        if self.map_type.is_empty() {
            return !self.indoor;
        }
        matches!(self.map_type.as_str(), "MAP_TYPE_ROUTE" | "MAP_TYPE_TOWN" | "MAP_TYPE_UNDERWATER" | "MAP_TYPE_CITY" | "MAP_TYPE_OCEAN_ROUTE")
    }
    /// Closed over, with no sky and the light of a room or a cave.
    pub fn closed_over(&self) -> bool {
        !self.open_sky()
    }
    /// Under the open sky: out of doors by its type, on the sea, under the ground on a tileset drawn out of doors (Mt. Ember's
    /// summit), or with the sky for its border (the summit of Navel Rock, the roofs). FireRed's map type does not say it.
    pub fn open_sky(&self) -> bool {
        if let Some(kept) = self.laid_sky {
            return kept;
        }
        const SECOND: u16 = 640;      // the first metatile of a map's second tileset
        let table = sky_table();
        let sky_tile = |&word: &u16| {
            let tile = word & 0x3FF;
            self.tilesets.get((tile >= SECOND) as usize).is_some_and(|t| table.tiles.iter().any(|(set, id)| set == t && *id == tile))
        };
        let indoors = self.indoor && !self.on_the_sea();
        let rock = self.map_type == "MAP_TYPE_UNDERGROUND" && !self.tilesets.get(1).is_some_and(|t| table.tilesets.contains(t));
        self.border.len() == 4 && self.border.iter().all(sky_tile) || !(indoors || rock)
    }
    /// A cave by FireRed's type with rock over it: the cave's camera and far battle set.
    pub fn under_rock(&self) -> bool {
        self.map_type == "MAP_TYPE_UNDERGROUND" && !self.open_sky()
    }
    /// A dock or a ship's deck: FireRed's map type calls it a room, but it holds the sea, and a gym's pool is not the sea.
    pub fn on_the_sea(&self) -> bool {
        const MB_OCEAN_WATER: u16 = 0x15;
        self.indoor && self.behaviors.contains(&MB_OCEAN_WATER) && !self.tilesets.get(1).is_some_and(|t| t.ends_with("_gym"))
    }
    /// Inside a building: a room a doorway leads into (an indoor map, a secret base). A cave and the open air are not (FP-6: only a
    /// doorway keeps a tall Pokemon out).
    pub fn inside_building(&self) -> bool {
        !self.outdoors() && self.map_type != "MAP_TYPE_UNDERGROUND"
    }
    /// A made zone's door that lies on water (D-1543): its behaviour is a door's, its height still the water's, so one on it surfs on.
    pub fn water_door(&self, p: Cell) -> bool {
        !self.heights.is_empty() && self.in_bounds(p) && warp_tile(self.behavior(p)) && self.elevation(p) == 1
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
    fn index(&self, p: Cell) -> usize {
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
            self.shipped.get(&i).map_or(self.cells[i], |s| s.0)
        } else {
            0xffff
        }
    }
    /// The cell's behaviour as the import shipped it (before any `setmetatile` gave the cell another metatile's): what the room's match reads.
    pub fn shipped_behavior(&self, p: Cell) -> u16 {
        if self.in_bounds(p) {
            let i = self.index(p);
            self.shipped.get(&i).map_or(self.behaviors[i], |s| s.1)
        } else {
            0
        }
    }
    /// GetAttributeByMetatileIdAndMapLayout (fieldmap.c 432-450): the attribute word of metatile `metatile` (its number, bits 0-9) in this map's
    /// tilesets, a number below 640 (NUM_METATILES_IN_PRIMARY) from the primary's table, the rest from the secondary's. None when the import kept
    /// no tables or the number is past the tileset's last metatile.
    pub fn metatile_attribute(&self, metatile: u16) -> Option<u32> {
        let [primary, secondary] = self.metatile_attributes.as_ref()?;
        let id = usize::from(metatile & 0x3ff);
        let table = if id < 640 { primary.get(id) } else { secondary.get(id - 640) };
        table.copied()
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
    /// setmetatile (scrcmd.c ScrCmd_setmetatile 2103-2117, fieldmap.c MapGridSetMetatileIdAt 401-409): the cell's metatile and its collision
    /// bits replaced (the script's own `impassable`: a tileset's attributes carry no collision), its elevation kept. FireRed keeps no behaviour
    /// per cell: MapGridGetMetatileBehaviorAt (385-394) reads the metatile on the cell now from its tileset at every look, so the cell's
    /// behaviour, terrain and encounter type become the new metatile's own (BUG-4ad0d9d7: the Rocket Warehouse's door, 0x2AF, is a door,
    /// MB_WARP_DOOR, once the password opens it). An import without the tables keeps the old ones. The letter follows tools/import_world.py's
    /// rule. A cell outside the map is left as it is.
    /// Shuts or opens each held gate's cell by the save: open where any of its conditions is true.
    pub fn open_held(&mut self, events: &crate::core::Events) {
        use crate::world_layer::BLOCKED;
        for (i, opens) in &self.held {
            let shut = if opens.iter().any(|o| o.holds(events)) { 0 } else { BLOCKED };
            self.cells[*i] = (self.cells[*i] & !BLOCKED) | shut;
            for alt in &mut self.alt_layouts {
                alt.cells[*i] = (alt.cells[*i] & !BLOCKED) | shut;
            }
        }
    }

    pub fn set_metatile(&mut self, p: Cell, metatile: u16, impassable: bool) {
        if !self.in_bounds(p) {
            return;
        }
        let i = self.index(p);
        self.shipped.entry(i).or_insert((self.cells[i], self.behaviors.get(i).copied().unwrap_or(0)));
        let word = (self.cells[i] & 0xf000) | (metatile & 0x3ff) | if impassable { 0x0c00 } else { 0 };
        self.cells[i] = word;
        // A gate's cells no script names shut and open with the gate's own.
        let followers: Vec<usize> = self.followers.iter().filter(|f| f.0 == p).map(|f| self.index(f.1)).collect();
        for j in followers {
            self.shipped.entry(j).or_insert((self.cells[j], self.behaviors.get(j).copied().unwrap_or(0)));
            self.cells[j] = (self.cells[j] & !0x0c00) | (word & 0x0c00);
        }
        // decode_layout's fields of the attribute word (tools/import_world.py): behaviour bits 0-8, terrain 9-13, encounter type 24-26.
        // A made zone (it has heights of its own) takes only the arrows from FireRed's tiles: the rest of what a tile does is the zone's own.
        if let Some(a) = self.metatile_attribute(metatile).filter(|a| self.heights.is_empty() || (u32::from(MB_SPIN_RIGHT)..=u32::from(MB_STOP_SPINNING)).contains(&(a & 0x1ff))) {
            if let Some(b) = self.behaviors.get_mut(i) {
                *b = (a & 0x1ff) as u16;
            }
            if let Some(t) = self.terrains.get_mut(i) {
                *t = ((a >> 9) & 31) as u8;
            }
            if let Some(e) = self.encounter_types.get_mut(i) {
                *e = ((a >> 24) & 7) as u8;
            }
        }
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
    /// SV-10: the name of the second layout whose cells this map shows now, None while it shows its first. Read from the cells themselves, so
    /// it holds however the layout was set (`set_layout`, `set_layout_named`) and after an entry put the first one back. The scenery draws the
    /// scenes the import made for this layout (models.rs `Scenery::off_layout`): the Dunsparce Tunnel's dug-out tunnel.
    pub fn layout_showing(&self) -> Option<&str> {
        self.alt_layouts.iter().find(|a| a.cells == self.cells && a.tiles == self.tiles).map(|a| a.name.as_str())
    }
    /// D-1020: a solid Let's Go prop's footprint blocks the cell (FireRed's impassable collision, the word a script's setmetatile makes), or the
    /// cell goes back to FireRed's own (`blocked` false: the import lists only cells FireRed lets one walk, so the cell is walkable again).
    /// A cell outside the map stops with its name.
    pub fn set_prop_block(&mut self, p: Cell, blocked: bool) {
        assert!(self.in_bounds(p), "{}: a prop's blocked cell ({}, {}) lies outside the map", self.id, p.0, p.1);
        let i = self.index(p);
        self.cells[i] = if blocked { self.cells[i] | 0x0c00 } else { self.cells[i] & !0x0c00 };
    }
    pub fn terrain_walkable(&self, p: Cell) -> bool {
        self.in_bounds(p) && ((self.cell(p) >> 10) & 3) == 0
    }
    /// Whether the cell has no collision as the map SHIPPED (a script's setmetatile does not change it): what the room's plan reads, so a
    /// gate a script opens or shuts is still the room's same piece.
    pub fn shipped_walkable(&self, p: Cell) -> bool {
        self.in_bounds(p) && ((self.shipped_cell(p) >> 10) & 3) == 0
    }
    /// D-1106: the warp a step onto `c` takes (`Game::arrive`). A warp event fires on arrival only on a warp tile (`warp_tile`) or on an
    /// exit mat's side cell (BL-3282: a plain cell beside a warp tile whose warp leads to the same map, the other half of a wide mat), as the
    /// game's own lanes do (`LANE`: doors.rs, rooms.rs). Any other FireRed warp event on a cell the map ships open is only where warps arrive
    /// (field_control_avatar.c 860: TryStartWarpEventScript takes no warp off a tile IsWarpMetatileBehavior refuses): the cell a hole drops
    /// the player on (Seafoam, the Dotted Hole, the Mansion, Victory Road), the Game Corner's (11, 13), Lance's room's way in and the Hall of
    /// Fame's; stepping there takes him nowhere. One the map ships blocked fires: a script may open it with setmetatile (the League's doors,
    /// which `set_metatile` makes cave doors, MB_CAVE_DOOR, the metatile's own behaviour).
    /// A directional stairs is such a cell too, whichever way he steps onto it (what the rooms, the diagonals and the boulders read); the step
    /// itself takes it only its own way (`warp_taken_by`).
    pub fn warp_taken_at(&self, c: Cell) -> Option<&Warp> {
        self.warps.iter().find(|w| w.at == c && self.fires(w))
    }
    /// BUG-d65a974e: the warp a step onto `c` going `d` takes (`Game::arrive`, route.rs): `warp_taken_at`'s, except that a directional
    /// stairs and an arrow warp (BUG-04b7f29b) are taken only going their own way (`warp_way`); any other way they are floor (FireRed's
    /// TryArrowWarp, field_control_avatar.c 825-850: only the held key that way warps from them).
    pub fn warp_taken_by(&self, c: Cell, d: Cell) -> Option<&Warp> {
        self.warps.iter().find(|w| w.at == c && self.fires(w) && self.warp_way(w).is_none_or(|way| way == d))
    }
    /// The directional stairs' or arrow warp's warp taken by the key `d` from where he stands on `c` (TryArrowWarp: standing on it, the key
    /// held its way; what lies beyond it does not matter). None for any other cell or way, and for a warp taken by any step.
    pub fn stair_warp(&self, c: Cell, d: Cell) -> Option<&Warp> {
        self.warps.iter().find(|w| w.at == c && self.fires(w) && self.warp_way(w) == Some(d))
    }
    /// The one way the warp `w` is taken, or None where any step onto it takes it: a directional stairs' (`stair_way`) and an arrow warp's
    /// (`arrow_way`, BUG-04b7f29b); a lane the game adds beside one (BL-3256, `LANE`) is the same way through, taken the same way as the
    /// FireRed warp it copies (the same place, the same cell); an exit mat's side cell (BL-3282, `fires`: the other half of a wide mat) the
    /// way of the arrow beside it.
    pub fn warp_way(&self, w: &Warp) -> Option<Cell> {
        let way = |c: Cell| stair_way(self.behavior(c)).or_else(|| arrow_way(self.behavior(c)));
        if w.source_index == LANE {
            return self.warps.iter().find(|v| v.source_index != LANE && v.map == w.map && v.to == w.to).and_then(|v| way(v.at));
        }
        if !warp_tile(self.behavior(w.at)) {
            return self
                .warps
                .iter()
                .find(|v| v.source_index != LANE && v.map == w.map && (v.at.0 - w.at.0).abs() + (v.at.1 - w.at.1).abs() == 1)
                .and_then(|v| arrow_way(self.behavior(v.at)));
        }
        way(w.at)
    }
    /// A laid zone's door seen from the cell before it (`warp_doors`: its arrow warp leads north, the door tile ahead). A step onto it takes
    /// nothing: the key held north from it opens the door (`Game::try_laid_door`), the free walk's way and the grid's (BUG-5e1a7c6b).
    pub fn door_step(&self, c: Cell) -> bool {
        self.in_bounds(c.offset(NORTH)) && self.warp_doors.contains(&c) && self.stair_warp(c, NORTH).is_some()
    }
    /// Whether the step onto the warp `w` of this map takes it (`warp_taken_at`).
    pub fn fires(&self, w: &Warp) -> bool {
        self.fires_by(w, |c| self.behavior(c))
    }
    /// `fires` on the map as it shipped (the behaviours before any script's `setmetatile`): what the room's plan reads, so the Game Corner's
    /// hidden stairs are drawn as the room ships them.
    pub fn fires_as_shipped(&self, w: &Warp) -> bool {
        self.fires_by(w, |c| self.shipped_behavior(c))
    }
    fn fires_by(&self, w: &Warp, behavior: impl Fn(Cell) -> u16) -> bool {
        let mat_side = || {
            self.warps.iter().any(|v| v.source_index != LANE && v.map == w.map && (v.at.0 - w.at.0).abs() + (v.at.1 - w.at.1).abs() == 1 && warp_tile(behavior(v.at)))
        };
        w.source_index == LANE || warp_tile(behavior(w.at)) || !self.shipped_walkable(w.at) || mat_side()
    }
    /// Whether the cell is one of this place's own: on its grid and not written blank.
    pub fn holds(&self, p: Cell) -> bool {
        self.in_bounds(p) && self.tiles[p.1 as usize].as_bytes()[p.0 as usize] != b' '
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
            metatile_attributes: None,
            behaviors: vec![0; width * height],
            terrains: vec![],
            encounter_types,
            indoor: false,
            map_type: String::new(),
            allow_running: true,
            allow_escaping: false,
            allow_cycling: false,
            requires_flash: false,
            weather: String::new(),
            region_section: String::new(),
            floor_number: 0,
            music: 0,
            props: vec![],
            npcs: vec![],
            signs: vec![],
            hidden: vec![],
            warps: vec![],
            connections: vec![],
            source: String::new(),
            heights: vec![],
            over: vec![],
            cameras: vec![],
            arenas: Default::default(),
            door_faces: vec![],
            joined: vec![],
            border: vec![],
            tilesets: vec![],
            tree_metatiles: None,
            bush_metatiles: Vec::new(),
            fence_metatiles: Vec::new(),
            stone_metatiles: Vec::new(),
            alt_layouts: vec![],
            followers: Vec::new(),
            held: Vec::new(),
            on_layout: None,
            first_layout: None,
            dynamic_warps: Vec::new(),
            warp_doors: Vec::new(),
            laid_sky: None,
        }
    }
}
/// Task_DoorWarp under way (field_fadetransition.c 743-784): the door's cell, its sequence, and whether his one step into it has begun.
#[derive(Clone, Debug)]
pub struct DoorWarp {
    pub cell: Cell,
    pub entering: door_anim::Entering,
    pub walked: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Collision {
    None,
    Boundary,
    Impassable,
    Elevation,
    Npc,
    Ledge,
}
fn directional_block(b: u16, d: Cell) -> bool {
    match d {
        EAST => [0x30, 0x34, 0x36].contains(&b),
        WEST => [0x31, 0x35, 0x37].contains(&b),
        NORTH => [0x32, 0x34, 0x35].contains(&b),
        SOUTH => [0x33, 0x36, 0x37].contains(&b),
        _ => true,
    }
}
/// Whether a warp taken from a cell of this behaviour plays `SE_EXIT` as its fade begins: DoWarp does (field_fadetransition.c 535-544), and
/// the stair warps do (Task_StairWarp, 818). The others make their own sequence without it: the animated door (DoDoorWarp), the escalators,
/// the Lavaridge floor warp, the warp pad (DoTeleportWarp, its own SE_WARP_IN), the fall (DoFallWarp) and the Union Room's.
pub fn warp_plays_exit(behavior: u16) -> bool {
    !matches!(behavior, 0x66 | 0x67 | 0x68 | 0x69 | 0x6A | 0x6B | 0x71)
}
/// GetWalkInPlaceSlowMovementAction: the frames a walk in place after a collision lasts.
pub const BUMP_FRAMES: u8 = 16;
/// PlayCollisionSoundIfNotFacingWarp: whether a step into something is heard. `here` is the behaviour of the cell he stands on and `ahead` the
/// one he pushes toward (None past the world): no sound on a stairs or an arrow warp of that way (its own warp is what the key asks for) or
/// pushing north at a warp door (the door is what he walks into).
pub fn bump_is_heard(here: u16, ahead: Option<u16>, d: Cell) -> bool {
    if arrow_way(here) == Some(d) || stair_way(here) == Some(d) {
        return false;
    }
    !(d == NORTH && ahead == Some(0x69))
}
/// Whether a tile of this behaviour is a ledge that is jumped in direction `d` (the jump lands two cells on).
pub fn ledge_jump(b: u16, d: Cell) -> bool {
    ledge(b, d)
}
fn ledge(b: u16, d: Cell) -> bool {
    matches!(
        (b, d),
        (0x38, EAST) | (0x39, WEST) | (0x3a, NORTH) | (0x3b, SOUTH)
    )
}
/// PC extension: both routes around a diagonal must be clear, preventing corner cutting.
fn diagonal_collision(world: &World, id: &str, p: Cell, elevation: u8, d: Cell) -> Collision {
    let Some(end) = world.destination(id, p.offset(d)) else {
        return Collision::Boundary;
    };
    for first in [Cell(d.0, 0), Cell(0, d.1)] {
        let result = collision(world, id, p, elevation, first);
        if result != Collision::None {
            return if result == Collision::Ledge {
                Collision::Impassable
            } else {
                result
            };
        }
        let Some((map, q)) = world.destination(id, p.offset(first)) else {
            return Collision::Boundary;
        };
        let m = world.map(&map);
        // Doors, stairs and ledges retain cardinal entry semantics (a warp event that does not fire, D-1106, is floor).
        if m.warp_taken_at(q).is_some() {
            return Collision::Impassable;
        }
        let second = Cell(d.0 - first.0, d.1 - first.1);
        let result = collision(world, &map, q, elevation, second);
        if result != Collision::None {
            return if result == Collision::Ledge {
                Collision::Impassable
            } else {
                result
            };
        }
        if world.destination(&map, q.offset(second)) != Some(end.clone()) {
            return Collision::Boundary;
        }
    }
    if world.map(&end.0).warp_taken_at(end.1).is_some() {
        return Collision::Impassable;
    }
    Collision::None
}
/// Camera-relative keyboard intent, quantized to four or eight directions.
pub fn camera_direction(x: i32, z: i32, yaw: f32, diagonal: bool) -> Option<Cell> {
    if x == 0 && z == 0 {
        return None;
    }
    let (sn, cs) = yaw.sin_cos();
    let (x, z) = (
        x as f32 * cs + z as f32 * sn,
        -x as f32 * sn + z as f32 * cs,
    );
    if diagonal {
        let angle =
            (x.atan2(z) / std::f32::consts::FRAC_PI_4).round() * std::f32::consts::FRAC_PI_4;
        Some(Cell(angle.sin().round() as i32, angle.cos().round() as i32))
    } else if x.abs() > z.abs() {
        Some(Cell(if x > 0. { 1 } else { -1 }, 0))
    } else {
        Some(Cell(0, if z > 0. { 1 } else { -1 }))
    }
}
/// FireRed's currentElevation for a step from `cell` of `map` by one who keeps `kept` (`Game::elevation`): 0 on a 0 cell, else the one kept. The one
/// rule: `Game::collision_elevation` and every search that walks the player (route, flight, the puzzle rigs) read it here.
pub fn step_elevation(world: &World, map: &str, cell: Cell, kept: u8) -> u8 {
    if world.map(map).elevation(cell) == 0 { 0 } else { kept }
}

pub fn collision(world: &World, id: &str, p: Cell, elevation: u8, d: Cell) -> Collision {
    if d.0.abs() == 1 && d.1.abs() == 1 {
        return diagonal_collision(world, id, p, elevation, d);
    }

    let Some((target, q)) = world.destination(id, p.offset(d)) else {
        return Collision::Boundary;
    };
    let m = world.map(&target);
    let current = world.map(id);
    // CheckForObjectEventCollision: ledge behaviour overrides the ordinary solid tile bit.
    if ledge(m.behavior(q), d) {
        return Collision::Ledge;
    }
    // TryDoorWarp is handled before ordinary collision in field_control_avatar.c (a directional stairs is not a door: BUG-d65a974e).
    if d == NORTH && m.behavior(q) == 0x69 && m.warps.iter().any(|w| w.at == q) {
        return Collision::None;
    }
    // The Mew truck stands on FireRed's own truck cells, which the map blocks: pushing it is the way the player meets it (mew_truck.rs).
    if m.npcs.iter().any(|n| n.claims(q) && n.script == crate::mew_truck::TRUCK_SCRIPT) {
        return Collision::Npc;
    }
    if !m.terrain_walkable(q)
        || directional_block(current.behavior(p), d)
        || directional_block(m.behavior(q), Cell(-d.0, -d.1))
    {
        return Collision::Impassable;
    }
    let e = m.elevation(q);
    if elevation != 0 && e != 0 && e != 15 && e != elevation {
        return Collision::Elevation;
    }
    if m.npcs
        .iter()
        .any(|n| n.claims(q) && (elevation == 0 || n.elevation == 0 || n.elevation == elevation))
    {
        return Collision::Npc;
    }
    Collision::None
}
#[derive(Clone, Copy, Default)]
pub struct Input {
    pub direction: Option<Cell>,
    pub run: bool,
    pub interact: bool,
}
#[derive(Clone, Debug)]
pub struct Motion {
    pub from: Cell,
    pub to: Cell,
    pub target_map: String,
    pub ticks: u8,
    pub duration: u8,
    pub jump: bool,
}
/// How high a jump lifts the player `progress` (0 to 1) of the way through it (a ledge jump); 0 when it is no jump.
pub fn jump_rise(jump: bool, progress: f32) -> f32 {
    if jump { (progress.clamp(0., 1.) * std::f32::consts::PI).sin() * 0.6 } else { 0. }
}
impl Motion {
    pub fn progress(&self) -> f32 {
        self.ticks as f32 / self.duration as f32
    }
}
#[derive(Clone, Debug)]
pub struct Game {
    /// The arrow held as a warp took him, and the place he left: until a frame without it, no warp of the grid's step leads him
    /// back there (BUG-5e1a7c7b; the free walk holds its own, `free::Controller`).
    pub(crate) back: Option<(Cell, String)>,
    /// FireRed's escape warp (gSaveBlock1Ptr->escapeWarp): the outdoor cell in front of the door last entered from the
    /// outdoors into a place that is not (UpdateEscapeWarp). The ESCAPE ROPE and DIG take the player there. The save keeps
    /// it (core::State::escape_warp); None until a door has been taken.
    pub escape_warp: Option<(String, Cell)>,
    /// The player's name for the lines the Game says itself (the scripts-off Route 1 POTION); the field keeps it the
    /// save's (core::State::player_name).
    pub player_name: String,
    pub map: String,
    pub position: Cell,
    pub facing: Cell,
    pub elevation: u8,
    /// FireRed's `previousCoords` (ObjectEvent): the cell the last step left, with its map. ObjectEventUpdateElevation reads the elevation of
    /// both this and the current cell. A teleport (warp, spawn) sets it to the cell he stands on.
    pub previous: (String, Cell),
    pub dialogue: Option<(String, Vec<String>, usize)>,
    pub motion: Option<Motion>,
    pub running_shoes: bool,
    pub field_scripts: bool,
    pub script_locked: bool,
    /// How many warps (doors, stairs, cave mouths) the player has gone through: the field loads the map anew at each
    /// one, also at a warp that lands on the map it started on (FireRed's LoadMapFromWarp runs at every warp).
    pub warps: u32,
    pub pending_script: Option<(String, String)>,
    /// A hidden item was pressed: the field puts its flag, item and quantity where its script reads them.
    pub pending_hidden: Option<HiddenItem>,
    /// A PC was booted up (A in front of an MB_PC tile): the boxes open after FireRed's line (BL-3011).
    pub pending_pc: bool,
    pub allow_diagonal: bool,
    pub flags: HashSet<String>,
    pub inventory: HashMap<String, u16>,
    pub ticks: u64,
    /// The tick on which the last step ended (he stood on its cell): what a pace is read from.
    pub step_ended_at: u64,
    pub last_collision: Collision,
    /// The Pokemon the player rides (FireRed's bike avatar state, riding.rs): set by the BICYCLE or RIDE, cleared by the same use
    /// again or by a warp into a map that does not allow cycling; it moves at the mount's speed.
    pub mount: Option<riding::Mount>,
    /// The Pokemon that carries him on the water (surf.rs, RD-8): FireRed's SURFING avatar state. Set by the jump onto the water and by
    /// `surf::keep` (a way in that ends on the water), cleared by the jump onto the land; he moves at the run's speed on it.
    pub surf: Option<surf::Surfer>,
    /// A at the water he faces: what FireRed's script would be asked (surf.rs); the field answers it by its rules.
    pub pending_surf: Option<surf::Ask>,
    /// FireRed's FLAG_SYS_USE_STRENGTH as the technique rules set it (field_move::is_on, mirrored every frame by `surf::keep`): boulders move.
    pub strength: bool,
    /// High flight (flight.rs, FL-6): the sky he is in, if any. Set by X RISE on a flyer, ended by the landing.
    pub sky: Option<flight::Sky>,
    /// What the sky rules ask of the player's game (flight.rs Pass), copied by the field every frame.
    pub sky_pass: flight::Pass,
    /// The line a closed sky turned him round with (FL-9): the field says it once.
    pub sky_said: Option<String>,
    /// A boulder is being pushed (strength.rs): the cell it stands on and the way; the field takes it and moves the boulder.
    pub pending_push: Option<(Cell, Cell)>,
    /// The world's data named the boulder of `pending_push` as leaving a cell: (its cell, that cell). The room's own check says whether it was so (surf_field.rs).
    pub leaving_seen: Option<(Cell, Cell)>,
    /// The doors that open before the step into them (FireRed's Task_DoorWarp, door_anim.rs), by map: the cell of each door whose panel the
    /// install draws (the importer's per-door records, scenery.json fit.door_panels.doors) and how it sounds. A map with no records keeps
    /// the step-and-warp it always had: no door wait, no sequence. The real game fills this from the install; the tests' games keep it empty.
    pub door_cells: HashMap<String, Vec<(Cell, door_anim::DoorSound)>>,
    /// The doors of the drawn place before which he stands as they open, by a cell of the door (D-2310, `door_anim::he_stands`). The
    /// presentation fills it from the leaves it stands; empty, he walks in.
    pub door_stands: Vec<Cell>,
    /// The door sequence under way, and whether the player is hidden by it (Task_DoorWarp case 2 hides him as the door closes).
    pub door_warp: Option<DoorWarp>,
    pub door_hidden: bool,
    /// The door sequence of an arrival under way (a way out through a door that has a record in `door_cells`).
    /// He has gone through a door, in or out, and the screen is still dark: nobody moves until the picture comes back (BUG-24511ded, D-2173).
    pub door_arrival: bool,
    /// The doors a script holds open (`opendoor` until `closedoor`), each by its map and its door's own cell.
    pub script_doors: Vec<(String, Cell)>,
    /// The sounds the door sequences asked for since the field last took them (PlaySE of Task_DoorWarp and Task_ExitDoor).
    pub door_sounds: Vec<door_anim::DoorSound>,
    /// The screen is dark while the new place is built: the arrival's door sequence does not count its frames then (FireRed's map is loaded
    /// before the fade-in begins). The presentation sets it every frame from the darkness; an arrival through a door sets it until then.
    pub screen_held: bool,
    /// FieldFadeTransitionBackgroundEffectIsFinished: the screen is fully lit again. The presentation sets it every frame.
    pub fade_done: bool,
    /// Frames left of the player's walk in place while the boulder he pushes moves (PUSH_FRAMES at the start).
    pub pushing: u8,
    /// Where the free-moving player's body is while that controller drives (None in grid movement: the cell's centre).
    pub body: Option<[f32; 2]>,
    /// FireRed's dynamic warp (gSaveBlock1Ptr->dynamicWarp): where the doors of a lift ([`Map::dynamic_warps`]) lead. Set by the
    /// way into a lift (the cell the player stood on, SetupWarp: the floor he came from) and by the lift's script
    /// (`setdynamicwarp`: the floor he chose). The save keeps it (core::State::dynamic_warp).
    pub dynamic_warp: Option<(String, Cell)>,
    /// The last warp the player took was a fall through a hole (the cell he stepped on has MB_FALL_WARP, 0x66): the field reads it once
    /// when the map is made (FieldCB_FallWarpExit: landing on the water of the Seafoam Islands' B3F or B4F sets VAR_TEMP_1).
    pub fell: bool,
    /// The way the spinner floor is carrying the player (FireRed's PLAYER_AVATAR_FLAG_FORCED with its lastSpinTile): set when a
    /// step ends on a spinner tile, kept over the plain floor between, ended by a stopping tile or a wall.
    spin: Option<Cell>,
    /// ForcedMovement_Slip: a step ended on ice (MB_ICE or the Trick House's slippery floor) and the player is not his own: the next step is taken the way he was
    /// moving (his facing), whatever key is held, until a step ends on another floor or a wall or a person is ahead. Not set by a warp: FireRed's
    /// PlayerAllowForcedMovementIfMovingSameDirection takes the controls away only when a step was under way.
    slip: bool,
    /// A spin step began since the field last asked: it plays the spin's sound (PlaySpinSound).
    pub spun: bool,
    /// A warp taken from an escalator's tile this tick (field_effect.c EscalatorWarpEffect_2: `PlaySE(SE_ESCALATOR)` as the ride starts); the field plays the sound and clears it.
    pub escalator: bool,
    /// The hooks the walk asked for since the field last took them (`sound_hooks`): the ledge's jump (PlayerJumpLedge, SE_LEDGE) and
    /// a step into a wall (PlayCollisionSoundIfNotFacingWarp, SE_WALL_HIT). Both the grid's step and free movement push here.
    pub step_sounds: Vec<&'static str>,
    /// The tick from which a wall is heard again: FireRed's walk in place after a collision (GetWalkInPlaceSlowMovementAction, 16 frames)
    /// holds the next try, so a key held against a wall bumps once in 16 ticks, not on every one.
    bump_after: u64,
    /// WATERFALL is carrying him up (waterfall.rs, Task_UseWaterfall): he walks north, a tile at a time, while he stands on a waterfall.
    pub climbing: bool,
    turn_ticks: u8,
    continuous: bool,
    pending_potion: bool,
}
/// The cell a warp puts the player on, and the way he then faces: a door puts him on the room-side cell to the south; an arrow warp (an
/// exit mat) leaves him ON it, facing as he came (BUG-04b7f29b: Task_ExitNonDoor, field_fadetransition.c 441-459, moves him nowhere; an
/// arrow warp is taken only by its arrow's key held on it, TryArrowWarp 825-838, `arrow_way`, so he walks off it any other way; set north of
/// the south arrow, he lost the cells beside the mat that only a step across it reaches, as Victory Road 2F's (49, 12)); a warp
/// pad (MB_REGULAR_WARP 0x67) leaves him ON the pad (BUG-9fc1d89e: SetUpWarpExitTask, field_fadetransition.c 242-279, runs Task_ExitNonDoor
/// 441-459 for it, which moves him nowhere; a pad is taken only by a step onto it, field_control_avatar.c 856-860 and 901-921 on tookStep, so
/// landing on one takes nothing until he steps off and back on; set north of Silph Co. 5F's pad from 9F, he stood on the corridor side, and
/// the CARD KEY's room, entered only from the pad's south, was a step onto the pad away); a directional stairs leaves him ON the stairs facing away from its way (BUG-d65a974e:
/// field_fadetransition.c ExitStairsMovement 922-946 walks him in place onto it, facing east from the left stairs, west from the right, and
/// he walks off it; the down-left stairs once moved him south, into a pocket at Pokemon Tower 5F whose only way out was the stairs back);
/// the rest leave him on the warp's own cell. Where a warp ends is one rule, for the step (`Game::arrive`), the way-finder (route.rs) and
/// the landing question (flight::can_land).
pub fn arrival_cell(world: &World, map: &str, to: Cell) -> (Cell, Option<Cell>) {
    let m = world.map(map);
    if let Some(way) = stair_way(m.behavior(to)) {
        return (to, Some(Cell(-way.0, -way.1)));
    }
    let d = if m.behavior(to) == 0x69 { Some(SOUTH) } else { None };
    match d {
        Some(d) if m.terrain_walkable(to.offset(d)) => (to.offset(d), Some(d)),
        _ => (to, None),
    }
}

impl Game {
    /// A new game, Story or Free play, where FireRed starts one (design BL-2859 V-8, 0.9.0 C-2): the map and tile of
    /// new_game.c WarpToPlayersRoom as the intro import holds them (the one source), facing south (overworld.c
    /// GetAdjustedInitialDirection: a warp with no direction onto plain floor); Pallet Town in a world without it.
    /// A new game begins as FireRed's does: without the RUNNING SHOES (the aide gives them in Pewter City); the rules' own grant is
    /// `Session::follow_shoes`, every frame.
    pub fn new_game(world: &World, intro: &intro::Intro) -> Self {
        match intro.start_in(world) {
            Some((map, cell)) => {
                let mut g = Self::new(world, &map);
                g.position = cell;
                g.elevation = world.map(&map).elevation(cell);
                g.facing = SOUTH;
                g.running_shoes = false;
                g
            }
            None => {
                let mut g = Self::new(world, "pallet");
                g.running_shoes = false;
                g
            }
        }
    }
    pub fn new(world: &World, id: &str) -> Self {
        let position = world.map(id).spawn;
        Self {
            escape_warp: None,
            dynamic_warp: None,
            fell: false,
            spin: None,
            slip: false,
            spun: false,
            escalator: false,
            back: None,
            climbing: false,
            map: id.into(),
            position,
            facing: SOUTH,
            elevation: world.map(id).elevation(position),
            previous: (id.into(), position),
            dialogue: None,
            motion: None,
            running_shoes: true,
            field_scripts: false,
            script_locked: false,
            warps: 0,
            pending_script: None,
            pending_hidden: None,
            pending_pc: false,
            allow_diagonal: false,
            flags: HashSet::new(),
            inventory: HashMap::new(),
            ticks: 0,
            step_ended_at: 0,
            last_collision: Collision::None,
            mount: None,
            surf: None,
            pending_surf: None,
            strength: false,
            sky: None,
            sky_pass: flight::Pass::default(),
            sky_said: None,
            pending_push: None,
            leaving_seen: None,
            door_cells: HashMap::new(),
            door_stands: Vec::new(),
            door_warp: None,
            door_hidden: false,
            door_arrival: false,
            script_doors: Vec::new(),
            door_sounds: Vec::new(),
            step_sounds: Vec::new(),
            bump_after: 0,
            screen_held: false,
            fade_done: true,
            pushing: 0,
            turn_ticks: 0,
            continuous: false,
            pending_potion: false,
            body: None,
            player_name: crate::core::DEFAULT_PLAYER_NAME.into(),
        }
    }
    pub fn busy(&self) -> bool {
        self.motion.is_some() || self.turn_ticks > 0 || self.pushing > 0 || self.script_locked || self.sky.as_ref().is_some_and(flight::Sky::moving)
    }
    /// He is in continuous movement (CheckMovementInputNotOnBike): a new direction now moves him at once instead of turning him in place.
    /// It ends on the first tick that reads no direction (`tick`).
    pub fn continuous(&self) -> bool {
        self.continuous
    }
    /// Where the player's body is, for the people who must not step into it: the free controller's position while it
    /// stands in `position`'s cell, else the cell's centre.
    pub fn body_pos(&self) -> [f32; 2] {
        self.body.filter(|b| free::cell(*b) == self.position).unwrap_or([self.position.0 as f32, self.position.1 as f32])
    }
    /// Riding is allowed where the player stands: the map's header allows cycling and the tile does not forbid it
    /// (FieldUseFunc_Bike: Overworld_IsBikingAllowed and IsBikingDisallowedByPlayer; MB_RUNNING_DISALLOWED).
    pub fn can_ride_here(&self, world: &World) -> bool {
        let m = world.map(&self.map);
        self.surf.is_none() && m.allow_cycling && riding::bike_tile(m.behavior(self.position)) != riding::BikeTile::Forbidden
    }
    /// GetOnOffBike, getting on: false (nothing changes) where riding is not allowed.
    pub fn get_on(&mut self, world: &World, mount: riding::Mount) -> bool {
        if !self.can_ride_here(world) {
            return false;
        }
        self.mount = Some(mount);
        true
    }
    pub fn tick(&mut self, world: &World, input: Input) {
        self.body = None;
        self.ticks += 1;
        self.sky_tick();
        if self.back.as_ref().is_some_and(|(way, _)| input.direction != Some(*way)) {
            self.back = None;
        }
        // GetAdjustedInitialTransitionFlags: a map that does not allow cycling puts the player on foot, whatever brought him in.
        if self.mount.is_some() && (!world.map(&self.map).allow_cycling || self.surf.is_some()) {
            self.mount = None;
        }
        // Task_DoorWarp: the door opens, he steps in, it closes and the screen fades before the warp (the task runs before the movement).
        if self.door_warp.is_some() {
            self.door_frame(world);
            return;
        }
        if self.door_held() {
            return;
        }
        // A step under way takes the whole frame.
        if self.motion.is_some() {
            self.advance_motion(world);
            return;
        }
        self.control(world, input);
        // A step begun this frame also takes its first frame of movement now (event_object_movement.c 5649-5653: every
        // MovementAction_*_Step0 inits the step and returns its Step1, which moves the sprite, in the same frame). So a step of
        // `duration` frames ends on its duration-th frame counting the frame of the key, and the next starts on the frame after:
        // a tile takes exactly `duration` frames (16 on foot, 6 on the bike), and the frame between, where the step has ended and
        // the next has not begun, is the one FireRed's ProcessPlayerFieldInput runs the step's events on (field_control_avatar.c
        // 137-142: tookStep at T_TILE_CENTER, before the player's movement that frame; overworld.c 1401-1405).
        if self.motion.is_some() {
            self.advance_motion(world);
        }
    }
    /// One frame of the step under way: on its last, he stands on its cell.
    pub(crate) fn advance_motion(&mut self, world: &World) {
        let Some(m) = &mut self.motion else {
            return;
        };
        m.ticks += 1;
        if m.ticks >= m.duration {
            let m = self.motion.take().unwrap();
            self.previous = (std::mem::replace(&mut self.map, m.target_map), m.from);
            self.position = m.to;
            self.step_ended_at = self.ticks;
            self.settle_elevation(world);
            // The warp of a door waits for the door (Task_DoorWarp case 4 begins it); a step north onto the cell before a laid door
            // takes nothing either, its door opens to the key held from there.
            if self.door_warp.is_none() {
                if self.facing == NORTH && world.map(&self.map).door_step(self.position) {
                    self.entered_cell(world);
                } else {
                    self.arrive_at(world, true);
                }
            }
        }
    }
    /// TryDoorWarp (field_control_avatar.c 987-1004): north into an animated warp door that has a record and a warp opens the door first (Task_DoorWarp
    /// begins, its case 0 in this frame); false where the cell ahead is no such door. The grid's step and the free body's both ask it.
    /// Where the door sequence under way has the door that covers a cell of `has`: FireRed moves a door only as he walks in
    /// (Task_DoorWarp) or out (Task_ExitDoor); one he merely stands by is shut.
    pub fn door_moving(&self, has: &dyn Fn(Cell) -> bool) -> door_anim::Door {
        // A laid zone names its door by the cell before it (the arrow warp), FireRed by the door's own tile.
        let has = |c: Cell| has(c) || has(c.offset(SOUTH));
        match &self.door_warp {
            Some(w) if has(w.cell) => w.entering.door,
            _ if self.script_doors.iter().any(|(map, c)| *map == self.map && has(*c)) => door_anim::Door::Open,
            _ => door_anim::Door::Closed,
        }
    }
    /// A script's `opendoor` / `closedoor` at `cell`: true where the made place has a door there (its warp, or the arrow warp on the
    /// cell before it), whose leaf then stands open until the close.
    pub fn script_door(&mut self, world: &World, open: bool, cell: Cell) -> bool {
        let m = world.map(&self.map);
        let door = m.warp_doors.contains(&cell.offset(SOUTH)) || m.warps.iter().any(|w| w.at == cell);
        if door {
            self.script_doors.retain(|(map, c)| (map, *c) != (&self.map, cell));
            if open {
                self.script_doors.push((self.map.clone(), cell));
            }
        }
        door
    }
    /// Task_DoorWarp on a laid zone's door: its arrow warp stands on the cell before the door (`Map::warp_doors`), so north from
    /// there opens the door tile ahead and walks him into it, as FireRed does from the same cell.
    pub(crate) fn try_laid_door(&mut self, world: &World) -> bool {
        if !world.map(&self.map).door_step(self.position) {
            return false;
        }
        let tile = self.position.offset(NORTH);
        self.door_sounds.push(door_anim::DoorSound::Normal);
        self.door_warp = Some(DoorWarp { cell: tile, entering: door_anim::Entering::new(), walked: false });
        self.door_frame(world);
        true
    }
    pub(crate) fn try_door_warp(&mut self, world: &World) -> bool {
        let ahead = self.position.offset(NORTH);
        let m = world.map(&self.map);
        let record = self.door_cells.get(&self.map).and_then(|cells| cells.iter().find(|(c, _)| *c == ahead));
        let Some((_, sound)) = record.filter(|_| door_anim::animates(m.behavior(ahead)) && m.warp_taken_at(ahead).is_some()) else { return false };
        self.door_sounds.push(*sound);
        self.door_warp = Some(DoorWarp { cell: ahead, entering: door_anim::Entering::new(), walked: false });
        self.door_frame(world);
        true
    }
    /// One frame of Task_DoorWarp: its events, then the movement of the frame.
    fn door_frame(&mut self, world: &World) {
        let Some(mut dw) = self.door_warp.take() else { return };
        let still = dw.walked && self.motion.is_none();
        let event = dw.entering.frame(still);
        match event {
            Some(door_anim::Event::Walk(door_anim::Way::North)) => {
                // MOVEMENT_ACTION_WALK_NORMAL_UP: one step at the normal pace, whatever he rides.
                // (before a leaf he would walk into he stands, the step's time the same: D-2310)
                let stands = self.door_stands.iter().any(|c| *c == dw.cell || *c == dw.cell.offset(SOUTH));
                let to = if stands { self.position } else { dw.cell };
                self.motion = Some(Motion { from: self.position, to, target_map: self.map.clone(), ticks: 0, duration: 16, jump: false });
                dw.walked = true;
            }
            Some(door_anim::Event::FadeOutAndWarp) => {
                self.door_hidden = false;
                // A laid zone's warp is on the cell before the door he walked into.
                // (FireRed's own door tile holds its warp itself, walked to or stood before)
                self.position = if world.map(&self.map).warp_doors.contains(&dw.cell.offset(SOUTH)) { dw.cell.offset(SOUTH) } else { dw.cell };
                self.arrive_at(world, true);
                // Into a door as out of one, the room's first step waits for its light (BUG-24511ded: a held key walked him back out unseen).
                self.door_arrival = true;
                self.screen_held = true;
                return;
            }
            _ => {}
        }
        self.door_warp = Some(dw);
        if self.motion.is_some() {
            self.advance_motion(world);
        }
    }
    /// Whether his keys wait for the picture: the screen is dark for a new place, whatever way took him there (door, stair, ladder, mat,
    /// cave mouth), from the black's first frame until the light starts to come back (`fade::tell_the_game`; BUG-24511ded).
    pub(crate) fn door_held(&mut self) -> bool {
        self.door_arrival &= self.screen_held;
        self.screen_held
    }
    /// The frame's input when no step is under way: a turn, a push, the spinner, A, or a step begun.
    fn control(&mut self, world: &World, input: Input) {
        if self.turn_ticks > 0 {
            self.turn_ticks -= 1;
            return;
        }
        // Task_BumpBoulder: he walks in place until the boulder has taken its step.
        if self.pushing > 0 {
            self.pushing -= 1;
            return;
        }
        // The spinner floor carries him on: no key is read while it does (TryUpdatePlayerSpinDirection comes before the keypad).
        if self.spin_step(world) {
            return;
        }
        if input.interact {
            // FL-11: nothing on the ground happens to a high flyer: no one is talked to from the air.
            if self.sky.is_none() || self.dialogue.is_some() {
                self.interact(world);
            }
            return;
        }
        if self.script_locked {
            return;
        }
        if self.dialogue.is_some() {
            return;
        }
        // The rise and the landing take his keys (FL-6).
        if self.sky.as_ref().is_some_and(flight::Sky::moving) {
            return;
        }
        // The Cycling Road's slope pulls him down it (BikeInputHandler_Normal comes with the keypad, after A and before the walk).
        if self.slope_step(world, &input) {
            return;
        }
        let Some(d) = input.direction else {
            self.continuous = false;
            return;
        };
        let diagonal = d.0.abs() == 1 && d.1.abs() == 1;
        if ![NORTH, SOUTH, EAST, WEST].contains(&d) && !(self.allow_diagonal && diagonal) {
            return;
        }
        // CheckMovementInputNotOnBike: a fresh direction turns in place; continuous movement can turn directly. On the bike
        // (BikeInputHandler_Normal, _Turning) the same input is BikeTransition_TurnDirection = PlayerFaceDirection, one frame
        // with no wait: he faces it and moves on the next tick.
        if d != self.facing && !self.continuous {
            self.facing = d;
            self.turn_ticks = if self.mount.is_some() { 0 } else { 7 };
            return;
        }
        self.facing = d;
        // FL-7: high up nothing collides; the only edges are the world's and a closed sky's.
        if self.sky.is_some() {
            if !diagonal {
                self.sky_step(world, d);
            }
            return;
        }
        if d == NORTH && self.try_laid_door(world) {
            return;
        }
        // TryArrowWarp (field_control_avatar.c 825-850, BUG-d65a974e, BUG-04b7f29b): standing on a directional stairs or an arrow warp, the
        // key held its way (west for the left stairs, east for the right, an exit mat's arrow) takes its warp, whatever lies beyond it. It
        // is the grid's key, as a step onto it is (`arrive_at` by_door): out through a door that has a record, Task_ExitDoor walks him out.
        if !diagonal && world.map(&self.map).stair_warp(self.position, d).is_some() {
            self.arrive_at(world, true);
            return;
        }
        self.last_collision = collision(world, &self.map, self.position, self.collision_elevation(world), d);
        // FL-4: a low flyer with SURF on goes out over the water and comes in from it, as the same press moves it on the land.
        if self.last_collision == Collision::Elevation && self.skims() {
            let ahead = world.destination(&self.map, self.position.offset(d));
            if ahead.is_some_and(|(m, q)| (world.map(&m).water(q) || world.map(&self.map).water(self.position)) && !world.map(&m).npcs.iter().any(|n| n.claims(q))) {
                self.last_collision = Collision::None;
            }
        }
        // CheckForObjectEventCollision: land ahead of a surfing player is a jump onto it (CanStopSurfing); an object ahead is pushed when
        // it is a boulder and STRENGTH is on (TryPushBoulder). Both are for the four ways, as FireRed's.
        let acted = !diagonal
            && match self.last_collision {
                Collision::Elevation => self.stop_surfing(world, d),
                Collision::Npc => self.push_boulder(world, d),
                // The Mew truck's other half stands on open floor (strength.rs).
                _ => self.map == mew_truck::DOCK && self.push_boulder(world, d),
            };
        if acted {
            return;
        }
        // GetBikeCollisionAt: the bike rides onto cracked ice whatever else the tile's collision says.
        if self.mount.is_some() {
            let ahead = world.destination(&self.map, self.position.offset(d));
            if ahead.is_some_and(|(m, c)| riding::bike_tile(world.map(&m).behavior(c)) == riding::BikeTile::Passes) {
                self.last_collision = Collision::None;
            }
        }
        // TryDoorWarp (field_control_avatar.c 987-1004): north into an animated warp door that has a warp opens the door first; the step
        // is the sequence's own, once it has opened. The warp is one the step would take (D-1106, `Map::warp_taken_at`: 996's
        // IsWarpMetatileBehavior, which MB_WARP_DOOR is).
        if d == NORTH && self.last_collision == Collision::None && self.try_door_warp(world) {
            return;
        }
        let distance = if self.last_collision == Collision::Ledge {
            2
        } else {
            1
        };
        if ![Collision::None, Collision::Ledge].contains(&self.last_collision) {
            self.continuous = false;
            self.bump(world, d);
            return;
        }
        let Some((target, to)) = world.destination(
            &self.map,
            self.position.offset(Cell(d.0 * distance, d.1 * distance)),
        ) else {
            return;
        };
        if distance == 2 && !world.map(&target).walkable(to) {
            return;
        }
        // GetBikeCollisionAt: a tile that forbids biking is impassable for the bike.
        if self.mount.is_some() && riding::bike_tile(world.map(&target).behavior(to)) == riding::BikeTile::Forbidden {
            self.continuous = false;
            return;
        }
        let running = input.run
            && self.running_shoes
            && world.map(&self.map).allow_running
            && world.map(&self.map).behavior(self.position) != 0x0a;
        // Riding moves at the mount's own speed (PlayerWalkFast at the bicycle's, the run's below the line), whatever the B button
        // says; a ledge is jumped as on foot.
        let ridden = self.surf.map(|_| surf::TICKS_PER_TILE).or_else(|| self.mount.map(riding::Mount::ticks_per_tile));
        // PlayerJumpLedge: SE_LEDGE as the jump begins.
        if distance == 2 {
            self.step_sounds.push("ledge");
        }
        self.motion = Some(Motion {
            from: self.position,
            to,
            target_map: target,
            ticks: 0,
            duration: if distance == 2 {
                32
            } else if let Some(t) = ridden {
                if diagonal { u8::try_from(u16::from(t) * 23 / 16).unwrap_or(u8::MAX) } else { t }
            } else if diagonal {
                if running { 11 } else { 23 }
            } else if running {
                8
            } else {
                16
            },
            jump: distance == 2,
        });
        self.continuous = true;
    }
    /// A step the walk could not take, heard as FireRed hears it (PlayCollisionSoundIfNotFacingWarp, field_player_avatar.c 1005-1031):
    /// `SE_WALL_HIT` unless he stands on a stairs or an arrow warp of the way he pushes, or pushes north at a warp door. One sound
    /// then waits out the walk in place that FireRed plays after a collision (`BUMP_FRAMES`).
    pub fn bump(&mut self, world: &World, d: Cell) {
        if self.ticks < self.bump_after {
            return;
        }
        let m = world.map(&self.map);
        let ahead = world.destination(&self.map, self.position.offset(d)).map(|(id, c)| world.map(&id).behavior(c));
        if bump_is_heard(m.behavior(self.position), ahead, d) {
            self.step_sounds.push("bump");
            self.bump_after = self.ticks + u64::from(BUMP_FRAMES);
        }
    }
    /// He was put on this cell (a warp, a spawn): previousCoords are the current ones too (FireRed sets both), then `apply_elevation`.
    pub(crate) fn update_elevation(&mut self, world: &World) {
        self.previous = (self.map.clone(), self.position);
        self.apply_elevation(world);
    }
    /// ObjectEventUpdateElevation (pokefirered src/event_object_movement.c 8400-8412): if the elevation of the current cell or of the previous
    /// one is 15 nothing changes; otherwise `currentElevation` is the current cell's, a 0 included, and `previousElevation` the last that was
    /// not 0 or 15. `Game::elevation` is FireRed's previousElevation, what PlayerGetElevation returns (coord events, hidden items, the surf
    /// checks read it); the elevation a step is checked against is currentElevation: `collision_elevation`.
    pub(crate) fn apply_elevation(&mut self, world: &World) {
        let current = world.map(&self.map).elevation(self.position);
        let previous = world.map(&self.previous.0).elevation(self.previous.1);
        if current == 15 || previous == 15 {
            return;
        }
        if current != 0 {
            self.elevation = current;
        }
    }
    /// The step is over: UpdateMovementNormal's ShiftStillObjectEventCoords (event_object_movement.c 5343) makes previousCoords the current ones
    /// again, and the next frame's update (no previous cell of 15 now) takes the cell's elevation: `apply_elevation` for the frames of the step,
    /// then this for the one after it.
    pub(crate) fn settle_elevation(&mut self, world: &World) {
        self.apply_elevation(world);
        self.previous = (self.map.clone(), self.position);
        self.apply_elevation(world);
    }
    /// FireRed's currentElevation, the one `GetCollisionAtCoords` hands IsElevationMismatchAt (8346-8362, 4838): the elevation of the cell he stands
    /// on, so 0 on a 0 cell ("any": an elevation-0 object steps on to every elevation), else the one `apply_elevation` kept.
    pub fn collision_elevation(&self, world: &World) -> u8 {
        step_elevation(world, &self.map, self.position, self.elevation)
    }
    fn arrive(&mut self, world: &World) {
        self.arrive_at(world, false);
    }
    /// A warp taken: `by_door` is a step of the grid that ended on the warp (or a door's sequence that ended): arriving on a door that has a
    /// record keeps him on the door's cell for Task_ExitDoor; the free body and every other caller put him on the cell south of it as before.
    pub(crate) fn arrive_at(&mut self, world: &World, by_door: bool) {
        // FL-14: doors, stairs and warps are tiles; the air has none.
        if self.sky.is_some() {
            self.continuous = false;
            return;
        }
        let here = world.map(&self.map);
        // A lift's door (a warp of FireRed's to MAP_DYNAMIC) goes where the dynamic warp says; the other warps go where they go.
        let dynamic = if here.dynamic_warps.contains(&self.position) { self.dynamic_warp.clone() } else { None };
        // D-1106: only a warp tile's warp, or an exit mat's side cell's, is taken; where a hole drops him is not a way back. A directional
        // stairs only the way it leads (BUG-d65a974e, `Map::warp_taken_by`: the way he steps, which is the way he faces).
        let taken = here.warp_taken_by(self.position, self.facing).filter(|w| self.back.as_ref().is_none_or(|(_, left)| *left != w.map));
        let door_face = taken.and_then(|w| here.door_faces.get(w.source_index).copied());
        let ordinary = taken.map(|w| (w.map.clone(), w.to));
        if let Some((to_map, to)) = dynamic.or(ordinary) {
            // SetupWarp (field_control_avatar.c 982-983): a warp into a lift's door remembers the cell it was taken from, on the
            // map it was taken from, as the lift's dynamic warp: the way out of the lift goes back to the floor it came from.
            if world.map(&to_map).dynamic_warps.contains(&to) {
                self.dynamic_warp = Some((self.map.clone(), self.position));
            }
            self.update_escape_warp(world, &to_map);
            self.fell = here.behavior(self.position) == MB_FALL_WARP;
            self.escalator = matches!(here.behavior(self.position), 0x6A | 0x6B);      // MB_UP_ESCALATOR, MB_DOWN_ESCALATOR
            // DoWarp's PlaySE(SE_EXIT): a mat, a cave's mouth, a ladder, a stairs.
            if here.warp_doors.contains(&self.position) {
                // Through the sequence the door has had its sound as it opened.
                if !(by_door && here.in_bounds(self.position.offset(NORTH))) {
                    self.step_sounds.push("door");
                }
            } else if warp_plays_exit(here.behavior(self.position)) {
                self.step_sounds.push("exit");
            }
            // A warp to a tile of the same map is a pad (the Saffron Gym's, Silph Co.'s): FireRed sets him on the tile (SetUpWarpExitTask moves him only
            // out of a door or down a directional stair), and the arrow-warp and stair rules below are for arrivals from another map.
            let pad = to_map == self.map;
            self.back = (!pad).then(|| (self.facing, self.map.clone()));
            self.map = to_map;
            self.position = to;
            self.spin = None;
            self.slip = false;
            self.warps = self.warps.wrapping_add(1);
            // Clear door thresholds; stair destinations stay on the original warp coordinate.
            let (cell, facing) = if pad { (self.position, None) } else { arrival_cell(world, &self.map, self.position) };
            // SetUpWarpExitTask (field_fadetransition.c 248-251): Task_ExitDoor only where he lands on MB_WARP_DOOR
            // (MetatileBehavior_IsWarpDoor_2); its door opens only where the table has the cell's metatile (the record).
            let record = if by_door && cell != self.position && door_anim::animates(world.map(&self.map).behavior(self.position)) {
                self.door_cells.get(&self.map).and_then(|cells| cells.iter().find(|(c, _)| *c == self.position)).map(|(_, sound)| *sound)
            } else {
                None
            };
            // D-2173 (BUG-24511ded): he stands outside at once, the door shut behind him, where FireRed played the door and a step south in the
            // lit picture (Task_ExitDoor). A laid zone's door is the arrow warp's own cell; FireRed's is the cell south of the door.
            let arrived = world.map(&self.map);
            let laid = by_door && !pad && arrived.warp_doors.contains(&self.position) && arrived.in_bounds(self.position.offset(NORTH));
            if let Some(sound) = record.or(laid.then_some(door_anim::DoorSound::Normal)) {
                self.door_sounds.push(sound);
                self.door_arrival = true;
                self.screen_held = true;
            }
            // (a laid zone's arrow warp is the cell outside its door already; FireRed's door has him south of it)
            if !laid {
                self.position = cell;
            }
            if laid {
                self.facing = SOUTH;
            }
            if let Some(d) = door_face.or(facing).filter(|_| !laid) {
                self.facing = d;
            }
            self.update_elevation(world);
            self.continuous = false;
        } else {
            self.entered_cell(world);
        }
    }
    /// A step has ended on this cell. A spinner tile starts the spin the way it points, a stopping tile ends it, and any other
    /// floor leaves it as it is (TryUpdatePlayerSpinDirection: lastSpinTile is only replaced by another spinner tile).
    pub fn entered_cell(&mut self, world: &World) {
        let behavior = world.map(&self.map).behavior(self.position);
        if let Some(d) = spin_direction(behavior) {
            self.spin = Some(d);
        } else if behavior == MB_STOP_SPINNING {
            self.spin = None;
        }
        self.slip = is_slippery(behavior);
    }
    /// Whether the ice is carrying the player on (ForcedMovement_Slip).
    pub fn slipping(&self) -> bool {
        self.slip
    }
    /// Whether the spinner floor is carrying the player on.
    pub fn spinning(&self) -> bool {
        self.spin.is_some()
    }
    /// The pose RED has in the spin step under way (sAnim_Spin*: four poses, two ticks each, counter-clockwise from above),
    /// None when no spin step is.
    pub fn spin_facing(&self) -> Option<Cell> {
        let (m, d) = (self.motion.as_ref()?, self.spin?);
        let start = match d {
            // The animations begin on the way he goes for south and north, and on the opposite pose for east and west
            // (sAnim_SpinWest starts facing east, sAnim_SpinEast facing west).
            WEST => EAST,
            EAST => WEST,
            other => other,
        };
        let at = SPIN_POSES.iter().position(|p| *p == start)?;
        Some(SPIN_POSES[(at + usize::from(m.ticks / 2)) % SPIN_POSES.len()])
    }
    /// ForcedMovement_SpinRight .. Down (field_player_avatar.c): while the spinner floor carries him, the player takes his next step
    /// the way it points, at the run's pace (MOVE_SPEED_FAST_1), whatever key is held. A wall or a person ahead ends it
    /// (DoForcedMovement: ForcedMovement_None) and his keys are read again. (FireRed's DoForcedMovement would jump a ledge ahead and keep
    /// the slide, and a bicycle spins as RED does, but no map with spinners has a ledge tile (0x38 to 0x3b), and all three, the Hideout's B2F and
    /// B3F and the Viridian Gym, are indoor maps with allow_cycling off, where a ridden mount is put down on the way in: not built.) While a script runs or words are on screen no step is
    /// taken (overworld.c 1403-1414: player_step is not called while the field controls are locked, so a trainer who sees him
    /// mid-slide stops him where the step ended), and the slide goes on the way it was once the script is over
    /// (PLAYER_AVATAR_FLAG_FORCED and lastSpinTile are kept, TryUpdatePlayerSpinDirection takes it up again). Returns whether a
    /// step began.
    pub fn spin_step(&mut self, world: &World) -> bool {
        // WATERFALL carries him on (waterfall_3/4: while his tile is a waterfall he walks north again, whatever stands in the way).
        if self.climbing {
            return self.climb_step(world);
        }
        // A surfer on a water current is carried the same way (ForcedMovement_PushedBy*Current: PlayerRideWaterCurrent, MOVE_SPEED_FAST_2).
        let (d, frames, spinning) = match self.spin {
            Some(d) => (d, 8, true),
            None => match surf::current_direction(world.map(&self.map).behavior(self.position)).filter(|_| self.surf.is_some()) {
                Some(d) => (d, surf::CURRENT_TICKS, false),
                // ForcedMovement_Slip: on ice the player goes on the way he was moving (DoForcedMovementInCurrentDirection(PlayerWalkFast): the fast walk, no spin, no sound).
                None if self.slip && self.surf.is_none() && is_slippery(world.map(&self.map).behavior(self.position)) => (self.facing, 8, false),
                None => return false,
            },
        };
        if self.motion.is_some() {
            return false;
        }
        if self.script_locked || self.dialogue.is_some() {
            return false;
        }
        self.last_collision = collision(world, &self.map, self.position, self.collision_elevation(world), d);
        let ahead = world.destination(&self.map, self.position.offset(d));
        let Some((target, to)) = ahead.filter(|_| self.last_collision == Collision::None) else {
            // A wall or a person ahead ends the forced movement (DoForcedMovement: collision, ForcedMovement_None): the keys are read again. (A ledge ahead is jumped
            // by FireRed and the slide goes on; no ice cell of any map has a ledge in front of it, as with the spinners, so it is not built.)
            self.spin = None;
            self.slip = false;
            return false;
        };
        self.facing = d;
        self.continuous = true;
        self.spun = spinning;
        self.motion = Some(Motion { from: self.position, to, target_map: target, ticks: 0, duration: frames, jump: false });
        true
    }
    /// The Cycling Road's slope (bike.c BikeInputHandler_Normal, _Slope, BikeTransition_Downhill and _Uphill): on a pull-down tile
    /// (MB_CYCLING_ROAD_PULL_DOWN, and its grass) a rider is taken south with no key held, or with DOWN, at MOVE_SPEED_FASTER
    /// (`SLOPE_TICKS` a tile; a ledge ahead is jumped, anything else in the way stops him). Any other direction, or any direction with B
    /// held, is the way back up: a plain walk (PlayerWalkNormal, sixteen ticks a tile) where nothing is in the way. B held with no
    /// direction leaves him where he is (the ordinary rules). Returns whether a step began or the keys were spent on the slope.
    pub fn slope_step(&mut self, world: &World, input: &Input) -> bool {
        // Only the bicycle is pulled (bike.c): a rider on a Pokemon (Let's Go's ride) is not on a bike and is not taken down the slope.
        if !self.mount.is_some_and(|m| m.species == riding::Mount::BICYCLE) || self.motion.is_some() || self.script_locked || self.dialogue.is_some() {
            return false;
        }
        if !is_pull_down(world.map(&self.map).behavior(self.position)) {
            return false;
        }
        // (The bike takes no diagonal: FireRed's keypad gives it one of four.)
        let (d, downhill) = match (input.direction, input.run) {
            (None, false) | (Some(SOUTH), false) => (SOUTH, true),
            (Some(d), _) if [NORTH, SOUTH, EAST, WEST].contains(&d) => (d, false),
            _ => return false,
        };
        self.facing = d;
        self.last_collision = collision(world, &self.map, self.position, self.collision_elevation(world), d);
        let ledge = downhill && self.last_collision == Collision::Ledge;
        if self.last_collision != Collision::None && !ledge {
            // Blocked (or, going up, a ledge): the step does not happen. With a key held it is his keys that were spent; on the way
            // down with none held, the ordinary rules go on (he faces south and stays).
            self.continuous = false;
            return input.direction.is_some();
        }
        let distance = if ledge { 2 } else { 1 };
        let Some((target, to)) = world.destination(&self.map, self.position.offset(Cell(d.0 * distance, d.1 * distance))) else {
            return false;
        };
        if distance == 2 && !world.map(&target).walkable(to) {
            return false;
        }
        // GetBikeCollisionAt: a tile that forbids biking is impassable for the bike.
        if riding::bike_tile(world.map(&target).behavior(to)) == riding::BikeTile::Forbidden {
            self.continuous = false;
            return input.direction.is_some();
        }
        self.motion = Some(Motion {
            from: self.position,
            to,
            target_map: target,
            ticks: 0,
            duration: if ledge { 32 } else if downhill { SLOPE_TICKS } else { 16 },
            jump: ledge,
        });
        self.continuous = true;
        true
    }
    /// UpdateEscapeWarp (overworld.c 639-649, called at every map warp, field_control_avatar.c 980): from an outdoor map into
    /// one that is not (and not out of VIRIDIAN FOREST), the escape warp is the warp's own cell, one cell south of it unless
    /// the player faces south as he takes it (the cell in front of a door).
    fn update_escape_warp(&mut self, world: &World, to: &str) {
        if world.map(&self.map).outdoors() && !world.map(to).outdoors() && self.map != "viridian_forest" {
            let delta = i32::from(self.facing != SOUTH);
            self.escape_warp = Some((self.map.clone(), Cell(self.position.0, self.position.1 + delta)));
        }
    }
    pub fn interact(&mut self, world: &World) {
        if self.busy() {
            return;
        }
        if let Some((_, lines, i)) = &mut self.dialogue {
            *i += 1;
            if *i == lines.len() {
                self.dialogue = None;
                if self.pending_potion {
                    *self.inventory.entry("ITEM_POTION".into()).or_default() += 1;
                    self.flags.insert("FLAG_GOT_POTION_ON_ROUTE_1".into());
                    self.pending_potion = false;
                }
            }
            return;
        }
        let m = world.map(&self.map);
        let q = self.position.offset(self.facing);
        if self.facing.0 != 0
            && self.facing.1 != 0
            && (!m.walkable(self.position.offset(Cell(self.facing.0, 0)))
                || !m.walkable(self.position.offset(Cell(0, self.facing.1))))
        {
            return;
        }
        // field_control_avatar.c: with nobody on the tile ahead and a counter there, the person
        // behind the counter is the one talked to (a nurse, a clerk).
        let q = if m.behavior(q) == MB_COUNTER && !m.npcs.iter().any(|n| n.at == q) { q.offset(self.facing) } else { q };
        self.interact_at(world, q);
        // Nothing of the cell's own answered: the water in front of him (GetInteractedWaterScript comes last).
        if !self.script_locked && self.dialogue.is_none() && !self.pending_pc && self.pending_hidden.is_none() {
            self.interact_water(world);
        }
    }
    pub fn interact_at(&mut self, world: &World, q: Cell) {
        if self.busy() || self.dialogue.is_some() {
            return;
        }
        let m = world.map(&self.map);
        if let Some(n) = m.npcs.iter().find(|n| n.at == q) {
            let service = m.service(n);
            // A nurse and Mom run their original script even with story scripts off (D-41).
            if self.field_scripts || service == Some(Service::Heal) {
                // Mom with the story scripts off: straight to her "rest a while" branch. The story
                // gate before it (the rival battle in Oak's lab) belongs to the story the player
                // turned off (D-41).
                let script = if !self.field_scripts && n.graphics == "OBJ_EVENT_GFX_MOM" { format!("{}Heal", n.script) } else { n.script.clone() };
                // A thing (an item ball: FireRed's graphics info says `.inanimate`) is no speaker: its script's own people are.
                let speaker = if crate::actors::Data::is_inanimate(&n.graphics) { SPEAKER_FROM_SCRIPT.to_owned() } else { n.name.clone() };
                self.pending_script = Some((script, speaker));
                self.script_locked = true;
                return;
            }
            let mut lines = n.lines.clone();
            // Native port of Route1_EventScript_MartClerk's one-time item/flag branch.
            if n.script == "Route1_EventScript_MartClerk" {
                if self.flags.contains("FLAG_GOT_POTION_ON_ROUTE_1") {
                    lines = vec![
                        "Please come see us if you need\nPOKé BALLS for catching POKéMON.".into(),
                    ];
                } else {
                    lines.push(format!("{} obtained the POTION!", self.player_name));
                    lines.push(format!("{} put the POTION away in\nthe BAG's ITEMS POCKET.", self.player_name));
                    self.pending_potion = true;
                }
            }
            if lines.is_empty() {
                lines.push("This interaction is not available in this slice yet.".into());
            }
            self.dialogue = Some((n.name.clone(), lines, 0));
        } else if let Some(s) = m.signs.iter().find(|s| s.at == q) {
            if self.field_scripts {
                self.pending_script = Some((s.script.clone(), String::new()));
                self.script_locked = true;
                return;
            }
            let lines = if s.lines.is_empty() {
                vec!["This interaction is not available in this slice yet.".into()]
            } else {
                s.lines.clone()
            };
            self.dialogue = Some(("".into(), lines, 0));
        } else if let Some(h) = m.hidden.iter().find(|h| h.at == q && (h.elevation == self.elevation || h.elevation == 0)) {
            // A hidden item (GetInteractedBackgroundEventScript, field_control_avatar.c 496-506; the cell's event at the
            // player's height or at height 0, GetBackgroundEventAtPosition 1101-1113): pressed facing any way, its
            // script EventScript_HiddenItemScript. Only with the story's scripts.
            if self.field_scripts {
                self.pending_hidden = Some(h.clone());
                self.pending_script = Some(("EventScript_HiddenItemScript".into(), String::new()));
                self.script_locked = true;
            }
        } else if self.field_scripts && beds(world, &self.map).contains(&q) {
            // The bed (TD-5): rest until night or morning, one question; only with the story's scripts (it is a script).
            self.pending_script = Some((BED_SCRIPT.into(), String::new()));
            self.script_locked = true;
        } else if m.behavior(q) == MB_PC && world.laid.as_ref().and_then(|l| l.pc_from(&self.map, q)).is_some_and(|from| from != self.position) {
            // A made PC's sides are open floor where FireRed's are walls: it answers from its front only (FORM.md `pc`).
        } else if m.behavior(q) == MB_PC && !self.field_scripts {
            // With the story's scripts off the boxes open as before (BL-3011).
            self.pending_pc = true;
        } else if let Some(script) = metatile_scripts::script(m.behavior(q), self.facing).filter(|_| self.field_scripts) {
            // The tile's own script, by its behaviour and the way he faces (GetInteractedMetatileScript, field_control_avatar.c 515-599; the one table is
            // metatile_scripts.rs): after the people, the signs and the hidden items, as GetInteractionScript asks them. A PC, a bookshelf, a
            // television, the Cable Club's monitors, the Indigo Plateau's signs. Only with the story's scripts (they are scripts).
            self.pending_script = Some((script.into(), String::new()));
            self.script_locked = true;
        }
    }
    pub fn cancel_dialogue(&mut self) {
        self.dialogue = None;
        self.pending_potion = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// outdoors-all-have-sky (BUG-3a6e2412), OWNER: "Why is there no sky even th ur outdoors? See if any other areas have this issue and fix".
    /// Every map of FireRed: the game takes it as under the sky exactly where the place is drawn out of doors.
    #[test]
    fn every_place_out_of_doors_has_the_sky() {
        let world = World::load(&crate::game_data("world.json")).unwrap();
        // Out of doors though FireRed's map type calls them a room (docks, the ship's deck, the roofs), or a cave type (Ember's summit).
        let also = ["SSAnne_Exterior", "SSAnne_Deck", "OneIsland_Harbor", "TwoIsland_Harbor", "ThreeIsland_Harbor", "FourIsland_Harbor", "FiveIsland_Harbor",
            "SixIsland_Harbor", "SevenIsland_Harbor", "NavelRock_Harbor", "BirthIsland_Harbor", "CeladonCity_Condominiums_Roof",
            "CeladonCity_DepartmentStore_Roof", "TrainerTower_Roof", "MtEmber_Summit", "NavelRock_Summit"];
        let (mut dark, mut bright) = (Vec::new(), Vec::new());
        for m in &world.maps {
            let want = m.outdoors() || also.contains(&m.source.as_str());
            let got = m.open_sky();
            if want && !got { dark.push(m.source.clone()); }
            if got && !want { bright.push(m.source.clone()); }
        }
        assert!(dark.is_empty() && bright.is_empty(), "out of doors and taken as indoors: {dark:?}; indoors and taken as open: {bright:?}");
    }
    #[test]
    fn money_is_the_sign_and_the_grouped_number() {
        assert_eq!(thousands(1240), "1,240");
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(1_000_000), "1,000,000");
        assert_eq!((money(0), money(3608), money(999_999)), ("\u{e000}0".to_string(), "\u{e000}3,608".to_string(), "\u{e000}999,999".to_string()));
        // FireRed's character in a data text, a JSON escape or the character, is the sign; nothing else changes.
        assert_eq!(made("It cost \\u00a5500! \u{a5}1,000 \\u00e9"), "It cost \\ue000500! \u{e000}1,000 \\u00e9");
    }
    fn world() -> World {
        World::load(&game_data("world.json")).unwrap()
    }

    /// AUDIO-CENSUS must-fix 7 (PlayCollisionSoundIfNotFacingWarp): a step into something is heard, except on a stairs or an arrow warp of the
    /// way he pushes, or pushing north at a warp door.
    #[test]
    fn a_step_into_a_wall_is_heard_unless_it_faces_a_warp() {
        assert!(bump_is_heard(0x00, Some(0x00), NORTH));
        assert!(bump_is_heard(0x00, None, WEST), "the world's edge is a wall");
        assert!(!bump_is_heard(0x65, Some(0x00), SOUTH), "a south arrow warp, pushing south");
        assert!(bump_is_heard(0x65, Some(0x00), NORTH), "a south arrow warp, pushing north");
        assert!(!bump_is_heard(0x6D, Some(0x00), WEST), "a left stairs, pushing west");
        assert!(bump_is_heard(0x6D, Some(0x00), EAST));
        assert!(!bump_is_heard(0x00, Some(0x69), NORTH), "north at a warp door");
        assert!(bump_is_heard(0x00, Some(0x69), EAST), "a warp door seen from the side is a wall");
    }

    /// The same press held against a wall on the grid: one sound as it is met, then one more each walk in place (16 ticks) and not one a tick.
    #[test]
    fn a_key_held_against_a_wall_bumps_once_in_sixteen_ticks_on_the_grid() {
        let w = world();
        let m = w.map("route1");
        let (start, d) = (0..m.height() as i32)
            .flat_map(|y| (0..m.width() as i32).map(move |x| Cell(x, y)))
            .find_map(|p| {
                if !m.walkable(p) || m.behavior(p) != 0x00 {
                    return None;
                }
                [NORTH, SOUTH, EAST, WEST].into_iter().find(|d| collision(&w, "route1", p, m.elevation(p), *d) == Collision::Impassable && w.destination("route1", p.offset(*d)).is_some_and(|(id, q)| bump_is_heard(m.behavior(p), Some(w.map(&id).behavior(q)), *d))).map(|d| (p, d))
            })
            .expect("a wall beside a plain cell of Route 1");
        let mut g = Game::new(&w, "route1");
        g.position = start;
        g.facing = d;
        g.elevation = m.elevation(start);
        let mut heard = Vec::new();
        for t in 0..60u32 {
            g.tick(&w, Input { direction: Some(d), run: false, interact: false });
            if std::mem::take(&mut g.step_sounds).contains(&"bump") {
                heard.push(t);
            }
        }
        assert!(heard.len() >= 3 && heard.len() <= 4, "60 ticks against a wall: {heard:?}");
        assert!(heard.windows(2).all(|p| p[1] - p[0] >= u32::from(BUMP_FRAMES)), "one sound a walk in place: {heard:?}");
        assert_eq!(g.position, start);
    }

    /// AUDIO-CENSUS must-fix 6 (PlayerJumpLedge): the ledge's sound is asked for as the jump begins, once.
    #[test]
    fn a_ledge_jump_asks_for_its_sound_as_it_begins_once() {
        let w = world();
        let m = w.map("route1");
        let start = (0..m.height() as i32 - 2)
            .flat_map(|y| (0..m.width() as i32).map(move |x| Cell(x, y)))
            .find(|p| m.walkable(*p) && collision(&w, "route1", *p, 3, SOUTH) == Collision::Ledge && m.walkable(p.offset(Cell(0, 2))))
            .expect("a ledge on Route 1");
        let mut g = Game::new(&w, "route1");
        g.position = start;
        g.facing = SOUTH;
        g.elevation = m.elevation(start);
        let mut all = Vec::new();
        for _ in 0..80 {
            g.tick(&w, Input { direction: Some(SOUTH), run: false, interact: false });
            all.extend(std::mem::take(&mut g.step_sounds));
            if g.position == start.offset(Cell(0, 2)) && g.motion.is_none() {
                break;
            }
        }
        assert_eq!(g.position, start.offset(Cell(0, 2)), "he jumped");
        assert_eq!(all, ["ledge"]);
    }

    /// AUDIO-CENSUS must-fix 5 (DoWarp, Task_StairWarp): a way out that is not a door, a pad, an escalator or a fall plays SE_EXIT as the
    /// warp is taken.
    #[test]
    fn a_plain_way_out_asks_for_exit_and_a_door_a_pad_or_a_fall_does_not() {
        for (b, plays) in [(0x60, true), (0x61, true), (0x62, true), (0x65, true), (0x6C, true), (0x6F, true), (0x00, true), (0x66, false), (0x67, false), (0x68, false), (0x69, false), (0x6A, false), (0x6B, false), (0x71, false)] {
            assert_eq!(warp_plays_exit(b), plays, "behaviour {b:#x}");
        }
        let w = world();
        let mut seen = std::collections::BTreeMap::new();
        for map in &w.maps {
            for warp in &map.warps {
                let b = map.behavior(warp.at);
                if warp.map != map.id && map.fires(warp) && [0x60, 0x69].contains(&b) {
                    seen.entry(b).or_insert((map.id.clone(), warp.at));
                }
            }
        }
        for (b, plays) in [(0x60, true), (0x69, false)] {
            let (id, at) = seen.get(&b).cloned().unwrap_or_else(|| panic!("no warp on behaviour {b:#x} in the world"));
            let mut g = Game::new(&w, &id);
            g.position = at;
            g.facing = w.map(&id).warp_way(w.map(&id).warp_taken_at(at).unwrap()).unwrap_or(NORTH);
            g.arrive_at(&w, b == 0x69);
            assert_eq!(g.step_sounds.contains(&"exit"), plays, "{id} {at:?} behaviour {b:#x}");
        }
    }
    /// D-956: the world carries each map's floor number as FireRed's own map.json gives it: the reader keeps it (not ignored as an unknown field).
    #[test]
    fn the_world_keeps_each_maps_floor_number() {
        let w = world();
        let floor = |id: &str| w.maps.iter().find(|m| m.id == id).unwrap_or_else(|| panic!("no map {id}")).floor_number;
        assert_eq!(floor("rocket_hideout_b1f"), -1, "data/maps/RocketHideout_B1F/map.json: floor_number -1");
        assert_eq!(floor("underground_path_north_entrance"), 0, "data/maps/UndergroundPath_NorthEntrance/map.json: floor_number 0");
        assert_eq!(floor("rocket_hideout_b4f"), -4, "data/maps/RocketHideout_B4F/map.json: floor_number -4");
    }
    /// stills10-diglett-entrances-sealed: every map's spawn (where a hidden run, a tour or a test puts the player) is a cell one can stand on
    /// and no FireRed object's: the tour drew the player inside the Diglett's Cave entrances' hiker and old man, whose cell the spawn was.
    /// D-1026: a spawn is computed by the importer (the new game's start, a heal location's spot, the cell after the first warp, a route's first
    /// connection border), never typed, and is never a warp (FireRed's, a lift's, or a cell the game gave its neighbour's warp: LANE) or an object.
    #[test]
    fn every_spawn_is_free_of_objects() {
        let w = world();
        let mut on_warp: Vec<String> = Vec::new();
        for m in &w.maps {
            assert!(m.terrain_walkable(m.spawn), "{}: spawn {:?} is not a cell one can stand on", m.id, m.spawn);
            let on: Vec<&str> = m.npcs.iter().filter(|n| n.at == m.spawn).map(|n| n.graphics.as_str()).collect();
            assert!(on.is_empty(), "{}: spawn {:?} is the cell of {:?}", m.id, m.spawn, on);
            if m.warps.iter().any(|x| x.at == m.spawn) || m.dynamic_warps.contains(&m.spawn) {
                on_warp.push(format!("{} {:?}", m.id, m.spawn));
            }
        }
        assert!(on_warp.is_empty(), "spawns that are a warp or lane cell: {on_warp:?}");
        // The cells of the ones that once stood on an object, and of the three real-play starts: the new game's room (new_game.c (6,6)), the
        // home's whiteout spot (heal_location.c (8,5)) and Pallet Town's fly spot (heal_locations.json).
        for (id, at) in [("digletts_cave_north_entrance", Cell(6, 5)), ("digletts_cave_south_entrance", Cell(4, 5)), ("route2", Cell(5, 12)), ("ruin_valley", Cell(24, 26)), ("bedroom", Cell(6, 6)), ("home", Cell(8, 5)), ("pallet", Cell(6, 8)), ("route1", Cell(11, 0))] {
            assert_eq!(w.map(id).spawn, at, "{id}");
        }
    }
    /// S-2, setmetatile: the cell's metatile and collision change, its elevation stays; outside the map, nothing.
    #[test]
    fn set_metatile_changes_the_cell_and_keeps_its_elevation() {
        let mut w = world();
        let m = w.maps.iter_mut().find(|m| m.id == "viridian_mart").unwrap();
        let p = Cell(1, 3);
        let before = m.cell(p);
        m.set_metatile(p, 0x2a5, true);
        assert_eq!((m.cell(p) & 0xf000, m.cell(p) & 0x3ff), (before & 0xf000, 0x2a5));
        assert!(!m.terrain_walkable(p));
        m.set_metatile(p, 0x2a5, false);
        assert!(m.terrain_walkable(p));
        m.set_metatile(Cell(-1, 99), 1, true);
    }
    /// The script whose metatile `label` sets, run as the field runs it from its first command: the cells it sets (x, y, metatile, impassable).
    fn script_sets(label: &str, state: &mut crate::core::State) -> Vec<(Cell, u16, bool)> {
        use crate::field::{Data as FieldData, Host, Step, Vm};
        let (field, core) = (FieldData::source(), crate::core::Data::source());
        let mut vm = Vm::start(&field, label).unwrap_or_else(|e| panic!("{label}: {e}"));
        let mut sets = Vec::new();
        for _ in 0..64 {
            match vm.run(&field, &core, state, 64).unwrap_or_else(|e| panic!("{label}: {e}")) {
                Step::End => return sets,
                Step::Budget => {}
                Step::Host(Host::SetMetatile { x, y, metatile, impassable }) => sets.push((Cell(i32::from(x), i32::from(y)), metatile, impassable)),
                Step::Host(h) => panic!("{label}: {h:?}"),
            }
        }
        panic!("{label}: the script did not reach its end")
    }
    /// BUG-4ad0d9d7 (play test P05): the Rocket Warehouse's door opened but was no door. Reading its sign with the password learned runs
    /// FiveIsland_Meadow_EventScript_SetWarehouseDoorUnlocked (data/maps/FiveIsland_Meadow/scripts.inc 34-36: `setmetatile 12, 21,
    /// METATILE_SeviiIslands45_RocketWarehouseDoor_Unlocked, 1`). FireRed reads a cell's behaviour from the metatile on it at every look
    /// (fieldmap.c 385-394, 432-450), so the open door 0x2AF is MB_WARP_DOOR (0x69, sevii_islands_45's metatile_attributes.bin) and the step north
    /// into it is TryDoorWarp's: in through the door, though the cell keeps the collision the script gives it. The locked door 0x30B (MB_NORMAL)
    /// stops him. The room's match still reads the shipped behaviour.
    #[test]
    fn the_rocket_warehouse_door_a_script_opens_is_a_door_and_takes_the_player_in() {
        let mut world = world();
        let (door, front) = (Cell(12, 21), Cell(12, 22));
        let walk_in = |world: &World| {
            let mut g = Game::new(world, "five_isle_meadow");
            (g.position, g.facing, g.elevation, g.continuous) = (front, NORTH, world.map("five_isle_meadow").elevation(front), true);
            g.tick(world, Input { direction: Some(NORTH), run: false, interact: false });
            for _ in 0..4000 {
                if g.motion.is_none() {
                    break;
                }
                g.tick(world, Input::default());
            }
            g.map
        };
        let m = world.map("five_isle_meadow");
        assert_eq!((m.cell(door) & 0x3ff, m.behavior(door)), (0x30b, 0), "the locked door as the map ships: METATILE_SeviiIslands45_RocketWarehouseDoor_Locked, MB_NORMAL");
        assert_eq!(m.warps.iter().find(|w| w.at == door).map(|w| w.map.as_str()), Some("rocket_warehouse"), "the door's warp event");
        assert_eq!(walk_in(&world), "five_isle_meadow", "the locked door lets nobody in");

        let core = crate::core::Data::source();
        let sets = script_sets("FiveIsland_Meadow_EventScript_SetWarehouseDoorUnlocked", &mut crate::core::State::new(&core, 1, 2));
        assert_eq!(sets, vec![(door, 0x2af, true)], "scripts.inc 35, METATILE_SeviiIslands45_RocketWarehouseDoor_Unlocked (metatile_labels.h 202)");
        let m = world.maps.iter_mut().find(|m| m.id == "five_isle_meadow").unwrap();
        for (c, metatile, impassable) in sets {
            m.set_metatile(c, metatile, impassable);
        }
        assert_eq!((m.cell(door) & 0x3ff, m.behavior(door)), (0x2af, doors::MB_WARP_DOOR), "the open door is FireRed's door, MB_WARP_DOOR");
        assert!(!m.terrain_walkable(door), "the script sets it impassable: only the door rule goes in");
        assert_eq!(m.shipped_behavior(door), 0, "the room's match reads the door as shipped");
        assert_eq!(m.warp_taken_at(door).map(|w| w.map.as_str()), Some("rocket_warehouse"), "a door's warp fires");
        assert_eq!(collision(&world, "five_isle_meadow", front, 3, NORTH), Collision::None, "TryDoorWarp: north into the door");
        assert_eq!(walk_in(&world), "rocket_warehouse", "the step north into the open door warps into the warehouse");
    }
    /// The census of the join `set_metatile` reads (BUG-4ad0d9d7): every map carries its two tilesets' attribute tables, and every cell of every
    /// map, first layouts and second ones, has the behaviour, terrain and encounter type the tables give its metatile (a number below 640 the
    /// primary's), as the import read them: the table is the one FireRed reads, joined the way it joins it, counted over all the data.
    #[test]
    fn every_cell_s_behaviour_is_its_metatile_s_own_in_the_tables() {
        let w = world();
        let (mut cells, mut all) = (0usize, 0usize);
        for m in &w.maps {
            assert!(m.metatile_attributes.is_some(), "{}: no attribute tables for {:?} (make the data again: tools/import_world.py)", m.id, m.tilesets);
            let layouts = std::iter::once((m.cells.as_slice(), m.behaviors.as_slice(), m.terrains.as_slice(), m.encounter_types.as_slice()))
                .chain(m.alt_layouts.iter().map(|a| (a.cells.as_slice(), a.behaviors.as_slice(), a.terrains.as_slice(), a.encounter_types.as_slice())));
            for (words, behaviors, terrains, encounters) in layouts {
                all += words.len();
                for (i, word) in words.iter().enumerate() {
                    let a = m.metatile_attribute(*word).unwrap_or_else(|| panic!("{}: metatile {:#x} is past its tileset's table", m.id, word & 0x3ff));
                    let at = Cell((i % m.width()) as i32, (i / m.width()) as i32);
                    assert_eq!(behaviors[i], (a & 0x1ff) as u16, "{} {at:?}: behaviour of metatile {:#x}", m.id, word & 0x3ff);
                    assert_eq!(terrains[i], ((a >> 9) & 31) as u8, "{} {at:?}: terrain of metatile {:#x}", m.id, word & 0x3ff);
                    assert_eq!(encounters[i], ((a >> 24) & 7) as u8, "{} {at:?}: encounter type of metatile {:#x}", m.id, word & 0x3ff);
                    cells += 1;
                }
            }
        }
        assert_eq!(cells, all, "every cell was checked");
        assert!(cells > 200_000, "the whole world: {cells} cells");
        eprintln!("{cells} cells of {} maps match their metatiles' attributes", w.maps.len());
    }
    /// Every script of the game's maps that gives a cell a warp tile with `setmetatile` (each map's own labels, run from their first command with the
    /// story's flags clear and with them set): the cell then has the metatile's own warp behaviour and its warp event fires there, counted over all the
    /// scripts. FireRed's list: the Rocket Warehouse's door (BUG-4ad0d9d7, MB_WARP_DOOR), Mt. Ember's cave (MtEmber_Exterior_EventScript_OpenCave),
    /// the Dotted Hole's door (SixIsland_RuinValley_EventScript_OpenDottedHoleDoor, as CUT's field_move.rs) and the League's doors
    /// (PokemonLeague_EventScript_SetDoorOpen and SetDoorOpenLance, the rooms' OnLoad), each MB_CAVE_DOOR. The Celadon Game Corner's hidden stairs
    /// lose their stairs warp (MB_DOWN_RIGHT_STAIR_WARP to MB_NORMAL) while the Hideout is hidden.
    #[test]
    fn every_script_that_sets_a_warp_tile_makes_a_warp_that_fires() {
        let core = crate::core::Data::source();
        let field = crate::field::Data::source();
        let world = world();
        let mut labels: Vec<&String> = field.labels.keys().collect();
        labels.sort();
        // A label is its map's by the longest map name it starts with (CeladonCity_GameCorner_..., not CeladonCity_...).
        let prefixes: Vec<(String, &Map)> = world.maps.iter().map(|m| (format!("{}_", m.source), m)).collect();
        let (mut opened, mut closed, mut ran) = (std::collections::BTreeSet::new(), std::collections::BTreeSet::new(), 0);
        for label in labels {
            let Some(m) = prefixes.iter().filter(|(p, _)| label.starts_with(p.as_str())).max_by_key(|(p, _)| p.len()).map(|(_, m)| *m) else { continue };
            for flags in [false, true] {
                let mut state = crate::core::State::new(&core, 1, 2);
                if flags {
                    for f in 0x21..0x300u16 {
                        state.events.flag_set(f);
                    }
                }
                let mut vm = match crate::field::Vm::start(&field, label) {
                    Ok(vm) => vm,
                    Err(_) => continue,
                };
                let mut map = m.clone();
                for _ in 0..4096 {
                    match vm.run(&field, &core, &mut state, 64) {
                        Ok(crate::field::Step::End) | Err(_) => break,
                        Ok(crate::field::Step::Host(crate::field::Host::SetMetatile { x, y, metatile, impassable })) => {
                            let c = Cell(i32::from(x), i32::from(y));
                            map.set_metatile(c, metatile, impassable);
                            let (now, then) = (map.behavior(c), m.behavior(c));
                            if warp_tile(now) && now != then {
                                assert!(map.warp_taken_at(c).is_some(), "{label}: {} {c:?} is a warp tile ({now:#x}) with no warp that fires", m.id);
                                opened.insert((m.id.clone(), c.0, c.1, now));
                            } else if warp_tile(then) && now != then {
                                closed.insert((m.id.clone(), c.0, c.1, now));
                            }
                        }
                        Ok(_) => {}
                    }
                }
                ran += 1;
            }
        }
        let want: std::collections::BTreeSet<(String, i32, i32, u16)> = [
            ("five_isle_meadow", 12, 21, doors::MB_WARP_DOOR),
            ("league_agatha", 6, 2, 0x60),
            ("league_bruno", 6, 2, 0x60),
            ("league_lance", 6, 5, 0x60),
            ("league_lorelei", 6, 2, 0x60),
            ("mt_ember_exterior", 42, 39, 0x60),
            ("ruin_valley", 24, 24, 0x60),
        ]
        .into_iter()
        .map(|(m, x, y, b)| (m.to_string(), x, y, b))
        .collect();
        assert!(ran > 1000, "the maps' scripts were run ({ran})");
        assert_eq!(opened, want, "the cells a script opens as warp tiles");
        assert_eq!(closed, [("celadon_game_corner".to_string(), 15, 2, 0)].into_iter().collect(), "the cells a script makes no warp tile");
    }
    /// 0.19.0 (Seafoam): every second layout carries FireRed's own LAYOUT_ number (the importer's `id`), `set_layout` swaps the cells by
    /// it and refuses a number the map has no layout for; the Seafoam 1F's two holes are fall warps (MB_FALL_WARP).
    #[test]
    fn second_layouts_swap_by_their_number_and_the_seafoam_holes_are_fall_warps() {
        let mut w = world();
        let with: Vec<usize> = (0..w.maps.len()).filter(|&i| !w.maps[i].alt_layouts.is_empty()).collect();
        assert!(!with.is_empty(), "the Seafoam Islands' stopped currents are second layouts");
        for i in with {
            let m = &mut w.maps[i];
            assert!(m.alt_layouts.iter().all(|a| a.id != 0), "{}: a second layout without its number (import the world again)", m.id);
            let alt = m.alt_layouts[0].clone();
            assert!(m.set_layout(alt.id), "{}", m.id);
            assert_eq!((&m.cells, &m.behaviors), (&alt.cells, &alt.behaviors), "{}", m.id);
            assert!(!m.set_layout(0), "{}: no layout is number 0", m.id);
        }
        let one = w.maps.iter().find(|m| m.id == "seafoam_islands_1f").unwrap();
        for hole in [Cell(21, 8), Cell(30, 8)] {
            assert_eq!(one.behavior(hole), MB_FALL_WARP, "{hole:?}");
        }
    }
    /// SV-10: the layout a map shows is read from its cells: none (its first) as loaded and once its first is back, the second's name
    /// while it shows a second, whichever way it was set. The Dunsparce Tunnel shows its dug-out tunnel after `setmaplayoutindex`.
    #[test]
    fn the_layout_a_map_shows_is_read_from_its_cells() {
        let mut w = world();
        let mut seen = 0;
        for m in w.maps.iter_mut().filter(|m| !m.alt_layouts.is_empty()) {
            assert_eq!(m.layout_showing(), None, "{}: as loaded it shows its first layout", m.id);
            let (cells, tiles, behaviors) = (m.cells.clone(), m.tiles.clone(), m.behaviors.clone());
            for alt in m.alt_layouts.clone().into_iter().filter(|a| a.cells != cells) {
                assert!(m.set_layout(alt.id), "{}", m.id);
                assert_eq!(m.layout_showing(), Some(alt.name.as_str()), "{}", m.id);
                (m.cells, m.tiles, m.behaviors) = (cells.clone(), tiles.clone(), behaviors.clone());
                assert_eq!(m.layout_showing(), None, "{}: the entry put its first layout back", m.id);
                seen += 1;
            }
        }
        assert!(seen > 0);
        let tunnel = w.maps.iter_mut().find(|m| m.id == "three_island_dunsparce_tunnel").unwrap();
        let dug = tunnel.alt_layouts.iter().find(|a| a.name == "dug_out").expect("the dug-out tunnel").id;
        assert!(tunnel.set_layout(dug) && tunnel.layout_showing() == Some("dug_out"));
    }
    /// S-1 (BL-3017; SO-1, SO-7): world.json keeps every object with its flag; Free play places only those without
    /// one, exactly the ones it placed before; the script runner's objects are the world's, by local id.
    #[test]
    fn free_play_places_only_objects_without_a_flag() {
        let raw: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(crate::game_data("world.json")).unwrap()).unwrap();
        let w = world();
        let runner = crate::actors::Data::source();
        let mut flagged = 0;
        for (m, r) in w.maps.iter().zip(raw["maps"].as_array().unwrap()) {
            let all = r["npcs"].as_array().unwrap();
            let id = |n: &serde_json::Value| n["local_id"].as_u64().unwrap();
            let free: Vec<u64> = all.iter().filter(|n| n["flag"] == "0").map(id).collect();
            assert_eq!(m.npcs.iter().map(|n| u64::from(n.local_id)).collect::<Vec<_>>(), free, "{}", m.id);
            flagged += all.len() - free.len();
            // (FireRed's objects: the game's own people are not in the world's file.)
            let own = |local: u16| crate::own_scenes::file().people.iter().any(|p| p.map == m.id && p.local_id == local);
            let ids: Vec<u64> = runner.maps[&m.id].objects.iter().filter(|o| !own(o.local_id)).map(|o| u64::from(o.local_id)).collect();
            assert_eq!(ids, all.iter().map(id).collect::<Vec<_>>(), "{}", m.id);
        }
        assert!(flagged > 100, "{flagged}");
    }
    /// SV-7: the sky goes by the tileset: under the ground on a cave's tileset is closed over, on the islands' outdoor one it is
    /// not (Mt. Ember's summit), a room always is, and the open air never is.
    #[test]
    fn under_the_ground_on_an_outdoor_tileset_has_sky() {
        let mut m = Map::test_grid(1, 1, |_| false);
        m.map_type = "MAP_TYPE_UNDERGROUND".into();
        m.tilesets = vec!["primary/general".into(), "secondary/cave".into()];
        assert!(m.closed_over());
        m.tilesets[1] = "secondary/sevii_islands_123".into();
        assert!(!m.closed_over());
        m.indoor = true;
        assert!(m.closed_over());
        m.indoor = false;
        m.tilesets[1] = "secondary/cave".into();
        for kind in ["MAP_TYPE_TOWN", "MAP_TYPE_CITY", "MAP_TYPE_ROUTE", "MAP_TYPE_OCEAN_ROUTE"] {
            m.map_type = kind.into();
            assert!(!m.closed_over(), "{kind}");
        }
    }
    /// FireRed says a place stands under the open sky by its border block, what it draws past the edge: four sky tiles.
    #[test]
    fn a_border_of_sky_tiles_is_the_open_sky() {
        let at = |second: &str, kind: &str, border: [u16; 4]| {
            let mut m = Map::test_grid(1, 1, |_| false);
            m.map_type = kind.into();
            m.indoor = kind == "MAP_TYPE_INDOOR";
            m.tilesets = vec!["primary/general".into(), format!("secondary/{second}")];
            m.border = border.to_vec();
            m.open_sky()
        };
        assert!(at("navel_rock", "MAP_TYPE_UNDERGROUND", [0x2B7; 4]), "Navel Rock's summit");
        assert!(!at("navel_rock", "MAP_TYPE_UNDERGROUND", [0x2B7, 0x2B7, 0x2B7, 0x30E]), "three sky tiles are not the sky");
        assert!(!at("mt_ember", "MAP_TYPE_UNDERGROUND", [0x2B7; 4]), "another tileset's tile");
        assert!(at("trainer_tower", "MAP_TYPE_INDOOR", [0x32F; 4]), "a roof FireRed calls a room");
    }
    /// BattleSetup_GetTerrainId (design BATTLE-B0 section 1): the tile first (tall grass, sand or shallow water),
    /// then the map's type (a cave is CAVE whatever its floor, its water POND; indoor is BUILDING), then deep water
    /// WATER, other surfable water POND, a mountain top MOUNTAIN, else PLAIN. An import without map types reads
    /// indoor maps as BUILDING and the rest as routes.
    #[test]
    fn battle_ground_follows_firered() {
        let mut m = Map::test_grid(4, 1, |_| false);
        let at = |m: &mut Map, behavior: u16, map_type: &str| {
            m.behaviors[0] = behavior;
            m.map_type = map_type.into();
            m.battle_ground(Cell(0, 0))
        };
        assert_eq!(at(&mut m, 0x02, "MAP_TYPE_ROUTE"), ground::GRASS);
        assert_eq!(at(&mut m, 0x02, "MAP_TYPE_UNDERGROUND"), ground::GRASS);
        assert_eq!(at(&mut m, 0x21, "MAP_TYPE_CITY"), ground::SAND);
        assert_eq!(at(&mut m, 0x17, "MAP_TYPE_ROUTE"), ground::SAND);
        assert_eq!(at(&mut m, 0x00, "MAP_TYPE_UNDERGROUND"), ground::CAVE);
        assert_eq!(at(&mut m, 0x12, "MAP_TYPE_UNDERGROUND"), ground::POND);
        assert_eq!(at(&mut m, 0x0B, "MAP_TYPE_UNDERGROUND"), ground::BUILDING);
        assert_eq!(at(&mut m, 0x12, "MAP_TYPE_INDOOR"), ground::BUILDING);
        assert_eq!(at(&mut m, 0x12, "MAP_TYPE_ROUTE"), ground::WATER);
        assert_eq!(at(&mut m, 0x15, "MAP_TYPE_TOWN"), ground::WATER);
        assert_eq!(at(&mut m, 0x10, "MAP_TYPE_ROUTE"), ground::POND);
        assert_eq!(at(&mut m, 0x0C, "MAP_TYPE_ROUTE"), ground::MOUNTAIN);
        assert_eq!(at(&mut m, 0x00, "MAP_TYPE_TOWN"), ground::PLAIN);
        // An older import: no map type.
        m.indoor = true;
        assert_eq!(at(&mut m, 0x00, ""), ground::BUILDING);
        m.indoor = false;
        assert_eq!(at(&mut m, 0x00, ""), ground::PLAIN);
    }
    /// The ways-through audit, data part (BL-2859 section 6, step W1): every one of FireRed's ways through
    /// on all 180 maps leads to a map that exists, onto a tile in it where the player can stand (after the
    /// door-threshold step `arrive` takes), and, where FireRed has a way back, it is there. A way through
    /// indoors has its marker (the test below, BL-3015). 591 ways through today. A way through is a warp that fires on arrival:
    /// D-1106, a warp event fires only on a warp tile or on an exit mat's side cell (BL-3282, `Map::fires`); the 21 that do not
    /// (where a hole lands, and three ways in FireRed never walks back through) are a_warp_event_fires_..._side_cell's (puzzle_tests.rs).
    #[test]
    fn every_way_through_leads_somewhere_you_can_stand() {
        let w = world();
        let ids: std::collections::HashSet<&str> = w.maps.iter().map(|m| m.id.as_str()).collect();
        let (mut ways, mut one_way, mut problems) = (0, Vec::new(), Vec::new());
        for m in &w.maps {
            for warp in m.warps.iter().filter(|x| m.fires(x)) {
                ways += 1;
                let here = format!("{} {:?} -> {} {:?}", m.id, warp.at, warp.map, warp.to);
                if !ids.contains(warp.map.as_str()) {
                    problems.push(format!("{here}: no such map"));
                    continue;
                }
                // Where `arrive` puts the player: the arrival tile, or one step off a door threshold (a directional stairs stepped its way).
                let mut g = Game::new(&w, &m.id);
                g.position = warp.at;
                g.facing = m.warp_way(warp).unwrap_or(g.facing);
                g.arrive(&w);
                let dest = w.map(&g.map);
                if !dest.in_bounds(g.position) {
                    problems.push(format!("{here}: arrives outside the map at {:?}", g.position));
                } else if !dest.terrain_walkable(g.position) && !dest.warps.iter().any(|x| x.at == g.position) {
                    problems.push(format!("{here}: arrives on a tile nobody can stand on, {:?}", g.position));
                }
                if !dest.warps.iter().any(|x| x.map == m.id) {
                    one_way.push(here);
                }
            }
        }
        assert!(problems.is_empty(), "{} of {ways} ways through:
{}", problems.len(), problems.join("
"));
        eprintln!("audit: {ways} ways through, {} one-way: {one_way:?}", one_way.len());
        assert!(ways > 400, "{ways} ways through");
        // The only ways through with no way back in the data are into the elevators (Celadon's store, the Rocket Hideout, Silph Co.,
        // the Trainer Tower): FireRed picks their way out by floor while the game runs; the Lost Cave's rooms, a maze whose warps lead
        // on to rooms that do not lead back; and the holes of the Dotted Hole's B2F to B4F, which land on its 1F's ladder. Any other
        // is a way back gone missing.
        let lost: Vec<&String> = one_way
            .iter()
            .filter(|w| !w.contains("_elevator ") && !w.starts_with("lost_cave_") && !(w.starts_with("dotted_hole_b") && w.contains("-> dotted_hole_1f ")))
            .collect();
        assert!(lost.is_empty(), "no way back:
{lost:?}");
    }

    /// BUG-d65a974e (play test K10, v0.20.5): coming up to Pokemon Tower 5F the game put the player one cell south of its stairs, (4, 11), in a
    /// pocket of 10 cells whose only way out was the stairs back down, and the step north onto them took them. FireRed lands him ON the
    /// stairs (field_fadetransition.c ExitStairsMovement 922-946), facing away from their way, and he walks off them; a directional stairs is
    /// no warp tile (IsWarpMetatileBehavior, field_control_avatar.c 901-922) and is taken only by the key held its way (TryArrowWarp 825-850,
    /// IsDirectionalStairWarpMetatileBehavior 924-942: west for the left stairs, east for the right). The rule, over every directional stairs
    /// of the world: he lands on the stairs he arrives at, facing away; from on them their own way takes them, and no other way does.
    #[test]
    fn a_directional_stairs_lands_him_on_it_and_is_taken_only_its_own_way() {
        let w = world();
        // Up from 4F: west onto 4F's up-left stairs (4, 10) lands him on 5F's down-left stairs (4, 10), facing east.
        let mut g = Game::new(&w, "pokemon_tower_4f");
        g.position = Cell(5, 10);
        complete(&mut g, &w, WEST, false);
        assert_eq!((&*g.map, g.position, g.facing), ("pokemon_tower_5f", Cell(4, 10), EAST), "5F's landing is its stairs");
        let landing = g.clone();
        // North off them is the floor, not the way back down; the whole floor and its stairs up to 6F are reached from the landing.
        complete(&mut g, &w, NORTH, false);
        assert_eq!((&*g.map, g.position), ("pokemon_tower_5f", Cell(4, 9)));
        let at = route::At { map: landing.map.clone(), cell: landing.position, elevation: landing.elevation };
        assert!(route::route(&w, &at, "pokemon_tower_6f", None).is_some(), "5F's stairs up to 6F are reached from the landing");
        // The west still held from the climb takes nothing (D-2336); let go and pressed again it is the way back down, onto 4F's
        // stairs, facing east.
        let mut held = landing.clone();
        complete(&mut held, &w, WEST, false);
        assert_eq!(&*held.map, "pokemon_tower_5f", "the arrow still held from the climb");
        let mut back = landing.clone();
        back.tick(&w, Input::default());
        complete(&mut back, &w, WEST, false);
        assert_eq!((&*back.map, back.position, back.facing), ("pokemon_tower_4f", Cell(4, 10), EAST));
        // 5F's up-right stairs (18, 10): south onto them from the floor he stands on them; east from on them takes them up to 6F.
        let mut up = Game::new(&w, "pokemon_tower_5f");
        up.position = Cell(18, 9);
        complete(&mut up, &w, SOUTH, false);
        assert_eq!((&*up.map, up.position), ("pokemon_tower_5f", Cell(18, 10)), "south onto the stairs is no warp");
        complete(&mut up, &w, EAST, false);
        assert_eq!(&*up.map, "pokemon_tower_6f");

        // Every directional stairs of the world that leads onto another map's directional stairs.
        let mut stairs = 0;
        for m in &w.maps {
            for warp in m.warps.iter().filter(|x| x.source_index != LANE && x.map != m.id && m.fires(x)) {
                let Some(way) = m.warp_way(warp) else { continue };
                if !w.maps.iter().any(|d| d.id == warp.map) {
                    continue;
                }
                let Some(back_way) = stair_way(w.map(&warp.map).behavior(warp.to)) else { continue };
                stairs += 1;
                let here = format!("{} {:?} -> {} {:?}", m.id, warp.at, warp.map, warp.to);
                let mut g = Game::new(&w, &m.id);
                g.position = warp.at;
                g.facing = way;
                g.arrive(&w);
                assert_eq!((&*g.map, g.position, g.facing), (warp.map.as_str(), warp.to, Cell(-back_way.0, -back_way.1)), "{here}: he lands on the stairs, facing away");
                for d in [NORTH, SOUTH, WEST, EAST] {
                    if d == back_way && back_way == way {
                        let mut held = g.clone();
                        complete(&mut held, &w, d, false);
                        assert_eq!(held.map, g.map, "{here}: the arrow still held takes nothing");
                    }
                    let mut next = g.clone();
                    next.tick(&w, Input::default());
                    complete(&mut next, &w, d, false);
                    if d == back_way {
                        assert_ne!(next.map, g.map, "{here}: their own way from on them takes the stairs");
                    } else if w.map(&g.map).warp_taken_by(g.position.offset(d), d).is_none() {
                        // (A step onto another warp that way takes that one: the Celadon Condominiums' up and down stairs stand side by side.)
                        assert_eq!(next.map, g.map, "{here}: {d:?} from on the stairs is no warp");
                    }
                }
            }
        }
        assert!(stairs >= 120, "{stairs} directional stairs");
    }

    /// BUG-9fc1d89e (play test K14, v0.20.5 + #1144): Silph Co. 5F's CARD KEY room (row 21) is entered only from the cell 9F's pad lands on,
    /// (10, 20), by a step south. The game set the player one cell north of the pad, (10, 19), on the corridor side, where a step south is the
    /// pad back to 9F. FireRed leaves him ON a pad: SetUpWarpExitTask (field_fadetransition.c 242-279) runs Task_ExitNonDoor (441-459) for
    /// MB_REGULAR_WARP, which moves him nowhere; and a pad is taken by a step onto it (TryStartWarpEventScript on tookStep,
    /// field_control_avatar.c 856-860, IsWarpMetatileBehavior 901-921), so landing on one takes nothing. The rule, over every pad another
    /// map's warp lands on: he lands on the pad, landing takes nothing, and a step off it and back onto it takes the pad.
    #[test]
    fn a_warp_pad_lands_him_on_it_and_landing_takes_nothing() {
        let w = world();
        let nine = w.map("silph_co_9f");
        let to_five = nine.warps.iter().find(|x| x.map == "silph_co_5f" && x.to == Cell(10, 20)).expect("9F's pad to 5F's (10, 20)");
        let mut g = Game::new(&w, "silph_co_9f");
        g.position = to_five.at;
        g.arrive(&w);
        assert_eq!((&*g.map, g.position), ("silph_co_5f", Cell(10, 20)), "he lands on 5F's pad");
        let landing = g.clone();
        complete(&mut g, &w, SOUTH, false);
        assert_eq!((&*g.map, g.position), ("silph_co_5f", Cell(10, 21)), "south off the pad is the CARD KEY's room");
        complete(&mut g, &w, NORTH, false);
        assert_eq!(&*g.map, "silph_co_9f", "back onto the pad takes it");
        let mut north = landing.clone();
        complete(&mut north, &w, NORTH, false);
        assert_eq!((&*north.map, north.position), ("silph_co_5f", Cell(10, 19)), "north off the pad is the corridor");

        let mut pads = 0;
        for m in &w.maps {
            for warp in m.warps.iter().filter(|x| x.source_index != LANE && x.map != m.id && m.fires(x)) {
                if !w.maps.iter().any(|d| d.id == warp.map) || w.map(&warp.map).behavior(warp.to) != 0x67 {
                    continue;
                }
                pads += 1;
                let here = format!("{} {:?} -> {} {:?}", m.id, warp.at, warp.map, warp.to);
                assert_eq!(arrival_cell(&w, &warp.map, warp.to), (warp.to, None), "{here}: the landing is the pad");
                let mut g = Game::new(&w, &m.id);
                g.position = warp.at;
                g.arrive(&w);
                assert_eq!((&*g.map, g.position), (warp.map.as_str(), warp.to), "{here}: he stands on the pad, and landing took nothing");
            }
        }
        assert_eq!(pads, 30, "the pads another map's warp lands on (Silph Co.'s)");
    }

    /// BUG-04b7f29b: an arrow warp (an exit mat) is taken as FireRed takes it (TryArrowWarp, field_control_avatar.c 825-838): from on it with
    /// its arrow's key, or by the step onto it that way. A step onto it any other way is a step onto floor (it is not in
    /// IsWarpMetatileBehavior, 901-922), and a warp lands him ON it (SetUpWarpExitTask runs Task_ExitNonDoor, field_fadetransition.c
    /// 441-459, which moves him nowhere). In by the player's house's door and out by both halves of its mat; every exit mat of each of the
    /// four arrows, and every mat's other half (BL-3282), taken only the arrow's way; every landing on one; and the cells beside a mat that
    /// only a step across it reaches, which the old rule (any step onto it took it, and the south arrow set him north of it) lost.
    #[test]
    fn an_exit_mat_is_taken_only_its_arrows_way_and_lands_him_on_it() {
        use crate::route::{step, At};
        let w = world();
        // FireRed's arrows (IsArrowWarpMetatileBehavior 944-958): MB_EAST_ARROW_WARP 0x62 to MB_SOUTH_ARROW_WARP 0x65.
        let arrow = |b: u16| [(0x62, EAST), (0x63, WEST), (0x64, NORTH), (0x65, SOUTH)].into_iter().find(|a| a.0 == b).map(|a| a.1);
        // A door: in from Pallet Town, he stands on the mat facing north, as he walked in.
        let door = w.map("pallet").warps.iter().find(|x| x.map == "home").expect("Pallet Town's door to the house").at;
        let outside = door.offset(SOUTH);
        let mut g = Game::new(&w, "pallet");
        g.position = door;
        g.facing = NORTH;
        g.arrive(&w);
        assert_eq!((&*g.map, g.position, g.facing), ("home", Cell(4, 8), NORTH), "the door lands him on the mat");
        let mat = g.clone();
        complete(&mut g, &w, EAST, false);
        assert_eq!((&*g.map, g.position), ("home", Cell(5, 8)), "east along the mat is floor");
        complete(&mut g, &w, WEST, false);
        assert_eq!((&*g.map, g.position), ("home", Cell(4, 8)), "and back west onto the arrow");
        let mut half = mat.clone();
        half.position = Cell(5, 8);
        complete(&mut half, &w, SOUTH, false);
        assert_eq!((&*half.map, half.position), ("pallet", outside), "south from the mat's other half takes him out, a step off the door");
        let mut g = mat.clone();
        complete(&mut g, &w, NORTH, false);
        assert_eq!((&*g.map, g.position), ("home", Cell(4, 7)), "north off the mat is the room");
        complete(&mut g, &w, SOUTH, false);
        assert_eq!((&*g.map, g.position), ("pallet", outside), "south onto the mat takes it");
        let mut g = mat;
        complete(&mut g, &w, SOUTH, false);
        assert_eq!((&*g.map, g.position), ("pallet", outside), "south from on the mat takes it");

        // Every exit mat, and every mat's other half: taken by the step onto it its arrow's way and by that key from on it; any other step
        // onto it is floor.
        let mut seen: std::collections::BTreeMap<String, usize> = Default::default();
        for m in &w.maps {
            for warp in m.warps.iter().filter(|x| x.source_index != LANE && x.map != m.id && m.fires(x) && w.maps.iter().any(|d| d.id == x.map)) {
                let b = m.behavior(warp.at);
                let Some(way) = arrow(b).or_else(|| if warp_tile(b) { None } else { m.warp_way(warp) }) else { continue };
                *seen.entry(if warp_tile(b) { format!("{b:#x}") } else { "other half".into() }).or_default() += 1;
                let here = format!("{} {:?} -> {} {:?}", m.id, warp.at, warp.map, warp.to);
                assert_eq!(m.warp_way(warp), Some(way), "{here}");
                for d in [NORTH, SOUTH, WEST, EAST] {
                    let mut g = Game::new(&w, &m.id);
                    g.position = warp.at;
                    g.facing = d;
                    g.arrive(&w);
                    if d == way {
                        assert_eq!(&*g.map, warp.map.as_str(), "{here}: the step onto it its arrow's way takes it");
                    } else {
                        assert_eq!((&*g.map, g.position), (m.id.as_str(), warp.at), "{here}: a step onto it going {d:?} is floor");
                    }
                }
                let mut g = Game::new(&w, &m.id);
                g.position = warp.at;
                complete(&mut g, &w, way, false);
                assert_eq!(&*g.map, warp.map.as_str(), "{here}: its arrow's key from on it takes it");
            }
        }
        let want: std::collections::BTreeMap<String, usize> = [("0x62", 34), ("0x63", 31), ("0x64", 16), ("0x65", 246), ("other half", 175)].into_iter().map(|(k, n)| (k.to_string(), n)).collect();
        assert_eq!(seen, want, "the exit mats by arrow (east, west, north, south) and their other halves");

        // Every landing on an exit mat is the mat, and landing takes nothing.
        let mut landings = 0;
        for m in &w.maps {
            for warp in m.warps.iter().filter(|x| x.source_index != LANE && x.map != m.id && m.fires(x) && w.maps.iter().any(|d| d.id == x.map)) {
                if arrow(w.map(&warp.map).behavior(warp.to)).is_none() {
                    continue;
                }
                landings += 1;
                let here = format!("{} {:?} -> {} {:?}", m.id, warp.at, warp.map, warp.to);
                assert_eq!(arrival_cell(&w, &warp.map, warp.to), (warp.to, None), "{here}: the landing is the mat");
                let mut g = Game::new(&w, &m.id);
                g.position = warp.at;
                g.facing = m.warp_way(warp).unwrap_or(g.facing);
                g.arrive(&w);
                assert_eq!((&*g.map, g.position), (warp.map.as_str(), warp.to), "{here}: he stands on the mat, and landing took nothing");
            }
        }
        assert_eq!(landings, 371, "the warps that land on an exit mat");

        // The cells that only a walk across a mat reaches, which the old rule lost (he was set north of the south arrow, and any step onto
        // a mat or its other half took it): reached on foot from the landing without leaving the map.
        let on_foot = |map: &str, from: Cell, to: Cell| -> bool {
            let m = w.map(map);
            let mut seen = std::collections::HashSet::from([from]);
            let mut todo = vec![At { map: map.to_string(), cell: from, elevation: m.elevation(from) }];
            while let Some(at) = todo.pop() {
                if at.cell == to {
                    return true;
                }
                for d in [NORTH, SOUTH, WEST, EAST] {
                    if let Some(next) = step(&w, &at, d).filter(|n| n.map == map) {
                        if seen.insert(next.cell) {
                            todo.push(next);
                        }
                    }
                }
            }
            false
        };
        for (map, mat, cells) in [
            // Victory Road 2F: the cell east of Route 23's mat.
            ("victory_road_2f", Cell(48, 12), &[Cell(49, 12)][..]),
            // Cerulean Gym: the walk round the pool, entered along the door's row from the mat's halves (68 cells).
            ("cerulean_gym", Cell(8, 18), &[Cell(5, 18), Cell(11, 18), Cell(1, 3), Cell(15, 3)][..]),
            // The Cerulean and Saffron Marts' corner west of the mat.
            ("cerulean_mart", Cell(4, 7), &[Cell(2, 7)][..]),
            ("saffron_mart", Cell(4, 7), &[Cell(2, 7)][..]),
            // The Route 7 and Route 8 gates: the corner past the far mat.
            ("route7_gate_east", Cell(1, 5), &[Cell(11, 7)][..]),
            ("route7_gate_east", Cell(11, 5), &[Cell(1, 7)][..]),
            ("route8_gate_west", Cell(11, 5), &[Cell(1, 3)][..]),
            ("route8_gate_west", Cell(1, 5), &[Cell(11, 7)][..]),
        ] {
            assert!(w.maps.iter().any(|m| m.warps.iter().any(|x| x.map == map && x.to == mat)), "{map} {mat:?}: a warp lands there");
            for cell in cells {
                assert!(on_foot(map, mat, *cell), "{map} {cell:?}: no walk from the mat {mat:?}");
            }
        }
        // Mt. Ember: the mats in the middle of a cave path are walked across, east and west; the old rule took each step onto one.
        for (map, mat) in [("mt_ember_ruby_path_1f", Cell(22, 17)), ("mt_ember_summit_path_2f", Cell(8, 39)), ("mt_ember_summit_path_3f", Cell(11, 8))] {
            for d in [EAST, WEST] {
                let mut g = Game::new(&w, map);
                g.position = mat.offset(Cell(-d.0, -d.1));
                complete(&mut g, &w, d, false);
                assert_eq!((&*g.map, g.position), (map, mat), "{map}: {d:?} onto the mat {mat:?} is floor");
                complete(&mut g, &w, d, false);
                assert_eq!((&*g.map, g.position), (map, mat.offset(d)), "{map}: and {d:?} off it");
            }
        }
    }

    /// 0.18.1 (BUG-e603951b, BUG-bb1e2fee): wherever a door, a stair, a lift, FLY or a heal puts the player, he can walk on from there: the cell is
    /// inside the map, one the game's own collision lets him stand on, and he has a first step off it in some way (or it is itself a warp that
    /// leads on). Every one of the world's warps, each lift's way out to the floor it was taken from, every heal and every FLY spot.
    #[test]
    fn every_arrival_has_a_way_off_it() {
        let w = world();
        let check = |map: &str, at: Cell| -> Option<String> {
            let m = w.map(map);
            if !m.in_bounds(at) {
                return Some(format!("{map} {at:?}: outside the map"));
            }
            let warp = m.warps.iter().any(|x| x.at == at);
            if !m.terrain_walkable(at) && !warp {
                return Some(format!("{map} {at:?}: a tile nobody can stand on"));
            }
            let e = m.elevation(at);
            let e = if e == 15 { 0 } else { e };
            let way = [NORTH, SOUTH, WEST, EAST].iter().any(|d| matches!(collision(&w, map, at, e, *d), Collision::None | Collision::Ledge));
            (!way && !warp).then(|| format!("{map} {at:?}: no way off it"))
        };
        let (mut seen, mut problems) = (0, Vec::new());
        for m in &w.maps {
            for warp in &m.warps {
                let mut g = Game::new(&w, &m.id);
                g.position = warp.at;
                g.facing = m.warp_way(warp).unwrap_or(g.facing);
                g.arrive(&w);
                seen += 1;
                if let Some(p) = check(&g.map, g.position) {
                    problems.push(format!("{} {:?} -> {p}", m.id, warp.at));
                }
            }
        }
        // A lift's way out goes back to the floor it was taken from, by the same arrival rule.
        let mut lifts = 0;
        for lift in w.maps.iter().filter(|m| !m.dynamic_warps.is_empty()) {
            for cell in &lift.dynamic_warps {
                for from in &w.maps {
                    for warp in from.warps.iter().filter(|x| x.map == lift.id && x.to == *cell) {
                        let mut g = Game::new(&w, &lift.id);
                        g.position = *cell;
                        g.dynamic_warp = Some((from.id.clone(), warp.at));
                        g.arrive(&w);
                        lifts += 1;
                        if let Some(p) = check(&g.map, g.position) {
                            problems.push(format!("lift {} {:?} out to {} {:?} -> {p}", lift.id, cell, from.id, warp.at));
                        }
                    }
                }
            }
        }
        for r in &w.respawns {
            if let Some(map) = &r.map {
                seen += 1;
                problems.extend(check(map, Cell(r.x, r.y)).map(|p| format!("heal {p}")));
            }
            if let Some(map) = &r.fly_map {
                seen += 1;
                problems.extend(check(map, Cell(r.fly_x, r.fly_y)).map(|p| format!("fly {p}")));
            }
        }
        eprintln!("arrivals: {seen} warps, heals and FLY spots, {lifts} lift ways out");
        assert!(seen > 1200 && lifts > 0, "{seen} arrivals, {lifts} lift ways out");
        assert!(problems.is_empty(), "{} arrivals with no way off them:
{}", problems.len(), problems.join("
"));
    }

    /// 0.18.2 (BUG-c6f0443f): every FLY destination is FireRed's own heal spot (heal_locations.json: map and cell, in the same order as the
    /// whiteout places), and the player put on any heal spot takes a real step off it (the world's own tick, not only the collision rule).
    /// The landing is FLY's own: every section of the FLY map that has a heal location is chosen as a player who has visited it would
    /// (`town_map::fly_destination`, the Town Map's A), and it must answer that section's heal spot. The FLY map is the four pages (Kanto
    /// and the three Sevii pages, region_map_layout_*.h), so every heal spot of the decomp, the Sevii Islands' too, is flown to here.
    #[test]
    fn every_fly_spot_is_the_heal_spot_and_he_walks_off_it() {
        let w = world();
        let spots: Vec<&Respawn> = w.respawns.iter().filter(|r| r.fly_map.is_some()).collect();
        // The decomp's table (the cells are the importer's input, so any difference is the importer's). A checkout without it is a failure,
        // not a pass: the count and the cells are read from it.
        let table = concat!(env!("CARGO_MANIFEST_DIR"), "/reference/pokefirered/src/data/heal_locations.json");
        let text = std::fs::read_to_string(table).unwrap_or_else(|e| panic!("the decomp's heal locations ({table}) must be there to be checked against: {e}"));
        let heals = serde_json::from_str::<serde_json::Value>(&text).unwrap();
        let heals = heals["heal_locations"].as_array().unwrap();
        assert_eq!(heals.len(), w.respawns.len(), "one respawn per heal location");
        // Every heal location of the decomp is a FLY destination here: the list's own count, not a floor.
        assert_eq!(spots.len(), heals.len(), "{} FLY spots for {} heal locations", spots.len(), heals.len());
        for (h, r) in heals.iter().zip(&w.respawns) {
            let at = (h["x"].as_i64().unwrap() as i32, h["y"].as_i64().unwrap() as i32);
            assert_eq!((r.fly_x, r.fly_y), at, "{}", h["id"]);
        }
        let mut stuck = Vec::new();
        let fly = &w.town_map.as_ref().expect("the FLY map").fly;
        let mut sections: Vec<(&String, &u16)> = fly.iter().collect();
        sections.sort();
        assert!(!sections.is_empty(), "the FLY map has no section to fly to");
        // The decomp's own FLY table (region_map.c sMapFlyDestinations: a section, its map and its heal location), read from the source: each
        // section FLY can go to lands on the cell of the heal location that row names, on the map the decomp's heal location names (the
        // map's own decomp folder says its MAP_ id). Not the game's respawn table, which fly_destination itself reads.
        let rm = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/reference/pokefirered/src/region_map.c")).expect("the decomp's region_map.c");
        let rows: std::collections::HashMap<String, String> = rm
            .lines()
            .filter_map(|l| {
                let l = l.trim();
                let section = l.strip_prefix('[')?.split_whitespace().next()?.to_string();
                let heal = l.rsplit_once("HEAL_LOCATION_")?.1.trim_end_matches(['}', ',', ' ']).to_string();
                Some((section, format!("HEAL_LOCATION_{heal}")))
            })
            .filter(|(_, h)| h != "HEAL_LOCATION_NONE")
            .collect();
        // And the other way: every section of the four pages (region_map_layout_kanto.h, _sevii_123.h, _sevii_45.h, _sevii_67.h) whose row names
        // a heal location is on the game's FLY map.
        let page: String = ["kanto", "sevii_123", "sevii_45", "sevii_67"]
            .iter()
            .map(|p| std::fs::read_to_string(format!("{}/reference/pokefirered/src/data/region_map/region_map_layout_{p}.h", env!("CARGO_MANIFEST_DIR"))).unwrap_or_else(|e| panic!("the decomp's {p} page: {e}")))
            .collect();
        let mut on_page: Vec<&String> = rows.keys().filter(|k| page.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).any(|w| w == k.as_str())).collect();
        on_page.sort();
        let mut flown: Vec<&String> = fly.keys().collect();
        flown.sort();
        assert_eq!(flown, on_page, "the game's FLY sections are the pages' sections with a heal location");
        let mut flown_heals: Vec<&str> = flown.iter().map(|k| rows[k.as_str()].as_str()).collect();
        flown_heals.sort();
        let mut all_heals: Vec<&str> = heals.iter().map(|h| h["id"].as_str().expect("a heal location id")).collect();
        all_heals.sort();
        assert_eq!(flown_heals, all_heals, "every heal location has its own FLY section, and no heal location is flown to twice");
        let decomp_id = |map: &str| {
            let source = &w.map(map).source;
            let text = std::fs::read_to_string(format!("{}/reference/pokefirered/data/maps/{source}/map.json", env!("CARGO_MANIFEST_DIR"))).unwrap_or_else(|e| panic!("{source}'s map.json: {e}"));
            serde_json::from_str::<serde_json::Value>(&text).unwrap()["id"].as_str().unwrap().to_string()
        };
        for (section, _) in sections {
            let dest = crate::town_map::fly_destination(&w, section, section, |_| true).unwrap_or_else(|e| panic!("FLY to {section}: {e:?}"));
            let heal_id = rows.get(section.as_str()).unwrap_or_else(|| panic!("{section} is a FLY section here but has no heal location in sMapFlyDestinations"));
            let h = heals.iter().find(|h| h["id"] == heal_id.as_str()).unwrap_or_else(|| panic!("{heal_id} is not in heal_locations.json"));
            let want = (h["map"].as_str().unwrap().to_string(), Cell(h["x"].as_i64().unwrap() as i32, h["y"].as_i64().unwrap() as i32));
            assert_eq!((decomp_id(&dest.map), dest.cell), want, "FLY to {section} lands on {heal_id}");
        }
        for r in &spots {
            let map = r.fly_map.clone().expect("a FLY spot");
            let at = Cell(r.fly_x, r.fly_y);
            let moved = [NORTH, SOUTH, WEST, EAST].iter().any(|d| {
                let mut g = Game::new(&w, &map);
                g.position = at;
                // The game's own steps: he turns in place first (turn_ticks counts down), then the very next tick either starts the step or the
                // game refuses it; no count of ticks is chosen here.
                loop {
                    let ready = g.facing == *d && g.turn_ticks == 0;
                    g.tick(&w, Input { direction: Some(*d), ..Default::default() });
                    if g.map != map || g.position != at || g.motion.is_some() {
                        break true;
                    }
                    if ready {
                        break false;
                    }
                }
            });
            if !moved {
                stuck.push(format!("{map} {at:?}"));
            }
        }
        assert!(stuck.is_empty(), "FLY spots he cannot step off: {stuck:?}");
    }

    /// The connections census as a function of the world (W10): the borders it looked at, the ones the game cannot cross though FireRed can, and the
    /// ones FireRed has no crossing on. `only` limits it to one map's own borders.
    fn connection_census(w: &World, only: Option<&str>) -> (usize, Vec<String>, Vec<String>) {
        let (mut borders, mut problems, mut shut) = (0, Vec::new(), Vec::new());
        for m in w.maps.iter().filter(|m| only.map_or(true, |o| m.id == o)) {
            for c in &m.connections {
                let (d, cells): (Cell, Vec<Cell>) = match c.direction.as_str() {
                    "up" => (NORTH, (0..m.width() as i32).map(|x| Cell(x, 0)).collect()),
                    "down" => (SOUTH, (0..m.width() as i32).map(|x| Cell(x, m.height() as i32 - 1)).collect()),
                    "left" => (WEST, (0..m.height() as i32).map(|y| Cell(0, y)).collect()),
                    _ => (EAST, (0..m.height() as i32).map(|y| Cell(m.width() as i32 - 1, y)).collect()),
                };
                borders += 1;
                let (mut firered, mut game, mut first) = (0, 0, None);
                for at in cells {
                    let Some((tid, to)) = w.destination(&m.id, at.offset(d)) else { continue };
                    let t = w.map(&tid);
                    if !(m.shipped_walkable(at) && t.shipped_walkable(to)) {
                        continue;
                    }
                    firered += 1;
                    let el = |mm: &Map, p: Cell| if mm.elevation(p) == 15 { 0 } else { mm.elevation(p) };
                    let there = collision(&w, &m.id, at, el(m, at), d) == Collision::None;
                    let back = collision(&w, &tid, to, el(t, to), Cell(-d.0, -d.1)) == Collision::None;
                    if there && back {
                        game += 1;
                    } else if first.is_none() {
                        first = Some((at, to, collision(&w, &m.id, at, el(m, at), d), collision(&w, &tid, to, el(t, to), Cell(-d.0, -d.1))));
                    }
                }
                if firered == 0 {
                    shut.push(format!("{} {} -> {}", m.id, c.direction, c.map));
                } else if game == 0 {
                    problems.push(format!("{} {} -> {}: {firered} pairs open in FireRed, none in the game; first {:?}", m.id, c.direction, c.map, first));
                }
            }
        }
        (borders, problems, shut)
    }

    /// W10: the connections census says nothing of Route 1 as shipped and something of Route 1 with one connection dropped: the way Viridian
    /// City leads down to Route 1 taken out of Viridian, so the pair FireRed lets you cross is crossable one way only.
    #[test]
    fn the_connections_census_says_zero_for_a_good_route_and_more_for_a_bad_one() {
        let good = world();
        let (borders, problems, _) = connection_census(&good, Some("route1"));
        assert_eq!((borders, problems.len()), (2, 0), "Route 1 as shipped: {problems:?}");
        let mut bad = good.clone();
        let viridian = bad.maps.iter_mut().find(|m| m.id == "viridian").unwrap();
        viridian.connections.retain(|c| !(c.direction == "down" && c.map == "route1"));
        let (_, problems, _) = connection_census(&bad, Some("route1"));
        assert_eq!(problems.len(), 1, "Route 1 with Viridian's way down dropped: {problems:?}");
        assert!(problems[0].starts_with("route1 up -> viridian"), "{problems:?}");
    }

    /// 0.18.1: every connection of every map (both directions) can be crossed. Along the shared border some pair of cells is one FireRed's own
    /// collision lets you cross (both cells open as the maps shipped), and the game's collision lets you cross that same pair, there and back.
    /// Borders FireRed itself has no crossing on are printed, not failed.
    #[test]
    fn every_connection_can_be_crossed_where_firered_can() {
        let w = world();
        let (borders, problems, shut) = connection_census(&w, None);
        eprintln!("connections: {borders} borders; none open in FireRed itself: {shut:?}");
        assert!(borders > 100, "{borders} borders");
        assert!(problems.is_empty(), "{} borders the game cannot cross:
{}", problems.len(), problems.join("
"));
    }

    /// BL-3015, D-1106: every way through inside a building has a marker of its kind: one per warp that fires (`Map::fires`), in the map's
    /// order; a warp event that does not fire has none (a_warp_event_that_does_not_fire_has_no_marker). None outdoors.
    #[test]
    fn every_indoor_way_through_has_a_marker() {
        let w = world();
        let mut ways = 0;
        for m in w.maps.iter().filter(|m| m.indoor) {
            let marks = markers(m);
            let firing: Vec<&Warp> = m.warps.iter().filter(|x| m.fires(x)).collect();
            assert_eq!(marks.len(), firing.len(), "{}", m.id);
            for (warp, (at, _)) in firing.iter().zip(&marks) {
                assert_eq!(warp.at, *at, "{}", m.id);
            }
            ways += marks.len();
        }
        assert!(ways > 300, "{ways} indoor ways through");
        let at = |map: &str, c: Cell| markers(w.map(map)).into_iter().find(|(a, _)| *a == c).map(|(_, m)| m);
        // Red's house: both halves of the front mat point out (south); the stairs go up, and down again.
        assert_eq!(at("home", Cell(4, 8)), Some(Marker::Exit(Cell(0, 1))));
        assert_eq!(at("home", Cell(5, 8)), Some(Marker::Exit(Cell(0, 1))));
        assert_eq!(at("home", Cell(10, 2)), Some(Marker::Stairs { up: true }));
        assert_eq!(at("bedroom", Cell(10, 2)), Some(Marker::Stairs { up: false }));
        // A gate's side exits point east and west.
        assert_eq!(at("route11_gate_1f", Cell(11, 6)), Some(Marker::Exit(Cell(1, 0))));
        assert_eq!(at("route11_gate_1f", Cell(1, 6)), Some(Marker::Exit(Cell(-1, 0))));
        assert!(markers(w.map("pallet")).is_empty(), "outdoors: doors are on the buildings");
    }

    /// BL-3056 (V-2a), D-1106: every way out of every room has exactly one doormat: the cell of each warp that fires (`Map::fires`) is under
    /// one mat and a warp event that does not fire under none; a wide exit is one mat reaching the wall, and stairs get their own.
    #[test]
    fn every_way_out_has_exactly_one_mat() {
        let w = world();
        let (mut ways, mut wide) = (0, 0);
        for m in w.maps.iter().filter(|m| m.indoor) {
            let mats = mats(m);
            for warp in &m.warps {
                let under = mats.iter().filter(|mat| mat.cells.contains(&warp.at)).count();
                assert_eq!(under, usize::from(m.fires(warp)), "{} {:?}: under {under} mats", m.id, warp.at);
            }
            let cells: usize = mats.iter().map(|mat| mat.cells.len()).sum();
            assert_eq!(cells, m.warps.iter().filter(|x| m.fires(x)).count(), "{}: a cell twice", m.id);
            ways += mats.len();
            wide += mats.iter().filter(|mat| mat.cells.len() > 1).count();
        }
        assert!(ways > 250 && wide > 50, "{ways} mats, {wide} wide");
        let home = mats(w.map("home"));
        let front = home.iter().find(|mat| mat.cells.contains(&Cell(4, 8))).unwrap();
        assert_eq!((front.cells.len(), front.out), (2, Some(Cell(0, 1))), "Red's house: one mat across the door, reaching south");
        assert!(front.cells.contains(&Cell(5, 8)));
        let stairs = home.iter().find(|mat| mat.cells.contains(&Cell(10, 2))).unwrap();
        assert_eq!((stairs.cells.len(), stairs.out), (1, None), "the stairs: a mat of their own");
        assert!(mats(w.map("pallet")).is_empty());
    }

    /// D-1106: a FireRed warp event that does not fire on arrival (`Map::fires`) is drawn as plain floor in FireRed, and the game draws no
    /// marker on it. Indoors there are six: the Pokemon Mansion's (19, 22) and (20, 22) on 1F and (27, 17) on 2F, where its holes land
    /// (METATILE_PokemonMansion_Floor 0x284, MB_CAVE, as the floor round them); the Game Corner's (11, 13), beside FireRed's mat (0x291, the
    /// floor beside it, MB_NORMAL; the mat is 0x2D0..0x2D2 on (8..10, 13)); Lance's room's way in from Agatha's, (23, 13) (0x310, its floor);
    /// the Hall of Fame's, (5, 12) (0x2B0, its floor, MB_ICE). None of them has a pad or a mat (`markers`, `mats`), nothing of a built room's
    /// plan (a door, a mat, an opening: `crate::furniture_plan::plan`), and none is a way out (`crate::furniture_plan::ways_out`). The other 15 are in caves (Seafoam, the
    /// Dotted Hole, Victory Road), which draw no markers. The ways through beside them keep theirs: the Game Corner's exit mat.
    #[test]
    fn a_warp_event_that_does_not_fire_has_no_marker() {
        let w = world();
        let six = [
            ("celadon_game_corner", Cell(11, 13)),
            ("hall_of_fame", Cell(5, 12)),
            ("league_lance", Cell(23, 13)),
            ("pokemon_mansion_1f", Cell(19, 22)),
            ("pokemon_mansion_1f", Cell(20, 22)),
            ("pokemon_mansion_2f", Cell(27, 17)),
        ];
        let (mut indoor, mut caves) = (Vec::new(), 0);
        for m in &w.maps {
            for x in m.warps.iter().filter(|x| !m.fires(x)) {
                if m.indoor || m.map_type == "MAP_TYPE_INDOOR" {
                    indoor.push((m.id.as_str(), x.at));
                } else {
                    caves += 1;
                    assert!(markers(m).is_empty() && mats(m).is_empty(), "{} {:?}: a cave draws no markers", m.id, x.at);
                }
            }
        }
        indoor.sort_by_key(|(id, c)| (id.to_string(), c.0, c.1));
        assert_eq!(indoor, six, "the indoor warp events that do not fire");
        assert_eq!(caves, 15, "the cave cells where a hole lands");
        for (id, c) in six {
            let m = w.map(id);
            assert!(m.indoor && m.warps.iter().any(|x| x.at == c), "{id} {c:?}: an indoor warp event");
            assert!(!markers(m).iter().any(|(at, _)| *at == c), "{id} {c:?}: no pad or mat");
            assert!(!mats(m).iter().any(|mat| mat.cells.contains(&c)), "{id} {c:?}: under no mat");
            assert!(!crate::furniture_plan::ways_out(m).contains(&c), "{id} {c:?}: no way out");
            let p = crate::furniture_plan::plan(m);
            let drawn = p.door_mats.iter().flatten().any(|d| *d == c)
                || p.door_cells.contains(&c)
                || p.openings.contains(&c)
                || p.doors.iter().any(|d| d.row.contains(&c) || d.mat.contains(&c))
                || p.marked.contains(&c);
            assert!(!drawn, "{id} {c:?}: nothing of the room's plan marks it");
            assert_eq!(crate::furniture_plan::warps_without_marker(m).unwrap_or_default(), Vec::<Cell>::new(), "{id}: every way out keeps its marker");
        }
        // The Game Corner's way out keeps FireRed's mat: its two warp cells are one exit mat reaching south, and the built room's mat is
        // FireRed's own three cells over the exit opening.
        let gc = w.map("celadon_game_corner");
        let exit = mats(gc).into_iter().find(|mat| mat.cells.contains(&Cell(9, 13))).expect("the Game Corner's exit mat");
        assert_eq!((exit.cells, exit.out), (vec![Cell(9, 13), Cell(10, 13)], Some(Cell(0, 1))), "the Game Corner: one mat across its exit, reaching south");
        let p = crate::furniture_plan::plan(gc);
        assert!(
            p.door_mats.iter().any(|d| d.len() == 3 && [8, 9, 10].iter().all(|x| d.contains(&Cell(*x, 13)))),
            "the built Game Corner: FireRed's mat on (8..10, 13): {:?}",
            p.door_mats
        );
    }
    // BL-2861 T6 (D-41): services go by what the person is, and the person behind a counter is talked
    // to across it, with the story scripts off.
    /// A on any person runs that person's own script: the one step from the press to the script's label, for every person of every map
    /// that has a script and is no service (a nurse, Mom, a clerk have their own tests above). Nothing is named: the lesson of Viridian's old
    /// man, a gym guide and every other person's script are started by this one rule (`Game::interact_at`).
    #[test]
    fn a_on_a_person_runs_that_person_s_own_script() {
        let w = world();
        let mut checked = 0;
        for m in &w.maps {
            for n in m.npcs.iter().filter(|n| !n.script.is_empty() && m.service(n).is_none() && n.graphics != "OBJ_EVENT_GFX_MOM") {
                // The first person at a cell answers; two at one cell are not a case for this rule.
                if m.npcs.iter().filter(|o| o.at == n.at).count() != 1 {
                    continue;
                }
                let mut g = Game::new(&w, &m.id);
                g.field_scripts = true;
                g.interact_at(&w, n.at);
                assert_eq!(g.pending_script.as_ref().map(|s| s.0.as_str()), Some(n.script.as_str()), "{} {}", m.name, n.name);
                checked += 1;
            }
        }
        assert!(checked > 100, "{checked} people checked");
    }

    #[test]
    fn nurses_mom_and_shop_clerks_serve_and_are_reached_across_counters() {
        let w = world();
        let find = |map: &str, gfx: &str| {
            let m = w.map(map);
            (m, m.npcs.iter().find(|n| n.graphics == gfx).unwrap_or_else(|| panic!("{map} {gfx}")))
        };
        let (m, n) = find("viridian_center", "OBJ_EVENT_GFX_NURSE");
        assert_eq!(m.service(n), Some(Service::Heal));
        let (m, n) = find("home", "OBJ_EVENT_GFX_MOM");
        assert_eq!(m.service(n), Some(Service::Heal));
        let mut g = Game::new(&w, "home");
        g.position = n.at.offset(Cell(0, 1));
        g.facing = Cell(0, -1);
        g.interact(&w);
        assert_eq!(g.pending_script.as_ref().map(|s| s.0.as_str()), Some("PalletTown_PlayersHouse_1F_EventScript_MomHeal"));
        for map in ["viridian_mart", "pewter_mart", "cerulean_mart", "celadon_dept_store_2f"] {
            let (m, n) = find(map, "OBJ_EVENT_GFX_CLERK");
            // The clerk is no free service any more: the shop's own script serves the player.
            assert_eq!(m.service(n), None, "{map}");
        }
        // Route 1's clerk hands a Potion out in the open: no counter, no service.
        let m = w.map("route1");
        let n = m.npcs.iter().find(|n| n.script == "Route1_EventScript_MartClerk").unwrap();
        assert_eq!(m.service(n), None);
        // Shoppers in a Mart are not clerks.
        let m = w.map("viridian_mart");
        assert!(m.npcs.iter().filter(|n| n.graphics != "OBJ_EVENT_GFX_CLERK").all(|n| m.service(n).is_none()));
        // Facing the counter: the nurse behind it runs her script; the clerk runs the shop's own script (the story path).
        let mut g = Game::new(&w, "viridian_center");
        g.position = Cell(7, 4);
        g.facing = Cell(0, -1);
        g.interact(&w);
        assert_eq!(g.pending_script.as_ref().map(|s| s.0.as_str()), Some("ViridianCity_PokemonCenter_1F_EventScript_Nurse"));
        let mut g = Game::new(&w, "viridian_mart");
        g.position = Cell(4, 3);
        g.facing = Cell(-1, 0);
        g.field_scripts = true;
        g.interact(&w);
        assert!(g.dialogue.is_none());
        assert_eq!(g.pending_script.as_ref().map(|s| s.0.as_str()), Some("ViridianCity_Mart_EventScript_Clerk"));
        // Facing a Pokemon Center's PC boots it up (BL-3011); facing a wall does not.
        let mut g = Game::new(&w, "viridian_center");
        g.position = Cell(11, 2);
        g.facing = Cell(0, -1);
        g.interact(&w);
        assert!(g.pending_pc && g.dialogue.is_none());
        // With the story's scripts, A on it starts FireRed's EventScript_PC instead.
        let mut g = Game::new(&w, "viridian_center");
        (g.position, g.facing, g.field_scripts) = (Cell(11, 2), Cell(0, -1), true);
        g.interact(&w);
        assert_eq!(g.pending_script.as_ref().map(|s| s.0.as_str()), Some("EventScript_PC"));
        assert!(!g.pending_pc);
        let mut g = Game::new(&w, "viridian_center");
        g.position = Cell(9, 2);
        g.facing = Cell(0, -1);
        g.interact(&w);
        assert!(!g.pending_pc);
    }
    // BL-2926: a whiteout wakes the player on a walkable tile of the map they healed in; the list is
    // the decompilation's 20 heal locations. A place that is not loaded (or an unknown index) is a
    // named error, never home.
    #[test]
    fn whiteout_wakes_where_healed_or_is_a_named_error() {
        let w = world();
        assert_eq!(w.respawns.len(), 20);
        assert_eq!(w.respawns[0].map.as_deref(), Some("home"));
        for index in 1..=20u16 {
            match w.respawn(index) {
                Ok((map, cell)) => assert!(w.map(&map).walkable(cell), "respawn {index}: {map} {cell:?}"),
                Err(e) => {
                    let place = w.respawns[usize::from(index) - 1].map.clone().expect("a heal location with a map");
                    assert_eq!(e, format!("Whiteout: heal location {index} wakes the player in map {place}, which is not loaded"));
                }
            }
        }
        let mut no_map = world();
        no_map.respawns[3].map = None;
        assert_eq!(no_map.respawn(4), Err("Whiteout: heal location 4 has no map in the game data".to_string()));
        assert_eq!(w.respawn(2), Ok(("viridian_center".into(), Cell(7, 4))));
        assert_eq!(w.respawn(8), Ok(("fuchsia_center".into(), Cell(7, 4))), "Fuchsia was missing from the old list");
        assert_eq!(w.respawn(99), Err("Whiteout: heal location 99 is not one of the game's 20 heal locations".into()));
        assert_eq!(w.respawn(0), Err("Whiteout: heal location 0 is not one of the game's 20 heal locations".into()));
    }
    // The pin run of 12-10: the saved respawn (Cerulean's Center, index 4) with that map missing woke the
    // player at home. With the map there they wake in it; without it the error names the map.
    #[test]
    fn whiteout_respawn_map_present_wakes_there_and_absent_is_a_named_error() {
        let w = world();
        let index = 1 + w.respawns.iter().position(|r| r.map.as_deref() == Some("cerulean_center")).expect("a heal location at Cerulean's Center") as u16;
        let r = &w.respawns[usize::from(index) - 1];
        assert_eq!(w.respawn(index), Ok(("cerulean_center".into(), Cell(r.x, r.y))));
        let mut without = w.clone();
        without.maps.retain(|m| m.id != "cerulean_center");
        assert_eq!(without.respawn(index), Err(format!("Whiteout: heal location {index} wakes the player in map cerulean_center, which is not loaded")));
    }
    fn complete(g: &mut Game, w: &World, d: Cell, run: bool) {
        g.facing = d;
        g.tick(
            w,
            Input {
                direction: Some(d),
                run,
                interact: false,
            },
        );
        for _ in 0..40 {
            if !g.busy() {
                break;
            }
            g.tick(w, Input::default());
        }
    }
    #[test]
    fn dimensions_and_doors() {
        let w = world();
        assert_eq!(
            (w.map("pallet").width(), w.map("pallet").height()),
            (24, 20)
        );
        assert_eq!(
            (w.map("route1").width(), w.map("route1").height()),
            (24, 40)
        );
        assert_eq!(w.map("pallet").warps[0].at, Cell(6, 7));
        assert_eq!(w.map("home").width(), 13);
    }
    #[test]
    fn turning_does_not_move() {
        let w = world();
        let mut g = Game::new(&w, "pallet");
        g.position = Cell(10, 10);
        g.tick(
            &w,
            Input {
                direction: Some(EAST),
                ..Default::default()
            },
        );
        assert_eq!(g.position, Cell(10, 10));
        assert!(g.motion.is_none());
        assert_eq!(g.facing, EAST);
    }
    #[test]
    fn completes_without_renderer() {
        let w = world();
        let mut g = Game::new(&w, "pallet");
        let p = g.position;
        complete(&mut g, &w, EAST, false);
        assert_eq!(g.position, p.offset(EAST));
    }
    #[test]
    fn source_walk_and_run_durations() {
        let w = world();
        for (run, ticks) in [(false, 16), (true, 8)] {
            let mut g = Game::new(&w, "pallet");
            g.facing = EAST;
            g.tick(
                &w,
                Input {
                    direction: Some(EAST),
                    run,
                    interact: false,
                },
            );
            assert_eq!(g.motion.unwrap().duration, ticks);
        }
    }
    #[test]
    fn running_restrictions() {
        let w = world();
        let mut g = Game::new(&w, "home");
        g.position = Cell(4, 7);
        g.facing = NORTH;
        g.tick(
            &w,
            Input {
                direction: Some(NORTH),
                run: true,
                interact: false,
            },
        );
        assert_eq!(g.motion.unwrap().duration, 16);
        let mut g = Game::new(&w, "pallet");
        g.running_shoes = false;
        g.facing = EAST;
        g.tick(
            &w,
            Input {
                direction: Some(EAST),
                run: true,
                interact: false,
            },
        );
        assert_eq!(g.motion.unwrap().duration, 16);
    }
    #[test]
    fn elevation_rules() {
        let w = world();
        assert_eq!(
            collision(&w, "pallet", Cell(10, 10), 4, EAST),
            Collision::Elevation
        );
        assert_eq!(
            collision(&w, "pallet", Cell(10, 10), 0, EAST),
            Collision::None
        );
    }
    /// ObjectEventUpdateElevation (pokefirered event_object_movement.c 8400-8412): a 0 cell sets `currentElevation` to 0 (`currentElevation =
    /// curElevation`), and IsElevationMismatchAt (8346-8362) lets an elevation-0 object step on to any elevation; `previousElevation` (what
    /// PlayerGetElevation returns, `Game::elevation`) is only set from a cell that is not 0 or 15. Sevault Canyon's Entrance: the way
    /// in is the plateau at (21..23, 28..29), elevation 3, entered from the elevation-5 ground below by the 0 cells (21, 30) and (22, 30).
    #[test]
    fn a_zero_cell_sets_the_elevation_to_zero_and_the_step_on_to_the_plateau_is_open() {
        let w = world();
        let id = "sevault_canyon_entrance";
        assert_eq!((w.map(id).elevation(Cell(22, 31)), w.map(id).elevation(Cell(22, 30)), w.map(id).elevation(Cell(22, 29))), (5, 0, 3));
        let mut g = Game::new(&w, id);
        g.position = Cell(22, 31);
        g.elevation = 5;
        g.previous = (id.into(), g.position);
        complete(&mut g, &w, NORTH, false);
        assert_eq!((g.position, g.collision_elevation(&w)), (Cell(22, 30), 0), "on the 0 cell the elevation a step is checked against is 0");
        assert_eq!(g.elevation, 5, "PlayerGetElevation (previousElevation) is still the last that was not 0 or 15");
        complete(&mut g, &w, NORTH, false);
        assert_eq!((g.position, g.collision_elevation(&w), g.elevation), (Cell(22, 29), 3, 3), "the plateau is open to him and he is at its height");
        complete(&mut g, &w, SOUTH, false);
        assert_eq!((g.position, g.collision_elevation(&w)), (Cell(22, 30), 0));
    }
    /// A step whose current or previous cell is 15 changes neither elevation (8405-8406: `return`). Three cells of Pallet Town's top row,
    /// their elevation made 4, 15, 4 (over the bridge) and then 3, 15, 3 (under it): the player's elevation holds, on and off the 15 cell.
    #[test]
    fn an_elevation_15_cell_keeps_the_elevation_over_and_under() {
        for (level, over) in [(4u8, "over"), (3u8, "under")] {
            let mut w = world();
            let id = "pallet";
            let width = w.map(id).width();
            let m = w.maps.iter_mut().find(|m| m.id == id).unwrap();
            for (x, e) in [(2usize, level as u16), (3, 15), (4, level as u16)] {
                let i = 2 * width + x;
                m.cells[i] = (m.cells[i] & 0x0fff) | (e << 12);
            }
            let mut g = Game::new(&w, id);
            g.position = Cell(2, 2);
            g.elevation = level;
            g.previous = (id.into(), g.position);
            complete(&mut g, &w, EAST, false);
            assert_eq!((g.position, g.elevation, g.collision_elevation(&w)), (Cell(3, 2), level, level), "{over}: on the 15 cell");
            complete(&mut g, &w, EAST, false);
            assert_eq!((g.position, g.elevation, g.collision_elevation(&w)), (Cell(4, 2), level, level), "{over}: off the 15 cell");
        }
        // The cell after the 15 cell one height lower (4, 15, 3): the elevation he kept on the 15 cell (4) meets the 3 as a mismatch, so he stays on the 15 cell.
        let mut w = world();
        let width = w.map("pallet").width();
        let m = w.maps.iter_mut().find(|m| m.id == "pallet").unwrap();
        for (x, e) in [(2usize, 4u16), (3, 15), (4, 3)] {
            let i = 2 * width + x;
            m.cells[i] = (m.cells[i] & 0x0fff) | (e << 12);
        }
        let mut g = Game::new(&w, "pallet");
        g.position = Cell(2, 2);
        g.elevation = 4;
        g.previous = ("pallet".into(), g.position);
        complete(&mut g, &w, EAST, false);
        complete(&mut g, &w, EAST, false);
        assert_eq!((g.position, g.elevation), (Cell(3, 2), 4), "a 15 cell keeps the height, and the 3 beyond it is a mismatch against it");
    }
    /// `step_elevation`, the one rule every walk of the player reads (Game::collision_elevation, route, flight, the puzzle rigs): FireRed's currentElevation
    /// (event_object_movement.c 8346-8362, 8400-8412) is 0 on a 0 cell ("any"), and on any other cell, a 15 cell included (which changes nothing), the elevation
    /// he kept. Pallet Town's top row made 0, 15, 4: whatever he kept, the 0 cell gives 0, the 15 cell and the 4 cell give what he kept.
    #[test]
    fn step_elevation_is_zero_on_a_zero_cell_and_the_kept_one_elsewhere() {
        let mut w = world();
        let id = "pallet";
        let width = w.map(id).width();
        let m = w.maps.iter_mut().find(|m| m.id == id).unwrap();
        for (x, e) in [(2usize, 0u16), (3, 15), (4, 4)] {
            let i = 2 * width + x;
            m.cells[i] = (m.cells[i] & 0x0fff) | (e << 12);
        }
        for kept in [0u8, 3, 4, 5] {
            assert_eq!(step_elevation(&w, id, Cell(2, 2), kept), 0, "a 0 cell, kept {kept}");
            assert_eq!(step_elevation(&w, id, Cell(3, 2), kept), kept, "a 15 cell, kept {kept}");
            assert_eq!(step_elevation(&w, id, Cell(4, 2), kept), kept, "a 4 cell, kept {kept}");
            for x in 2..=4 {
                let mut g = Game::new(&w, id);
                g.position = Cell(x, 2);
                g.elevation = kept;
                assert_eq!(g.collision_elevation(&w), step_elevation(&w, id, Cell(x, 2), kept), "Game::collision_elevation reads the same rule: cell {x}, kept {kept}");
            }
        }
    }
    /// The pin under `step_elevation`: FireRed keeps the last currentElevation when a step goes from a 0 cell onto a 15 cell (event_object_movement.c
    /// 8405-8408), which `step_elevation` (one rule, the kept height) does not carry. No cell of the made world has elevation 15, so that case is
    /// unreachable; if the data ever gets one, this fails with the map and cell and that case becomes reachable, to be ported (current and previous
    /// elevation as a pair carried by every search).
    #[test]
    fn no_cell_of_the_world_has_elevation_15() {
        let w = world();
        let found: Vec<String> = w
            .maps
            .iter()
            .flat_map(|m| {
                let (width, height) = (m.width(), m.height());
                (0..height)
                    .flat_map(move |y| (0..width).map(move |x| (x, y)))
                    .filter(|&(x, y)| m.elevation(Cell(x as i32, y as i32)) == 15)
                    .map(|(x, y)| format!("{} ({x}, {y})", m.id))
                    .collect::<Vec<_>>()
            })
            .collect();
        assert!(
            found.is_empty(),
            "elevation 15 cells exist: {found:?}; a step from a 0 cell onto one keeps currentElevation 0 in FireRed (event_object_movement.c 8405-8408), which step_elevation does not carry yet"
        );
    }
    /// From the water (elevation 1) a surfer climbs out on to land of height 3 (CanStopSurfing): he is on foot at the land's elevation. Pallet
    /// Town's south shore: the water (8, 17), the land (8, 16).
    #[test]
    fn a_surfer_coming_ashore_stands_at_the_lands_elevation() {
        let w = world();
        let id = "pallet";
        assert_eq!((w.map(id).elevation(Cell(8, 17)), w.map(id).elevation(Cell(8, 16))), (1, 3));
        let mut g = Game::new(&w, id);
        g.position = Cell(8, 17);
        g.elevation = 1;
        g.previous = (id.into(), g.position);
        g.surf = Some(crate::surf::Surfer { species: 131, slot: crate::field_move::LENT_SLOT as u8, pid: 0 });
        complete(&mut g, &w, NORTH, false);
        assert_eq!((g.position, g.elevation, g.surf.is_none()), (Cell(8, 16), 3, true));
    }
    #[test]
    fn route_round_trip() {
        let w = world();
        let mut g = Game::new(&w, "pallet");
        g.position = Cell(12, 0);
        complete(&mut g, &w, NORTH, false);
        assert_eq!((&*g.map, g.position), ("route1", Cell(12, 39)));
        complete(&mut g, &w, SOUTH, false);
        assert_eq!((&*g.map, g.position), ("pallet", Cell(12, 0)));
    }
    #[test]
    fn house_round_trip() {
        let w = world();
        let mut g = Game::new(&w, "pallet");
        g.position = Cell(6, 8);
        complete(&mut g, &w, NORTH, false);
        // On the mat (BUG-04b7f29b), and south from on it is the way out.
        assert_eq!((&*g.map, g.position), ("home", Cell(4, 8)));
        complete(&mut g, &w, SOUTH, false);
        assert_eq!((&*g.map, g.position), ("pallet", Cell(6, 8)));
    }
    /// BUG-d65a974e: the house's stairs are FireRed's directional stairs (TryArrowWarp, field_control_avatar.c 825-850). North from the floor
    /// onto 1F's up-right stairs he stands on them; east from on them takes them up, and he lands ON the bedroom's down-left stairs facing
    /// east (field_fadetransition.c ExitStairsMovement 922-946), then walks off them onto the room's floor.
    #[test]
    fn bedroom_stair_landing_steps_onto_the_room_floor() {
        let w = world();
        let mut g = Game::new(&w, "home");
        g.position = Cell(10, 3);
        complete(&mut g, &w, NORTH, false);
        assert_eq!((&*g.map, g.position), ("home", Cell(10, 2)), "north onto the stairs is no warp");
        complete(&mut g, &w, EAST, false);
        assert_eq!((&*g.map, g.position, g.facing), ("bedroom", Cell(10, 2), EAST));
        complete(&mut g, &w, SOUTH, false);
        assert_eq!((&*g.map, g.position), ("bedroom", Cell(10, 3)));
    }
    /// BUG-d65a974e: the bedroom's down-left stairs: north onto them from the floor he stands on them; west from on them takes them down,
    /// onto 1F's up-right stairs, facing west.
    #[test]
    fn bedroom_down_stair_warp_is_taken_west_from_on_it() {
        let w = world();
        assert_eq!(collision(&w, "bedroom", Cell(10, 3), 0, NORTH), Collision::None);
        let mut g = Game::new(&w, "bedroom");
        g.position = Cell(10, 3);
        complete(&mut g, &w, NORTH, false);
        assert_eq!((&*g.map, g.position), ("bedroom", Cell(10, 2)), "north onto the stairs is no warp");
        complete(&mut g, &w, WEST, false);
        assert_eq!((&*g.map, g.position, g.facing), ("home", Cell(10, 2), WEST));
    }
    /// field_effect.c EscalatorWarpEffect_2: the ride begins with `PlaySE(SE_ESCALATOR)`, so a warp taken from an escalator's tile (a Pokemon Center's, MB_UP/DOWN_ESCALATOR)
    /// is marked for the sound, and a warp from any other tile is not.
    #[test]
    fn a_warp_from_an_escalator_s_tile_is_marked_for_its_sound() {
        let w = world();
        let at = Cell(1, 6);
        assert_eq!(w.map("viridian_center").behavior(at), 0x6A);
        let mut hit = false;
        for d in [NORTH, SOUTH, EAST, WEST] {
            let from = at.offset(Cell(-d.0, -d.1));
            if !w.map("viridian_center").walkable(from) {
                continue;
            }
            let mut g = Game::new(&w, "viridian_center");
            g.position = from;
            g.update_elevation(&w); // the escalator's floor has its own elevation, which a new game's does not
            complete(&mut g, &w, d, false);
            if &*g.map == "viridian_center_2f" {
                assert!(g.escalator, "the ride's sound is asked for");
                hit = true;
            }
        }
        assert!(hit, "an escalator warp was taken");
        let mut g = Game::new(&w, "bedroom");
        g.position = Cell(10, 3);
        complete(&mut g, &w, NORTH, false);
        complete(&mut g, &w, WEST, false);
        assert_eq!(&*g.map, "home");
        assert!(!g.escalator, "a stairs is no escalator");
    }
    #[test]
    fn source_ledges() {
        let w = world();
        let m = w.map("route1");
        let mut count = 0;
        for y in 1..m.height() - 2 {
            for x in 1..m.width() - 1 {
                let p = Cell(x as i32, y as i32);
                if m.behavior(p) == 0x3b
                    && m.walkable(p.offset(NORTH))
                    && m.walkable(p.offset(SOUTH))
                {
                    let mut g = Game::new(&w, "route1");
                    g.position = p.offset(NORTH);
                    complete(&mut g, &w, SOUTH, false);
                    assert_eq!(g.position, p.offset(SOUTH));
                    assert_ne!(
                        collision(&w, "route1", g.position, 3, NORTH),
                        Collision::Ledge
                    );
                    count += 1;
                }
            }
        }
        assert!(count > 0);
    }
    #[test]
    fn one_potion_and_dialogue_lock() {
        let w = world();
        let mut g = Game::new(&w, "route1");
        g.position = Cell(6, 29);
        g.facing = NORTH;
        g.interact(&w);
        assert!(g.dialogue.is_some());
        g.tick(
            &w,
            Input {
                direction: Some(EAST),
                ..Default::default()
            },
        );
        assert!(g.motion.is_none());
        while g.dialogue.is_some() {
            g.interact(&w);
        }
        assert_eq!(g.inventory["ITEM_POTION"], 1);
        g.interact(&w);
        while g.dialogue.is_some() {
            g.interact(&w);
        }
        assert_eq!(g.inventory["ITEM_POTION"], 1);
    }
    #[test]
    fn bounded_world() {
        let w = world();
        // Route 1 connects to Viridian City to the north
        assert_eq!(w.destination("route1", Cell(12, -1)).unwrap().0, "viridian");
        // Viridian City connects to Route 2 to the north and Route 22 to the west
        assert_eq!(w.destination("viridian", Cell(21, -1)).unwrap().0, "route2");
        assert_eq!(
            w.destination("viridian", Cell(-1, 26)).unwrap().0,
            "route22"
        );
        // Route 2 connects to Pewter City to the north
        assert_eq!(w.destination("route2", Cell(15, -1)).unwrap().0, "pewter");
        // West of Route 1 has no map connection
        assert!(w.destination("route1", Cell(-1, 20)).is_none());
        // Pallet Town has no map to the west; its south edge is Route 21 North since 0.19.0
        assert!(w.destination("pallet", Cell(-1, 10)).is_none());
        assert_eq!(w.destination("pallet", Cell(12, 20)).unwrap().0, "route21_north");
    }
    #[test]
    fn collision_is_independent_of_art() {
        let w = world();
        let mut m = w.map("pallet").clone();
        m.props.clear();
        assert!(!m.terrain_walkable(Cell(5, 5)));
    }
    #[test]
    fn missing_connection_rejected() {
        let mut w = world();
        w.maps[0].connections[0].map = "missing".into();
        assert!(w.validate().is_err());
    }
    /// 0.19.0 (stretches 6 and 7): the maps tools/import_world.py names for Saffron City, Silph Co., Routes 19 to 21, the Seafoam
    /// Islands, Cinnabar Island with its Lab and the Pokemon Mansion. The Cable Club floors of the two Centers and Route 19's house
    /// nothing links to are left out, as every earlier Center's and Route 6's are.
    const STRETCH_6_7_MAPS: [&str; 44] = [
        "saffron",
        "saffron_connection",
        "saffron_copycat_1f",
        "saffron_copycat_2f",
        "saffron_dojo",
        "saffron_gym",
        "saffron_house",
        "saffron_mart",
        "saffron_mr_psychic",
        "saffron_center",
        "saffron_fan_club",
        "silph_co_1f",
        "silph_co_2f",
        "silph_co_3f",
        "silph_co_4f",
        "silph_co_5f",
        "silph_co_6f",
        "silph_co_7f",
        "silph_co_8f",
        "silph_co_9f",
        "silph_co_10f",
        "silph_co_11f",
        "silph_co_elevator",
        "route19",
        "route20",
        "route21_north",
        "route21_south",
        "seafoam_islands_1f",
        "seafoam_islands_b1f",
        "seafoam_islands_b2f",
        "seafoam_islands_b3f",
        "seafoam_islands_b4f",
        "cinnabar_island",
        "cinnabar_gym",
        "cinnabar_mart",
        "cinnabar_center",
        "cinnabar_lab_entrance",
        "cinnabar_lab_experiment_room",
        "cinnabar_lab_lounge",
        "cinnabar_lab_research_room",
        "pokemon_mansion_1f",
        "pokemon_mansion_2f",
        "pokemon_mansion_3f",
        "pokemon_mansion_b1f",
    ];
    #[test]
    fn the_maps_of_stretches_6_and_7_are_in_the_world() {
        let w = world();
        for id in STRETCH_6_7_MAPS {
            assert!(w.maps.iter().any(|m| m.id == id), "{id} is not in the world");
        }
        // (The Centers' upper floors are in now: maps batch 3.)
        for id in ["saffron_center_2f", "cinnabar_center_2f"] {
            assert!(w.maps.iter().any(|m| m.id == id), "{id} is not in the world");
        }
        for id in ["route19_unused_house"] {
            assert!(!w.maps.iter().any(|m| m.id == id), "{id} is left out");
        }
    }
    /// The roads are joined edge to edge as FireRed's headers join them (offsets from map.json): Pallet Town's south edge is Route 21
    /// North, Fuchsia City's is Route 19, Route 19 goes on west to Route 20 and Route 20 to Cinnabar Island, which Route 21 South
    /// reaches from Pallet; the four roads of Saffron City meet its stand-in map. Walked as a player walks it, both ways.
    #[test]
    fn the_sea_roads_and_the_roads_to_saffron_are_joined_edge_to_edge() {
        let w = world();
        let edges = [
            ("pallet", "down", "route21_north", 0),
            ("route21_north", "up", "pallet", 0),
            ("route21_north", "down", "route21_south", 0),
            ("route21_south", "up", "route21_north", 0),
            ("route21_south", "down", "cinnabar_island", 0),
            ("cinnabar_island", "up", "route21_south", 0),
            ("cinnabar_island", "right", "route20", 0),
            ("route20", "left", "cinnabar_island", 0),
            ("route20", "right", "route19", -40),
            ("route19", "left", "route20", 40),
            ("route19", "up", "fuchsia", -12),
            ("fuchsia", "down", "route19", 12),
            ("route5", "down", "saffron_connection", 0),
            ("route7", "right", "saffron_connection", -10),
            ("route8", "left", "saffron_connection", -10),
            ("saffron_connection", "up", "route5", 0),
            ("saffron_connection", "left", "route7", 10),
            ("saffron_connection", "right", "route8", 10),
        ];
        for (from, direction, to, offset) in edges {
            let c = w.map(from).connections.iter().find(|c| c.direction == direction).unwrap_or_else(|| panic!("{from} has no {direction} edge"));
            assert_eq!((c.map.as_str(), c.offset), (to, offset), "{from} {direction}");
        }
        // FireRed's Saffron City lists the four roads but they join the map made for them, so the city has no edge of its own.
        assert!(w.map("saffron").connections.is_empty());
        // Route 6 and the stand-in map are 12 cells off each other in FireRed's own headers: no edge either way.
        assert!(w.map("route6").connections.iter().all(|c| c.direction != "up") && w.map("saffron_connection").connections.iter().all(|c| c.direction != "down"));
        for (from, at, direction, to, landing) in [
            ("pallet", Cell(8, 19), SOUTH, "route21_north", Cell(8, 0)),
            ("fuchsia", Cell(20, 39), SOUTH, "route19", Cell(8, 0)),
            ("route21_south", Cell(3, 49), SOUTH, "cinnabar_island", Cell(3, 0)),
            ("cinnabar_island", Cell(23, 1), EAST, "route20", Cell(0, 1)),
            ("route20", Cell(119, 4), EAST, "route19", Cell(0, 44)),
        ] {
            let mut g = Game::new(&w, from);
            g.position = at;
            g.elevation = w.map(from).elevation(at);
            complete(&mut g, &w, direction, false);
            assert_eq!((g.map.as_str(), g.position), (to, landing), "{from} to {to}");
            complete(&mut g, &w, Cell(-direction.0, -direction.1), false);
            assert_eq!((g.map.as_str(), g.position), (from, at), "{to} back to {from}");
        }
    }
    /// A door is walked in and out of: Saffron City's Center and Silph Co.'s front door (FireRed's warps 6 and 0 of the city).
    #[test]
    fn the_doors_of_saffron_city_are_walked_in_and_out() {
        let w = world();
        // He stands on the room's mat (BUG-04b7f29b).
        for (at, inside, room) in [(Cell(24, 39), "saffron_center", Cell(7, 8)), (Cell(33, 31), "silph_co_1f", Cell(8, 20))] {
            let mut g = Game::new(&w, "saffron");
            g.position = at;
            g.elevation = w.map("saffron").elevation(at);
            complete(&mut g, &w, NORTH, false);
            assert_eq!((g.map.as_str(), g.position), (inside, room), "in at {at:?}");
            complete(&mut g, &w, SOUTH, false);
            assert_eq!((g.map.as_str(), g.position), ("saffron", at), "out of {inside}");
        }
    }
    /// The two kinds of door Saffron City has, from the game's own data and nothing typed: the Pokemon Center's door and a house's, each with the
    /// sound FireRed's door table gives the metatile at its cell (the world data's `door_metatiles`, tools/import_world.py from field_door.c
    /// sDoorGraphics; the rule of tools/letsgo/door_panels.py `door_sound`, which is what the importer's record says), the room its warp leads to
    /// and the cell he stands on there after the walk in (the warp's own cell, the room's mat: BUG-04b7f29b).
    fn saffron_doors(w: &World) -> Vec<(Cell, door_anim::DoorSound, String, Cell)> {
        let raw: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(crate::game_data("world.json")).unwrap()).unwrap();
        let data = raw["maps"].as_array().unwrap().iter().find(|m| m["id"] == "saffron").expect("world.json has Saffron City");
        let doors: Vec<_> = [Cell(24, 38), Cell(27, 21)]
            .into_iter()
            .map(|door| {
                let warp = w.map("saffron").warps.iter().find(|x| x.at == door).unwrap_or_else(|| panic!("Saffron City has no warp at {door:?}"));
                let metatile = u64::from(w.map("saffron").cell(door) & 0x3ff);
                let listed = |kind: &str| data["door_metatiles"][kind].as_array().unwrap_or_else(|| panic!("world.json: Saffron City has no door table ({kind})")).iter().any(|v| v.as_u64() == Some(metatile));
                let sound = match (listed("sliding"), listed("normal")) {
                    (true, false) => door_anim::DoorSound::Sliding,
                    (false, true) => door_anim::DoorSound::Normal,
                    (sliding, normal) => panic!("Saffron City {door:?}: metatile {metatile} is in the sliding list {sliding}, the normal list {normal}: not one door of the table"),
                };
                (door, sound, warp.map.clone(), warp.to)
            })
            .collect();
        assert_eq!(doors.iter().map(|d| (d.0, d.1, d.2.as_str(), d.3)).collect::<Vec<_>>(), [
            (Cell(24, 38), door_anim::DoorSound::Sliding, "saffron_center", Cell(7, 8)),
            (Cell(27, 21), door_anim::DoorSound::Normal, "saffron_house", Cell(4, 7)),
        ], "the world data's two doors");
        doors
    }
    /// Row door-opening-animation: a door opens before the step into it only where the map has a record for its cell (the importer's per-door
    /// records); a game with no records at all, or records for other maps only, takes the step-and-warp it always took (no door wait, no sequence).
    #[test]
    fn a_door_with_a_record_opens_before_the_step_and_a_map_without_records_does_not() {
        let w = world();
        for (door, sound, inside, room) in saffron_doors(&w) {
            let from = Cell(door.0, door.1 + 1);
            for (records, opens) in [(vec![("saffron", door)], true), (vec![("pallet", door)], false), (vec![("saffron", Cell(door.0 + 1, door.1))], false), (vec![], false)] {
                let mut g = Game::new(&w, "saffron");
                g.position = from;
                g.elevation = w.map("saffron").elevation(g.position);
                for (map, cell) in records {
                    g.door_cells.entry(map.to_string()).or_default().push((cell, sound));
                }
                g.facing = NORTH;
                g.tick(&w, Input { direction: Some(NORTH), run: false, interact: false });
                assert_eq!(g.door_warp.is_some(), opens, "{inside}");
                // D-2173: the step begins on the key's frame, a door's with its opening, a plain one by itself
                assert!(g.motion.is_some(), "{inside}: the step begins at once");
                let mut ticks = 1;
                while g.map == "saffron" && ticks < 600 {
                    g.tick(&w, Input::default());
                    ticks += 1;
                }
                assert_eq!((g.map.as_str(), g.position, g.door_warp.is_none(), g.door_hidden), (inside.as_str(), room, true, false));
                // The step is 16 frames, the key's included, and the warp comes in the frame it ends: a door's as a plain one (D-2173).
                assert_eq!(ticks, 16, "{inside}: the frames from the key to the arrival");
            }
        }
    }
    /// Row door-arrive-sounds-and-hidden-player, walking in: the door's sound plays as it opens (Task_DoorWarp case 0, PlaySE), the step into it
    /// is not begun before that frame, and each sound is given to the field once.
    #[test]
    fn walking_into_a_door_plays_its_sound_as_it_opens() {
        let w = world();
        for (door, kind, inside, _) in saffron_doors(&w) {
            let mut g = Game::new(&w, "saffron");
            g.position = Cell(door.0, door.1 + 1);
            g.elevation = w.map("saffron").elevation(g.position);
            g.door_cells.entry("saffron".to_string()).or_default().push((door, kind));
            g.facing = NORTH;
            g.tick(&w, Input { direction: Some(NORTH), run: false, interact: false });
            assert!(g.door_warp.is_some(), "{inside}: the sequence begins");
            assert_eq!(g.door_sounds, vec![kind], "{inside}: the door's sound on the key's frame (case 0 runs in the frame the task is made)");
            assert!(g.motion.is_some(), "{inside}: his step begins with the key, the door opening as he goes");
            g.door_sounds.clear();
            let mut ticks = 0;
            while g.map == "saffron" && ticks < 600 {
                g.tick(&w, Input::default());
                ticks += 1;
            }
            // D-2173: the warp comes in the frame his step ends, 16 frames with the key's
            assert_eq!((g.map.as_str(), ticks), (inside.as_str(), 15), "{inside}: the walk in ends in the room, 15 frames after the key's");
            assert_eq!(g.door_sounds, Vec::<door_anim::DoorSound>::new(), "{inside}: the sound is made once");
        }
    }
    /// BUG-24511ded, walking in: a held direction takes no step in the room while the screen is dark. Without the hold RED walked into a house
    /// and straight back out of it before the room was ever shown.
    #[test]
    fn a_direction_held_through_a_door_takes_no_step_until_the_room_comes_back() {
        let w = world();
        for (door, kind, inside, room) in saffron_doors(&w) {
            let mut g = Game::new(&w, "saffron");
            g.position = Cell(door.0, door.1 + 1);
            g.elevation = w.map("saffron").elevation(g.position);
            g.door_cells.entry("saffron".to_string()).or_default().push((door, kind));
            g.facing = NORTH;
            let mut ticks = 0;
            while g.map == "saffron" && ticks < 100 {
                g.tick(&w, Input { direction: Some(NORTH), run: false, interact: false });
                ticks += 1;
            }
            assert_eq!((g.map.as_str(), g.position), (inside.as_str(), room), "the walk in ends in the room");
            for _ in 0..40 {
                g.tick(&w, Input { direction: Some(SOUTH), run: false, interact: false });
            }
            assert_eq!((g.map.as_str(), g.position, g.motion.is_none()), (inside.as_str(), room, true), "{inside}: nobody moves in the dark");
            g.screen_held = false;
            g.tick(&w, Input { direction: Some(SOUTH), run: false, interact: false });
            assert!(g.motion.is_some() || g.turn_ticks > 0 || g.map != inside, "{inside}: his key is taken on the first frame of the light");
        }
    }
    /// D-2173 (BUG-24511ded), walking out: when the picture comes back he stands outside, facing out, the door shut behind him: no door and no
    /// step are played in the lit picture. While the screen is dark his key moves nobody; from the first light it moves him.
    #[test]
    fn out_of_a_door_he_stands_outside_with_the_door_shut_and_moves_with_the_light() {
        let w = world();
        for (door, kind, inside, room) in saffron_doors(&w) {
            let south = Cell(door.0, door.1 + 1);
            let mut g = Game::new(&w, &inside);
            g.position = room;
            g.elevation = w.map(&inside).elevation(g.position);
            g.door_cells.entry("saffron".to_string()).or_default().push((door, kind));
            g.facing = SOUTH;
            let mut ticks = 0;
            while g.map == inside && ticks < 100 {
                g.tick(&w, Input { direction: Some(SOUTH), run: false, interact: false });
                ticks += 1;
            }
            assert_eq!((g.map.as_str(), g.position, g.facing, g.door_hidden), ("saffron", south, SOUTH, false), "{inside}: outside at once, seen, facing out");
            assert!(g.screen_held && g.motion.is_none(), "{inside}: dark, no step under way");
            assert_eq!(g.door_moving(&|c| c == door), door_anim::Door::Closed, "{inside}: the door is shut behind him");
            assert_eq!(g.door_sounds, vec![kind], "{inside}: the door's sound once");
            for _ in 0..40 {
                g.tick(&w, Input { direction: Some(SOUTH), run: false, interact: false });
            }
            assert_eq!((g.position, g.motion.is_none()), (south, true), "{inside}: nobody moves in the dark");
            g.screen_held = false;
            g.tick(&w, Input { direction: Some(SOUTH), run: false, interact: false });
            assert!(g.motion.is_some(), "{inside}: his key moves him on the first frame of the light");
        }
    }
    /// A door that has no record for the cell he arrives on puts him on the cell south of it at once, as it always did (no hidden player, no
    /// sequence): the arrival of the test above on a game with no records, and on a game whose records are for other cells.
    #[test]
    fn arriving_on_a_door_with_no_record_puts_him_outside_at_once() {
        let w = world();
        for (door, sound, inside, room) in saffron_doors(&w) {
            for records in [vec![], vec![("saffron", Cell(door.0 + 1, door.1))], vec![("pallet", door)]] {
                let mut g = Game::new(&w, &inside);
                g.position = room;
                g.elevation = w.map(&inside).elevation(g.position);
                for (map, cell) in records {
                    g.door_cells.entry(map.to_string()).or_default().push((cell, sound));
                }
                g.facing = SOUTH;
                let mut ticks = 0;
                while g.map == inside && ticks < 100 {
                    g.tick(&w, Input { direction: Some(SOUTH), run: false, interact: false });
                    ticks += 1;
                }
                assert_eq!((g.map.as_str(), g.position, g.door_hidden, !g.door_arrival, g.door_sounds.clone()), ("saffron", Cell(door.0, door.1 + 1), false, true, Vec::new()), "{inside}");
            }
        }
    }
    /// Every warp of the new maps has its way back: the cell it lands on warps to the map it came from. FireRed's two ways that do not:
    /// the doors of the Silph Co. lift (a dynamic warp, set by the way in) and the two holes of Seafoam B3F (they land on B2F's
    /// own cells, which lead up to B1F). The gates' two warps each into Saffron City are in, and Saffron's 15 warps and its Gym's
    /// 33 pads are all there.
    /// The link rooms (Union Room, Trade Center) are not in the game, and neither are the warps to them: no warp of any map leads to a map
    /// that is not there, and the two door cells upstairs in a Pokemon Center are blocked cells with no warp, as FireRed draws them.
    #[test]
    fn no_warp_leads_to_a_map_that_is_not_in_the_game() {
        let w = world();
        for m in &w.maps {
            assert!(m.warps.iter().all(|x| w.maps.iter().any(|t| t.id == x.map)), "{}", m.id);
        }
        let m = w.map("viridian_center_2f");
        for cell in [Cell(5, 1), Cell(9, 1)] {
            assert!(!m.warps.iter().any(|x| x.at == cell) && !m.terrain_walkable(cell), "{cell:?}");
        }
        assert!(w.map("viridian_center").warps.iter().any(|x| x.map == "viridian_center_2f"), "the stairs up go to the 2F");
    }
    #[test]
    fn every_warp_of_the_new_maps_has_its_way_back() {
        let w = world();
        for id in STRETCH_6_7_MAPS {
            for warp in &w.map(id).warps {
                if warp.map == "silph_co_elevator" || (id == "seafoam_islands_b3f" && warp.map == "seafoam_islands_b2f") {
                    continue;
                }
                let back = w.map(&warp.map).warps.iter().find(|x| x.at == warp.to);
                assert_eq!(back.map(|x| x.map.as_str()), Some(id), "{id} -> {} {:?}", warp.map, warp.to);
            }
        }
        let has_all = |id: &str, n: usize| (0..n).all(|i| w.map(id).warps.iter().any(|x| x.source_index == i));
        for (id, n) in [("saffron", 15), ("saffron_gym", 33), ("silph_co_3f", 10), ("seafoam_islands_b1f", 11), ("pokemon_mansion_1f", 10), ("cinnabar_island", 5)] {
            assert!(has_all(id, n), "{id}: FireRed's {n} warps");
        }
        for gate in ["route5_gate_south", "route6_gate_north", "route7_gate_east", "route8_gate_west"] {
            assert!(w.map(gate).warps.iter().filter(|x| x.map == "saffron").count() >= 2, "{gate} warps into Saffron City");
        }
        assert_eq!(w.map("silph_co_elevator").dynamic_warps, vec![Cell(2, 5)]);
        assert!(w.map("silph_co_1f").warps.iter().any(|x| x.map == "silph_co_2f"));
    }
    /// FireRed's `setmaplayoutindex`: the Seafoam Islands' B3F and B4F keep the layout their currents stopped leave beside the first,
    /// the same size, with fewer current tiles (behaviours 0x50 to 0x53). The Trainer Tower's eight floors keep the two layouts
    /// trainer_tower.c's sFloorLayouts gives each of them besides the first (SetCurrentMapLayout: doubles and knockout, the same size and
    /// tilesets); no other map has a second layout (Seven Island's house of the e-Reader trainer is left out: no e-Reader).
    #[test]
    fn the_seafoam_floors_and_the_trainer_tower_keep_their_second_layouts() {
        let w = world();
        let currents = |behaviors: &[u16]| behaviors.iter().filter(|&&b| (0x50..=0x53).contains(&b)).count();
        let mut tower = 0;
        for m in &w.maps {
            let switches = ["seafoam_islands_b3f", "seafoam_islands_b4f"].contains(&m.id.as_str());
            let floor = (1..=8).any(|n| m.id == format!("trainer_tower_{n}f"));
            let names: Vec<&str> = m.alt_layouts.iter().map(|a| a.name.as_str()).collect();
            let expected: &[&str] = if switches {
                &["current_stopped"]
            } else if floor {
                &["doubles", "knockout"]
            } else if m.id == "three_island_dunsparce_tunnel" {
                &["dug_out"] // the tunnel the DUNSPARCE dug out (maps batch 3)
            } else {
                &[]
            };
            assert_eq!(names, expected, "{}", m.id);
            tower += usize::from(floor) * (1 + m.alt_layouts.len());
            for alt in &m.alt_layouts {
                assert_eq!((alt.tiles.len(), alt.cells.len(), alt.behaviors.len(), alt.encounter_types.len()), (m.tiles.len(), m.cells.len(), m.behaviors.len(), m.encounter_types.len()), "{}", m.id);
                assert_ne!(alt.cells, m.cells, "{}", m.id);
                if switches {
                    assert!(currents(&alt.behaviors) < currents(&m.behaviors), "{}: the stopped layout has fewer currents", m.id);
                }
            }
        }
        assert_eq!(tower, 24, "the Tower's 8 floors with 3 layouts each");
    }
    /// Saffron City and Cinnabar Island are places a whiteout wakes in and FLY lands on (heal_locations.json: the Center's 7,4 and the
    /// city's own 24,39 and 14,12).
    #[test]
    fn saffron_and_cinnabar_are_heal_locations() {
        let w = world();
        for (center, town, at) in [("saffron_center", "saffron", Cell(24, 39)), ("cinnabar_center", "cinnabar_island", Cell(14, 12))] {
            let r = w.respawns.iter().find(|r| r.map.as_deref() == Some(center)).unwrap_or_else(|| panic!("no heal location in {center}"));
            assert_eq!((r.x, r.y, r.fly_map.as_deref(), Cell(r.fly_x, r.fly_y)), (7, 4, Some(town), at), "{center}");
        }
    }
    /// 0.19.0 (the first Sevii visit): the maps tools/import_world.py names for One, Two and Three Island with their buildings and
    /// harbours, Kindle Road, Treasure Beach, Cape Brink, Bond Bridge, the Berry Forest, Three Isle Port and every floor of Mt. Ember.
    /// The Centers' 2F is left out, as in every Center; Three Isle Port's Dunsparce Tunnel is the Rockets' story, a later visit.
    const SEVII_1_3_MAPS: [&str; 40] = [
        "one_island",
        "one_island_harbor",
        "one_island_house1",
        "one_island_house2",
        "kindle_road",
        "kindle_road_ember_spa",
        "one_island_center",
        "treasure_beach",
        "two_island",
        "two_island_harbor",
        "two_island_house",
        "two_island_game_corner",
        "two_island_center",
        "cape_brink",
        "cape_brink_house",
        "three_island",
        "three_island_harbor",
        "three_island_house1",
        "three_island_house2",
        "three_island_house3",
        "three_island_house4",
        "three_island_house5",
        "three_island_mart",
        "three_island_center",
        "berry_forest",
        "bond_bridge",
        "three_isle_port",
        "mt_ember_exterior",
        "mt_ember_ruby_path_1f",
        "mt_ember_ruby_path_b1f",
        "mt_ember_ruby_path_b1f_stairs",
        "mt_ember_ruby_path_b2f",
        "mt_ember_ruby_path_b2f_stairs",
        "mt_ember_ruby_path_b3f",
        "mt_ember_ruby_path_b4f",
        "mt_ember_ruby_path_b5f",
        "mt_ember_summit",
        "mt_ember_summit_path_1f",
        "mt_ember_summit_path_2f",
        "mt_ember_summit_path_3f",
    ];
    #[test]
    fn the_maps_of_the_first_sevii_visit_are_in_the_world() {
        let w = world();
        for id in SEVII_1_3_MAPS {
            assert!(w.maps.iter().any(|m| m.id == id), "{id} is not in the world");
        }
        for id in ["one_island_center_2f", "two_island_center_2f", "three_island_center_2f", "three_island_dunsparce_tunnel"] {
            assert!(w.maps.iter().any(|m| m.id == id), "{id} is not in the world (maps batch 3)");
        }
        // The harbours are the same room (LAYOUT_ISLAND_HARBOR), the houses the same layout, with their own people.
        assert_eq!(w.map("one_island_harbor").tiles, w.map("three_island_harbor").tiles);
        assert!(w.map("mt_ember_exterior").warps.iter().any(|x| x.map == "kindle_road") && w.map("kindle_road").warps.iter().any(|x| x.map == "mt_ember_exterior"));
    }
    /// The islands' roads are joined edge to edge as FireRed's headers join them (offsets from map.json), and the ways across are walked
    /// both ways: Kindle Road at One Island's east edge, Cape Brink north of Two Island, Three Isle Port south of Three Island and Bond
    /// Bridge to its west. Treasure Beach's edge is open sea at One Island's south edge: the edge is joined, nobody walks it.
    #[test]
    fn the_islands_and_their_roads_are_joined_edge_to_edge() {
        let w = world();
        let edges = [
            ("one_island", "down", "treasure_beach", 0),
            ("treasure_beach", "up", "one_island", 0),
            ("one_island", "right", "kindle_road", -120),
            ("kindle_road", "left", "one_island", 120),
            ("two_island", "up", "cape_brink", 24),
            ("cape_brink", "down", "two_island", -24),
            ("three_island", "down", "three_isle_port", 0),
            ("three_isle_port", "up", "three_island", 0),
            ("three_island", "left", "bond_bridge", 0),
            ("bond_bridge", "right", "three_island", 0),
        ];
        for (from, direction, to, offset) in edges {
            let c = w.map(from).connections.iter().find(|c| c.direction == direction).unwrap_or_else(|| panic!("{from} has no {direction} edge"));
            assert_eq!((c.map.as_str(), c.offset), (to, offset), "{from} {direction}");
        }
        for (from, at, direction, to, landing) in [
            ("one_island", Cell(23, 12), EAST, "kindle_road", Cell(0, 132)),
            ("two_island", Cell(36, 0), NORTH, "cape_brink", Cell(12, 39)),
            ("three_island", Cell(10, 39), SOUTH, "three_isle_port", Cell(10, 0)),
            ("three_island", Cell(0, 7), WEST, "bond_bridge", Cell(95, 7)),
        ] {
            let mut g = Game::new(&w, from);
            g.position = at;
            g.elevation = w.map(from).elevation(at);
            complete(&mut g, &w, direction, false);
            assert_eq!((g.map.as_str(), g.position), (to, landing), "{from} to {to}");
            complete(&mut g, &w, Cell(-direction.0, -direction.1), false);
            assert_eq!((g.map.as_str(), g.position), (from, at), "{to} back to {from}");
        }
    }
    /// Every warp of the first Sevii visit's maps has its way back (the cell it lands on warps to the map it came from), and the
    /// towns' doors are all there: One Island's four, Two Island's four and Three Island's seven, Mt. Ember's six outside.
    #[test]
    fn every_warp_of_the_sevii_maps_has_its_way_back() {
        let w = world();
        for id in SEVII_1_3_MAPS {
            for warp in &w.map(id).warps {
                let back = w.map(&warp.map).warps.iter().find(|x| x.at == warp.to);
                assert_eq!(back.map(|x| x.map.as_str()), Some(id), "{id} -> {} {:?}", warp.map, warp.to);
            }
        }
        let has_all = |id: &str, n: usize| (0..n).all(|i| w.map(id).warps.iter().any(|x| x.source_index == i));
        // Mt. Ember's outside has FireRed's six, Three Island's seven, Two and One Island's four, Three Isle Port's third (its two
        // tunnel warps are not in).
        for (id, n) in [("one_island", 4), ("two_island", 4), ("three_island", 7), ("mt_ember_exterior", 6), ("kindle_road", 3), ("mt_ember_ruby_path_b3f", 3)] {
            assert!(has_all(id, n), "{id}: FireRed's {n} warps");
        }
        assert!(w.map("three_isle_port").warps.iter().any(|x| x.map == "three_island_harbor" && x.source_index == 2));
        // The doorway's lane cells beside it warp too (doors.rs), and are not FireRed's own.
        // (Three Isle Port's two tunnel warps are in too, now that the Dunsparce Tunnel is: maps batch 3.)
        assert_eq!(w.map("three_isle_port").warps.iter().filter(|x| x.source_index != LANE).count(), 3);
        // No map of the visit has a second layout.
        assert!(SEVII_1_3_MAPS.iter().all(|id| w.map(id).alt_layouts.is_empty()));
    }
    /// One, Two and Three Island are places a whiteout wakes in and FLY lands on (heal_locations.json: One Island's Center 5,4, the others'
    /// 7,4, and the towns' own 14,6, 21,8 and 14,28).
    #[test]
    fn the_three_islands_are_heal_locations() {
        let w = world();
        for (center, town, wake, at) in [
            ("one_island_center", "one_island", Cell(5, 4), Cell(14, 6)),
            ("two_island_center", "two_island", Cell(7, 4), Cell(21, 8)),
            ("three_island_center", "three_island", Cell(7, 4), Cell(14, 28)),
        ] {
            let r = w.respawns.iter().find(|r| r.map.as_deref() == Some(center)).unwrap_or_else(|| panic!("no heal location in {center}"));
            assert_eq!((Cell(r.x, r.y), r.fly_map.as_deref(), Cell(r.fly_x, r.fly_y)), (wake, Some(town), at), "{center}");
        }
    }
    /// 0.21.0 (stretch 8): the maps tools/import_world.py names for Route 23, Victory Road, the Indigo Plateau with its Center, the
    /// Elite Four's rooms, the Champion's room and the Hall of Fame. Route 22, its gate and the Viridian Gym were in already; Route 23's
    /// house nothing links to is left out, as every unused house and every Center's Cable Club floor is.
    const STRETCH_8_MAPS: [&str; 13] = [
        "route23",
        "victory_road_1f",
        "victory_road_2f",
        "victory_road_3f",
        "indigo_plateau",
        "indigo_center",
        "indigo_center_2f",
        "league_lorelei",
        "league_bruno",
        "league_agatha",
        "league_lance",
        "league_champion",
        "hall_of_fame",
    ];
    #[test]
    fn the_maps_of_stretch_8_are_in_the_world() {
        let w = world();
        for id in STRETCH_8_MAPS {
            assert!(w.maps.iter().any(|m| m.id == id), "{id} is not in the world");
        }
        assert!(!w.maps.iter().any(|m| m.id == "route23_unused_house"), "Route 23's unused house is left out");
        assert!(w.maps.iter().any(|m| m.id == "viridian_gym"), "the Viridian Gym was in already");
    }
    /// The road to the League is joined edge to edge as FireRed's headers join it: Route 22's north edge is Route 23, whose north edge
    /// is the Indigo Plateau (the offsets are all 0).
    #[test]
    fn route_22_goes_on_to_route_23_and_the_indigo_plateau() {
        let w = world();
        for (from, direction, to) in [("route22", "up", "route23"), ("route23", "down", "route22"), ("route23", "up", "indigo_plateau"), ("indigo_plateau", "down", "route23")] {
            let c = w.map(from).connections.iter().find(|c| c.direction == direction).unwrap_or_else(|| panic!("{from} has no {direction} edge"));
            assert_eq!((c.map.as_str(), c.offset), (to, 0), "{from} {direction}");
        }
        assert_eq!(w.destination("route22", Cell(8, -1)).unwrap().0, "route23");
        assert_eq!(w.destination("route23", Cell(8, 160)).unwrap().0, "route22");
        assert_eq!(w.destination("route23", Cell(8, -1)).unwrap().0, "indigo_plateau");
        assert_eq!(w.destination("indigo_plateau", Cell(8, 20)).unwrap().0, "route23");
    }
    /// Every warp of the new maps has its way back: the cell it lands on warps to the map it came from (FireRed's own warps here are all
    /// paired), and the warps of Route 23 (4), Victory Road's floors (2, 9 and 5) and the Center (3) are all there.
    #[test]
    fn every_warp_of_stretch_8_has_its_way_back() {
        let w = world();
        for id in STRETCH_8_MAPS {
            for warp in &w.map(id).warps {
                let back = w.map(&warp.map).warps.iter().find(|x| x.at == warp.to);
                assert_eq!(back.map(|x| x.map.as_str()), Some(id), "{id} -> {} {:?}", warp.map, warp.to);
            }
        }
        let has_all = |id: &str, n: usize| (0..n).all(|i| w.map(id).warps.iter().any(|x| x.source_index == i));
        for (id, n) in [("route23", 4), ("victory_road_1f", 2), ("victory_road_2f", 9), ("victory_road_3f", 5), ("indigo_center", 3)] {
            assert!(has_all(id, n), "{id}: FireRed's {n} warps");
        }
        // The League's rooms are one corridor: the Center's door at the top, then the four, the Champion and the Hall of Fame.
        let mut at = "indigo_center".to_string();
        for next in ["league_lorelei", "league_bruno", "league_agatha", "league_lance", "league_champion", "hall_of_fame"] {
            assert!(w.map(&at).warps.iter().any(|x| x.map == next), "{at} leads to {next}");
            at = next.to_string();
        }
    }
    /// The Indigo Plateau is a place a whiteout wakes in and FLY lands on (heal_locations.json: the Center's 13,12 and the plateau's 11,7).
    #[test]
    fn the_indigo_plateau_is_a_heal_location() {
        let w = world();
        let r = w.respawns.iter().find(|r| r.map.as_deref() == Some("indigo_center")).expect("no heal location in indigo_center");
        assert_eq!((r.x, r.y, r.fly_map.as_deref(), Cell(r.fly_x, r.fly_y)), (13, 12, Some("indigo_plateau"), Cell(11, 7)));
        assert!(w.map("indigo_center").walkable(Cell(13, 12)));
    }
    /// 0.23.0 (the Sevii Islands, islands 4 to 7): the maps tools/import_world.py names for Four, Five, Six and Seven Island with their
    /// buildings and harbours, the Icefall Cave, Five Isle Meadow, the Rocket Warehouse, Memorial Pillar, the Water Labyrinth, Resort
    /// Gorgeous, the Lost Cave, the Dotted Hole, Ruin Valley, Pattern Bush, Green Path, Outcast Island, Water Path, the Altering Cave,
    /// Tanoby Ruins and its chambers, Sevault Canyon, the Canyon Entrance and the Trainer Tower with its lobby and floors. The Centers' 2F
    /// is left out, as in every Center; Seven Island's unused house has no warp and nothing leads to it.
    const SEVII_4_7_MAPS: [&str; 87] = [
        "four_island",
        "four_island_harbor",
        "four_island_house1",
        "four_island_house2",
        "four_island_lorelei_house",
        "four_island_mart",
        "four_island_center",
        "four_island_day_care",
        "icefall_cave_entrance",
        "icefall_cave_1f",
        "icefall_cave_b1f",
        "icefall_cave_back",
        "five_island",
        "five_island_harbor",
        "five_island_house1",
        "five_island_house2",
        "five_island_center",
        "five_isle_meadow",
        "memorial_pillar",
        "water_labyrinth",
        "resort_gorgeous",
        "resort_gorgeous_house",
        "rocket_warehouse",
        "lost_cave_entrance",
        "lost_cave_room1",
        "lost_cave_room2",
        "lost_cave_room3",
        "lost_cave_room4",
        "lost_cave_room5",
        "lost_cave_room6",
        "lost_cave_room7",
        "lost_cave_room8",
        "lost_cave_room9",
        "lost_cave_room10",
        "lost_cave_room11",
        "lost_cave_room12",
        "lost_cave_room13",
        "lost_cave_room14",
        "six_island",
        "six_island_harbor",
        "six_island_house",
        "six_island_mart",
        "six_island_center",
        "dotted_hole_1f",
        "dotted_hole_b1f",
        "dotted_hole_b2f",
        "dotted_hole_b3f",
        "dotted_hole_b4f",
        "dotted_hole_sapphire_room",
        "ruin_valley",
        "pattern_bush",
        "green_path",
        "outcast_island",
        "water_path",
        "water_path_house1",
        "water_path_house2",
        "altering_cave",
        "seven_island",
        "seven_island_harbor",
        "seven_island_house_room1",
        "seven_island_house_room2",
        "seven_island_mart",
        "seven_island_center",
        "sevault_canyon_entrance",
        "sevault_canyon",
        "sevault_canyon_house",
        "tanoby_key",
        "tanoby_ruins",
        "tanoby_ruins_monean_chamber",
        "tanoby_ruins_liptoo_chamber",
        "tanoby_ruins_weepth_chamber",
        "tanoby_ruins_dilford_chamber",
        "tanoby_ruins_scufib_chamber",
        "tanoby_ruins_rixy_chamber",
        "tanoby_ruins_viapois_chamber",
        "seven_island_trainer_tower",
        "trainer_tower_lobby",
        "trainer_tower_1f",
        "trainer_tower_2f",
        "trainer_tower_3f",
        "trainer_tower_4f",
        "trainer_tower_5f",
        "trainer_tower_6f",
        "trainer_tower_7f",
        "trainer_tower_8f",
        "trainer_tower_elevator",
        "trainer_tower_roof",
    ];
    #[test]
    fn the_maps_of_the_sevii_islands_four_to_seven_are_in_the_world() {
        let w = world();
        for id in SEVII_4_7_MAPS {
            assert!(w.maps.iter().any(|m| m.id == id), "{id} is not in the world");
        }
        for id in ["four_island_center_2f", "five_island_center_2f", "six_island_center_2f", "seven_island_center_2f"] {
            assert!(w.maps.iter().any(|m| m.id == id), "{id} is not in the world (maps batch 3)");
        }
        assert!(!w.maps.iter().any(|m| m.source == "SevenIsland_UnusedHouse"), "the unused house is left out");
        // The harbours are the same room (LAYOUT_ISLAND_HARBOR); the Trainer Tower's lobby leads to its first floor, its outside and its lift.
        assert_eq!(w.map("four_island_harbor").tiles, w.map("seven_island_harbor").tiles);
        // FireRed's own warps (a built room's stairs add `LANE` warps across their width, BL-3256: the lobby is built since rooms-sevii-by-rule).
        let lobby: Vec<&str> = w.map("trainer_tower_lobby").warps.iter().filter(|x| x.source_index != LANE).map(|x| x.map.as_str()).collect();
        assert_eq!(lobby, ["trainer_tower_1f", "seven_island_trainer_tower", "trainer_tower_elevator"]);
        assert_eq!(w.map("trainer_tower_elevator").dynamic_warps, vec![Cell(2, 5)]);
    }
    /// The islands' roads are joined edge to edge as FireRed's headers join them (offsets from map.json): Five Island, its Meadow, Memorial
    /// Pillar, the Water Labyrinth and Resort Gorgeous; Six Island, Green Path, Outcast Island, Ruin Valley and Water Path (whose west
    /// edge joins three maps); Seven Island, the Trainer Tower's outside, the Canyon Entrance, Sevault Canyon and Tanoby Ruins.
    #[test]
    fn the_sevii_roads_are_joined_edge_to_edge() {
        let w = world();
        let edges = [
            ("five_island", "up", "water_labyrinth", -48),
            ("water_labyrinth", "down", "five_island", 48),
            ("five_island", "right", "five_isle_meadow", 0),
            ("five_isle_meadow", "left", "five_island", 0),
            ("five_isle_meadow", "right", "memorial_pillar", 20),
            ("memorial_pillar", "left", "five_isle_meadow", -20),
            ("water_labyrinth", "up", "resort_gorgeous", 48),
            ("resort_gorgeous", "down", "water_labyrinth", -48),
            ("six_island", "right", "water_path", -40),
            ("ruin_valley", "right", "water_path", -80),
            ("green_path", "right", "water_path", 0),
            ("water_path", "left", "green_path", 0),
            ("water_path", "left", "six_island", 40),
            ("water_path", "left", "ruin_valley", 80),
            ("green_path", "up", "outcast_island", 0),
            ("outcast_island", "down", "green_path", 0),
            ("seven_island", "up", "seven_island_trainer_tower", -48),
            ("seven_island_trainer_tower", "down", "seven_island", 48),
            ("seven_island", "down", "sevault_canyon_entrance", 0),
            ("sevault_canyon_entrance", "up", "seven_island", 0),
            ("sevault_canyon_entrance", "right", "sevault_canyon", 20),
            ("sevault_canyon", "left", "sevault_canyon_entrance", -20),
            ("sevault_canyon", "down", "tanoby_ruins", -48),
            ("tanoby_ruins", "up", "sevault_canyon", 48),
        ];
        for (from, direction, to, offset) in edges {
            let c = w.map(from).connections.iter().find(|c| c.direction == direction && c.map == to).unwrap_or_else(|| panic!("{from} has no {direction} edge to {to}"));
            assert_eq!(c.offset, offset, "{from} {direction} to {to}");
        }
        // Four Island has no road: its ways in and out are its doors, the Icefall Cave's and the harbour's.
        assert!(w.map("four_island").connections.is_empty());
    }
    /// 0.24.0 (Navel Rock and Birth Island): the maps tools/import_world.py names for Navel Rock's outside, harbour, first floor, basement,
    /// fork, summit and base, the four floors of the summit path and the eleven of the base path, and Birth Island's outside and harbour.
    const NAVEL_ROCK_AND_BIRTH_ISLAND_MAPS: [&str; 24] = [
        "navel_rock_exterior",
        "navel_rock_harbor",
        "navel_rock_1f",
        "navel_rock_b1f",
        "navel_rock_fork",
        "navel_rock_summit",
        "navel_rock_base",
        "navel_rock_summit_path_2f",
        "navel_rock_summit_path_3f",
        "navel_rock_summit_path_4f",
        "navel_rock_summit_path_5f",
        "navel_rock_base_path_b1f",
        "navel_rock_base_path_b2f",
        "navel_rock_base_path_b3f",
        "navel_rock_base_path_b4f",
        "navel_rock_base_path_b5f",
        "navel_rock_base_path_b6f",
        "navel_rock_base_path_b7f",
        "navel_rock_base_path_b8f",
        "navel_rock_base_path_b9f",
        "navel_rock_base_path_b10f",
        "navel_rock_base_path_b11f",
        "birth_island_exterior",
        "birth_island_harbor",
    ];
    #[test]
    fn navel_rock_and_birth_island_are_in_the_world_with_their_ways_back() {
        let w = world();
        for id in NAVEL_ROCK_AND_BIRTH_ISLAND_MAPS {
            let m = w.maps.iter().find(|m| m.id == id).unwrap_or_else(|| panic!("{id} is not in the world"));
            assert!(!m.warps.is_empty(), "{id} has a way out");
            for warp in &m.warps {
                let back = w.map(&warp.map).warps.iter().find(|x| x.at == warp.to);
                assert_eq!(back.map(|x| x.map.as_str()), Some(id), "{id} -> {} {:?}", warp.map, warp.to);
            }
        }
        // The rock is a stack: the summit path climbs 2F to 5F and the base path falls B1F to B11F, the base path's last floor ends at the base.
        let exits = |id: &str| w.map(id).warps.iter().map(|x| x.map.clone()).collect::<Vec<_>>();
        assert!(exits("navel_rock_summit_path_2f").contains(&"navel_rock_summit_path_3f".to_string()) || exits("navel_rock_summit_path_3f").contains(&"navel_rock_summit_path_2f".to_string()));
        assert!(exits("navel_rock_base_path_b11f").contains(&"navel_rock_base".to_string()));
        assert!(exits("navel_rock_fork").contains(&"navel_rock_summit_path_2f".to_string()) || exits("navel_rock_fork").contains(&"navel_rock_base_path_b1f".to_string()));
    }
    /// Every warp of the Sevii maps of islands 4 to 7 has its way back (the cell it lands on warps to the map it came from), except the
    /// Lost Cave's maze, the holes of the Dotted Hole's B2F to B4F (they land on its 1F's ladder) and the Trainer Tower's lift (a dynamic
    /// warp, set by the way in); the towns' doors, Tanoby Ruins' seven chambers and Pattern Bush's six ways are all there.
    #[test]
    fn every_warp_of_the_sevii_four_to_seven_maps_has_its_way_back() {
        let w = world();
        for id in SEVII_4_7_MAPS {
            if id.starts_with("lost_cave_") {
                continue;
            }
            for warp in &w.map(id).warps {
                if warp.map == "trainer_tower_elevator" || (id.starts_with("dotted_hole_b") && warp.map == "dotted_hole_1f" && id != "dotted_hole_b1f") {
                    continue;
                }
                let back = w.map(&warp.map).warps.iter().find(|x| x.at == warp.to);
                assert_eq!(back.map(|x| x.map.as_str()), Some(id), "{id} -> {} {:?}", warp.map, warp.to);
            }
        }
        let has_all = |id: &str, n: usize| (0..n).all(|i| w.map(id).warps.iter().any(|x| x.source_index == i));
        for (id, n) in [("four_island", 8), ("five_island", 4), ("six_island", 4), ("seven_island", 4), ("tanoby_ruins", 7), ("pattern_bush", 6), ("green_path", 4), ("trainer_tower_lobby", 3)] {
            assert!(has_all(id, n), "{id}: FireRed's {n} warps");
        }
    }
    /// Four, Five, Six and Seven Island are places a whiteout wakes in and FLY lands on (heal_locations.json: the Centers' 7,4 and the towns'
    /// own 18,21, 18,7, 11,12 and 12,4).
    #[test]
    fn the_four_outer_islands_are_heal_locations() {
        let w = world();
        for (center, town, at) in [
            ("four_island_center", "four_island", Cell(18, 21)),
            ("five_island_center", "five_island", Cell(18, 7)),
            ("six_island_center", "six_island", Cell(11, 12)),
            ("seven_island_center", "seven_island", Cell(12, 4)),
        ] {
            let r = w.respawns.iter().find(|r| r.map.as_deref() == Some(center)).unwrap_or_else(|| panic!("no heal location in {center}"));
            assert_eq!((r.x, r.y, r.fly_map.as_deref(), Cell(r.fly_x, r.fly_y)), (7, 4, Some(town), at), "{center}");
        }
    }
    fn open_world() -> World {
        let mut w = world();
        for m in &mut w.maps {
            m.cells.fill(0x3000);
            m.behaviors.fill(0);
            m.npcs.clear();
            m.warps.clear();
            // The open fixture's own start: the cell the movement tests were written around.
            m.spawn = Cell(10, 10);
        }
        w
    }
    /// BUG-24511ded: whatever the way (cave mouth, ladder, mat, stairs, escalator), a key held through a warp takes no step while the screen
    /// is dark for the new place, and the key back the way he came does not carry him there unseen.
    #[test]
    fn a_direction_held_through_any_warp_takes_no_step_until_the_picture_comes_back() {
        for (kind, way_in, behavior, back_behavior, way_back) in [
            ("cave mouth", NORTH, 0x60, 0x60, SOUTH),
            ("ladder", NORTH, 0x61, 0x61, SOUTH),
            ("mat", SOUTH, 0x65, 0x64, NORTH),
            ("stairs", EAST, 0x6C, 0x6D, WEST),
            ("escalator", NORTH, 0x6A, 0x6B, SOUTH),
        ] {
            let mut w = open_world();
            let start = Cell(10, 10);
            let there = start.offset(way_in);
            for (map, at, b, to_map, to) in [("pallet", there, behavior, "route1", start), ("route1", start, back_behavior, "pallet", there)] {
                let m = w.maps.iter_mut().find(|m| m.id == map).unwrap();
                let i = m.index(at);
                m.behaviors[i] = b;
                m.warps.push(Warp { at, map: to_map.to_string(), to, source_index: 0, to_indoor: None });
            }
            let mut g = Game::new(&w, "pallet");
            g.position = start;
            g.facing = way_in;
            let mut ticks = 0;
            while g.map == "pallet" && ticks < 100 {
                g.tick(&w, Input { direction: Some(way_in), run: false, interact: false });
                ticks += 1;
            }
            assert_eq!(g.map, "route1", "{kind}: the walk ends through the warp");
            let arrived = g.position;
            // the front end's word from the warp's own frame (fade.rs tell_the_game)
            g.screen_held = true;
            for _ in 0..40 {
                g.tick(&w, Input { direction: Some(way_back), run: false, interact: false });
            }
            assert_eq!((g.map.as_str(), g.position, g.motion.is_none()), ("route1", arrived, true), "{kind}: nobody moves in the dark");
            g.screen_held = false;
            g.tick(&w, Input { direction: Some(way_back), run: false, interact: false });
            assert!(g.motion.is_some() || g.turn_ticks > 0 || g.map != "route1", "{kind}: his key is taken on the first frame of the light");
        }
    }
    #[test]
    fn diagonal_speed_and_original_mode() {
        let w = open_world();
        for d in [Cell(1, 1), Cell(1, -1), Cell(-1, 1), Cell(-1, -1)] {
            for (run, duration) in [(false, 23), (true, 11)] {
                let mut g = Game::new(&w, "pallet");
                g.allow_diagonal = true;
                g.facing = d;
                g.tick(
                    &w,
                    Input {
                        direction: Some(d),
                        run,
                        interact: false,
                    },
                );
                assert_eq!(g.motion.as_ref().unwrap().duration, duration);
                let origin = g.position;
                while g.busy() {
                    g.tick(&w, Input::default());
                }
                assert_eq!(g.position, origin.offset(d));
            }
        }
        let mut g = Game::new(&w, "pallet");
        complete(&mut g, &w, Cell(1, -1), false);
        assert_eq!(g.position, Cell(10, 10));
    }
    #[test]
    fn diagonal_cannot_cut_corners_or_bypass_elevation() {
        for q in [Cell(11, 10), Cell(10, 9), Cell(11, 9)] {
            let mut w = open_world();
            let m = &mut w.maps[0];
            let i = m.index(q);
            m.cells[i] |= 0x400;
            let mut g = Game::new(&w, "pallet");
            g.allow_diagonal = true;
            complete(&mut g, &w, Cell(1, -1), false);
            assert_eq!(g.position, Cell(10, 10));
        }
        let mut w = open_world();
        let m = &mut w.maps[0];
        let i = m.index(Cell(11, 9));
        m.cells[i] = 0x4000;
        assert_eq!(
            collision(&w, "pallet", Cell(10, 10), 3, Cell(1, -1)),
            Collision::Elevation
        );
    }
    #[test]
    fn diagonal_npc_interaction_and_dialogue_lock() {
        let mut w = open_world();
        let mut npc = world().map("pallet").npcs[0].clone();
        npc.at = Cell(11, 9);
        npc.elevation = 3;
        w.maps[0].npcs.push(npc);
        assert_eq!(
            collision(&w, "pallet", Cell(10, 10), 3, Cell(1, -1)),
            Collision::Npc
        );
        let mut g = Game::new(&w, "pallet");
        g.allow_diagonal = true;
        g.facing = Cell(1, -1);
        g.interact(&w);
        assert!(g.dialogue.is_some());
        g.tick(
            &w,
            Input {
                direction: Some(Cell(-1, 1)),
                ..Default::default()
            },
        );
        assert!(!g.busy());
        g.cancel_dialogue();
        let i = w.maps[0].index(Cell(11, 10));
        w.maps[0].cells[i] |= 0x400;
        g.interact(&w);
        assert!(g.dialogue.is_none());
        // A side NPC also stops diagonal passage.
        w.maps[0].cells[i] = 0x3000;
        w.maps[0].npcs[0].at = Cell(11, 10);
        assert_eq!(
            collision(&w, "pallet", Cell(10, 10), 3, Cell(1, -1)),
            Collision::Npc
        );
    }
    #[test]
    fn diagonal_preserves_cardinal_events_and_map_connections() {
        let mut w = open_world();
        let i = w.maps[0].index(Cell(10, 11));
        w.maps[0].behaviors[i] = 0x3b;
        assert_eq!(
            collision(&w, "pallet", Cell(10, 10), 3, Cell(1, 1)),
            Collision::Impassable
        );
        w.maps[0].behaviors[i] = 0;
        // A warp on a warp tile (a ladder): D-1106, a warp event on plain floor does not fire and is floor to a diagonal step.
        let ladder = w.maps[0].index(Cell(11, 11));
        w.maps[0].behaviors[ladder] = 0x61;
        w.maps[0].warps.push(Warp {
            at: Cell(11, 11),
            map: "home".into(),
            to: Cell(4, 7),
            source_index: 0,
            to_indoor: Some(true),
        });
        let mut g = Game::new(&w, "pallet");
        g.allow_diagonal = true;
        complete(&mut g, &w, Cell(1, 1), false);
        assert_eq!(g.map, "pallet");
        assert_eq!(g.position, Cell(10, 10));
        complete(&mut g, &w, EAST, false);
        complete(&mut g, &w, SOUTH, false);
        assert_eq!(g.map, "home");
        let w = open_world();
        let mut g = Game::new(&w, "pallet");
        g.allow_diagonal = true;
        g.position = Cell(12, 0);
        complete(&mut g, &w, Cell(1, -1), false);
        assert_eq!((g.map.as_str(), g.position), ("route1", Cell(13, 39)));
    }
    #[test]
    fn camera_intent_supports_diagonals_and_cancels_opposites() {
        assert_eq!(camera_direction(1, -1, 0., true), Some(Cell(1, -1)));
        assert_eq!(
            camera_direction(0, -1, std::f32::consts::FRAC_PI_2, true),
            Some(WEST)
        );
        assert_eq!(
            camera_direction(0, -1, std::f32::consts::FRAC_PI_4, true),
            Some(Cell(-1, -1))
        );
        assert_eq!(camera_direction(0, 0, 1., true), None);
        let d = camera_direction(1, -1, 0., false).unwrap();
        assert!([NORTH, SOUTH, EAST, WEST].contains(&d));
    }

    /// BUG-1ce5b11d: ice carries the player on (FireRed's ForcedMovement_Slip, field_player_avatar.c 330: MB_ICE, the Icefall Cave). One key press that steps onto an ice
    /// cell from a plain one slides him over every ice cell in that direction until the cell ahead is a wall or a person, or the floor after the ice is plain: the
    /// keys held meanwhile change nothing. On plain floor a step is one cell.
    #[test]
    fn ice_carries_the_player_on_until_a_wall_or_plain_floor() {
        let world = world();
        let mut slid = 0;
        // The ice of the game is on two maps. FireRed jumps a ledge ahead of a forced step (DoForcedMovement: COLLISION_LEDGE_JUMP) and keeps the slide; no ice cell has a
        // ledge (MB_JUMP_*) beside it on any map and neither map holds a ledge at all, so the case cannot occur and is not built. The bicycle is not asked about by
        // ForcedMovement_Slip (bike.c has no ice): the slide is the same on it, and is run below with the bicycle (B1F allows cycling, the Hall of Fame does not).
        let ice_maps: Vec<&str> = world.maps.iter().filter(|m| m.behaviors.iter().any(|b| is_slippery(*b))).map(|m| m.id.as_str()).collect();
        assert_eq!(ice_maps, ["hall_of_fame", "icefall_cave_b1f"], "the maps with a slippery floor");
        for id in &ice_maps {
            let m = world.map(id);
            assert!(!m.behaviors.iter().any(|b| (0x38..=0x3b).contains(b)), "{id} holds no ledge, so no ledge stands ahead of a slide");
        }
        assert!(world.map("icefall_cave_b1f").allow_cycling && !world.map("hall_of_fame").allow_cycling);
        for bike in [false, true] {
        for id in ["icefall_cave_b1f"] {
            let m = world.map(id);
            let (w, h) = (m.width() as i32, m.height() as i32);
            for y in 0..h {
                for x in 0..w {
                    let from = Cell(x, y);
                    if m.behavior(from) == MB_ICE || !m.terrain_walkable(from) {
                        continue;
                    }
                    for d in [NORTH, SOUTH, EAST, WEST] {
                        let first = from.offset(d);
                        if !m.in_bounds(first) || m.behavior(first) != MB_ICE {
                            continue;
                        }
                        let mut g = Game::new(&world, id);
                        g.position = from;
                        g.facing = d;
                        g.mount = bike.then(riding::Mount::bicycle);
                        g.update_elevation(&world);
                        if collision(&world, id, from, g.collision_elevation(&world), d) != Collision::None {
                            continue;
                        }
                        // The slide the rule gives: one step onto the ice, then on while the cell is ice and the way ahead is open.
                        let mut want = first;
                        while is_slippery(m.behavior(want)) {
                            let e = world.map(id).elevation(want);
                            if collision(&world, id, want, e, d) != Collision::None {
                                break;
                            }
                            want = want.offset(d);
                        }
                        g.tick(&world, Input { direction: Some(d), run: false, interact: false });
                        let mut ticks = 0;
                        // The key stays held: it must change nothing while the ice carries him.
                        while g.motion.is_some() || g.slip {
                            g.tick(&world, Input { direction: Some(d), run: false, interact: false });
                            ticks += 1;
                            assert!(ticks < 4000, "the ice never lets him go on {id} from {from:?} {d:?}");
                            if g.motion.is_none() && !g.slip {
                                break;
                            }
                        }
                        assert_eq!(g.position, want, "{id}: from {from:?} {d:?} the ice carries him to {want:?}");
                        slid += 1;
                    }
                }
            }
        }
        }
        assert!(slid > 0, "the Icefall Cave's ice was slid on");
    }

    /// R-5: the Rocket Hideout's spinner floor from the data. RED comes down B1F's stairs and, pressing only the four keys through
    /// the game's own step (Game::tick: the spin, the slide over plain floor, the stopping tiles, the walls), finds the way down
    /// on B2F and then on B3F. The tile counts are the data's (B2F 42 arrows and 12 stops, B3F 16 and 6).
    #[test]
    fn the_hideouts_spinners_are_solved_from_the_data() {
        let world = world();
        let count = |id: &str| {
            let m = world.map(id);
            let arrows = m.behaviors.iter().filter(|b| (0x54..=0x57).contains(*b)).count();
            (arrows, m.behaviors.iter().filter(|b| **b == MB_STOP_SPINNING).count())
        };
        assert_eq!((count("rocket_hideout_b2f"), count("rocket_hideout_b3f")), ((42, 12), (16, 6)));
        // One key press, settled: the step, and every step the spinner floor adds, until he is his own again.
        fn press(world: &World, game: &Game, d: Cell) -> Option<Game> {
            let mut g = game.clone();
            g.facing = d;
            g.continuous = true;
            g.tick(world, Input { direction: Some(d), run: false, interact: false });
            let mut ticks = 0;
            while g.motion.is_some() || g.spin.is_some() {
                g.tick(world, Input::default());
                ticks += 1;
                assert!(ticks < 4000, "the spinner floor never lets him go from {:?} {:?}", game.map, game.position);
            }
            (g.map != game.map || g.position != game.position).then_some(g)
        }
        // The shortest run of key presses from `start` to a way onto `goal`; the other ways on are not taken.
        fn solve(world: &World, start: &Game, goal: &str) -> (Game, Vec<Cell>) {
            let mut seen: HashMap<(String, Cell), ()> = HashMap::new();
            seen.insert((start.map.clone(), start.position), ());
            let mut queue = std::collections::VecDeque::from([(start.clone(), Vec::<Cell>::new())]);
            while let Some((game, path)) = queue.pop_front() {
                for d in [NORTH, SOUTH, EAST, WEST] {
                    let Some(next) = press(world, &game, d) else { continue };
                    let mut path = path.clone();
                    path.push(d);
                    if next.map == goal {
                        return (next, path);
                    }
                    if next.map == game.map && seen.insert((next.map.clone(), next.position), ()).is_none() {
                        queue.push_back((next, path));
                    }
                }
            }
            panic!("no way from {} {:?} to {goal} in {} places", start.map, start.position, seen.len());
        }
        let mut game = Game::new(&world, "rocket_hideout_b1f");
        let b1f = world.map("rocket_hideout_b1f");
        let stairs = b1f.warps.iter().find(|w| w.map == "rocket_hideout_b2f").unwrap();
        game.position = stairs.at;
        game.facing = b1f.warp_way(stairs).unwrap_or(game.facing);
        game.arrive(&world);
        assert_eq!(game.map, "rocket_hideout_b2f");
        // B2F's way down to B3F stands a few cells from where B1F's stairs come out (FireRed's own layout: the arrows guard the
        // rooms to the west and south, not this stairway), so this solve needs no slide; the named slides below are the proof of the floor.
        let (b3f, path) = solve(&world, &game, "rocket_hideout_b3f");
        eprintln!("B2F: {} presses", path.len());
        let (b4f, path) = solve(&world, &b3f, "rocket_hideout_b4f");
        eprintln!("B3F: {} presses", path.len());
        assert_eq!(b4f.map, "rocket_hideout_b4f");

        // Named slides, worked out from the data and FireRed's rule (field_player_avatar.c): the key pressed on `from` steps on the
        // arrow, which carries him the way it points, over plain floor, on to the next arrow (`second`, if there is one), until a
        // stopping tile (0x58) holds him. (map, from cell, key, first arrow and its behaviour, second arrow, the stopping cell.)
        let cases: [(&str, Cell, Cell, (Cell, u16), Option<(Cell, u16)>, Cell); 5] = [
            // One west arrow: east onto it, back west over (2, 4), held at the stop (1, 4).
            ("rocket_hideout_b2f", Cell(2, 4), EAST, (Cell(3, 4), 0x55), None, Cell(1, 4)),
            // The chain of two (both west arrows): from (6, 4) east onto (7, 4), west over plain floor, on over (3, 4), held at (1, 4).
            ("rocket_hideout_b2f", Cell(6, 4), EAST, (Cell(7, 4), 0x55), Some((Cell(3, 4), 0x55)), Cell(1, 4)),
            // The chain that turns: south onto (12, 5) (a south arrow), and (12, 7) (an east arrow) turns him to the stop (13, 7).
            ("rocket_hideout_b2f", Cell(12, 4), SOUTH, (Cell(12, 5), 0x57), Some((Cell(12, 7), 0x54)), Cell(13, 7)),
            // B3F: south onto (6, 9), an east arrow, over (7, 9), held at (8, 9).
            ("rocket_hideout_b3f", Cell(6, 8), SOUTH, (Cell(6, 9), 0x54), None, Cell(8, 9)),
            // B3F's chain: south onto (4, 15) (east), over (5, 15), north at (6, 15) (a north arrow), east again at (6, 13), held at (10, 13).
            ("rocket_hideout_b3f", Cell(4, 14), SOUTH, (Cell(4, 15), 0x54), Some((Cell(6, 15), 0x56)), Cell(10, 13)),
        ];
        for (map, from, key, (arrow, behavior), second, stop) in cases {
            let m = world.map(map);
            assert_eq!(m.behavior(arrow), behavior, "{map} {arrow:?}");
            if let Some((cell, b)) = second {
                assert_eq!(m.behavior(cell), b, "{map} {cell:?}");
            }
            assert_eq!(m.behavior(stop), MB_STOP_SPINNING, "{map} {stop:?}");
            assert_eq!(from.offset(key), arrow, "{map}: the key from {from:?} steps on the arrow");
            let mut g = Game::new(&world, map);
            g.position = from;
            g.elevation = m.elevation(from);
            let g = press(&world, &g, key).unwrap_or_else(|| panic!("{map} {from:?} {key:?} did not move"));
            assert_eq!((g.map.as_str(), g.position), (map, stop), "{map}: {key:?} from {from:?}");
            assert!(!g.spinning());
        }
    }

    /// The setmetatile lines of one Cinnabar Gym door script as the decomp's text gives them (x, y, the metatile's number from metatile_labels.h, whether
    /// it blocks), read from the source, not from the game's own script data.
    fn decomp_cinnabar_door(n: usize) -> Vec<(i32, i32, u16, bool)> {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/reference/pokefirered");
        let scripts = std::fs::read_to_string(format!("{root}/data/maps/CinnabarIsland_Gym/scripts.inc")).expect("the gym's scripts.inc");
        let labels = std::fs::read_to_string(format!("{root}/include/constants/metatile_labels.h")).expect("metatile_labels.h");
        let start = scripts.find(&format!("CinnabarIsland_Gym_EventScript_OpenDoor{n}::")).unwrap_or_else(|| panic!("OpenDoor{n}"));
        let body = &scripts[start..];
        let body = &body[..body.find("	return").expect("the door script returns")];
        let metatile = |name: &str| {
            let line = labels.lines().find(|l| l.split_whitespace().nth(1) == Some(name)).unwrap_or_else(|| panic!("{name} in metatile_labels.h"));
            u16::from_str_radix(line.split_whitespace().nth(2).unwrap().trim_start_matches("0x"), 16).unwrap()
        };
        body.lines()
            .filter_map(|l| l.trim().strip_prefix("setmetatile"))
            .map(|l| {
                let a: Vec<&str> = l.split(',').map(str::trim).collect();
                (a[0].parse().unwrap(), a[1].parse().unwrap(), metatile(a[2]), a[3] == "1")
            })
            .collect()
    }

    /// Cinnabar Gym's quiz gates (CinnabarIsland_Gym scripts.inc): each OpenDoorN script of FireRed, run as the field runs it, sets the cells of
    /// its gate with `setmetatile`; applied to the gym's own map each cell it names shows the script's metatile (impassable 0 except the one barrier
    /// cell the script itself marks impassable), and some cell each script opens is blocked as the map loads. A script that does not reach its end fails the test.
    #[test]
    fn the_cinnabar_gym_quiz_scripts_open_their_gates_in_the_map() {
        use crate::field::{Data as FieldData, Host, Step, Vm};
        let mut world = world();
        let (field, core) = (FieldData::source(), crate::core::Data::source());
        let mut state = crate::core::State::new(&core, 1, 2);
        let map = world.maps.iter_mut().find(|m| m.source == "CinnabarIsland_Gym").expect("the Cinnabar Gym");
        for door in 1..=6 {
            let label = format!("CinnabarIsland_Gym_EventScript_OpenDoor{door}");
            let mut vm = Vm::start(&field, &label).unwrap();
            let mut sets = Vec::new();
            let mut ended = false;
            for _ in 0..64 {
                match vm.run(&field, &core, &mut state, 64).unwrap_or_else(|e| panic!("{label}: {e}")) {
                    Step::End => {
                        ended = true;
                        break;
                    }
                    Step::Budget => {}
                    Step::Host(Host::SetMetatile { x, y, metatile, impassable }) => sets.push((Cell(i32::from(x), i32::from(y)), metatile, impassable)),
                    Step::Host(h) => panic!("{label}: {h:?}"),
                }
            }
            assert!(ended, "{label}: the script did not reach its end");
            let want = decomp_cinnabar_door(door);
            assert_eq!(sets.iter().map(|(c, m, i)| (c.0, c.1, *m, *i)).collect::<Vec<_>>(), want, "{label}: the decomp's own setmetatile lines");
            // The map as it loads has the gate shut: some cell the script opens is blocked (a gate's row also holds cells that stand open as drawn).
            assert!(sets.iter().any(|(c, _, i)| !i && !map.terrain_walkable(*c)), "{label}: its gate is shut before it runs");
            for (c, metatile, impassable) in &sets {
                map.set_metatile(*c, *metatile, *impassable);
                assert_eq!(map.cell(*c) & 0x3ff, *metatile, "{label}: {c:?}");
            }
        }
    }

    /// Cinnabar Gym's gates as FireRed opens them, through the gym's own scripts: a right answer (QuizNCorrect) and the tail a beaten quiz trainer's
    /// battle falls into (QuizNComplete: scripts.inc 237-243 and its five twins) each set the quiz's flag (flags.h 0x265, 0x267 to 0x26B) and run that
    /// door's setmetatile calls; an answer after the flag is set changes nothing (DoorAlreadyOpen); and the map's OnLoad opens the door of each set
    /// flag, and all six once Blaine is beaten (FLAG_DEFEATED_BLAINE 0x4B6), each cell those doors name showing the script's metatile.
    #[test]
    fn the_cinnabar_gym_gates_open_with_their_quiz_and_stay_open_on_reentry() {
        use crate::field::{Data as FieldData, Host, Step, Vm};
        const QUIZ: [u16; 6] = [0x265, 0x267, 0x268, 0x269, 0x26A, 0x26B];
        const BLAINE: u16 = 0x4B6;
        let (field, core) = (FieldData::source(), crate::core::Data::source());
        let run = |state: &mut crate::core::State, label: &str| -> Vec<(i32, i32, u16, bool)> {
            let mut vm = Vm::start(&field, label).unwrap_or_else(|e| panic!("{label}: {e}"));
            let mut sets = Vec::new();
            let mut ended = false;
            for _ in 0..256 {
                match vm.run(&field, &core, state, 64).unwrap_or_else(|e| panic!("{label}: {e}")) {
                    Step::End => {
                        ended = true;
                        break;
                    }
                    Step::Budget => {}
                    Step::Host(Host::SetMetatile { x, y, metatile, impassable }) => sets.push((i32::from(x), i32::from(y), metatile, impassable)),
                    // (the script's talk and jingle: the lock, the face, the message and its wait, the sound and its wait; the redraw of the map that QuizNComplete
                    // (the tail of QuizNCorrect) holds, `special DrawWholeMapView` by that name only; a warp, a choice or any other special is not one of them and
                    // stops the test by name)
                    Step::Host(Host::Special { name, .. }) if name == "DrawWholeMapView" => {}
                    Step::Host(Host::Lock(_) | Host::Release(_) | Host::FacePlayer | Host::Message(_) | Host::CloseMessage | Host::WaitMessage | Host::WaitButton | Host::Sound(..) | Host::WaitSound(_)) => {}
                    Step::Host(h) => panic!("{label}: {h:?}"),
                }
            }
            assert!(ended, "{label}: the script did not reach its end");
            sets
        };
        let fresh = || crate::core::State::new(&core, 1, 2);
        let doors: Vec<_> = (1..=6).map(|n| run(&mut fresh(), &format!("CinnabarIsland_Gym_EventScript_OpenDoor{n}"))).collect();
        assert!(doors.iter().all(|d| !d.is_empty()));
        for n in 1..=6usize {
            for tail in ["Correct", "Complete"] {
                let mut state = fresh();
                let label = format!("CinnabarIsland_Gym_EventScript_Quiz{n}{tail}");
                assert_eq!(run(&mut state, &label), doors[n - 1], "{label}: opens door {n}");
                assert!(state.events.flag_get(QUIZ[n - 1]), "{label}: sets the quiz's flag");
                assert!((1..=6).filter(|k| *k != n).all(|k| !state.events.flag_get(QUIZ[k - 1])), "{label}: only its own flag");
                if tail == "Correct" {
                    assert!(run(&mut state, &label).is_empty(), "{label}: the door is already open");
                }
            }
            let mut state = fresh();
            state.events.flag_set(QUIZ[n - 1]);
            assert_eq!(run(&mut state, "CinnabarIsland_Gym_OnLoad"), doors[n - 1], "OnLoad with quiz {n} answered opens only door {n}");
        }
        assert!(run(&mut fresh(), "CinnabarIsland_Gym_OnLoad").is_empty(), "no quiz answered: the gates stay shut");
        let mut state = fresh();
        state.events.flag_set(BLAINE);
        let all: Vec<_> = doors.iter().flatten().copied().collect();
        assert_eq!(run(&mut state, "CinnabarIsland_Gym_OnLoad"), all, "Blaine beaten: all six open");
        // In the map: every cell the six doors name shows the script's own metatile after (and its impassable bit as the script gives it), and some were shut before.
        let mut world = world();
        let map = world.maps.iter_mut().find(|m| m.source == "CinnabarIsland_Gym").expect("the Cinnabar Gym");
        for (n, door) in doors.iter().enumerate() {
            assert_eq!(*door, decomp_cinnabar_door(n + 1), "door {} against the decomp's own lines", n + 1);
            assert!(door.iter().any(|(x, y, _, i)| !i && !map.terrain_walkable(Cell(*x, *y))), "door {} is shut as the map loads", n + 1);
        }
        for (x, y, metatile, impassable) in &all {
            map.set_metatile(Cell(*x, *y), *metatile, *impassable);
            assert_eq!(map.cell(Cell(*x, *y)) & 0x3ff, *metatile, "({x}, {y}) shows the script's metatile");
        }
    }

    /// R-4: the lifts, one mechanism, through the scripts of FireRed. From a floor of the store the way into the lift remembers the
    /// floor; the lift's script (the specials of lift.rs and `setdynamicwarp`) sends the doors to the floor chosen; the doors
    /// take him there. The Hideout's lift does nothing before the LIFT KEY's script has set its flag, then takes him to B4F.
    #[test]
    fn the_stores_lift_and_the_hideouts_lift_ride_the_one_mechanism() {
        lifts_ride(world(), [Cell(13, 4), Cell(22, 4)]);
    }

    #[test]
    fn the_lifts_ride_from_and_to_floors_laid_on_made_zones() {
        let floors = ["celadon_dept_store_1f", "celadon_dept_store_4f", "celadon_dept_store_5f", "rocket_hideout_b2f", "rocket_hideout_b4f",
            // The cars too: the made world lays each as a place of FireRed's grid (layers/added), and its doors must still lead out.
            "celadon_dept_store_elevator", "rocket_hideout_elevator", "silph_co_elevator",
            // Every floor the rides below end on: a place no zone holds is not in a laid world (D-1666).
            "silph_co_1f", "silph_co_3f", "silph_co_11f"];
        // Laid a cell further on, the player comes out on the zone's own door: the script's (13, 3) and (22, 3), moved with the floor.
        lifts_ride(crate::made_grids::laid(&world(), &floors, Cell(1, 1)), [Cell(14, 4), Cell(23, 4)]);
    }

    /// The scripts' own floor cells are FireRed's: on a laid floor they are moved as the field moves them (`World::zone_cell`).
    fn lifts_ride(world: World, [to_11f, to_1f]: [Cell; 2]) {
        use crate::field::{Data as FieldData, Host, Step, Vm};
        let (field, core, actors) = (FieldData::source(), crate::core::Data::source(), crate::actors::Data::source());
        let mut state = crate::core::State::new(&core, 1, 2);
        // A script as the field runs it: the lift's specials and `setdynamicwarp` as the field answers them, the list answered by `row`.
        // Returns how many lists were asked.
        let run = |game: &mut Game, state: &mut crate::core::State, label: &str, row: u16| -> usize {
            let mut vm = Vm::start(&field, label).unwrap();
            let mut asked = 0;
            for _ in 0..4096 {
                match vm.run(&field, &core, state, 64).unwrap_or_else(|e| panic!("{label}: {e}")) {
                    Step::End => return asked,
                    Step::Budget => {}
                    Step::Host(Host::Choice(_)) => {
                        asked += 1;
                        state.events.var_set(crate::choice_list::VAR_RESULT, row).unwrap();
                    }
                    Step::Host(Host::DynamicWarp { map, x, y }) => {
                        let floor = actors.map_id(map).unwrap().to_string();
                        let cell = world.zone_cell(&floor, Cell(i32::from(x), i32::from(y)));
                        game.dynamic_warp = Some((floor, cell));
                    }
                    Step::Host(Host::Special { name, destination }) => {
                        let map = game.dynamic_warp.as_ref().map(|(m, _)| m.as_str());
                        crate::lift::special(&name, destination, map, state).unwrap();
                    }
                    Step::Host(_) => {}
                }
            }
            panic!("{label} did not end")
        };
        // Into the lift from `floor`'s door.
        let enter = |floor: &str, lift: &str| -> Game {
            let mut game = Game::new(&world, floor);
            let door = world.map(floor).warps.iter().find(|w| w.map == lift).unwrap_or_else(|| panic!("{floor} has no way into {lift}")).at;
            game.position = door;
            game.arrive(&world);
            assert_eq!(game.map, lift);
            assert_eq!(game.dynamic_warp, Some((floor.to_string(), door)), "the way in remembers the floor it was taken from");
            game
        };
        // Out through the lift's doors.
        let leave = |game: &mut Game| {
            let door = world.map(&game.map).dynamic_warps[0];
            game.position = door;
            game.arrive(&world);
        };

        // The store: from 4F up to 5F (row 0), then back down to 1F (row 4).
        let store = "celadon_dept_store_elevator";
        let mut game = enter("celadon_dept_store_4f", store);
        assert!(world.map(store).warps.is_empty() && world.map(store).dynamic_warps.len() == 2, "the lift's two doors are dynamic warps");
        assert_eq!(run(&mut game, &mut state, "CeladonCity_DepartmentStore_Elevator_EventScript_FloorSelect", 0), 1);
        assert_eq!(game.dynamic_warp.as_ref().map(|(m, _)| m.as_str()), Some("celadon_dept_store_5f"));
        assert_eq!(state.events.var_get(crate::lift::VAR_ELEVATOR_FLOOR).unwrap(), 8);
        leave(&mut game);
        assert_eq!(game.map, "celadon_dept_store_5f");
        let mut game = enter("celadon_dept_store_5f", store);
        assert_eq!(run(&mut game, &mut state, "CeladonCity_DepartmentStore_Elevator_EventScript_FloorSelect", 4), 1);
        leave(&mut game);
        assert_eq!(game.map, "celadon_dept_store_1f");

        // The Hideout: shut without the key (no list, the doors stay as the way in set them), open with it.
        let hideout = "rocket_hideout_elevator";
        let mut game = enter("rocket_hideout_b2f", hideout);
        let before = game.dynamic_warp.clone();
        assert_eq!(run(&mut game, &mut state, "RocketHideout_Elevator_EventScript_FloorSelect", 2), 0, "no key: no list");
        assert_eq!(game.dynamic_warp, before);
        assert!(!state.events.flag_get(crate::lift::FLAG_CAN_USE_ROCKET_HIDEOUT_LIFT));
        run(&mut game, &mut state, "RocketHideout_B4F_EventScript_LiftKey", 0);
        assert!(state.events.flag_get(crate::lift::FLAG_CAN_USE_ROCKET_HIDEOUT_LIFT), "the LIFT KEY's script sets its flag");
        state.events.flag_clear(0x02); // FLAG_TEMP_2 is a map's: the lift asks the floor again on a new visit
        assert_eq!(run(&mut game, &mut state, "RocketHideout_Elevator_EventScript_FloorSelect", 2), 1);
        leave(&mut game);
        assert_eq!(game.map, "rocket_hideout_b4f");

        // Silph Co. (0.19.0): the list's rows run 11F (row 0) to 1F (row 10); the cursor opens on the row of the floor the player came
        // from (InitElevatorFloorSelectMenuPos: 3F is scroll 4 and cursor 4 = row 8); 3F up to 11F, then down to 1F, then 1F again (no ride).
        let silph = "silph_co_elevator";
        let mut game = enter("silph_co_3f", silph);
        assert_eq!(crate::lift::menu_row(game.dynamic_warp.as_ref().map(|(m, _)| m.as_str())), 8);
        assert_eq!(run(&mut game, &mut state, "SilphCo_Elevator_EventScript_FloorSelect", 0), 1);
        assert_eq!(state.events.var_get(crate::lift::VAR_ELEVATOR_FLOOR).unwrap(), 14, "11F is floor 14 of the name table");
        leave(&mut game);
        assert_eq!((game.map.as_str(), game.position), ("silph_co_11f", to_11f), "SilphCo_Elevator_EventScript_To11F's setdynamicwarp (13, 3), whose door the player steps out of to the south");
        state.events.flag_clear(0x02);
        let mut game = enter("silph_co_11f", silph);
        assert_eq!(run(&mut game, &mut state, "SilphCo_Elevator_EventScript_FloorSelect", 10), 1);
        assert_eq!(state.events.var_get(crate::lift::VAR_ELEVATOR_FLOOR).unwrap(), 4);
        leave(&mut game);
        assert_eq!((game.map.as_str(), game.position), ("silph_co_1f", to_1f));
        state.events.flag_clear(0x02);
        let mut game = enter("silph_co_1f", silph);
        assert_eq!(run(&mut game, &mut state, "SilphCo_Elevator_EventScript_FloorSelect", 10), 1);
        leave(&mut game);
        assert_eq!(game.map, "silph_co_1f", "the floor he is on takes him back to it");
    }

    /// 0.19.0 (silphco_doors.inc): a Silph Co. door stays shut until the CARD KEY has been taken from 5F's item ball (the door script's
    /// own test is the key's hide flag), then the player's reading of the door says it is open, sets the floor's door flag and opens the
    /// barrier (setmetatile on the door's cells); read again it only says it is open.
    #[test]
    fn a_silph_door_opens_once_the_card_key_is_taken() {
        use crate::field::{Data as FieldData, Host, Step, Vm};
        let (field, core) = (FieldData::source(), crate::core::Data::source());
        let mut state = crate::core::State::new(&core, 1, 2);
        // Runs a script to its end as the field would, the lines and the metatiles it asks for collected.
        let run = |state: &mut crate::core::State, label: &str| -> Vec<(u16, u16)> {
            let mut vm = Vm::start(&field, label).unwrap();
            let mut tiles = Vec::new();
            for _ in 0..4096 {
                match vm.run(&field, &core, state, 64).unwrap_or_else(|e| panic!("{label}: {e}")) {
                    Step::End => return tiles,
                    Step::Budget => {}
                    Step::Host(Host::SetMetatile { x, y, .. }) => tiles.push((x, y)),
                    Step::Host(Host::Special { name, destination }) => {
                        // The door's flag is set by FireRed's SetHiddenItemFlag (the flag in VAR_0x8004), in the one place the field uses.
                        crate::field::item_special(&name, destination, &mut Default::default(), &core, state);
                    }
                    Step::Host(_) => {}
                }
            }
            panic!("{label} did not end")
        };
        let door = crate::own_scenes::term("FLAG_SILPH_2F_DOOR_1").unwrap().0 as u16;
        let tiles = run(&mut state, "SilphCo_2F_EventScript_Door1");
        assert!(tiles.is_empty() && !state.events.flag_get(door), "without the CARD KEY the door stays shut");
        // Taking the ball removes its object, and the field sets the object's hide flag (map.json: FLAG_HIDE_SILPH_CO_5F_CARD_KEY).
        state.events.flag_set(crate::own_scenes::term("FLAG_HIDE_SILPH_CO_5F_CARD_KEY").unwrap().0 as u16);
        let tiles = run(&mut state, "SilphCo_2F_EventScript_Door1");
        assert!(state.events.flag_get(door), "with the CARD KEY the door's flag is set");
        for cell in [(5, 8), (6, 8), (5, 9), (6, 9), (6, 10)] {
            assert!(tiles.contains(&cell), "EventScript_Open2FDoor1 sets the metatile at {cell:?}: {tiles:?}");
        }
        let tiles = run(&mut state, "SilphCo_2F_EventScript_Door1");
        assert!(tiles.is_empty(), "an open door is only said to be open");
    }

    /// 0.19.0 (PowerPlant/scripts.inc EventScript_Zapdos, E7): talking to ZAPDOS makes the level 50 wild battle and `special
    /// StartLegendaryBattle` starts it as a scripted wild battle; the bird is only marked fought (FLAG_FOUGHT_ZAPDOS) once the battle
    /// has been left without a win or a run, as the script says.
    #[test]
    fn zapdos_is_a_level_50_scripted_wild_battle() {
        use crate::field::{Data as FieldData, Host, Step, Vm};
        let (field, core) = (FieldData::source(), crate::core::Data::source());
        let mut state = crate::core::State::new(&core, 1, 2);
        let mut vm = Vm::start(&field, "PowerPlant_EventScript_Zapdos").unwrap();
        let mut battle = false;
        for _ in 0..4096 {
            match vm.run(&field, &core, &mut state, 64).unwrap() {
                // `special StartLegendaryBattle` is what starts it (PowerPlant/scripts.inc), the field's answer being the battle `setwildbattle` made.
                Step::Host(Host::Special { name, .. }) if name == "StartLegendaryBattle" => {
                    battle = true;
                    break;
                }
                Step::End => break,
                _ => {}
            }
        }
        assert!(battle, "StartLegendaryBattle starts the battle");
        let zapdos = *core.ids.get("SPECIES_ZAPDOS").unwrap();
        assert_eq!(vm.wild.map(|(species, level, _)| (species, level)), Some((zapdos, 50)));
        assert!(!state.events.flag_get(FLAG_FOUGHT_ZAPDOS), "not fought before the battle is over");
    }

    /// 0.24.0 (CeruleanCave_B1F/scripts.inc EventScript_Mewtwo, both presets: MEWTWO is on FireRed's own cartridge): runs the script (or
    /// another of the map's) with the battle ending as `outcome` (B_OUTCOME_*): the legendary battle it starts, the objects it removes
    /// and the flags it leaves, through the runner.
    struct MewtwoRun {
        state: crate::core::State,
        battle: Option<(u16, u32)>,
        removed: usize,
        shown: Vec<u32>,
    }
    fn mewtwo_run(label: &str, outcome: u16, setup: impl FnOnce(&mut crate::core::State)) -> MewtwoRun {
        use crate::field::{Data as FieldData, Host, Step, Vm};
        let (field, core) = (FieldData::source(), crate::core::Data::source());
        let mut state = crate::core::State::new(&core, 1, 2);
        setup(&mut state);
        let mut vm = Vm::start(&field, label).unwrap();
        let mut run = MewtwoRun { state: crate::core::State::new(&core, 1, 2), battle: None, removed: 0, shown: Vec::new() };
        for _ in 0..4096 {
            match vm.run(&field, &core, &mut state, 64).unwrap() {
                Step::End => break,
                Step::Host(Host::DoWildBattle) => run.battle = vm.wild.map(|(species, level, _)| (species, u32::from(level))),
                Step::Host(Host::Special { name, .. }) if name == "StartLegendaryBattle" => run.battle = vm.wild.map(|(species, level, _)| (species, u32::from(level))),
                Step::Host(Host::Special { name, destination }) => {
                    let value = if name == "GetBattleOutcome" { outcome } else { 0 };
                    state.events.var_set(destination.unwrap_or(0x800d), value).unwrap();
                }
                Step::Host(Host::Object { command, .. }) if command == "removeobject" => run.removed += 1,
                Step::Host(Host::Message(a)) => run.shown.push(a),
                _ => {}
            }
        }
        run.state = state;
        run
    }
    // FireRed's own flags (include/constants/flags.h): game-flags.json holds only the game's added ones.
    const FLAG_HIDE_CERULEAN_CAVE_GUARD: u16 = 0x05C;
    const FLAG_HIDE_MEWTWO: u16 = 0x081;
    const FLAG_FOUGHT_MEWTWO: u16 = 0x2BC;
    const FLAG_FOUGHT_ZAPDOS: u16 = 0x2BF;
    const FLAG_SYS_SPECIAL_WILD_BATTLE: u16 = 0x807;
    const B_OUTCOME_WON: u16 = 1;
    const B_OUTCOME_LOST: u16 = 2;
    const B_OUTCOME_RAN: u16 = 4;
    const B_OUTCOME_PLAYER_TELEPORTED: u16 = 5;
    const B_OUTCOME_CAUGHT: u16 = 7;

    /// MEWTWO is a level 70 legendary battle (StartLegendaryBattle: the blur and MUS_VS_MEWTWO), and the script ends as FireRed's does
    /// for each way the battle can end: caught or lost leaves FLAG_FOUGHT_MEWTWO set and (caught) the map's OnResume removes it; beaten
    /// sets it and removes it; run from (or teleported away) it flies off and is NOT marked fought, so it is back on the next entry.
    #[test]
    fn mewtwo_is_a_level_70_legendary_battle_and_leaves_as_firered_does() {
        let core = crate::core::Data::source();
        let mewtwo = core.ids["SPECIES_MEWTWO"];
        let fought = FLAG_FOUGHT_MEWTWO;
        let script = "CeruleanCave_B1F_EventScript_Mewtwo";
        let field = crate::field::Data::source();
        for (name, outcome, flagged, removed) in [("caught", B_OUTCOME_CAUGHT, true, 0), ("beaten", B_OUTCOME_WON, true, 1), ("lost", B_OUTCOME_LOST, true, 0), ("run", B_OUTCOME_RAN, false, 1), ("teleported", B_OUTCOME_PLAYER_TELEPORTED, false, 1)] {
            let r = mewtwo_run(script, outcome, |_| {});
            assert_eq!(r.battle, Some((mewtwo, 70)), "{name}: the legendary battle with MEWTWO at level 70");
            assert_eq!((r.state.events.flag_get(fought), r.removed), (flagged, removed), "{name}");
            assert_eq!(r.shown.contains(&field.labels["Text_MonFlewAway"]), !flagged, "{name}: it flies away only when run from");
            assert!(!r.state.events.flag_get(FLAG_SYS_SPECIAL_WILD_BATTLE), "{name}: cleared after the battle");
        }
        // The map's OnResume (FLAG_SYS_SPECIAL_WILD_BATTLE set): only a catch removes MEWTWO.
        let special = FLAG_SYS_SPECIAL_WILD_BATTLE;
        for (outcome, removed) in [(B_OUTCOME_CAUGHT, 1), (B_OUTCOME_WON, 0), (B_OUTCOME_RAN, 0)] {
            let r = mewtwo_run("CeruleanCave_B1F_EventScript_TryRemoveMewtwo", outcome, |s| {
                s.events.flag_set(special);
            });
            assert_eq!(r.removed, removed, "OnResume after outcome {outcome}");
        }
        // The entry script (OnTransition): MEWTWO is shown (its hide flag cleared) until it has been fought; gone for good after (D-134).
        let hide = FLAG_HIDE_MEWTWO;
        let fresh = mewtwo_run("CeruleanCave_B1F_OnTransition", 0, |s| {
            s.events.flag_set(hide);
        });
        assert!(!fresh.state.events.flag_get(hide), "not fought yet: MEWTWO is there");
        let after = mewtwo_run("CeruleanCave_B1F_OnTransition", 0, |s| {
            s.events.flag_set(hide);
            s.events.flag_set(fought);
        });
        assert!(after.state.events.flag_get(hide), "fought: MEWTWO stays gone");
    }

    /// Runs one script label of FireRed's to its end on `state`: the battle ends as `outcome` (B_OUTCOME_*), a YES/NO question is answered YES,
    /// and `removeobject` sets `hide` (the object's own hide flag, as `Actors::remove` does).
    fn run_standing(label: &str, outcome: u16, hide: u16, state: &mut crate::core::State) -> Result<(), String> {
        use crate::field::{Data as FieldData, Host, Step, Vm};
        let (field, core) = (FieldData::source(), crate::core::Data::source());
        let mut vm = Vm::start(&field, label)?;
        for _ in 0..4096 {
            match vm.run(&field, &core, state, 64)? {
                Step::End => return Ok(()),
                Step::Host(Host::Choice(_)) => {
                    state.events.var_set(0x800d, 1).unwrap();
                }
                Step::Host(Host::Special { name, destination }) => {
                    let value = if name == "GetBattleOutcome" { outcome } else { 0 };
                    state.events.var_set(destination.unwrap_or(0x800d), value).unwrap();
                }
                Step::Host(Host::Object { command, .. }) if command == "removeobject" => {
                    state.events.flag_set(hide);
                }
                _ => {}
            }
        }
        Err(format!("{label} does not end"))
    }

    /// 0.18.2 (BUG-5ce64a27), every Pokemon that stands in the world and is fought by talking to it, from FireRed's own scripts under both presets
    /// (A-59 is a rule of the game's own legends; FireRed's stand by their scripts in each): after a win, a catch, a run, a loss and a teleport
    /// out, the object is gone or back on the map's next entry exactly as the script's flags and `removeobject` leave it. Run the way the game does:
    /// the entry script shows it, the battle's return (OnResume, FLAG_SYS_SPECIAL_WILD_BATTLE set) removes a caught one, the script goes on with
    /// the outcome, and the map is entered again. A beaten one is gone in every row; a bird, MEWTWO, LUGIA, HO-OH and DEOXYS that was run from (or
    /// teleported away from) is back; both SNORLAX and the Berry Forest's HYPNO are gone whatever the end (their hide flag is set before the
    /// battle, so a run does not bring them back as it does for the legends).
    #[test]
    fn standing_pokemon_are_gone_or_back_after_each_battle_end_as_firered_has_it() {
        const FLAG_SYS_SPECIAL_WILD_BATTLE: u16 = 0x807;
        const FLAG_GOT_POKE_FLUTE: u16 = 0x23D;
        let (fought_deoxys, flew_deoxys) = (0x2E4_u16, 0x2F7_u16);
        let outcomes = [("won", B_OUTCOME_WON), ("caught", B_OUTCOME_CAUGHT), ("ran", B_OUTCOME_RAN), ("lost", B_OUTCOME_LOST), ("teleported", B_OUTCOME_PLAYER_TELEPORTED)];
        // (script, the map's entry script, its battle-return script, the object's hide flag, present on the next entry after [won, caught, ran, lost, teleported]).
        // The hide flag is FireRed's (include/constants/flags.h); "" for a map with no entry script of the object's.
        const GONE: [bool; 5] = [false; 5];
        let table: [(&str, &str, &str, u16, [bool; 5]); 12] = [
            ("PowerPlant_EventScript_Zapdos", "PowerPlant_OnTransition", "PowerPlant_OnResume", 0x05D, [false, false, true, true, true]),
            ("PowerPlant_EventScript_Electrode1", "PowerPlant_OnTransition", "PowerPlant_OnResume", 0x085, [false, false, false, true, false]),
            ("PowerPlant_EventScript_Electrode2", "PowerPlant_OnTransition", "PowerPlant_OnResume", 0x086, [false, false, false, true, false]),
            ("CeruleanCave_B1F_EventScript_Mewtwo", "CeruleanCave_B1F_OnTransition", "CeruleanCave_B1F_OnResume", 0x081, [false, false, true, true, true]),
            ("MtEmber_Summit_EventScript_Moltres", "MtEmber_Summit_OnTransition", "MtEmber_Summit_OnResume", 0x052, [false, false, true, true, true]),
            ("SeafoamIslands_B4F_EventScript_Articuno", "SeafoamIslands_B4F_OnTransition", "SeafoamIslands_B4F_OnResume", 0x082, [false, false, true, true, true]),
            ("NavelRock_Base_EventScript_Lugia", "NavelRock_Base_OnTransition", "NavelRock_Base_OnResume", 0x09B, [false, false, true, false, true]),
            ("NavelRock_Summit_EventScript_HoOh", "NavelRock_Summit_OnTransition", "NavelRock_Summit_OnResume", 0x09C, [false, false, true, false, true]),
            ("BirthIsland_Exterior_EventScript_Deoxys", "BirthIsland_Exterior_OnTransition", "BirthIsland_Exterior_OnResume", 0, [false, false, true, false, true]),
            ("Route12_EventScript_Snorlax", "", "Route12_OnResume", 0x054, GONE),
            ("Route16_EventScript_Snorlax", "", "Route16_OnResume", 0x080, GONE),
            ("ThreeIsland_BerryForest_EventScript_Lostelle", "", "", 0x07A, GONE),
        ];
        let core = crate::core::Data::source();
        let mut failures = Vec::new();
        for (preset, rules) in [("modern", crate::core::Rules::modern()), ("firered", crate::core::Rules::firered())] {
            for (script, entry, resume, hide, present) in table {
                for (i, (name, outcome)) in outcomes.into_iter().enumerate() {
                    let mut state = crate::core::State::new(&core, 1, 2);
                    state.rules = Some(rules);
                    state.events.flag_set(FLAG_GOT_POKE_FLUTE);
                    // First entry: the legends are hidden until the entry script shows them; the others stand there from the start.
                    if hide != 0 && !entry.is_empty() {
                        state.events.flag_set(hide);
                    }
                    let mut step = |label: &str, flagged: bool, state: &mut crate::core::State| {
                        if label.is_empty() {
                            return;
                        }
                        if flagged {
                            state.events.flag_set(FLAG_SYS_SPECIAL_WILD_BATTLE);
                        }
                        if let Err(e) = run_standing(label, outcome, hide, state) {
                            failures.push(format!("{preset} {script} {name}: {label}: {e}"));
                        }
                        state.events.flag_clear(FLAG_SYS_SPECIAL_WILD_BATTLE);
                    };
                    step(entry, false, &mut state);
                    step(resume, true, &mut state);
                    step(script, false, &mut state);
                    step(entry, false, &mut state);
                    let there = if hide == 0 { !state.events.flag_get(fought_deoxys) && !state.events.flag_get(flew_deoxys) } else { !state.events.flag_get(hide) };
                    if there != present[i] {
                        failures.push(format!("{preset} {script} {name}: {} on the next entry, FireRed's is {}", if there { "back" } else { "gone" }, if present[i] { "back" } else { "gone" }));
                    }
                }
            }
        }
        assert!(failures.is_empty(), "{failures:#?}");
    }

    /// Cerulean Cave as FireRed has it: the 1F, 2F and B1F are joined by FireRed's own warps (each way back paired), the guard stands on the
    /// only cell that reaches the door in Cerulean City until FLAG_HIDE_CERULEAN_CAVE_GUARD is set (FireRed's own flag; the Sevii story
    /// sets it with FLAG_SYS_CAN_LINK_WITH_RS), MEWTWO waits on the B1F, and the cave's items, hidden item and wild tables are all there.
    #[test]
    fn cerulean_cave_is_in_the_game_with_its_guard_items_and_wild_tables() {
        let w = world();
        for id in ["cerulean_cave_1f", "cerulean_cave_2f", "cerulean_cave_b1f"] {
            for warp in &w.map(id).warps {
                let back = w.map(&warp.map).warps.iter().find(|x| x.at == warp.to);
                assert_eq!(back.map(|x| x.map.as_str()), Some(id), "{id} -> {} {:?}", warp.map, warp.to);
            }
        }
        let door = w.map("cerulean").warps.iter().find(|x| x.map == "cerulean_cave_1f").expect("Cerulean City's cave door");
        let actors = crate::actors::Data::source();
        let guard = actors.maps["cerulean"].objects.iter().find(|o| o.script == "CeruleanCity_EventScript_CeruleanCaveGuard").expect("the guard");
        assert_eq!(guard.flag, FLAG_HIDE_CERULEAN_CAVE_GUARD, "he is there until FireRed's own flag hides him");
        assert_eq!(guard.at, door.at.offset(Cell(0, 1)), "he stands in front of the door");
        let city = w.map("cerulean");
        let open: Vec<Cell> = [Cell(0, -1), Cell(0, 1), Cell(-1, 0), Cell(1, 0)].into_iter().map(|d| door.at.offset(d)).filter(|c| city.terrain_walkable(*c)).collect();
        assert_eq!(open, [guard.at], "the guard's cell is the only way to the door");
        // The items: the balls by script, the hidden Ultra Ball of the 1F.
        let balls = |id: &str| actors.maps[id].objects.iter().filter(|o| o.script.contains("_EventScript_Item")).map(|o| o.script.rsplit("_EventScript_").next().unwrap().to_string()).collect::<Vec<_>>();
        assert_eq!(balls("cerulean_cave_1f"), ["ItemNugget", "ItemFullRestore", "ItemMaxElixir"]);
        assert_eq!(balls("cerulean_cave_2f"), ["ItemPPUp", "ItemUltraBall", "ItemFullRestore"]);
        assert_eq!(balls("cerulean_cave_b1f"), ["ItemUltraBall", "ItemMaxRevive"]);
        assert_eq!(actors.maps["cerulean_cave_1f"].hidden.iter().map(|h| h.item.as_str()).collect::<Vec<_>>(), ["ITEM_ULTRA_BALL"]);
        // MEWTWO stands on the B1F, hidden by FLAG_HIDE_MEWTWO, with its script.
        let mewtwo = actors.maps["cerulean_cave_b1f"].objects.iter().find(|o| o.script == "CeruleanCave_B1F_EventScript_Mewtwo").expect("MEWTWO");
        assert_eq!((mewtwo.at, mewtwo.flag), (Cell(7, 12), FLAG_HIDE_MEWTWO));
        // The wild tables: land, water, rock smash and fishing on the floors FireRed gives them.
        let wild = crate::encounter::Data::source();
        for (id, water) in [("cerulean_cave_1f", true), ("cerulean_cave_2f", false), ("cerulean_cave_b1f", true)] {
            let e = &wild.encounters[id];
            assert!(e.land.is_some() && e.rock_smash.is_some(), "{id}: land and rock smash");
            assert_eq!((e.water.is_some(), e.fishing.is_some()), (water, water), "{id}: water and fishing where FireRed gives them");
        }
    }
}

#[cfg(test)]
mod data_file_tests {
    use super::data_file_from;
    use std::path::Path;

    /// One data source: with FR3D_GAME_DATA set the game reads that folder and never the tree's or the exe's own copy, even when one is
    /// there; unset (a player's game) it reads the copy beside its exe, else the working folder's.
    #[test]
    fn the_running_game_reads_the_one_data_set_when_it_is_named() {
        let dir = crate::TestPath::new(format!("fr3d-data-file-{}", crate::test_run_id()));
        std::fs::create_dir_all(dir.join("data")).unwrap();
        std::fs::write(dir.join("data").join("world.json"), "{}").unwrap();
        let made = Path::new("made-folder");
        assert_eq!(data_file_from(Some(made.as_os_str()), &dir, "world.json"), made.join("world.json"), "the named set wins over the copy beside the exe");
        assert_eq!(data_file_from(None, &dir, "world.json"), dir.join("data").join("world.json"), "a player's game: the copy beside the exe");
        assert_eq!(data_file_from(Some(std::ffi::OsStr::new("")), &dir, "world.json"), dir.join("data").join("world.json"), "an empty setting is no setting");
        assert_eq!(data_file_from(None, &dir, "art.json"), Path::new("data").join("art.json"), "else the working folder's");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

#[cfg(test)]
mod puzzle_tests;
#[cfg(test)]
mod rules_parity;

#[cfg(test)]
mod door_moving_tests {
    use super::*;

    #[test]
    fn a_door_moves_only_while_he_walks_in_or_out() {
        let world = World::load(&game_data("world.json")).unwrap();
        let mut g = Game::new(&world, "pallet");
        let door = Cell(3, 4);
        let has = |c: Cell| c == door;
        assert_eq!(g.door_moving(&has), door_anim::Door::Closed, "nothing under way");
        let mut entering = door_anim::Entering::new();
        entering.door = door_anim::Door::Open;
        g.door_warp = Some(DoorWarp { cell: door, entering, walked: false });
        assert_eq!(g.door_moving(&has), door_anim::Door::Open, "walking in");
        assert_eq!(g.door_moving(&|_| false), door_anim::Door::Closed, "another door");
    }

    /// The ending at Indigo Plateau, and Oak's lab: a script opens a door the player is not walking through.
    #[test]
    fn a_door_a_script_opens_stands_open_until_it_is_shut() {
        let mut world = World::load(&game_data("world.json")).unwrap();
        let mut g = Game::new(&world, "pallet");
        let (door, elsewhere) = (Cell(3, 4), Cell(9, 9));
        let has = |c: Cell| c == door;
        let town = world.maps.iter_mut().find(|m| m.id == "pallet").unwrap();
        town.warps.clear();
        town.warp_doors = [door.offset(SOUTH)].into_iter().collect();
        g.position = elsewhere;
        assert!(!g.script_door(&world, true, elsewhere), "no door there");
        assert!(g.script_door(&world, true, door));
        assert_eq!(g.door_moving(&has), door_anim::Door::Open);
        assert_eq!(g.door_moving(&|_| false), door_anim::Door::Closed, "another door");
        assert!(g.script_door(&world, false, door));
        assert_eq!(g.door_moving(&has), door_anim::Door::Closed);
    }

    /// A laid zone's Pallet door for the two tests below: the arrow warp on the cell before the door, north its way.
    fn laid_pallet() -> (World, Cell, String) {
        let mut world = World::load(&game_data("world.json")).unwrap();
        let tile = Cell(6, 7);
        let step = tile.offset(SOUTH);
        let way = world.map("pallet").warps.iter().find(|w| w.at == tile).unwrap().clone();
        let town = world.maps.iter_mut().find(|m| m.id == "pallet").unwrap();
        let i = step.1 as usize * town.width() + step.0 as usize;
        town.behaviors[i] = 0x64;
        town.warps.push(Warp { at: step, map: way.map.clone(), to: way.to, source_index: town.warps.len(), to_indoor: None });
        town.door_faces.push(SOUTH);
        town.warp_doors.push(step);
        (world, step, way.map)
    }

    /// BUG-5e1a7c6b: the grid's walk from further back arrives on the cell before a laid door without taking its warp (TryArrowWarp wants
    /// the key held on him standing there, and the door's own sequence answers it): the leaf opens as he steps in, whether he was facing it
    /// or turned to it, and a walk that ends on that cell stays outside.
    #[test]
    fn a_grid_walk_up_to_a_laid_door_opens_it_too() {
        let (world, step, inside) = laid_pallet();
        let has = |c: Cell| c == step;
        let walk = |g: &mut Game, key: Option<Cell>| g.tick(&world, Input { direction: key, run: false, interact: false });
        for facing in [NORTH, SOUTH] {
            let mut g = Game::new(&world, "pallet");
            (g.position, g.facing) = (step.offset(SOUTH), facing);
            g.elevation = world.map("pallet").elevation(g.position);
            let (mut shown, mut frames) = (Vec::new(), 0);
            while g.map == "pallet" && frames < 200 {
                walk(&mut g, Some(NORTH));
                frames += 1;
                if g.map == "pallet" && g.door_moving(&has) != door_anim::Door::Closed {
                    shown.push(g.door_moving(&has));
                }
            }
            assert_eq!(g.map, inside, "{facing:?}: he gets in");
            assert!(shown.first().is_some_and(|d| matches!(d, door_anim::Door::Opening(_))) && shown.last().is_some_and(|d| d.step() == door_anim::STEPS - 1), "{facing:?}: the leaf opens as he steps in: {shown:?}");
            assert_eq!(g.door_sounds.len(), 1, "{facing:?}: one door sound going in");
        }
        let mut g = Game::new(&world, "pallet");
        (g.position, g.facing) = (step.offset(SOUTH), NORTH);
        g.elevation = world.map("pallet").elevation(g.position);
        walk(&mut g, Some(NORTH));
        for _ in 0..60 {
            walk(&mut g, None);
        }
        assert_eq!((g.map.as_str(), g.position), ("pallet", step), "the key let go: he stands before the door");
    }

    /// The planner (the story bot's, the smokes') walks the same way the game does: onto the cell before a laid door he stays, the next
    /// step north takes him in.
    #[test]
    fn a_planned_way_up_to_a_laid_door_goes_in_on_the_second_step_north() {
        let (world, step, inside) = laid_pallet();
        let from = step.offset(SOUTH);
        let start = route::At { map: "pallet".into(), cell: from, elevation: world.map("pallet").elevation(from) };
        let before = route::step(&world, &start, NORTH).expect("a step up to the door");
        assert_eq!((before.map.as_str(), before.cell), ("pallet", step));
        assert_eq!(route::step(&world, &before, NORTH).expect("in through the door").map, inside);
    }

    /// BUG-5e1a7c6b (D-2310): before a door he would walk into he stands, both ways of walking; the leaf opens and the warp comes in the
    /// same frame as if he had walked.
    #[test]
    fn before_a_house_door_he_stands_as_it_opens_and_is_warped_as_late() {
        let (world, step, inside) = laid_pallet();
        let tile = step.offset(NORTH);
        let into = |stands: bool, free: bool| {
            let mut g = Game::new(&world, "pallet");
            (g.position, g.facing) = (step, NORTH);
            if stands {
                g.door_stands.push(step);
            }
            let mut c = crate::free::Controller::new(&g);
            c.warp_ready = true;
            let (mut frames, mut moved_off, mut opened) = (0, false, false);
            while g.map == "pallet" && frames < 200 {
                if free {
                    c.tick(&mut g, &world, [0., -1.], false, false);
                } else {
                    g.tick(&world, Input { direction: Some(NORTH), run: false, interact: false });
                }
                frames += 1;
                if g.map == "pallet" {
                    moved_off |= g.position == tile || free && c.position[1] < step.1 as f32 - 0.05;
                    opened |= g.door_moving(&|cell| cell == step) != door_anim::Door::Closed;
                }
            }
            assert_eq!(g.map, inside, "stands {stands}, free {free}: he gets in");
            (frames, moved_off, opened)
        };
        for free in [false, true] {
            let (walked, stood) = (into(false, free), into(true, free));
            assert_eq!((walked.0, walked.2), (stood.0, stood.2), "free {free}: the same black");
            assert!(walked.1 && !stood.1, "free {free}: he stands before the leaf");
        }
    }

    /// A laid zone has its door as an arrow warp on the cell before it: the same two sequences run there, the door tile north of him.
    #[test]
    fn a_door_moves_only_as_he_walks_a_laid_door_in_and_out() {
        let mut world = World::load(&game_data("world.json")).unwrap();
        let tile = Cell(6, 7);
        let step = tile.offset(SOUTH);
        let way = world.map("pallet").warps.iter().find(|w| w.at == tile).unwrap().clone();
        let town = world.maps.iter_mut().find(|m| m.id == "pallet").unwrap();
        let i = step.1 as usize * town.width() + step.0 as usize;
        town.behaviors[i] = 0x64;
        town.warps.push(Warp { at: step, map: way.map.clone(), to: way.to, source_index: town.warps.len(), to_indoor: None });
        town.door_faces.push(SOUTH);
        town.warp_doors.push(step);
        let house = world.maps.iter_mut().find(|m| m.id == way.map).unwrap();
        // The house's exit arrow is the cell the way in lands on; its other warps are the mat's side cells.
        let mat = way.to;
        for w in house.warps.iter_mut().filter(|w| w.map == "pallet") {
            w.to = step;
        }
        let has = |c: Cell| c == step;
        let mut g = Game::new(&world, "pallet");
        (g.position, g.facing) = (step, NORTH);
        let (mut shown, mut into, mut ticks) = (Vec::new(), false, 0);
        while g.map == "pallet" && ticks < 200 {
            g.tick(&world, Input { direction: Some(NORTH), run: false, interact: false });
            shown.push(g.door_moving(&has));
            into |= g.map == "pallet" && g.position == tile;
            ticks += 1;
        }
        assert_eq!(g.map, way.map, "the way was taken");
        // D-2173: the door is opening in every frame of his step, drawn to its open step as the black begins
        let walk = &shown[..shown.len() - 1];      // (the last frame is the warp's)
        assert!(into && walk.iter().all(|d| matches!(d, door_anim::Door::Opening(_))) && walk.last().is_some_and(|d| d.step() == door_anim::STEPS - 1), "it opens and he walks into it: {into} {shown:?}");
        assert_eq!(g.door_sounds.len(), 1, "one door sound going in");
        (g.position, g.facing, g.motion, g.door_sounds) = (mat, SOUTH, None, Vec::new());
        let (mut shown, mut ticks) = (Vec::new(), 0);
        while (g.map != "pallet" || g.motion.is_some()) && ticks < 200 {
            g.screen_held = false;
            g.tick(&world, Input { direction: (g.map != "pallet").then_some(SOUTH), run: false, interact: false });
            shown.push(g.door_moving(&has));
            ticks += 1;
        }
        assert_eq!((g.map.as_str(), g.position, g.door_hidden, g.facing), ("pallet", step, false, SOUTH), "out, before the door");
        assert!(shown.iter().all(|d| *d == door_anim::Door::Closed), "shut behind him when the picture comes back: {shown:?}");
        assert_eq!(g.door_sounds.len(), 1, "one door sound coming out");
    }
    /// The free walk, which a player has, goes into a laid door as the grid's step does (BUG-5e1a7c6b, D-2158): the leaf opens as he steps in, the door is
    /// heard once, and the warp comes with the step's end, none ahead of it.
    #[test]
    fn a_free_body_walking_up_to_a_laid_door_opens_it_and_is_warped_as_the_step_ends() {
        let mut world = World::load(&game_data("world.json")).unwrap();
        let tile = Cell(6, 7);
        let step = tile.offset(SOUTH);
        let way = world.map("pallet").warps.iter().find(|w| w.at == tile).unwrap().clone();
        let town = world.maps.iter_mut().find(|m| m.id == "pallet").unwrap();
        let i = step.1 as usize * town.width() + step.0 as usize;
        town.behaviors[i] = 0x64;
        town.warps.push(Warp { at: step, map: way.map.clone(), to: way.to, source_index: town.warps.len(), to_indoor: None });
        town.door_faces.push(SOUTH);
        town.warp_doors.push(step);
        let has = |c: Cell| c == step;
        let mut g = Game::new(&world, "pallet");
        (g.position, g.facing) = (step.offset(SOUTH), NORTH);
        g.elevation = world.map("pallet").elevation(g.position);
        let mut c = crate::free::Controller::new(&g);
        c.warp_ready = true;
        stale_jump(&mut c);
        let mut drawn = c.position;
        let (mut frames, mut shown, mut into) = (0, Vec::new(), false);
        while g.map == "pallet" && frames < 200 {
            c.tick(&mut g, &world, [0., -1.], false, false);
            frames += 1;
            if g.map == "pallet" {
                assert!(moved(drawn, c.position) < 0.25, "frame {frames}: his body jumps from {drawn:?} to {:?}", c.position);
                drawn = c.position;
            }
            if g.map == "pallet" && g.door_moving(&has) != door_anim::Door::Closed || !shown.is_empty() {
                shown.push(g.door_moving(&has));
            }
            into |= g.map == "pallet" && g.position == tile;
        }
        assert_eq!(g.map, way.map, "he gets in");
        assert!(matches!(shown.first(), Some(door_anim::Door::Opening(_))), "the leaf opens as he steps in: {shown:?}");
        assert!(into, "he walks into the doorway, and no warp takes him ahead of it");
        assert!(shown.len() <= 21, "black within 0.35 s of the door's first frame: {} pictures", shown.len());
        assert_eq!(g.door_sounds.len(), 1, "one door sound going in");
    }

    /// The free body last jumped somewhere far from here: what a door's step must not be drawn from (BUG-5e1a7c6e).
    fn stale_jump(c: &mut crate::free::Controller) {
        let at = c.position;
        c.position = [40., 40.];
        c.begin_motion();
        c.position = at;
    }

    fn moved(a: [f32; 2], b: [f32; 2]) -> f32 {
        ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
    }

    /// BUG-5e1a7c6e: the free walk into FireRed's own door tile draws his step in from where he stands.
    #[test]
    fn a_free_body_going_into_a_door_tile_is_drawn_from_where_it_stands() {
        let world = World::load(&game_data("world.json")).unwrap();
        let tile = Cell(6, 7);
        let way = world.map("pallet").warps.iter().find(|w| w.at == tile).unwrap().map.clone();
        let mut g = Game::new(&world, "pallet");
        (g.position, g.facing) = (tile.offset(SOUTH), NORTH);
        g.elevation = world.map("pallet").elevation(g.position);
        g.door_cells.entry("pallet".to_string()).or_default().push((tile, door_anim::DoorSound::Normal));
        let mut c = crate::free::Controller::new(&g);
        c.warp_ready = true;
        stale_jump(&mut c);
        let (mut drawn, mut frames) = (c.position, 0);
        while g.map == "pallet" && frames < 200 {
            c.tick(&mut g, &world, [0., -1.], false, false);
            frames += 1;
            if g.map == "pallet" {
                assert!(moved(drawn, c.position) < 0.25, "frame {frames}: his body jumps from {drawn:?} to {:?}", c.position);
                drawn = c.position;
            }
        }
        assert_eq!(g.map, way, "he gets in");
        assert_eq!(g.door_sounds.len(), 1, "the door opened as he went in");
    }
}

/// People FireRed names in their lines and draws with a picture many share: their script carries the name.
/// (how the script's name ends, the name on the box): the 3D REMAKER of the GAME FREAK room is drawn as an engineer and is none.
const NAMED_BY_SCRIPT: [(&str, &str); 3] = [("_Selphy", "Selphy"), ("_Lostelle", "Lostelle"), ("OwnScene_GameFreak_Remaker", "3D Remaker")];

/// People FireRed names whose own object holds no script of theirs: (map, local id, name). SELPHY waits in the last room of
/// Lost Cave.
const NAMED_BY_PLACE: [(&str, u16, &str); 1] = [("lost_cave_room10", 1, "Selphy")];

/// `speaker_tag`, one named by where he stands first.
fn tag_of(map: &str, local_id: u16, name: &str, script: &str) -> String {
    let placed = NAMED_BY_PLACE.iter().find(|p| p.0 == map && p.1 == local_id);
    match placed {
        Some(p) if name.chars().any(char::is_lowercase) => p.2.to_owned(),
        Some(p) => p.2.to_uppercase(),
        None => speaker_tag(name, script),
    }
}

/// The name on a speaker's box, in the letters it came in (the world's people read `Woman 2`, a story game's `WOMAN 2`). The import names a person after his picture file, with its number or letter (WOMAN 2, OLD MAN 1,
/// WORKER M, TUBER M WATER): those are dropped; TEAM ROCKET's are its grunts; one his script names wears that name.
fn speaker_tag(name: &str, script: &str) -> String {
    let capitals = !name.chars().any(char::is_lowercase);
    let said = |own: &str| if capitals { own.to_uppercase() } else { own.to_owned() };
    if let Some((_, own)) = NAMED_BY_SCRIPT.iter().find(|(end, _)| script.ends_with(end)) {
        return said(own);
    }
    if let Some((_, own)) = SAID_OTHERWISE.iter().find(|w| w.0.eq_ignore_ascii_case(name)) {
        return said(own);
    }
    let files_own = |w: &str| w.len() == 1 || w.chars().all(|c| c.is_ascii_digit()) || w.eq_ignore_ascii_case("land") || w.eq_ignore_ascii_case("water");
    name.split(' ').filter(|w| !files_own(w)).collect::<Vec<_>>().join(" ")
}

/// Pictures whose file's name is no word for a box: a thing that only speaks wears none, names are spelled as FireRed spells
/// them, and the files' own words are said plainly.
const SAID_OTHERWISE: [(&str, &str); 17] = [
    ("Rocket M", "Rocket Grunt"), ("Rocket F", "Rocket Grunt"),
    ("Mew Truck", ""), ("Mew Truck Tail", ""), ("Mew Gate", ""), ("Mew Switch", ""), ("Remaker Desk", ""), ("Seagallop", ""), ("SS Anne", ""),
    ("Ho Oh", "Ho-Oh"), ("Mr Fuji", "Mr. Fuji"), ("Prof Oak", "Prof. Oak"), ("Lt Surge", "Lt. Surge"),
    ("MG Deliveryman", "Man"), ("GBA Kid", "Boy"), ("Trainer Tower Dude", "Man"), ("Union Room Receptionist", "Receptionist"),
];

#[cfg(test)]
mod speaker_tag_tests {
    use super::*;

    /// BUG-5e1a7b93: the box read the picture file's name (WOMAN 2 over SELPHY's first words).
    #[test]
    fn no_speaker_s_tag_ends_in_a_number_or_a_lone_letter() {
        let world = World::load(&game_data("world.json")).unwrap();
        for n in world.maps.iter().flat_map(|m| &m.npcs) {
            let last = n.name.rsplit(' ').next().unwrap_or("");
            assert!(n.name.is_empty() || (last.len() > 1 && !last.chars().any(|c| c.is_ascii_digit())), "{} {}: {:?}", n.script, n.graphics, n.name);
        }
        assert_eq!(speaker_tag("Woman 2", "FiveIsland_ResortGorgeous_House_EventScript_Selphy"), "Selphy");
        assert_eq!(speaker_tag("Woman 2", "Route1_EventScript_Woman"), "Woman");
        assert_eq!(speaker_tag("Old Man 1", "x"), "Old Man");
        assert_eq!(speaker_tag("Rocket F", "x"), "Rocket Grunt");
        assert_eq!(speaker_tag("Tuber M Water", "x"), "Tuber");
        assert_eq!(speaker_tag("Black Belt", "x"), "Black Belt");
    }

    #[test]
    fn the_3d_remaker_s_box_reads_who_he_is_and_his_desk_none() {
        assert_eq!(speaker_tag("WORKER M", "OwnScene_GameFreak_Remaker"), "3D REMAKER");
        assert_eq!(speaker_tag("Worker M", "OwnScene_GameFreak_Remaker"), "3D Remaker");
        assert_eq!(speaker_tag("Remaker Desk", "OwnScene_GameFreak_Desk"), "");
    }

    /// A person drawn by a variable (FireRed's `OBJ_EVENT_GFX_VAR_0` and on) has no name of his own: the speaker's tag over the old
    /// man's lines in Viridian read the variable's name.
    #[test]
    fn a_person_drawn_by_a_variable_gives_no_speaker_s_tag() {
        let world = World::load(&game_data("world.json")).unwrap();
        let named: Vec<&str> = world.maps.iter().flat_map(|m| &m.npcs).map(|n| n.name.as_str()).filter(|n| n.starts_with("Var ")).collect();
        assert!(named.is_empty(), "{named:?}");
        let old = world.map("viridian").npcs.iter().find(|n| n.script == "ViridianCity_EventScript_TutorialOldMan").expect("the old man").clone();
        let mut game = Game::new(&world, "viridian");
        game.field_scripts = true;
        game.interact_at(&world, old.at);
        assert_eq!(game.pending_script, Some((old.script.clone(), String::new())), "no tag, not the variable's name");
    }
}
