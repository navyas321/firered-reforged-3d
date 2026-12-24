//! "How far you can go today" in the README (design README-what-it-must-say.md section 5, D-90), worked
//! out from the game's own data and rules, never written from memory:
//! - walk around: every map a player reaches on foot from the bedroom with the library's movement rules
//!   (collision, ledges, doors, warps, map connections, people standing in the way; story scripts off:
//!   a measure of the map, not of how the game is played);
//! - Let's Go scenery: the maps the Let's Go field importer fits (tools/letsgo/import_letsgo_field.py);
//! - wild battles: the game's own readiness check for wild Pokémon (roam::roamable with battle_ready);
//! - buildings: the area's indoor maps, and whether they can be walked into;
//! - story: what of FireRed's story plays there, shown only when the automatic play test has played it through: every
//!   leg of the play test that plays the area's story is `reached` in playtest-results.json (tools/playtest.ps1 -Publish);
//!   an area whose story is in the game and not yet played through says so;
//! - rooms: how many of the area's indoor maps the room builder makes from Let's Go's furniture (crate::furniture_plan::built);
//! - state (the owner, 2026-12-01, BL-3201): an area is Done only with all three (the story played through there, every
//!   outdoor map wears Let's Go's scenery, every room is built), Partly done with some of them, Not done with none.
//!   The README's table shows the state, the story, the scenery, the rooms and the wild battles; walking and
//!   entering buildings stay in the facts file.
//! The facts go to docs/how-far-you-can-go.json; the test fails when that file or the README's table
//! differs from what the game says. Run with FR3D_WRITE_FACTS=1 to write both, then read the diff.
use firered_native_prototype::{Cell, Game, Input, World, battle, core, encounter, roam};
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};

/// The areas in story order, and which maps belong to each ("The rest of Kanto" takes every map no other area names). The
/// Sevii Islands and the way to the League have rows of their own, so the table shows each part of the story the play test has
/// reached and each it has not.
const AREAS: [(&str, &[&str]); 18] = [
    ("Pallet Town", &["pallet", "home", "bedroom", "rival_home", "lab"]),
    ("Route 1", &["route1"]),
    ("Viridian City", &["viridian", "viridian_*"]),
    ("Route 22", &["route22", "route22_*"]),
    ("Route 2", &["route2", "route2_*"]),
    ("Viridian Forest", &["viridian_forest"]),
    ("Pewter City", &["pewter", "pewter_*"]),
    ("Route 3", &["route3"]),
    ("Mt. Moon", &["mt_moon_*"]),
    ("Route 4", &["route4", "route4_*"]),
    ("Cerulean City", &["cerulean", "cerulean_*"]),
    ("Route 24 and Route 25", &["route24", "route25", "route25_*"]),
    ("Route 5 and Route 6", &["route5", "route5_*", "route6", "route6_*", "underground_path_north_entrance", "underground_path_tunnel", "underground_path_south_entrance"]),
    ("Vermilion City", &["vermilion", "vermilion_*", "ssanne_*"]),
    ("The rest of Kanto", &[]),
    ("One, Two and Three Island", &["one_island*", "two_island*", "three_island*", "three_isle_port", "kindle_road*", "mt_ember_*", "treasure_beach",
        "cape_brink*", "bond_bridge", "berry_forest"]),
    ("Route 23, Victory Road and the Indigo Plateau", &["route23", "victory_road_*", "indigo_*", "league_*", "hall_of_fame"]),
    ("The rest of the Sevii Islands", &["four_island*", "icefall_cave_*", "five_island*", "five_isle_meadow", "memorial_pillar", "water_labyrinth",
        "resort_gorgeous*", "lost_cave_*", "rocket_warehouse", "water_path*", "ruin_valley", "green_path", "outcast_island", "altering_cave",
        "pattern_bush", "dotted_hole_*", "six_island*", "seven_island*", "trainer_tower_*", "sevault_canyon*", "tanoby_*", "navel_rock_*",
        "birth_island_*"]),
];

