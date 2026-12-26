//! The map census (0.18.2): every map of data/world.json has what the game needs of a map, and the ones that do not are named here.
//!
//! - a PLACE NAME the HUD can show: `Map::name` (the line the field draws), not empty, printable; and the map's MAPSEC is a section the
//!   decomp names (src/data/region_map/region_map_sections.json, where the reference tree is present);
//! - a SONG the music table knows: `Map::music` is in `music::MAP_SONGS` (the files Setup renders, import_music.py), or is MUS_NONE where
//!   FireRed's own map says MUS_NONE; where the reference tree is present it also equals the number of the song the decomp's map.json names;
//! - a TOWN MAP position when FireRed gives one: a section the decomp places on the map (x, y not both 0, region_map_sections.json) is in the
//!   Kanto grid (`TownMap::cell_of`); the Sevii Islands' sections are not (their region maps are not in this game's Town Map yet);
//! - a BATTLE SCENE kind: the rule ground at the map's spawn (`Map::battle_ground`) and the far set (`battle_stage::far_set`) agree with the
//!   map's type (building, cave, or the outdoors: grass, sand, water, plain), and a map FireRed gives a gym or an Elite Four scene
//!   (battle_scene in its map.json) is a building.
//!
//! A miss is a line `map: what`, printed by map. The known cases are the three lists below, each with why; the census fails on any other
//! miss, and `the_known_lists_are_still_true` fails on a listed case that is gone (so the lists only shrink). Run `cargo test --bin firered-native-prototype map_census -- --nocapture`
//! to see the whole report.
use crate::battle_stage::{far_set, FarSet};
use crate::music::{MAP_SONGS, MUS_NONE};
use firered_native_prototype::{ground, game_data, sound_names::SONG_NAMES, Map, World};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Sections FireRed places on a Sevii Islands region map (region_map_layout_sevii_123.h, _45.h, _67.h); this game's Town Map holds Kanto only.
const SEVII_SECTIONS: [&str; 26] = [
    "MAPSEC_BIRTH_ISLAND", "MAPSEC_BOND_BRIDGE", "MAPSEC_CANYON_ENTRANCE", "MAPSEC_CAPE_BRINK", "MAPSEC_FIVE_ISLAND", "MAPSEC_FIVE_ISLE_MEADOW",
    "MAPSEC_FOUR_ISLAND", "MAPSEC_GREEN_PATH", "MAPSEC_KINDLE_ROAD", "MAPSEC_MEMORIAL_PILLAR", "MAPSEC_NAVEL_ROCK", "MAPSEC_ONE_ISLAND",
    "MAPSEC_OUTCAST_ISLAND", "MAPSEC_RESORT_GORGEOUS", "MAPSEC_RUIN_VALLEY", "MAPSEC_SEVAULT_CANYON", "MAPSEC_SEVEN_ISLAND", "MAPSEC_SIX_ISLAND",
    "MAPSEC_TANOBY_RUINS", "MAPSEC_THREE_ISLAND", "MAPSEC_THREE_ISLE_PORT", "MAPSEC_TRAINER_TOWER", "MAPSEC_TREASURE_BEACH", "MAPSEC_TWO_ISLAND",
    "MAPSEC_WATER_LABYRINTH", "MAPSEC_WATER_PATH",
];
/// Maps whose song is MUS_NONE because FireRed's map.json says MUS_NONE (data/maps/BirthIsland_Exterior and _Harbor).
const SILENT_MAPS: [&str; 2] = ["birth_island_exterior", "birth_island_harbor"];
/// The decomp's maps this game does not hold (the census reads the decomp's list where the reference tree is present): link rooms
/// (the colosseums, the Union Room, the Trade Center, the Record Corner: no cable or wireless here), the unused houses and the prototype
/// Sevii islands (FireRed's own warps never reach them).
const NOT_IN_THE_GAME: [&str; 13] = [
    "BattleColosseum_2P", "BattleColosseum_4P", "Prototype_SeviiIsle_6", "Prototype_SeviiIsle_7", "Prototype_SeviiIsle_8", "Prototype_SeviiIsle_9",
    "RecordCorner", "Route19_UnusedHouse", "Route23_UnusedHouse", "Route6_UnusedHouse", "SevenIsland_UnusedHouse", "TradeCenter", "UnionRoom",
];

type Misses = BTreeMap<String, Vec<String>>;
fn miss(m: &mut Misses, map: &str, what: impl Into<String>) {
    m.entry(map.to_string()).or_default().push(what.into());
}

/// The decomp's region sections: id -> (name, placed on the region map).
fn decomp_sections() -> Option<BTreeMap<String, (String, bool)>> {
    let text = std::fs::read_to_string(std::path::Path::new(firered_native_prototype::PROJECT_ROOT).join("reference/pokefirered/src/data/region_map/region_map_sections.json")).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    let list = v["map_sections"].as_array()?;
    let by: BTreeMap<&str, &serde_json::Value> = list.iter().filter_map(|s| s["id"].as_str().map(|i| (i, s))).collect();
    let mut out = BTreeMap::new();
    for (id, s) in &by {
        // A section with no name of its own takes the name of the one it clones (name_clone).
        let name = s["name"].as_str().or_else(|| s["name_clone"].as_str().and_then(|c| by.get(c)).and_then(|c| c["name"].as_str())).unwrap_or("");
        let placed = s["x"].as_i64().unwrap_or(0) != 0 || s["y"].as_i64().unwrap_or(0) != 0;
        out.insert((*id).to_string(), (name.to_string(), placed));
    }
    Some(out)
}

