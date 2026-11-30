//! The world import keeps every object that depends on the story (design WORLD-story-objects-in-the-import.md,
//! BL-3017, step SO-a). Each count is made here straight from the original's `map.json` files and compared with
//! what `tools/import_world.py` and `tools/import_actors.py` wrote, so a silent drop fails (SO-11).
//! Needs the generated data and the pinned decomp: `python tools/import_world.py`, `python tools/import_actors.py`,
//! then `cargo test --no-default-features --locked --test story_objects`.
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const MAPS: &str = "reference/pokefirered/data/maps";

fn read(path: &Path) -> Value {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}
fn world() -> Value {
    read(Path::new("data/world.json"))
}
fn original(source: &str) -> Value {
    read(&Path::new(MAPS).join(source).join("map.json"))
}
fn list<'a>(v: &'a Value, key: &str) -> &'a Vec<Value> {
    v[key].as_array().unwrap_or_else(|| panic!("no list {key:?} (run tools/import_world.py)"))
}
fn s(v: &Value) -> String {
    match v {
        Value::String(t) => t.clone(),
        other => other.to_string(),
    }
}
fn is_clone(o: &Value) -> bool {
    o["type"] == "clone"
}

/// SO-11, test 1: per imported map and in total, objects, flagged objects, distinct flags, hidden items and
/// triggers equal a count made from the original's files (757 objects with 6 clones, 197 flagged, 141 flags on
/// the 180 maps of today).
#[test]
fn the_import_keeps_every_object_hidden_item_and_trigger() {
    let world = world();
    let (mut all, mut flagged, mut flags) = (0usize, 0usize, BTreeSet::new());
    for m in list(&world, "maps") {
        let id = s(&m["id"]);
        let o = original(&s(&m["source"]));
        let events = list(&o, "object_events");
        let placed: Vec<&Value> = events.iter().filter(|e| !is_clone(e)).collect();
        let with_flag: Vec<&Value> = placed.iter().copied().filter(|e| s(&e["flag"]) != "0").collect();
        let map_flags: BTreeSet<String> = with_flag.iter().map(|e| s(&e["flag"])).collect();
        let hidden = list(&o, "bg_events").iter().filter(|b| b["type"] == "hidden_item").count();
        let objects = list(m, "objects");
        assert_eq!(objects.len(), placed.len(), "{id}: objects");
        assert_eq!(list(m, "clones").len(), events.len() - placed.len(), "{id}: clones");
        assert_eq!(objects.iter().filter(|x| s(&x["flag"]) != "0").count(), with_flag.len(), "{id}: flagged");
        let kept_flags: BTreeSet<String> = objects.iter().map(|x| s(&x["flag"])).filter(|f| f != "0").collect();
        assert_eq!(kept_flags, map_flags, "{id}: flags");
        assert_eq!(list(m, "hidden_items").len(), hidden, "{id}: hidden items");
        assert_eq!(list(m, "coord_events").len(), list(&o, "coord_events").len(), "{id}: coord events");
        // Each object is the original's own, in its place: local id = its 1-based place, clones counted.
        for x in objects {
            let e = &events[x["local_id"].as_u64().unwrap() as usize - 1];
            assert!(!is_clone(e), "{id}: local id {} is a clone", x["local_id"]);
            assert_eq!((s(&x["at"][0]), s(&x["at"][1]), s(&x["script"]), s(&x["flag"])), (s(&e["x"]), s(&e["y"]), s(&e["script"]), s(&e["flag"])), "{id}");
        }
        all += events.len();
        flagged += with_flag.len();
        flags.extend(map_flags);
    }
    // The design's own count (section 1), so a change to the set of imported maps is seen too.
    if list(&world, "maps").len() == 180 {
        assert_eq!((all, flagged, flags.len()), (757, 197, 141));
    }
}