/// The story written for each area: NEW GAME plays FireRed's story from Oak's welcome on, and a line says where it
/// ends for now (0.13.0). Changes with the story work (BL-2872). The README shows it only once the play test has
/// played it through (`story`).
fn story_written(area: &str) -> &'static str {
    match area {
        "Pallet Town" => "Oak's welcome, your first Pokémon and your rival",
        "Viridian City" => "OAK's PARCEL",
        "Route 22" => "Your rival",
        "Viridian Forest" => "Its trainers",
        "Pewter City" => "Brock and the BOULDERBADGE",
        "Mt. Moon" => "TEAM ROCKET and the fossils",
        "Cerulean City" => "Your rival, Misty and the CASCADEBADGE",
        "Route 5 and Route 6" => "The Rocket behind the robbed house and the Underground Path",
        "Vermilion City" => "The S.S. ANNE, CUT, LT. SURGE and the THUNDERBADGE",
        "Route 24 and Route 25" => "NUGGET BRIDGE and BILL",
        "The rest of Kanto" => "The POKéMON TOWER, Silph Co. and the badges from ERIKA's to GIOVANNI's",
        "One, Two and Three Island" => "The METEORITE, LOSTELLE and Mt. Ember's MOLTRES",
        "Route 23, Victory Road and the Indigo Plateau" => "Victory Road, the Elite Four and the Hall of Fame",
        "The rest of the Sevii Islands" => "The RUBY and the SAPPHIRE",
        "Route 1" | "Route 2" | "Route 3" | "Route 4" => "Yes",
        _ => "Not yet",
    }
}

/// What the README's story column says for an area whose story is in the game and not yet played through by the play test.
const NOT_PLAYED: &str = "Not played through yet";

/// The play test's legs that play each area's story (design/PLAYTEST-0.18.0.md section 1; the beats of src/story_smoke*.rs).
/// Cerulean City's rival waits at the NUGGET BRIDGE, the first beat of K05 (story_smoke_thunder.rs); Vermilion City is reached at K05's end and its gym is K06's. An area with no story has no leg.
fn legs(area: &str) -> &'static [&'static str] {
    match area {
        "Pallet Town" | "Route 1" | "Viridian City" => &["K01"],
        "Route 22" | "Route 2" | "Viridian Forest" | "Pewter City" => &["K02"],
        "Route 3" | "Mt. Moon" | "Route 4" => &["K03"],
        "Cerulean City" => &["K04", "K05"],
        "Route 24 and Route 25" | "Route 5 and Route 6" => &["K05"],
        "Vermilion City" => &["K05", "K06"],
        "The rest of Kanto" => &["K07", "K08", "K09", "K10", "K11", "K12", "K13", "K14", "K15", "K16", "K17", "K18"],
        "One, Two and Three Island" => &["S01", "S02", "S03"],
        "Route 23, Victory Road and the Indigo Plateau" => &["K19", "K20"],
        // After the credits: the RUBY and the SAPPHIRE (P02 to P08), the Trainer Tower (P11), Navel Rock and Birth Island (P13).
        "The rest of the Sevii Islands" => &["P02", "P03", "P04", "P05", "P06", "P07", "P08", "P11", "P13"],
        _ => &[],
    }
}