/// The decomp's map.json of a map by its source name.
fn decomp_map(source: &str) -> Option<serde_json::Value> {
    let text = std::fs::read_to_string(std::path::Path::new(firered_native_prototype::PROJECT_ROOT).join("reference/pokefirered/data/maps").join(source).join("map.json")).ok()?;
    serde_json::from_str(&text).ok()
}

fn place_names(world: &World, sections: Option<&BTreeMap<String, (String, bool)>>, out: &mut Misses) {
    for m in &world.maps {
        let name = m.name.as_str();
        if name.trim().is_empty() {
            miss(out, &m.id, "no place name");
        } else if name != name.trim() || name.chars().any(|c| c.is_control() || c == '\u{FFFD}') {
            miss(out, &m.id, format!("the place name {name:?} holds a character the HUD cannot draw"));
        }
        if let Some(sections) = sections {
            match sections.get(&m.region_section) {
                None => miss(out, &m.id, format!("section {} is not in the decomp's region_map_sections.json", m.region_section)),
                Some((n, _)) if n.is_empty() => miss(out, &m.id, format!("the decomp names no section {}", m.region_section)),
                Some(_) => {}
            }
        }
    }
}

fn songs(world: &World, out: &mut Misses) {
    let rendered: BTreeSet<u16> = MAP_SONGS.iter().map(|(n, _)| *n).collect();
    for m in &world.maps {
        if m.music == MUS_NONE {
            if !SILENT_MAPS.contains(&m.id.as_str()) {
                miss(out, &m.id, "no song (MUS_NONE) and FireRed's map has one");
            }
        } else if !rendered.contains(&m.music) {
            miss(out, &m.id, format!("song {} ({}) is not in MAP_SONGS, so Setup renders no file for it", m.music, SONG_NAMES.get(usize::from(m.music)).copied().unwrap_or("?")));
        }
        if let Some(d) = decomp_map(&m.source) {
            let named = d["music"].as_str().unwrap_or("");
            let number = SONG_NAMES.iter().position(|n| *n == named).map(|i| i as u16).unwrap_or(MUS_NONE);
            if number != m.music {
                miss(out, &m.id, format!("its song is {} but FireRed's map says {named} ({number})", m.music));
            }
        }
    }
}

fn town_map_positions(world: &World, sections: Option<&BTreeMap<String, (String, bool)>>, out: &mut Misses) {
    let Some(town) = world.town_map.as_ref() else {
        miss(out, "(world)", "the world holds no Town Map");
        return;
    };
    let Some(sections) = sections else { return };
    for m in &world.maps {
        let placed = sections.get(&m.region_section).is_some_and(|(_, p)| *p);
        if placed && town.cell_of(&m.region_section).is_none() && !SEVII_SECTIONS.contains(&m.region_section.as_str()) {
            miss(out, &m.id, format!("FireRed places {} on the region map and the Town Map has no cell for it", m.region_section));
        }
        if !placed && town.cell_of(&m.region_section).is_some() {
            miss(out, &m.id, format!("the Town Map places {} but FireRed gives it no place", m.region_section));
        }
    }
}

/// The battle scene a map gets: (the kind named for the report, a miss when the map's type and its ground disagree).
fn scene_kind(m: &Map) -> (&'static str, Option<String>) {
    let far = far_set(m);
    let g = m.battle_ground(m.spawn);
    let kind = match g {
        ground::GRASS | ground::LONG_GRASS => "grass",
        ground::SAND => "sand",
        ground::WATER | ground::POND | ground::UNDERWATER => "water",
        ground::MOUNTAIN => "mountain",
        ground::CAVE => "cave",
        ground::BUILDING => "building",
        _ => "plain",
    };
    let wrong = match m.map_type.as_str() {
        // under the open sky (a roof, a dock, a summit) the far set is out of doors whatever the type says
        "MAP_TYPE_INDOOR" if far != (if m.open_sky() { FarSet::Outdoor } else { FarSet::Room }) || g != ground::BUILDING => Some(format!("an indoor map whose scene is {kind} / {far:?}")),
        "MAP_TYPE_UNDERGROUND" if far != (if m.open_sky() { FarSet::Outdoor } else { FarSet::Cave }) || ![ground::CAVE, ground::POND, ground::BUILDING, ground::SAND, ground::GRASS].contains(&g) => Some(format!("an underground map whose scene is {kind} / {far:?}")),
        "MAP_TYPE_ROUTE" | "MAP_TYPE_TOWN" if far != FarSet::Outdoor => Some(format!("an outdoor map whose far set is {far:?}")),
        "MAP_TYPE_INDOOR" | "MAP_TYPE_UNDERGROUND" | "MAP_TYPE_ROUTE" | "MAP_TYPE_TOWN" => None,
        other => Some(format!("map type {other:?} has no battle scene")),
    };
    (kind, wrong)
}