/// SO-1, test 2: one list. Every object the script runner knows is an object of the world and the other way round,
/// and today's placed people (`npcs`) are exactly the objects with no flag (Free play, SO-7).
#[test]
fn the_world_and_the_script_runner_read_one_list() {
    let world = world();
    let actors = read(Path::new("data/actors.json"));
    for m in list(&world, "maps") {
        let id = s(&m["id"]);
        let key = |x: &Value| (x["local_id"].as_u64().unwrap(), s(&x["at"]), s(&x["script"]), s(&x["graphics"]));
        let ours: Vec<_> = list(m, "objects").iter().map(key).collect();
        let theirs: Vec<_> = list(&actors["maps"][id.as_str()], "objects").iter().map(key).collect();
        assert_eq!(ours, theirs, "{id}");
        // One list in the file: no second list of placed people (the game builds them from `objects`, lib.rs
        // placed_people), and every object carries the name and lines the field shows.
        assert!(m.get("npcs").is_none(), "{id}: a second list of people");
        assert!(list(m, "objects").iter().all(|x| x["name"].is_string() && x["lines"].is_array()), "{id}: name and lines");
        let triggers = list(m, "coord_events").iter().filter(|e| e["type"] == "trigger").count();
        assert_eq!(list(&actors["maps"][id.as_str()], "coords").len(), triggers, "{id}: triggers");
    }
}

/// Test 3: every object a script of an imported map names by its local id (applymovement, removeobject,
/// addobject, setobjectxyperm, ...) is an imported object of that map. The player and the camera are not objects.
#[test]
fn every_local_id_a_script_names_is_imported() {
    const COMMANDS: [&str; 10] = [
        "applymovement", "removeobject", "addobject", "setobjectxy", "setobjectxyperm", "setobjectmovementtype",
        "copyobjectxytoperm", "turnobject", "hideobjectat", "showobjectat",
    ];
    let world = world();
    let mut named = 0;
    let mut missing: Vec<String> = Vec::new();
    for m in list(&world, "maps") {
        let ids: BTreeSet<String> = list(m, "objects").iter().filter_map(|x| x["local_id_name"].as_str().map(str::to_string)).collect();
        let path = Path::new(MAPS).join(s(&m["source"])).join("scripts.inc");
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        for line in text.lines() {
            let mut words = line.trim().splitn(2, char::is_whitespace);
            let (Some(command), Some(rest)) = (words.next(), words.next()) else { continue };
            if !COMMANDS.contains(&command) {
                continue;
            }
            let arg = rest.split(',').next().unwrap_or("").trim();
            if !arg.starts_with("LOCALID_") || arg == "LOCALID_PLAYER" || arg == "LOCALID_CAMERA" {
                continue;
            }
            named += 1;
            if !ids.contains(arg) {
                missing.push(format!("{}: {command} {arg}", s(&m["id"])));
            }
        }
    }
    assert!(named > 0, "no script named an object");
    assert!(missing.is_empty(), "named but not imported: {missing:?}");
}

/// The body of a script label: its lines up to the next label.
fn label_body(text: &str, label: &str) -> Option<String> {
    let start = text.find(&format!("\n{label}::"))? + 1;
    let rest = &text[start..];
    let body: Vec<&str> = rest.lines().skip(1).take_while(|l| !(l.ends_with("::") && !l.starts_with(char::is_whitespace))).collect();
    Some(body.join("\n"))
}