/// The play test's result as published in the repo (rust-prototype/playtest-results.json, written by tools/playtest.ps1
/// -Publish): each leg's and check's state (reached, bug, owes, not-run), by id. Its rows must be the route's legs and checks
/// as they are now (rust-prototype/playtest-route.json). A leg reached stays reached (D-1033: a leg proven once stays proven): where the route's
/// proofs for it changed after the run, the row's own `proof_older_than` field says so, and its state is not touched.
fn play_test() -> HashMap<String, String> {
    let read = |name: &str| -> serde_json::Value {
        let text = std::fs::read_to_string(root().join(name)).unwrap_or_else(|e| panic!("rust-prototype/{name}: {e}"));
        serde_json::from_str(&text).unwrap_or_else(|e| panic!("rust-prototype/{name} is not JSON: {e}"))
    };
    let doc = read("playtest-results.json");
    let route = read("playtest-route.json");
    let legs = route["legs"].as_array().expect("playtest-route.json has its legs");
    let checks = route["checks"].as_array().expect("playtest-route.json has its checks");
    let rows = doc["rows"].as_array().expect("playtest-results.json has its rows");
    let want: Vec<&str> = legs.iter().chain(checks).map(|r| r["id"].as_str().expect("a route row's id")).collect();
    let have: Vec<&str> = rows.iter().map(|r| r["id"].as_str().expect("a row's id")).collect();
    assert_eq!(have, want, "playtest-results.json's rows are not playtest-route.json's legs and checks (tools/playtest.ps1 -Publish)");
    rows.iter()
        .map(|r| {
            let id = r["id"].as_str().expect("a row's id");
            let state = r["state"].as_str().expect("a row's state");
            // D-1033: a proof change never rewrites the result: a reached leg is reached (`proof_older_than`, where the table has it, says its proofs are older than a named change).
            (id.to_string(), state.to_string())
        })
        .collect()
}

/// An area's story is played through when the play test reached every leg that plays it.
fn played(area: &str, results: &HashMap<String, String>) -> bool {
    let legs = legs(area);
    !legs.is_empty() && legs.iter().all(|l| results.get(*l).map(String::as_str) == Some("reached"))
}

/// The README's story column: the story written for the area once the play test has played it through.
fn story(area: &str, results: &HashMap<String, String>) -> &'static str {
    match story_written(area) {
        "Not yet" => "Not yet",
        _ if !played(area, results) => NOT_PLAYED,
        text => text,
    }
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

fn in_area(id: &str, patterns: &[&str]) -> bool {
    patterns.iter().any(|p| match p.strip_suffix('*') {
        Some(prefix) => id.starts_with(prefix) && id != "viridian_forest" && !id.starts_with("cerulean_cave_"),
        None => id == *p,
    })
}

fn area_of(id: &str) -> &'static str {
    AREAS.iter().find(|(_, maps)| in_area(id, maps)).map_or("The rest of Kanto", |(name, _)| name)
}

/// Every map reached on foot from the bedroom.
fn reached(world: &World) -> BTreeSet<String> {
    let start = Game::new(world, "bedroom");
    let mut seen: HashSet<(String, Cell, u8)> = HashSet::new();
    let mut maps = BTreeSet::new();
    let mut queue = VecDeque::new();
    seen.insert((start.map.clone(), start.position, start.elevation));
    queue.push_back(start);
    while let Some(g) = queue.pop_front() {
        maps.insert(g.map.clone());
        for d in [Cell(0, -1), Cell(0, 1), Cell(-1, 0), Cell(1, 0)] {
            let mut n = g.clone();
            n.facing = d;
            let (map, at) = (n.map.clone(), n.position);
            for _ in 0..60 {
                n.tick(world, Input { direction: Some(d), run: false, interact: false });
                if (n.map != map || n.position != at) && !n.busy() {
                    break;
                }
            }
            for _ in 0..60 {
                if !n.busy() {
                    break;
                }
                n.tick(world, Input::default());
            }
            if n.map == map && n.position == at {
                continue;
            }
            n.dialogue = None;
            if seen.insert((n.map.clone(), n.position, n.elevation)) {
                queue.push_back(n);
            }
        }
    }
    maps
}

