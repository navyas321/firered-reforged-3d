//! "How far you can go today" in the README (design README-what-it-must-say.md section 5, D-90), worked
//! out from the game's own data and rules, never written from memory:
//! - walk around: every map a player reaches on foot from the bedroom with the library's movement rules
//!   (collision, ledges, doors, warps, map connections, people standing in the way; story scripts off, as
//!   the game ships);
//! - Let's Go scenery: the maps the Let's Go field importer fits (tools/letsgo/import_letsgo_field.py);
//! - wild battles: the game's own readiness check for wild Pokémon (roam::roamable with battle_ready);
//! - buildings: the area's indoor maps, and whether they can be walked into;
//! - story: how far the story runs (one line; the quick start is the only story the game plays today).
//! The facts go to docs/how-far-you-can-go.json; the test fails when that file or the README's table
//! differs from what the game says. Run with FR3D_WRITE_FACTS=1 to write both, then read the diff.
use firered_native_prototype::{Cell, Game, Input, World, battle, core, encounter, roam};
use std::collections::{BTreeSet, HashSet, VecDeque};
use std::path::{Path, PathBuf};

/// The areas in story order, and which maps belong to each (the last one takes every other map).
const AREAS: [(&str, &[&str]); 11] = [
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
    ("The rest of Kanto", &[]),
];

/// The story the game plays today, by area: NEW GAME plays FireRed's story from Oak's welcome to the
/// BOULDERBADGE (0.10.0), and a line on Route 3 says where it ends for now. Changes with the story work (BL-2872).
fn story(area: &str) -> &'static str {
    match area {
        "Pallet Town" => "Oak's welcome, your first Pokémon and your rival",
        "Viridian City" => "OAK's PARCEL",
        "Route 22" => "Your rival",
        "Viridian Forest" => "Its trainers",
        "Pewter City" => "Brock and the BOULDERBADGE",
        "Route 1" | "Route 2" => "Yes",
        _ => "Not yet",
    }
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

fn in_area(id: &str, patterns: &[&str]) -> bool {
    patterns.iter().any(|p| match p.strip_suffix('*') {
        Some(prefix) => id.starts_with(prefix) && id != "viridian_forest",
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

/// The maps the Let's Go field importer fits scenery to (the keys of its MAPS table).
fn fitted() -> BTreeSet<String> {
    let text = std::fs::read_to_string(root().join("tools/letsgo/import_letsgo_field.py")).expect("the field importer").replace('\r', "");
    let table = &text[text.find("MAPS = {").expect("its MAPS table")..];
    let table = &table[..table.find("\n}\n").expect("the table's end")];
    table
        .lines()
        .filter_map(|l| l.strip_prefix("    '").and_then(|r| r.split_once("': dict(")).map(|(k, _)| k.to_string()))
        .collect()
}

fn all_some_none(n: usize, of: usize, all: &str, some: &str, none: &str) -> String {
    if of > 0 && n == of { all } else if n > 0 { some } else { none }.to_string()
}

/// One row per area, in the README's words.
fn facts() -> Vec<[String; 6]> {
    let world = World::load(&root().join("data/world.json")).expect("data/world.json (run the importers)");
    let (core, battle, wild) = (core::Data::source(), battle::Data::source(), encounter::Data::source());
    let reached = reached(&world);
    let fitted = fitted();
    AREAS
        .iter()
        .map(|(area, _)| {
            let maps: Vec<_> = world.maps.iter().filter(|m| area_of(&m.id) == *area).collect();
            let outdoors: Vec<_> = maps.iter().filter(|m| !m.indoor).collect();
            let buildings: Vec<_> = maps.iter().filter(|m| m.indoor).collect();
            let walked = outdoors.iter().filter(|m| reached.contains(&m.id)).count();
            let walk = all_some_none(walked, outdoors.len(), "Yes", "Most of it", "Not yet");
            let scenery = all_some_none(outdoors.iter().filter(|m| fitted.contains(&m.id)).count(), outdoors.len(), "Yes", "In part", "Not yet");
            let tables: Vec<_> = outdoors.iter().filter_map(|m| wild.encounters.get(&m.id).and_then(|e| e.land.as_ref()).map(|t| (m.id.as_str(), t))).collect();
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
            [area.to_string(), walk, scenery, battles, inside, story(area).to_string()]
        })
        .collect()
}

fn table(rows: &[[String; 6]]) -> String {
    let mut t = String::from("| Area | Walk around | Let's Go scenery | Wild battles | Buildings | Story |\n|---|---|---|---|---|---|\n");
    for r in rows {
        t += &format!("| {} |\n", r.join(" | "));
    }
    t
}

#[test]
fn the_readme_says_how_far_you_can_go_as_the_game_does() {
    let rows = facts();
    let want = table(&rows);
    let json = serde_json::to_string_pretty(
        &rows
            .iter()
            .map(|r| serde_json::json!({ "area": r[0], "walk_around": r[1], "lets_go_scenery": r[2], "wild_battles": r[3], "buildings": r[4], "story": r[5] }))
            .collect::<Vec<_>>(),
    )
    .unwrap()
        + "\n";
    let repo = root().join("..");
    let facts_file = repo.join("docs/how-far-you-can-go.json");
    let readme_file = repo.join("README.md");
    let readme = std::fs::read_to_string(&readme_file).unwrap().replace("\r\n", "\n");
    let start = readme.find("| Area | Walk around |").expect("the README's table");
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

/// The README's box at the top names how far a player can walk and where wild battles work. Both come
/// from the game, as the table does, so the box cannot go stale either (it said "Pallet Town, Route 1 and
/// Viridian City" from 0.2.0 to 0.5.0).
#[test]
fn the_readme_box_names_the_reach_the_game_has() {
    let world = World::load(&root().join("data/world.json")).expect("data/world.json (run the importers)");
    let (core, battle, wild) = (core::Data::source(), battle::Data::source(), encounter::Data::source());
    let reached = reached(&world);
    // The towns in the order the road reaches them: the box names the last one a player can walk to.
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
    let town = towns.iter().rev().find(|(id, _)| reached.contains(*id)).map(|(_, name)| *name).expect("Pallet Town can be walked");
    // The routes by number from Route 1: the box names the last of the unbroken run whose wild Pokemon can be battled.
    let ready = |id: &str| {
        wild.encounters.get(id).and_then(|e| e.land.as_ref()).is_some_and(|t| roam::roamable(id, Some(t), |k, lo, hi| roam::battle_ready(&core, &battle, k, lo, hi)))
    };
    let last = (1..=25).take_while(|n| ready(&format!("route{n}"))).last().expect("Route 1 has wild battles");
    let want = format!("You can walk from Pallet Town to {town}, with wild battles from Route 1 to Route {last}");
    let readme = std::fs::read_to_string(root().join("../README.md")).unwrap();
    assert!(readme.contains(&want), "the README's box at the top should say: {want}");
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