/// TRAINERS-who-see-you.md T-a: the report's trainers (TRAINER_TYPE_NORMAL objects) by sight, the ones with sight
/// 0, and the pairs (a script that starts a double battle, in the map's scripts.inc or the shared trainers.inc),
/// recounted here from the original's files.
#[test]
fn the_report_lists_trainers_by_sight_and_the_pairs() {
    let world = world();
    let report = read(Path::new("data/world-report.json"));
    let shared = std::fs::read_to_string("reference/pokefirered/data/scripts/trainers.inc").unwrap();
    let mut pairs_total = BTreeSet::new();
    for m in list(&world, "maps") {
        let id = s(&m["id"]);
        let source = s(&m["source"]);
        let own = std::fs::read_to_string(Path::new(MAPS).join(&source).join("scripts.inc")).unwrap_or_default();
        let (mut by_sight, mut zero, mut pairs) = (BTreeMap::<String, u64>::new(), Vec::new(), Vec::new());
        for e in list(&original(&source), "object_events").iter().filter(|e| !is_clone(e) && e["trainer_type"] == "TRAINER_TYPE_NORMAL") {
            let sight = s(&e["trainer_sight_or_berry_tree_id"]);
            *by_sight.entry(sight.clone()).or_default() += 1;
            let script = s(&e["script"]);
            if sight == "0" {
                zero.push(script.clone());
            }
            let body = label_body(&own, &script).or_else(|| label_body(&shared, &script)).unwrap_or_default();
            let double = body.lines().map(str::trim).find(|l| l.starts_with("trainerbattle_double ") || l.starts_with("trainerbattle_rematch_double "));
            if let Some(line) = double {
                let trainer = line.split_whitespace().nth(1).unwrap().trim_end_matches(',').to_string();
                pairs.push((script, trainer.clone()));
                pairs_total.insert(trainer);
            }
        }
        let r = &report["maps"][id.as_str()]["trainers"];
        let kept: BTreeMap<String, u64> = r["by_sight"].as_object().unwrap().iter().map(|(k, v)| (k.clone(), v.as_u64().unwrap())).collect();
        assert_eq!(kept, by_sight, "{id}: trainers by sight");
        assert_eq!(list(r, "sight_zero").iter().map(s).collect::<Vec<_>>(), zero, "{id}: sight 0");
        let listed: Vec<(String, String)> = list(r, "pairs").iter().map(|p| (s(&p["script"]), s(&p["trainer"]))).collect();
        assert_eq!(listed, pairs, "{id}: pairs");
        // Every pair's trainer has its number from opponents.h (the importer reports a miss instead of stopping).
        for p in list(r, "pairs") {
            assert!(p["number"].as_u64().is_some(), "{id}: no number for {}", p["trainer"]);
        }
    }
    assert_eq!(report["totals"]["trainers"]["pairs"].as_u64().unwrap() as usize, pairs_total.len());
    assert_eq!(list(&report["totals"]["trainers"], "unresolved").len(), 0, "trainers with no number");
}

/// SO-3, test 4: clones stay out, and each clone's own object exists in its map (and is imported where that map
/// is).
#[test]
fn clones_stay_out_and_their_own_objects_exist() {
    let world = world();
    let mut by_constant: BTreeMap<String, String> = BTreeMap::new();
    for entry in std::fs::read_dir(MAPS).unwrap() {
        let dir = entry.unwrap().path();
        if dir.join("map.json").exists() {
            let o = read(&dir.join("map.json"));
            by_constant.insert(s(&o["id"]), dir.file_name().unwrap().to_string_lossy().into_owned());
        }
    }
    let imported: BTreeMap<String, &Value> = list(&world, "maps").iter().map(|m| (s(&m["source"]), m)).collect();
    let mut clones = 0;
    for m in list(&world, "maps") {
        for c in list(m, "clones") {
            clones += 1;
            assert!(!list(m, "objects").iter().any(|x| x["local_id"] == c["local_id"]), "{}: clone kept as an object", s(&m["id"]));
            let source = by_constant.get(&s(&c["target_map"])).unwrap_or_else(|| panic!("no map {}", c["target_map"]));
            let target = s(&c["target_local_id"]);
            let own = list(&original(source), "object_events").iter().any(|e| s(&e["local_id"]) == target && !is_clone(e));
            assert!(own, "{}: the clone's object {target} is not in {source}", s(&m["id"]));
            if let Some(t) = imported.get(source) {
                assert!(list(t, "objects").iter().any(|x| s(&x["local_id_name"]) == target), "{target} not imported in {source}");
            }
        }
    }
    let originals: usize = list(&world, "maps").iter().map(|m| list(&original(&s(&m["source"])), "object_events").iter().filter(|e| is_clone(e)).count()).sum();
    assert_eq!(clones, originals);
}