/// The maps the Let's Go field importer fits scenery to (the keys of its MAPS table), but the cave floors it has no Let's Go row for
/// (its NO_LETSGO_ROW table: Seafoam Islands B4F and Cerulean Cave B1F draw from the kit as a cave floor without a model).
fn fitted() -> BTreeSet<String> {
    let text = std::fs::read_to_string(root().join("tools/letsgo/import_letsgo_field.py")).expect("the field importer").replace('\r', "");
    let keys = |start: &str, value: &str| -> BTreeSet<String> {
        let table = &text[text.find(start).unwrap_or_else(|| panic!("the importer's {start}"))..];
        let table = &table[..table.find("\n}\n").expect("the table's end")];
        table.lines().filter_map(|l| l.strip_prefix("    '").and_then(|r| r.split_once(value)).map(|(k, _)| k.to_string())).collect()
    };
    let rowless = keys("NO_LETSGO_ROW = {", "': ");
    assert!(!rowless.is_empty(), "the importer's NO_LETSGO_ROW is read");
    keys("MAPS = {", "': dict(").into_iter().filter(|m| !rowless.contains(m)).collect()
}

/// The Sevii maps the Let's Go field importer makes by rule from a donor's Let's Go pieces, having no Let's Go model of their own
/// (import_letsgo_field.py sevii_made: SV-A's caves and SV-B's islands): a Sevii map section's outdoor map with no row of the MAPS table,
/// either with no sky (a cave) or on an island tileset. The sets are read from tools/letsgo/stand_in.py, as `fitted` reads the table.
fn made_by_rule(world: &World, fitted: &BTreeSet<String>) -> BTreeSet<String> {
    let text = std::fs::read_to_string(root().join("tools/letsgo/stand_in.py")).expect("tools/letsgo/stand_in.py").replace('\r', "");
    let set = |name: &str| -> BTreeSet<String> {
        let at = text.find(&format!("\n{name} = ")).unwrap_or_else(|| panic!("stand_in.py has no {name}"));
        let body = &text[at..];
        let body = &body[..body.find(')').expect("the set's closing bracket")];
        body.split('\'').skip(1).step_by(2).map(str::to_string).collect()
    };
    let (sections, sky, islands) = (set("SEVII_MAPSECS"), set("SKY_TILESETS"), set("ISLAND_TILESETS"));
    assert!(!sections.is_empty() && !sky.is_empty() && !islands.is_empty(), "stand_in.py's Sevii sets are read");
    world
        .maps
        .iter()
        .filter(|m| !m.indoor && sections.contains(&m.region_section) && !fitted.contains(&m.id))
        .filter(|m| m.tilesets.get(1).is_some_and(|t| !sky.contains(t) || islands.contains(t)))
        .map(|m| m.id.clone())
        .collect()
}

fn all_some_none(n: usize, of: usize, all: &str, some: &str, none: &str) -> String {
    if of > 0 && n == of { all } else if n > 0 { some } else { none }.to_string()
}

/// BL-3201, one rule for every area: Done needs the story played through, the scenery on every outdoor map and every room built;
/// an area with none of the three is Not done; anything between is Partly done.
fn state(story: bool, fitted: usize, outdoors: usize, built: usize, rooms: usize) -> &'static str {
    if story && fitted == outdoors && built == rooms {
        "Done"
    } else if story || fitted > 0 || built > 0 {
        "Partly done"
    } else {
        "Not done"
    }
}

#[test]
fn an_area_is_done_only_with_its_story_its_scenery_and_every_room() {
    assert_eq!(state(true, 1, 1, 0, 0), "Done", "a route with no buildings");
    assert_eq!(state(true, 1, 1, 4, 4), "Done");
    assert_eq!(state(true, 1, 1, 2, 4), "Partly done", "a room not built");
    assert_eq!(state(true, 0, 1, 0, 0), "Partly done", "the story alone");
    assert_eq!(state(false, 1, 1, 4, 4), "Partly done", "no story");
    assert_eq!(state(false, 0, 1, 0, 3), "Not done");
    // An area with nothing outdoors has no scenery to wait for, as one with no buildings has no rooms to wait for.
    assert_eq!(state(true, 0, 0, 1, 1), "Done", "rooms only, all built");
    // The scenery alone, with no story yet, is some of it: Partly done.
    assert_eq!(state(false, 1, 1, 0, 0), "Partly done", "the scenery alone");
}