fn scenes(world: &World, out: &mut Misses, kinds: &mut BTreeMap<&'static str, usize>) {
    for m in &world.maps {
        let (kind, wrong) = scene_kind(m);
        *kinds.entry(kind).or_default() += 1;
        if let Some(w) = wrong {
            miss(out, &m.id, w);
        }
        // A gym or an Elite Four room (FireRed's map.json battle_scene) is a building.
        if let Some(d) = decomp_map(&m.source) {
            let scene = d["battle_scene"].as_str().unwrap_or("");
            let special = ["GYM", "AGATHA", "BRUNO", "LANCE", "LORELEI"].iter().any(|s| scene.ends_with(s));
            if special && (kind != "building" || !m.indoor) {
                miss(out, &m.id, format!("FireRed gives it the scene {scene} and its scene here is {kind}"));
            }
        }
    }
}

/// Every map of the world, by what is missing; the report is by map.
fn census(world: &World) -> (Misses, String) {
    let sections = decomp_sections();
    let mut out = Misses::new();
    place_names(world, sections.as_ref(), &mut out);
    songs(world, &mut out);
    town_map_positions(world, sections.as_ref(), &mut out);
    let mut kinds = BTreeMap::new();
    scenes(world, &mut out, &mut kinds);
    // Decomp maps the world does not hold.
    if let Ok(dir) = std::fs::read_dir(std::path::Path::new(firered_native_prototype::PROJECT_ROOT).join("reference/pokefirered/data/maps")) {
        let have: BTreeSet<&str> = world.maps.iter().map(|m| m.source.as_str()).collect();
        for entry in dir.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if entry.path().join("map.json").is_file() && !have.contains(name.as_str()) && !NOT_IN_THE_GAME.contains(&name.as_str()) {
                miss(&mut out, &name, "a map of FireRed's the game does not hold");
            }
        }
    }
    let rendered: BTreeSet<u16> = MAP_SONGS.iter().map(|(n, _)| *n).collect();
    let unrendered: Vec<&str> = SONG_NAMES.iter().enumerate().filter(|(i, n)| n.starts_with("MUS_") && !rendered.contains(&(*i as u16))).map(|(_, n)| *n).collect();
    let mut report = format!(
        "{} maps; scenes {kinds:?}; {} sections placed on the Kanto Town Map grid; reference tree {}\nsongs of FireRed's table that no map plays and MAP_SONGS does not list ({}: no map needs them; the battle, fanfare and bike songs have tables of their own, and installer/recipes.json's firered_music recipes name what Setup renders): {}\n",
        world.maps.len(),
        world.town_map.as_ref().map_or(0, |t| t.grid().iter().flatten().filter(|s| s.as_str() != "MAPSEC_NONE").collect::<BTreeSet<_>>().len()),
        if sections.is_some() { "present: names, songs, positions and scenes were checked against it" } else { "absent: only the world's own data was checked" },
        unrendered.len(),
        unrendered.join(", "),
    );
    for (map, what) in &out {
        report.push_str(&format!("  {map}: {}\n", what.join("; ")));
    }
    (out, report)
}

#[test]
fn every_map_has_a_name_a_song_a_town_map_place_and_a_battle_scene() {
    let world = World::load(&game_data("world.json")).unwrap();
    let (misses, report) = census(&world);
    eprintln!("{report}");
    assert!(misses.is_empty(), "map census misses (none are known):\n{report}");
}

/// The census itself reads what it should: a map with no name, one with a song nobody renders and one on an unknown map type are each a miss.
#[test]
fn the_census_sees_a_missing_name_song_and_scene() {
    let mut world = World::load(&game_data("world.json")).unwrap();
    world.maps[0].name = String::new();
    world.maps[1].music = 1;
    world.maps[2].map_type = "MAP_TYPE_NOWHERE".into();
    let (misses, _) = census(&world);
    assert!(misses.contains_key(&world.maps[0].id) && misses.contains_key(&world.maps[1].id) && misses.contains_key(&world.maps[2].id), "{misses:?}");
}

/// The known lists hold only what is still so.
#[test]
fn the_known_lists_are_still_true() {
    let world = World::load(&game_data("world.json")).unwrap();
    let town = world.town_map.as_ref().unwrap();
    let used: BTreeSet<&str> = world.maps.iter().map(|m| m.region_section.as_str()).collect();
    for s in SEVII_SECTIONS {
        assert!(used.contains(s) && town.cell_of(s).is_none(), "{s} is no longer a section without a Kanto Town Map cell: take it off SEVII_SECTIONS");
    }
    for id in SILENT_MAPS {
        assert_eq!(world.map(id).music, MUS_NONE, "{id} has a song now: take it off SILENT_MAPS");
    }
    let have: BTreeSet<&str> = world.maps.iter().map(|m| m.source.as_str()).collect();
    for name in NOT_IN_THE_GAME {
        assert!(!have.contains(name), "{name} is in the game now: take it off NOT_IN_THE_GAME");
    }
}