/// The Sevii rows read the islands as the game draws and plays them: a Sevii cave or island the importer makes by rule from Let's Go's
/// pieces wears Let's Go's look, a cave floor with no Let's Go row is not fitted, and a Sevii
/// map's wild tables are found by its FireRed name, as the game's own step encounters find them.
#[test]
fn the_sevii_rows_read_the_look_by_rule_and_the_wild_tables_by_their_firered_name() {
    let world = World::load(&firered_native_prototype::game_data("world.json")).expect("data/world.json (run the importers)");
    let fitted = fitted();
    assert!(!fitted.contains("seafoam_islands_b4f") && !fitted.contains("cerulean_cave_b1f"), "the cave floors with no Let's Go row are fitted");
    assert!(fitted.contains("seafoam_islands_b3f"), "a cave floor with its row is not fitted");
    let by_rule = made_by_rule(&world, &fitted);
    // Berry Forest and Pattern Bush are made by rule too since 1.3.2 (their tilesets join stand_in.ISLAND_TILESETS: Let's Go's forest floor, the islands' paths and cliffs).
    for id in ["kindle_road", "icefall_cave_1f", "five_island", "lost_cave_room1", "berry_forest", "pattern_bush"] {
        assert!(by_rule.contains(id), "{id} is made by rule and its look is not counted");
    }
    for id in ["route1", "one_island_center"] {
        assert!(!by_rule.contains(id), "{id} is counted as made by rule");
    }
    let wild = encounter::Data::source();
    let land = |id: &str| wild.encounters.get(&firered_native_prototype::fishing::table_key(&world, id)).and_then(|e| e.land.as_ref()).is_some();
    assert!(wild.encounters.get("kindle_road").is_none(), "the wild tables are named by the world's ids, so the name rule is not needed");
    assert!(land("kindle_road") && land("icefall_cave_1f"), "a Sevii map's land table is not found by its FireRed name");
}

/// One area's facts, in the README's words.
struct Row {
    area: String,
    state: String,
    story: String,
    scenery: String,
    rooms: String,
    battles: String,
    walk: String,
    buildings: String,
}

/// One row per area, in the README's words.
fn facts() -> Vec<Row> {
    let world = World::load(&firered_native_prototype::game_data("world.json")).expect("data/world.json (run the importers)");
    let (core, battle, wild) = (core::Data::source(), battle::Data::source(), encounter::Data::source());
    let reached = reached(&world);
    let fitted = fitted();
    let by_rule = made_by_rule(&world, &fitted);
    let results = play_test();
    AREAS
        .iter()
        .map(|(area, _)| {
            let maps: Vec<_> = world.maps.iter().filter(|m| area_of(&m.id) == *area).collect();
            let outdoors: Vec<_> = maps.iter().filter(|m| !m.indoor).collect();
            let buildings: Vec<_> = maps.iter().filter(|m| m.indoor).collect();
            let walked = outdoors.iter().filter(|m| reached.contains(&m.id)).count();
            let walk = all_some_none(walked, outdoors.len(), "Yes", "Most of it", "Not yet");
            // A Sevii map made by rule from Let's Go's pieces wears Let's Go's look too (it has no Let's Go model of its own).
            let with_scenery = outdoors.iter().filter(|m| fitted.contains(&m.id) || by_rule.contains(&m.id)).count();
            let scenery = all_some_none(with_scenery, outdoors.len(), "Yes", "In part", "Not yet");
            let built = buildings.iter().filter(|m| crate::furniture_plan::built(m)).count();
            let rooms_built = match (built, buildings.len()) {
                (_, 0) => "No buildings".to_string(),
                (0, _) => "Not yet".to_string(),
                (b, n) if b == n => format!("All {n}"),
                (b, n) => format!("{b} of {n}"),
            };
            let state = state(played(area, &results), with_scenery, outdoors.len(), built, buildings.len()).to_string();
            // A map's wild tables are found by its FireRed name (fishing::table_key), as the game's step encounters find them: a Sevii map's
            // id is not its table's name ("kindle_road", "one_island_kindle_road").
            let tables: Vec<_> = outdoors
                .iter()
                .filter_map(|m| wild.encounters.get(&firered_native_prototype::fishing::table_key(&world, &m.id)).and_then(|e| e.land.as_ref()).map(|t| (m.id.as_str(), t)))
                .collect();
            let ready = tables.iter().filter(|(id, t)| roam::roamable(id, Some(t), |k, lo, hi| roam::battle_ready(&core, &battle, k, lo, hi))).count();
            let battles = if tables.is_empty() { "No wild Pokémon".to_string() } else { all_some_none(ready, tables.len(), "Yes", "In part", "Not yet") };
            let entered = buildings.iter().filter(|m| reached.contains(&m.id)).count();
            let has = |what: &str| buildings.iter().any(|m| m.name.contains(what) && reached.contains(&m.id));
            let inside = match (entered, has("Pokémon Center"), has("Mart")) {
                (0, ..) if buildings.is_empty() => "None".to_string(),
                (0, ..) => "Not yet".to_string(),
                (_, true, true) => "Yes, with a Pokémon Center and Mart".to_string(),
                (_, true, false) => "Yes, with a Pokémon Center".to_string(),
                _ => "Yes".to_string(),
            };
            Row { area: area.to_string(), state, story: story(area, &results).to_string(), scenery, rooms: rooms_built, battles, walk, buildings: inside }
        })
        .collect()
}

fn table(rows: &[Row]) -> String {
    let mut t = String::from("| Area | State | Story | Let's Go scenery | Rooms built | Wild battles |\n|---|---|---|---|---|---|\n");
    for r in rows {
        t += &format!("| {} | {} | {} | {} | {} | {} |\n", r.area, r.state, r.story, r.scenery, r.rooms, r.battles);
    }
    t
}

#[test]
fn the_readme_says_how_far_you_can_go_as_the_game_does() {
    let rows = facts();
    // The README's sentence under the table ("every place from Pallet Town to Vermilion City is reached on foot from your bedroom") holds
    // while this does; the walking facts themselves stay in the facts file. The areas before "The rest of Kanto" only: the places across
    // the sea take SURF, the Sevii Islands are reached by ferry, and the League lies past the badge guards.
    for r in rows.iter().take_while(|r| r.area != "The rest of Kanto") {
        assert_eq!(r.walk, "Yes", "{} cannot be walked whole, and the README's sentence under the table says it can", r.area);
    }
    let want = table(&rows);
    let json = serde_json::to_string_pretty(
        &rows
            .iter()
            .map(|r| {
                serde_json::json!({ "area": r.area, "state": r.state, "story": r.story, "lets_go_scenery": r.scenery, "rooms_built": r.rooms,
                    "wild_battles": r.battles, "walk_around": r.walk, "buildings": r.buildings })
            })
            .collect::<Vec<_>>(),
    )
    .unwrap()
        + "\n";
    let repo = root().join("..");
    let facts_file = repo.join("docs/how-far-you-can-go.json");
    let readme_file = repo.join("README.md");
    let readme = std::fs::read_to_string(&readme_file).unwrap().replace("\r\n", "\n");
    let start = readme.find("| Area | State |").expect("the README's table");
    let end = start + readme[start..].find("\n\n").expect("a blank line after the table") + 1;
    if std::env::var("FR3D_WRITE_FACTS").is_ok() {
        std::fs::write(&facts_file, &json).unwrap();
        std::fs::write(&readme_file, format!("{}{}{}", &readme[..start], want, &readme[end..])).unwrap();
        return;
    }
    let have_json = std::fs::read_to_string(&facts_file).unwrap_or_default().replace("\r\n", "\n");
    assert_eq!(have_json, json, "docs/how-far-you-can-go.json differs from the game: run with FR3D_WRITE_FACTS=1 and read the diff");
    assert_eq!(&readme[start..end], want, "the README's table differs from the game: run with FR3D_WRITE_FACTS=1 and read the diff");
}

/// The README's box at the top says how far the game is BUILT: to the last town the story plays in (the owner,
/// 2026-12-01, BL-3201: "only says the game is built up until pewter city (or wherever else the story ends)
/// instead of all the way to fuchsia"). It comes from the same facts as the table, and the town must be one a
/// player walks to, so the box cannot go stale (it said "Pallet Town, Route 1 and Viridian City" from 0.2.0 to
/// 0.5.0, and "to Fuchsia City" while the story ended in Pewter City).
#[test]
fn the_readme_box_names_how_far_the_game_is_built() {
    let world = World::load(&firered_native_prototype::game_data("world.json")).expect("data/world.json (run the importers)");
    let reached = reached(&world);
    // The towns in the order the road reaches them: the box names the last one the story plays in.
    let towns = [
        ("pallet", "Pallet Town"),
        ("viridian", "Viridian City"),
        ("pewter", "Pewter City"),
        ("cerulean", "Cerulean City"),
        ("vermilion", "Vermilion City"),
        ("lavender", "Lavender Town"),
        ("celadon", "Celadon City"),
        ("fuchsia", "Fuchsia City"),
    ];
    let (id, town) = towns.iter().rev().find(|(_, name)| story_written(name) != "Not yet").expect("the story plays in Pallet Town");
    assert!(reached.contains(*id), "{town} has a story and cannot be walked to");
    let want = format!("The game is built from Pallet Town to {town}");
    let readme = std::fs::read_to_string(root().join("../README.md")).unwrap();
    // The opening line that says so (the box was folded into it, 2026-12-05); a later town is not named in it, by its full name or its first word
    // ("to Fuchsia").
    let line = readme.lines().find(|l| l.contains(&want)).unwrap_or_else(|| panic!("the README's opening should say: {want}"));
    for (_, later) in towns.iter().skip_while(|(_, name)| name != town).skip(1) {
        let short = later.split(' ').next().unwrap_or(later);
        assert!(!line.contains(short), "the README's opening names {later}, where the story does not play yet");
    }
}

/// The README's table and the facts file call an area's story played only when the automatic play test reached every leg
/// that plays it (rust-prototype/playtest-results.json, written by tools/playtest.ps1 -Publish). Read from the two files
/// themselves, so a hand edit of either is caught as well as the generator.
#[test]
fn the_readme_calls_no_story_played_that_the_play_test_has_not_reached() {
    let results = play_test();
    let repo = root().join("..");
    let mut claims: Vec<(&str, String, String)> = Vec::new();
    let facts_text = std::fs::read_to_string(repo.join("docs/how-far-you-can-go.json")).expect("docs/how-far-you-can-go.json");
    let facts: serde_json::Value = serde_json::from_str(&facts_text).expect("the facts file is JSON");
    for row in facts.as_array().expect("the facts file is a list of areas") {
        claims.push(("docs/how-far-you-can-go.json", row["area"].as_str().expect("an area").to_string(), row["story"].as_str().expect("its story").to_string()));
    }
    let readme = std::fs::read_to_string(repo.join("README.md")).unwrap().replace("\r\n", "\n");
    let start = readme.find("| Area | State |").expect("the README's table");
    let end = start + readme[start..].find("\n\n").expect("a blank line after the table");
    for line in readme[start..end].lines().skip(2) {
        let cells: Vec<&str> = line.split('|').map(str::trim).collect();
        assert!(cells.len() >= 4, "a row of the README's table has no story column: {line}");
        claims.push(("README.md", cells[1].to_string(), cells[3].to_string()));
    }
    // Each file names every area exactly once, in AREAS' order.
    let names: Vec<&str> = AREAS.iter().map(|(name, _)| *name).collect();
    for file in ["docs/how-far-you-can-go.json", "README.md"] {
        let listed: Vec<&str> = claims.iter().filter(|(f, _, _)| *f == file).map(|(_, area, _)| area.as_str()).collect();
        assert_eq!(listed, names, "{file} does not list the areas of AREAS, each once and in order");
    }
    for (file, area, story) in claims {
        if story == "Not yet" || story == NOT_PLAYED {
            continue;
        }
        let legs = legs(&area);
        assert!(!legs.is_empty(), "{file} says {area}'s story plays (\"{story}\"), and no leg of the play test plays it");
        for leg in legs {
            let state = results.get(*leg).map_or("missing", String::as_str);
            assert_eq!(state, "reached", "{file} says {area}'s story plays (\"{story}\"), and the play test's leg {leg} is {state} in playtest-results.json");
        }
    }
}

/// The owner's wording (2026-11-29, D-110): the README, the release notes and Setup's welcome each say that
/// the game is a remake made from scratch, so a later rewrite of any of them cannot drop it unnoticed.
#[test]
fn the_readme_the_release_notes_and_setup_say_it_is_made_from_scratch() {
    let repo = root().join("..");
    let readme = std::fs::read_to_string(repo.join("README.md")).unwrap();
    let opening: String = readme.lines().take(3).collect::<Vec<_>>().join("\n");
    assert!(opening.contains("remade from scratch"), "the README's first sentence should say \"remade from scratch\"");
    assert!(readme.contains("**Made from scratch.**"), "\"What makes it special\" should say \"Made from scratch.\"");
    for file in [".github/release/NOTES.md", "installer/src/ui.rs"] {
        let text = std::fs::read_to_string(repo.join(file)).unwrap();
        assert!(text.contains("remade from scratch"), "{file} should say \"remade from scratch\"");
    }
}

/// The README's pictures (the owner, 2026-12-08): apart from the hero at the top, every picture sits in the
/// "A look at the game" grid, two to a row, so the grid stays even. The Trainer Card hung under its bullet and
/// Setup's welcome in the Install section before they were moved into the grid.
#[test]
fn every_readme_picture_but_the_hero_is_in_the_grid_two_to_a_row() {
    let readme = std::fs::read_to_string(root().join("../README.md")).unwrap();
    let pictures = |text: &str| text.matches("docs/screenshots/").count();
    let first_heading = readme.find("\n## ").expect("the README has headings");
    let top = &readme[..first_heading];
    assert_eq!(pictures(top), 1, "the README's top should hold the hero picture and no other");
    assert!(top.contains("docs/screenshots/readme-hero.jpg"), "the picture at the README's top should be the hero, docs/screenshots/readme-hero.jpg");
    let heading = readme.find("## A look at the game").expect("the README has \"## A look at the game\"");
    let start = heading + readme[heading..].find("<table>").expect("\"A look at the game\" is a table");
    let len = readme[start..].find("</table>").expect("\"A look at the game\"'s table is closed");
    let grid = &readme[start..start + len];
    let in_grid = pictures(grid);
    assert_eq!(in_grid, 8, "the \"A look at the game\" grid holds the eight pictures (D-1149)");
    // The Trainer Card and Setup's welcome stand as a pair under the grid, outside the eight (D-1149).
    let after = &readme[start + len + "</table>".len()..];
    let pair_start = after.find("<table>").expect("the Trainer Card and Setup pair stands under the grid");
    let pair_len = after[pair_start..].find("</table>").expect("the pair's table is closed");
    let pair = &after[pair_start..pair_start + pair_len];
    assert_eq!(pictures(pair), 2, "the pair under the grid holds the Trainer Card and Setup");
    assert!(pair.contains("trainer-card.jpg") && pair.contains("setup-welcome.jpg"), "the pair is the Trainer Card and Setup's welcome");
    assert_eq!(pictures(&readme) - 1, in_grid + 2, "every picture but the hero should be in the grid or the pair under it");
    for row in grid.split("<tr>").skip(1) {
        assert_eq!(pictures(row), 2, "each row of \"A look at the game\" should hold two pictures: {row}");
    }
}
