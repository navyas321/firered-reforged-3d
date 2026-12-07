//! `mod tests` of `models.rs`, moved out of it whole (tools/split_hot_files.py): nothing here changed.
use super::bow_clip_frame;

/// Maps batch 2: a room the plan completes is built whatever the import lacks. With no piece at all in the manifest the room still has a
/// look (floor and walls, the rest drawn as blocks) and `missing` names every kind of its plan, so the log says what was left out.
#[test]
fn a_complete_room_is_never_dropped_to_blocks_for_a_missing_piece() {
    use super::{RoomArt, RoomLook};
    use bevy::prelude::*;
    use std::collections::HashMap;
    let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).expect("data/world.json");
    let map = world.maps.iter().find(|m| firered_native_prototype::rooms::built(m) && !firered_native_prototype::rooms::plan(m).pieces.is_empty()).expect("a built room with pieces");
    let mut art = RoomArt::default();
    art.rooms.insert(
        map.source.clone(),
        RoomLook { floor: (Handle::default(), 1.), wall: (Handle::default(), 1.), trim: None, pieces: HashMap::new(), panels: HashMap::new(), fill: Vec::new() },
    );
    assert!(art.look(map).is_some(), "{} has a look with no piece in the import", map.source);
    let missing = art.missing(map);
    assert!(!missing.is_empty(), "the kinds left out are named");
    assert!(firered_native_prototype::rooms::plan(map).pieces.iter().all(|p| missing.contains(&p.kind)));
}

/// People are never seen as blocks while their model loads. Through the real pieces: a person whose model file is still being
/// read draws no block and the arrival fade holds for it (and lifts at its own longest hold); once the asset server says the load
/// FAILED (`watch_loads`), the block is drawn and nothing waits.
#[test]
fn a_loading_person_draws_no_block_and_holds_the_fade_and_a_failed_one_draws_the_block() {
    use super::{watch_loads, Character, Load, Role};
    use crate::{fade, presentation::block_shown};
    use bevy::prelude::*;
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default()));
    app.init_asset::<Scene>();
    app.add_systems(Update, watch_loads);
    let handle: Handle<Scene> = app.world().resource::<AssetServer>().load("no-such-person.glb#Scene0");
    let person = app.world_mut().spawn((Character::new("no-such-person", Role::Npc(1)), SceneRoot(handle))).id();
    let state = |app: &App| app.world().get::<Character>(person).unwrap().load();
    let waiting = |app: &mut App| { let w = app.world_mut(); w.query::<&Character>().iter(&*w).filter(|c| c.person_pending()).count() };
    // Loading: no block, and the fade is held for it until its own longest hold.
    assert_eq!(state(&app), Load::Pending);
    assert!(!block_shown(true, Some(state(&app))), "no block while the model loads");
    let n = waiting(&mut app);
    assert_eq!(n, 1);
    assert!(!fade::lifts(2, 0.1, n), "the dark waits for the person");
    assert!(fade::lifts(2, fade::MODELS_HOLD_MAX, n), "but never past its own longest hold");
    assert!(fade::lifts(2, 0.1, 0), "a room with nobody loading is not slowed");
    // Failed: the file is not there, so the load fails and the block stands in.
    for _ in 0..400 {
        app.update();
        if state(&app) == Load::Failed {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(state(&app), Load::Failed, "the asset server reports the missing model");
    assert!(block_shown(true, Some(state(&app))), "a failed load draws the block");
    assert_eq!(waiting(&mut app), 0, "nothing waits for it");
    assert!(block_shown(true, None) && block_shown(false, Some(Load::Ready)), "no model, or models off: the block as today");
    assert!(!block_shown(true, Some(Load::Ready)), "a loaded model hides it");
}

/// FireRed's bow is 8 frames down, 32 held, 8 up: the clip is at its start at 0, at its deepest pose from 8 to 40, and at its
/// end at 48, never going back on its way.
#[test]
fn the_bow_clip_goes_down_in_8_holds_its_deepest_pose_for_32_and_comes_up_in_8() {
    assert_eq!(bow_clip_frame(0.), 0.);
    assert_eq!(bow_clip_frame(8.), 30.);
    assert_eq!(bow_clip_frame(24.), 30.);
    assert_eq!(bow_clip_frame(39.9), 30.);
    assert!(bow_clip_frame(44.) > 39. && bow_clip_frame(44.) < 70.);
    assert_eq!(bow_clip_frame(48.), 70.);
    let frames: Vec<f32> = (0..=48).map(|f| bow_clip_frame(f as f32)).collect();
    assert!(frames.windows(2).all(|w| w[1] >= w[0]), "the clip is only ever played forward");
}
/// BL-3287: only the wanted maps' scenes are held; a map left behind is let go (its handle dropped, so its meshes and
/// textures go), a map that stays is not loaded again, and a map without scenery is never asked for.
#[test]
fn the_scenes_held_are_the_wanted_maps_only() {
    use super::SceneResidency;
    use bevy::prelude::{Handle, Scene};
    use std::cell::Cell;
    let paths: std::collections::HashMap<String, Vec<String>> = [("a", 2), ("b", 1), ("c", 3), ("d", 0)]
        .into_iter().map(|(m, n)| (m.to_string(), (0..n).map(|i| format!("letsgo/{m}_{i}.glb")).collect())).collect();
    let asked = Cell::new(0);
    let load = |_: &str| { asked.set(asked.get() + 1); Handle::default() };
    let ids = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let mut held = SceneResidency::default();
    held.keep(&ids(&["a", "b", "x"]), &[], &[], &paths, &load);
    assert_eq!((held.handles.len(), asked.get()), (2, 3), "a and b are loaded; x has no scenery");
    held.keep(&ids(&["b", "c"]), &[], &[], &paths, &load);
    let mut now: Vec<&String> = held.handles.keys().collect();
    now.sort();
    assert_eq!(now, ["b", "c"], "a is let go, c is loaded");
    assert_eq!(asked.get(), 6, "b stays loaded: only c's 3 scenes were asked for");
    held.keep(&[], &[], &[], &paths, &load);
    assert!(held.handles.is_empty(), "nothing wanted, nothing held");
    // The ring loads up to `limit` maps at a time, nearest first, once the drawn maps have loaded.
    asked.set(0);
    held.keep(&ids(&["a"]), &ids(&["b", "c", "d", "x"]), &[], &paths, &load);
    assert_eq!((held.handles.len(), held.queue.len(), asked.get()), (1, 3, 2), "a now; b, c and d wait (x has no entry)");
    let done = Cell::new(false);
    let loaded = |_: &Handle<Scene>| done.get();
    held.for_map = "a".into();
    assert_eq!(held.pending("a", &loaded), 1, "a drawn scene still loading is waited for");
    assert_eq!(held.pending("b", &loaded), 1, "scenes not chosen for the map yet are waited for");
    done.set(true);
    assert_eq!(held.pending("a", &loaded), 0);
    done.set(false);
    assert_eq!(held.step(2, &paths, &load, &loaded), 0, "while a drawn scene is still loading, no ring map starts");
    assert_eq!(asked.get(), 2);
    done.set(true);
    assert_eq!(held.step(2, &paths, &load, &loaded), 2, "a budget of two starts the two nearest ring maps");
    assert_eq!((held.queue.clone(), asked.get()), (ids(&["d"]), 6), "b and c started, d waits");
    done.set(false);
    assert_eq!(held.step(2, &paths, &load, &loaded), 0, "drawn maps not loaded: nothing more starts");
    done.set(true);
    assert_eq!(held.step(1, &paths, &load, &loaded), 1);
    assert!(held.queue.is_empty());
    held.keep(&ids(&["b"]), &ids(&["c"]), &[], &paths, &load);
    let mut kept: Vec<&String> = held.handles.keys().collect();
    kept.sort();
    assert_eq!(kept, ["b", "c"], "c, a ring map already loaded, is kept; a is let go");
}
/// Loads ahead of a border: one map at a time, nearest border first, only while nothing else loads and after a rest; a map no
/// longer wanted is let go; a map still loading for ever does not hold up the next, nor a hung ring file the loads for ever; and a
/// crossing, or a way into a building and out again, keeps the maps loaded ahead that the next border wants (no second read).
#[test]
fn maps_are_loaded_ahead_one_at_a_time_and_a_crossing_or_a_building_does_not_let_them_go() {
    use super::{SceneResidency, PRELOAD_GIVE_UP_SECS, PRELOAD_RING_WAIT_SECS, PRELOAD_SETTLE_SECS};
    use bevy::prelude::{Handle, Scene};
    use std::cell::Cell;
    let paths: std::collections::HashMap<String, Vec<String>> = [("a", 2), ("b", 1), ("c", 1), ("d", 1), ("e", 0)]
        .into_iter().map(|(m, n)| (m.to_string(), (0..n).map(|i| format!("letsgo/{m}_{i}.glb")).collect())).collect();
    let asked = Cell::new(0);
    let load = |_: &str| { asked.set(asked.get() + 1); Handle::default() };
    let over = Cell::new(true);
    let is_over = |_: &Handle<Scene>| over.get();
    let ids = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    // a quarter of a second a call: exact in binary, so the rests are exact
    const DT: f64 = 0.25;
    assert!(PRELOAD_SETTLE_SECS == 2. * DT);
    let time = Cell::new(0.);
    let tick = |held: &mut SceneResidency, wanted: &[String]| { time.set(time.get() + DT); held.preload(wanted, &paths, &load, &is_over, time.get()) };
    let mut held = SceneResidency::default();
    held.keep(&ids(&["a"]), &[], &[], &paths, &load);
    assert_eq!(asked.get(), 2);
    let wanted = ids(&["e", "b", "c", "d"]);
    // a rest first, then the nearest map with files (e has none), and only one
    assert_eq!((tick(&mut held, &wanted), tick(&mut held, &wanted), asked.get()), (0, 0, 2), "nothing starts before the rest is over");
    assert_eq!(tick(&mut held, &wanted), 1);
    assert_eq!((held.ahead.iter().map(|(id, _)| id.clone()).collect::<Vec<_>>(), asked.get()), (ids(&["b"]), 3));
    // while it loads nothing else starts, until the give-up; then the next map follows after a rest
    over.set(false);
    let mut slow = SceneResidency::default();
    tick(&mut slow, &wanted);
    tick(&mut slow, &wanted);
    let base = asked.get();
    assert_eq!(tick(&mut slow, &wanted), 1);
    let started_at = time.get();
    while time.get() - started_at < PRELOAD_GIVE_UP_SECS {
        assert_eq!(tick(&mut slow, &wanted), 0);
    }
    assert_eq!((asked.get(), slow.ahead.len()), (base + 1, 1), "one map is loading and nothing else is asked for");
    assert_eq!(tick(&mut slow, &wanted), 0, "the give-up starts the rest");
    assert_eq!((tick(&mut slow, &wanted), slow.ahead.len()), (1, 2), "a file that never lands holds nothing up for ever");
    // the ring's own loads come first: while one is queued, nothing is asked for ahead
    over.set(true);
    let mut held = SceneResidency::default();
    held.keep(&ids(&["a"]), &ids(&["d"]), &[], &paths, &load);
    for _ in 0..10 {
        assert_eq!(tick(&mut held, &wanted), 0, "the ring's d is still queued");
    }
    assert_eq!(held.step(3, &paths, &load, &is_over), 1);
    tick(&mut held, &wanted);
    tick(&mut held, &wanted);
    assert_eq!(tick(&mut held, &wanted), 1);
    assert_eq!(held.ahead.len(), 1, "once the ring has loaded and rested, one map is asked for ahead");
    let ahead_map = held.ahead[0].0.clone();
    // turning away lets it go
    tick(&mut held, &[]);
    assert!(held.ahead.is_empty() && !held.handles.contains_key(&ahead_map));
    // a ring file that hangs holds the loads ahead up for PRELOAD_RING_WAIT_SECS, not for ever
    over.set(false);
    let mut hung = SceneResidency::default();
    hung.keep(&ids(&["a"]), &[], &[], &paths, &load);
    let began = time.get() + DT;
    let mut started = 0.;
    while started == 0. && time.get() - began < 4. * PRELOAD_RING_WAIT_SECS {
        if tick(&mut hung, &wanted) == 1 {
            started = time.get() - began;
        }
    }
    assert!(started >= PRELOAD_RING_WAIT_SECS && started < PRELOAD_RING_WAIT_SECS + 2., "the loads ahead go on after {started} s");
    assert!(hung.hang_logged);
    over.set(true);
    // a crossing keeps the maps loaded ahead that the new map's borders want, as loaded ahead; a map nothing wants goes
    let mut held = SceneResidency::default();
    held.keep(&ids(&["a"]), &[], &[], &paths, &load);
    tick(&mut held, &ids(&["b"]));
    tick(&mut held, &ids(&["b"]));
    assert_eq!(tick(&mut held, &ids(&["b"])), 1);
    let before = asked.get();
    held.keep(&ids(&["a"]), &[], &ids(&["b"]), &paths, &load);
    assert_eq!((held.handles.contains_key("b"), held.ahead.iter().map(|(id, _)| id.clone()).collect::<Vec<_>>(), asked.get()), (true, ids(&["b"]), before), "kept, still loaded ahead, not read again");
    assert_eq!(tick(&mut held, &ids(&["b"])), 0, "and not asked for again");
    // a building: its own way out is queued (`also`) and nothing is let go; out again, the same maps are kept
    held.also(&ids(&["c"]), &paths);
    assert!(held.handles.contains_key("b") && held.queue == ids(&["c"]));
    held.keep(&ids(&["a"]), &[], &ids(&["b"]), &paths, &load);
    assert_eq!((held.handles.contains_key("b"), asked.get()), (true, before), "a way out of a building reads nothing again");
    // a map loaded ahead that the ring then holds is a ring map's, read once
    held.keep(&ids(&["a"]), &ids(&["b"]), &[], &paths, &load);
    assert_eq!((held.handles.contains_key("b"), held.ahead.is_empty(), held.queue.is_empty(), asked.get()), (true, true, true, before));
    // and a crossing that does not want a map loaded ahead lets it go
    held.keep(&ids(&["a"]), &[], &ids(&["b"]), &paths, &load);
    held.keep(&ids(&["a"]), &[], &[], &paths, &load);
    assert!(!held.handles.contains_key("b") && held.ahead.is_empty());
}
/// S-1, S-2: a made-up height file through the loader the game uses, then `Scenery::ground` over a ledge (FireRed's drop
/// is half a tile: terrace to terrace, checked against 0.5 itself), across the seam of two maps whose edges meet at
/// the same height, and at the grid's own edge (no step, no extrapolation).
#[test]
fn the_ground_of_a_made_up_height_file_steps_half_a_tile_at_a_ledge_and_is_level_at_a_seam_and_an_edge() {
    use super::scenery_from;
    let dir = std::env::temp_dir().join(format!("fr3d-ground-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("letsgo")).unwrap();
    // One tile wide, two tall, 8 samples a tile: the high terrace (0.5) to z 0.5, the low (0.0) beyond it.
    let rows: Vec<Vec<f64>> = (0..16).map(|j| vec![if j < 8 { 0.5 } else { 0.0 }; 8]).collect();
    let hole_rows: Vec<String> = (0..16).map(|_| "0".repeat(8)).collect();
    let file = serde_json::json!({"res": 8, "width": 1, "height": 2, "grid": rows, "trees": [], "holes": hole_rows,
        "cover": [[1.0], [1.0]], "buildings": [], "edge_tints": {}});
    // A second map whose edge row is level with the first's low terrace (the seam).
    let other = serde_json::json!({"res": 8, "width": 1, "height": 2, "grid": (0..16).map(|_| vec![0.0; 8]).collect::<Vec<_>>(),
        "trees": [], "holes": [], "cover": [[1.0], [1.0]], "buildings": [], "edge_tints": {}});
    std::fs::write(dir.join("letsgo/a_height.json"), file.to_string()).unwrap();
    std::fs::write(dir.join("letsgo/b_height.json"), other.to_string()).unwrap();
    let manifest = serde_json::json!({"a": {"scenes": [], "heights": "letsgo/a_height.json"}, "b": {"scenes": [], "heights": "letsgo/b_height.json"}});
    std::fs::write(dir.join("letsgo/scenery.json"), manifest.to_string()).unwrap();
    let sc = scenery_from(&dir.join("letsgo/scenery.json"));
    let g = |m: &str, x: f32, z: f32| sc.ground(true, m, x, z);
    // The ledge: the high terrace at 0.3 into the jump edge's cell, the low one at 0.7: a drop of 0.5.
    assert!((g("a", 0., 0.3) - g("a", 0., 0.7) - 0.5).abs() < 1e-4, "{} {}", g("a", 0., 0.3), g("a", 0., 0.7));
    // The seam (a's low terrace to b's high edge, 0 and 0): no step.
    assert!((g("a", 0., 1.5) - g("b", 0., -0.5)).abs() < 1e-4);
    // The grid's edge: at and beyond the edge the ground is the edge sample's, never extrapolated.
    assert_eq!(g("a", 0., -0.5), 0.5);
    assert_eq!(g("a", 0., -3.), 0.5);
    assert_eq!(g("a", 5., 1.5), 0.0);
    // A released-style height file (none of the fields the new importer writes) is drawn by the old rules.
    let old = sc.heights.get("a").unwrap();
    assert!(!old.walked_ground && old.ponds.is_empty(), "a file without the new fields keeps the old drawing");
    std::fs::remove_dir_all(&dir).ok();
}

/// D-260: a cell listed in <map>_walls.json (an invisible wall: a side of a blocked cell nothing drawn shows) has no cover
/// when the game loads the map, so its own filler stands there; a map without the file, and the other cells, keep theirs.
#[test]
fn a_cell_the_import_lists_as_an_invisible_wall_loses_its_cover() {
    use super::scenery_from;
    let dir = std::env::temp_dir().join(format!("fr3d-walls-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("letsgo")).unwrap();
    let height = |w: usize, h: usize| serde_json::json!({"res": 1, "width": w, "height": h, "grid": vec![vec![0.0; w]; h], "trees": [], "holes": [],
        "cover": vec![vec![1.0; w]; h], "buildings": [], "edge_tints": {}});
    std::fs::write(dir.join("letsgo/a_height.json"), height(2, 2).to_string()).unwrap();
    std::fs::write(dir.join("letsgo/a_walls.json"), r#"{"cells": [[1, 0], [5, 5]]}"#).unwrap();
    std::fs::write(dir.join("letsgo/b_height.json"), height(2, 2).to_string()).unwrap();
    let manifest = serde_json::json!({"a": {"scenes": [], "heights": "letsgo/a_height.json"}, "b": {"scenes": [], "heights": "letsgo/b_height.json"}});
    std::fs::write(dir.join("letsgo/scenery.json"), manifest.to_string()).unwrap();
    let sc = scenery_from(&dir.join("letsgo/scenery.json"));
    let (a, b) = (sc.heights.get("a").unwrap(), sc.heights.get("b").unwrap());
    assert_eq!((a.covered(1, 0), a.covered(0, 0), a.covered(1, 1)), (0., 1., 1.), "the listed cell is bare; a cell off the map is ignored");
    assert_eq!(b.covered(1, 0), 1., "a map with no file keeps its cover");
    std::fs::remove_dir_all(&dir).ok();
}

/// The harbour holds ONE ship: when its own scenery draws the S.S. ANNE at her berth (the scene whose gangway meets the dock's warp),
/// ss_anne_screen draws its sailing model only while she sails; a map without such a scene (or no manifest) still draws the model.
#[test]
fn the_harbour_s_own_scenery_ship_is_known_so_that_it_holds_one_ship() {
    use super::scenery_from;
    let dir = std::env::temp_dir().join(format!("fr3d-berth-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("letsgo")).unwrap();
    let gone = serde_json::json!({"map": "ssanne_exterior", "graphics": "OBJ_EVENT_GFX_SS_ANNE"});
    let manifest = serde_json::json!({
        "ssanne_exterior": {"scenes": [{"path": "letsgo/p.glb"}, {"path": "letsgo/ship.glb", "gone_with": gone}]},
        "town": {"scenes": [{"path": "letsgo/t_0.glb"}]}
    });
    std::fs::write(dir.join("letsgo/scenery.json"), manifest.to_string()).unwrap();
    let sc = scenery_from(&dir.join("letsgo/scenery.json"));
    assert!(sc.berths_ship("ssanne_exterior") && !sc.berths_ship("town"));
    assert!(!super::Scenery::default().berths_ship("ssanne_exterior"), "no manifest: the model draws the berthed ship");
    std::fs::remove_dir_all(&dir).ok();
}

/// V-1: the manifest's `sea_edges` (the sides of a map that open on the sea) is read when it names sides, and a map without the
/// key, or with an empty list, has none; the leaving scene's ship is held only when a scene names it, else the plain hull draws.
#[test]
fn sea_edges_are_read_with_or_without_the_key_and_the_leaving_ship_falls_back_to_the_plain_hull() {
    use super::scenery_from;
    let dir = std::env::temp_dir().join(format!("fr3d-sea-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("letsgo")).unwrap();
    let ship = crate::ss_anne_screen::LETS_GO_SHIP;
    let manifest = serde_json::json!({
        "harbour": {"scenes": [{"path": "letsgo/h_0.glb"}, {"path": "letsgo/h_ship.glb", "leaving": {"path": ship}}], "sea_edges": ["down", "left"]},
        "town": {"scenes": [{"path": "letsgo/t_0.glb"}]},
        "empty": {"scenes": [], "sea_edges": []}
    });
    std::fs::write(dir.join("letsgo/scenery.json"), manifest.to_string()).unwrap();
    let sc = scenery_from(&dir.join("letsgo/scenery.json"));
    assert_eq!(sc.sea_edges.get("harbour"), Some(&vec!["down".to_string(), "left".to_string()]));
    assert!(!sc.sea_edges.contains_key("town"), "no key: no sea edges");
    assert!(!sc.sea_edges.contains_key("empty"), "an empty list: no sea edges");
    assert!(sc.leaving_ships.contains(ship), "a scene names the leaving ship: it is held");
    // The same manifest without the ship's scene: nothing names it, so ss_anne_screen draws its plain hull.
    let plain = serde_json::json!({"harbour": {"scenes": [{"path": "letsgo/h_0.glb"}]}});
    std::fs::write(dir.join("letsgo/scenery.json"), plain.to_string()).unwrap();
    let sc = scenery_from(&dir.join("letsgo/scenery.json"));
    assert!(!sc.leaving_ships.contains(ship), "no ship in the manifest: the plain hull");
    assert!(super::Scenery::default().leaving_ships.is_empty(), "no manifest at all: the plain hull");
    std::fs::remove_dir_all(&dir).ok();
}

/// 0.17.1: FireRed's own data through the game's own path: the S.S. ANNE's dock (MAP_TYPE_INDOOR) with a scene in the manifest stops being a room;
/// a room and a cave with scenes, and every map with none, keep their flag.
#[test]
fn the_dock_with_a_scene_is_outdoors_in_the_world_and_nothing_else_changes() {
    let mut world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
    let before: Vec<(String, bool)> = world.maps.iter().map(|m| (m.id.clone(), m.indoor)).collect();
    assert!(world.map("ssanne_exterior").indoor, "FireRed marks the dock indoor");
    let mut sc = super::Scenery::default();
    sc.scenes.insert("ssanne_exterior".into(), vec!["letsgo/pier.glb".into()]);
    sc.scenes.insert("mt_moon_1f".into(), vec!["letsgo/mm.glb".into()]);
    sc.caves.insert("mt_moon_1f".into());
    for (i, indoor) in super::indoor_flags_to_set(&world, &sc, true) {
        world.maps[i].indoor = indoor;
    }
    for (id, was) in &before {
        assert_eq!(world.map(id).indoor, *was && id != "ssanne_exterior", "{id}");
    }
    // The LET'S GO SCENERY setting off: the dock is a room again; a world put back from an earlier clone is flipped again.
    for (i, indoor) in super::indoor_flags_to_set(&world, &sc, false) {
        world.maps[i].indoor = indoor;
    }
    assert!(world.map("ssanne_exterior").indoor);
    assert!(super::indoor_flags_to_set(&world, &sc, false).is_empty(), "nothing left to set");
}
/// 0.17.1: through the loader the game uses, a map with a scene of its own is drawn outdoors; a cave, an empty entry and a map with no entry are not.
#[test]
fn a_map_with_outdoor_scenery_in_the_manifest_is_drawn_outdoors() {
    let dir = std::env::temp_dir().join(format!("fr3d-outdoors-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("letsgo")).unwrap();
    let manifest = serde_json::json!({
        "dock": {"scenes": [{"path": "letsgo/d_pier.glb"}]},
        "cave": {"scenes": [{"path": "letsgo/c_0.glb"}], "cave": true},
        "empty": {"scenes": []}
    });
    std::fs::write(dir.join("letsgo/scenery.json"), manifest.to_string()).unwrap();
    let sc = super::scenery_from(&dir.join("letsgo/scenery.json"));
    assert!(sc.draws_outdoors("dock") && !sc.draws_outdoors("cave") && !sc.draws_outdoors("empty") && !sc.draws_outdoors("none"));
    std::fs::remove_dir_all(&dir).ok();
}

use super::{fit_levels, Heights, portrait_moment, turn_envelope, stride_speeds, foe_trainer_key_in, npc_key};

/// The foe's trainer: the field person's model, else the picture's, else nobody; a model that is not made is absent at
/// each step (the person's missing model no longer hides the picture's).
#[test]
fn the_foe_trainer_s_model_is_the_person_s_else_the_picture_s_else_nobody() {
    let pic = firered_native_prototype::people_models::pic_key("TRAINER_PIC_BUG_CATCHER").expect("the table's bug catcher");
    let person = ["OBJ_EVENT_GFX_BOY", "OBJ_EVENT_GFX_BUG_CATCHER"].into_iter().find(|g| npc_key(g).is_some_and(|k| k != pic)).expect("a person with a model of its own");
    let specs = [person, "TRAINER_PIC_BUG_CATCHER"];
    assert_eq!(foe_trainer_key_in(&specs, |_| true), npc_key(person), "the person's model first");
    assert_eq!(foe_trainer_key_in(&specs, |k| k == pic), Some(pic), "the person's not made: the picture's");
    assert_eq!(foe_trainer_key_in(&specs, |_| false), None, "neither made: nobody");
    assert_eq!(foe_trainer_key_in(&specs[1..], |k| k == pic), Some(pic), "no person: the picture's");
    assert_eq!(foe_trainer_key_in(&[], |_| true), None);
}

/// One key rule for a kind's model (the planner's ruling after #172): for all 386 kinds of the battle data, the
/// key from the kind's name (battle::kind_key_of, what the battle, the show, the wild warming and the roaming
/// models use) is the models' key from its SPECIES_ constant (species_key); MR. MIME, FARFETCH'D and both
/// NIDORANs included. Every wild slot's kind (the wild warming's key) and roaming model key is a kind's key too.
#[test]
fn every_kind_s_name_gives_the_models_key() {
    use firered_native_prototype::battle::kind_key_of;
    let core = firered_native_prototype::core::Data::source();
    let battle = firered_native_prototype::battle::Data::source();
    let mut ids = std::collections::BTreeSet::new();
    for kind in battle.species.iter().filter(|s| !s.name.ends_with("_Alola")) {
        let id = core.ids[&format!("SPECIES_{}", kind.name.to_ascii_uppercase())];
        assert_eq!(kind_key_of(&kind.name), super::species_key(&core, id), "{}", kind.name);
        ids.insert(id);
    }
    assert_eq!(ids, (1..=251).chain(277..=411).collect(), "the 386 kinds of FireRed's table");
    for (name, key) in [("Mr_Mime", "mr_mime"), ("Farfetchd", "farfetchd"), ("Nidoran_F", "nidoran_f"), ("Nidoran_M", "nidoran_m")] {
        assert_eq!(kind_key_of(name), key);
    }
    // The wild tables hold kinds past Kanto's 151 (the Sevii Islands' SLUGMA): every kind's key.
    let keys: std::collections::BTreeSet<String> =
        core.ids.iter().filter(|(k, _)| k.starts_with("SPECIES_")).map(|(_, &id)| super::species_key(&core, id)).collect();
    let wild = firered_native_prototype::encounter::Data::source();
    for map in wild.encounters.values() {
        for slot in map.land.iter().flat_map(|l| &l.slots) {
            for name in slot.kinds(true) {
                assert!(keys.contains(&kind_key_of(name)), "wild {name}");
                assert!(keys.contains(&super::super::roaming::model_key(name)), "roaming {name}");
            }
        }
    }
}

/// No place lower-cases a kind's name to make a key: every one calls battle::kind_key_of. A line that does is
/// allowed only when marked kind-key-source (the rule itself, a test's own expected key), or not-a-kind-key when
/// the lower case makes something else than a model key (a script label's spelling).
#[test]
fn no_kind_s_name_is_lower_cased_into_a_key_by_hand() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = Vec::new();
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        for (n, line) in text.lines().enumerate() {
            let lower = line.to_ascii_lowercase();
            let lowers = ["to_lowercase()", "to_ascii_lowercase()"].iter().any(|l| line.contains(l));
            let kind = ["species", "kind"].iter().any(|k| lower.contains(k));
            if lowers && kind && !["kind-key-source", "not-a-kind-key"].iter().any(|m| line.contains(m)) && !line.trim_start().starts_with("//") {
                found.push(format!("{}:{}: {}", path.file_name().unwrap().to_string_lossy(), n + 1, line.trim()));
            }
        }
    }
    assert!(found.is_empty(), "a kind's name lower-cased by hand: {found:?}");
}
/// FT-9: the turning envelope comes from the import; an older import, or one that is not a cylinder, has none.
#[test]
fn the_turning_envelope_comes_from_the_import() {
    let j = |s: &str| serde_json::from_str::<serde_json::Value>(s).unwrap();
    assert_eq!(turn_envelope(&j(r#"{"turn_radius_m": 0.5, "turn_low_m": 0.8, "turn_high_m": 1.4}"#)), Some((0.5, 0.8, 1.4)));
    assert_eq!(turn_envelope(&j(r#"{"turn_radius_m": 0.5, "turn_low_m": 0.8}"#)), None, "an import from before FT-9");
    assert_eq!(turn_envelope(&j(r#"{"turn_radius_m": 0.0, "turn_low_m": 0.0, "turn_high_m": 1.0}"#)), None);
    assert_eq!(turn_envelope(&j(r#"{"turn_radius_m": 0.5, "turn_low_m": 1.0, "turn_high_m": 1.0}"#)), None);
    assert_eq!(turn_envelope(&j(r#"{"turn_radius_m": null, "turn_low_m": 0.0, "turn_high_m": 1.0}"#)), None);
}
/// 0.18.0: the manifest's `clip_warp` is a curve the importer made for a clip that slides; anything else plays the clip as it is.
#[test]
fn a_clip_warp_is_read_only_when_it_is_a_curve() {
    let j = |s: &str| serde_json::from_str::<serde_json::Value>(s).unwrap();
    let w = super::clip_warps(&j(r#"[null, {"dur": 1.2, "knots": [[0,0],[0.7,0.5],[1,1]]}, {"dur": 1.0, "knots": [[0,0],[1,1]]}]"#));
    assert!(w[0].is_none() && w[1].is_some() && w[2].is_none(), "Run's curve has too few knots; Idle has none");
    assert!((w[1].as_ref().unwrap().clip_fraction(0.7) - 0.5).abs() < 1e-6);
    assert!(super::clip_warps(&j(r#"{}"#)).iter().all(Option::is_none), "an import from before it");
    assert!(super::clip_warps(&j(r#"[null, {"dur": "x", "knots": 3}]"#)).iter().all(Option::is_none));
}
use std::collections::HashMap;
/// BL-3183: a model's stride speeds are the importer's measured ones, the recorded speeds where a clip has none, and
/// nothing a clip could divide by: missing, short, zero, negative, null and text entries are all "none".
#[test]
fn stride_speeds_are_measured_recorded_or_zero_and_never_unusable() {
    let j = |s: &str| serde_json::from_str::<serde_json::Value>(s).unwrap();
    let rec = [0., 1.0, 4.0];
    assert_eq!(stride_speeds(&j(r#"{}"#), rec), rec, "an import from before it");
    assert_eq!(stride_speeds(&j(r#"{"stride_speed": [0, 1.2, 4.5]}"#), rec), [0., 1.2, 4.5]);
    assert_eq!(stride_speeds(&j(r#"{"stride_speed": [0, 0, 4.5]}"#), rec), [0., 1.0, 4.5], "no planted foot in Walk: recorded");
    assert_eq!(stride_speeds(&j(r#"{"stride_speed": [0, -1.2, null]}"#), rec), rec);
    assert_eq!(stride_speeds(&j(r#"{"stride_speed": ["x", -3, 2.5]}"#), rec), [0., 1.0, 2.5]);
    assert_eq!(stride_speeds(&j(r#"{"stride_speed": 7}"#), [0.; 3]), [0.; 3]);
    assert_eq!(stride_speeds(&j(r#"{"stride_speed": [0.0, 1.1]}"#), [0.; 3]), [0., 1.1, 0.]);
    for v in stride_speeds(&j(r#"{"stride_speed": [-0.0, 1e39, 3]}"#), [0.; 3]) {
        assert!(v.is_finite() && v >= 0.);
    }
}
/// RD-1: whether a kind can be ridden is what the importer wrote from the made files; an older import and a person have none.
/// A rider stands at the ridden kind's own scale, raised as it is less his own raise at that scale.
#[test]
fn a_kind_is_rideable_when_the_manifest_says_so() {
    let j = |s: &str| serde_json::from_str::<serde_json::Value>(s).unwrap();
    let entry = |extra: &str| super::model_from_entry(&j(&format!(r#"{{"key": "k", "file": "models/k/k.glb", "dex": 95{extra}}}"#)));
    assert!(entry(r#", "rideable": true"#).rideable);
    assert!(!entry(r#", "rideable": false"#).rideable);
    assert!(!entry("").rideable, "an import from before riding");
    assert!(!entry(r#", "rideable": "yes""#).rideable, "only a true");
    let onix = entry(r#", "rideable": true, "ride_scale": 0.528, "lift_m": 0.02, "ride_s": {"RideIdle": 4.0, "RideWalk": 2.0}"#);
    assert_eq!((onix.ride_scale, onix.ride_s, onix.lift_m), (0.528, [4.0, 2.0], 0.02));
    let none = entry(r#", "ride_scale": 0, "ride_s": {"RideIdle": -3}"#);
    assert_eq!((none.ride_scale, none.ride_s), (1.0, [0.; 2]), "nothing a rider could be divided or scaled by");
}
/// FT-8: the portrait's moment is the importer's, kept inside the idle; an older import holds the first frame.
#[test]
fn the_portrait_moment_comes_from_the_import_and_stays_in_the_idle() {
    let j = |s: &str| serde_json::from_str::<serde_json::Value>(s).unwrap();
    assert_eq!(portrait_moment(&j(r#"{"idle_s": 2.0, "portrait_s": 0.6}"#)), 0.6);
    assert_eq!(portrait_moment(&j(r#"{"idle_s": 2.0}"#)), 0.0, "an import from before FT-8");
    assert_eq!(portrait_moment(&j(r#"{"idle_s": 2.0, "portrait_s": 9.0}"#)), 2.0);
    assert_eq!(portrait_moment(&j(r#"{"idle_s": 2.0, "portrait_s": -1.0}"#)), 0.0);
    assert_eq!(portrait_moment(&j(r#"{"portrait_s": null}"#)), 0.0);
}
/// S2a (SW-15): the maps beside a map with a height map take the height of the edge they meet, and pass
/// it on: with Route 1's north edge at 3.5, Viridian City and the maps beyond it stand at 3.5.
#[test]
fn a_map_without_terrain_stands_level_with_its_neighbour() {
    let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
    let r1 = world.map("route1");
    let (w, h) = (r1.width(), r1.height());
    let res = 4usize;
    // Route 1 rising from 0.5 in the south to 3.5 in the north.
    let grid: Vec<f32> = (0..h * res).flat_map(|j| std::iter::repeat(3.5 - 3.0 * j as f32 / (h * res - 1) as f32).take(w * res)).collect();
    let mut heights = HashMap::new();
    heights.insert("route1".to_string(), Heights::new(res, w, h, grid));
    let bases = fit_levels(&world, &heights, &|_| false).levels;
    let route1_north = bases["route1"] + heights["route1"].at(10., -0.49);
    // (the kit maps round the world's ring stand level with each other, so the fit takes part of Route 1's climb off both ends)
    assert!((bases["viridian"] - route1_north).abs() < 0.5, "Viridian City at {}, Route 1's north edge at {route1_north}", bases["viridian"]);
    assert!(bases["viridian"] - bases["pallet"] > 2., "Pallet Town (no height map here) at {}, Viridian City at {}", bases["pallet"], bases["viridian"]);
    let beyond = world.map("viridian").connections.iter().map(|c| c.map.clone()).find(|m| m != "route1").unwrap();
    assert!((bases[&beyond] - bases["viridian"]).abs() < 0.5, "{beyond} carries Viridian City's base on");
}

/// A height map of `world`'s map `id` from a function of the map-local position (tiles), 4 samples a tile.
fn made_heights(world: &firered_native_prototype::World, id: &str, f: &dyn Fn(f32, f32) -> f32) -> Heights {
    let m = world.map(id);
    let (w, h, res) = (m.width(), m.height(), 4usize);
    let grid = (0..h * res).flat_map(|j| (0..w * res).map(move |i| (i, j))).map(|(i, j)| f((i as f32 + 0.5) / res as f32 - 0.5, (j as f32 + 0.5) / res as f32 - 0.5)).collect();
    Heights::new(res, w, h, grid)
}

/// The maps Setup's Let's Go import makes a height map for (tools/letsgo/import_letsgo_field.py's MAPS, 0.17.0), each as a bare
/// shape: a map's own height, 0 where a person can walk across the world without a climb, with Pallet Town rising 6 towards the
/// sea. Every other outdoor map (Saffron City, the sea routes 19 to 21, Cinnabar Island and the islands) is the kit's, flat.
const HEIGHT_MAPS: [&str; 34] = [
    "pallet", "route1", "route22", "route4", "cerulean", "route24", "route25", "route5", "vermilion", "route6", "route11", "route9", "route10", "lavender",
    "route8", "route7", "celadon", "route16", "route17", "route18", "fuchsia", "route15", "route14", "route13", "route12", "viridian", "pewter", "route3",
    "route2", "route23", "indigo_plateau", "viridian_forest", "mt_moon_1f", "mt_moon_b1f",
];

/// BL-3258 (S-1, the owner's find after 0.10.8) and 0.17.1 (the owner's find playing 0.17.0: Route 3 met Pewter City across a wall
/// of about 6): at EVERY border of EVERY outdoor map pair, the ring-closing ones included (0.17.0's maps close rings, e.g. Pallet
/// Town, Route 21, Cinnabar Island, Route 19, Fuchsia City, the roads round to Pewter City, Route 2, Viridian City, Route 1), whatever
/// maps have a Let's Go height map, the walkable ground of the two maps meets at one height, cell by cell, and no ramp is steeper than
/// `MAX_RAMP`. The shapes are made up: every height map holds its own height (0), except Pallet Town, which rises 6 towards Route 21
/// (a flat kit map), so the ring Pallet Town - Route 21 - Cinnabar - Route 19 - Fuchsia - roads - Pewter City - Route 1 - Pallet Town
/// has a misfit of 6 that no level can take. Before 0.17.1 the levels were spread through a tree of borders and the border where the
/// two ends met (Route 3 and Pewter City) kept all of it.
#[test]
fn the_ground_of_every_two_maps_meets_at_one_height_at_every_border() {
    use super::Scenery;
    let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
    let mut scenery = Scenery::default();
    let shape_of = |id: &str| -> Box<dyn Fn(f32, f32) -> f32> {
        let h = world.map(id).height() as f32;
        if id == "pallet" { Box::new(move |_, z| 6.0 * (z + 0.5) / h) } else { Box::new(|_, _| 0.) }
    };
    for id in HEIGHT_MAPS {
        scenery.heights.insert(id.to_string(), made_heights(&world, id, &*shape_of(id)));
    }
    let borders = |scenery: &Scenery, tol: f32, checked: &mut std::collections::BTreeSet<(String, String)>| {
        let mut worst = (0f32, String::new());
        for m in world.maps.iter().filter(|m| !m.indoor) {
            for c in &m.connections {
                let nb = world.map(&c.map);
                if nb.indoor {
                    continue;
                }
                for (p, q, _) in super::shared_edge(m, nb, c).into_iter().filter(|e| e.2) {
                    let (a, b) = (scenery.ground(true, &m.id, p.0, p.1), scenery.ground(true, &nb.id, q.0, q.1));
                    if (a - b).abs() > worst.0 {
                        worst = ((a - b).abs(), format!("{} at {p:?} is {a}, {} at {q:?} is {b}", m.id, nb.id));
                    }
                    checked.insert((m.id.clone(), nb.id.clone()));
                }
            }
        }
        (worst.0 < tol).then_some(worst.0).ok_or(format!("a step of {} at a border: {}", worst.0, worst.1))
    };
    // Without a ramp, one border of the ring keeps the ring's misfit: this is the wall the owner climbed.
    let flat = fit_levels(&world, &scenery.heights, &|_| false);
    scenery.bases = flat.levels;
    let mut none = std::collections::BTreeSet::new();
    let wall = borders(&scenery, 0.1, &mut none);
    assert!(wall.is_err(), "the made-up world has a ring whose misfit no level can take: {wall:?}");
    // With the ramps (the game's own rule: nothing built on a map, no ramp there) every border is level and the slopes are gentle.
    // (the maps of the real import with no building on them: the towns, the gates and the caves stay flat)
    let ramps = ["route1", "route3", "route9", "route12", "route13", "route14", "route17", "route23", "route24"];
    let fit = fit_levels(&world, &scenery.heights, &|id| ramps.contains(&id));
    scenery.bases = fit.levels;
    scenery.slopes = fit.slopes.clone();
    for (id, slope) in &fit.slopes {
        scenery.heights.get_mut(id).unwrap().tilt(*slope);
    }
    let mut checked = std::collections::BTreeSet::new();
    borders(&scenery, 0.1, &mut checked).unwrap();
    // Every building and gate stands on the ground of its own map's final level, ramp included: the model of a map is placed by
    // `scene_transform` (level and ramp), the ground it stands on is the height grid (level, and the ramp baked in), and the game's
    // door and kit pieces read `ground`. A point of the model on the map's own raw ground (a door cell, FireRed's warp) comes out
    // where the game's ground is, on every outdoor map with a height map.
    let mut doors = 0;
    for m in world.maps.iter().filter(|m| !m.indoor && scenery.heights.contains_key(&m.id)) {
        let raw = shape_of(&m.id);
        let at = scenery.scene_transform(&m.id, bevy::prelude::Vec3::ZERO);
        for w in &m.warps {
            let (x, z) = (w.at.0 as f32, w.at.1 as f32);
            let on_model = at.transform_point(bevy::prelude::Vec3::new(x, raw(x, z), z));
            let ground = scenery.ground(true, &m.id, x, z);
            assert!((on_model.y - ground).abs() < 0.05, "{}'s door at ({x}, {z}) stands on the model's ground at {} but the game's ground is at {ground}", m.id, on_model.y);
            assert!((on_model.x - x).abs() < 0.2 && (on_model.z - z).abs() < 0.2, "{}'s door at ({x}, {z}) moved to {on_model:?}", m.id);
            doors += 1;
        }
    }
    assert!(doors > 20, "{doors} doors");
    for (id, s) in &fit.slopes {
        assert!(s[0].abs() <= super::MAX_RAMP && s[1].abs() <= super::MAX_RAMP, "{id}'s ramp {s:?} is steeper than {}", super::MAX_RAMP);
    }
    for pair in [("viridian", "route1"), ("route2", "viridian"), ("pewter", "route2"), ("pewter", "route3"), ("route3", "pewter"), ("route3", "route4"), ("route4", "cerulean"), ("pallet", "route1"), ("fuchsia", "route15"), ("cerulean", "route24"), ("route7", "celadon")] {
        assert!(checked.contains(&(pair.0.to_string(), pair.1.to_string())), "{pair:?} was not checked");
    }
    assert!(checked.len() > 60, "{} pairs", checked.len());
}

/// A Mega Evolution or a regional form carries its base kind's number; no lookup of a model by number may take it for the kind
/// (the field's Pokemon mount, a field move's Pokemon): with the form's key sorting first, the kind is still the answer.
#[test]
fn a_lookup_by_number_never_takes_a_form_for_its_kind() {
    let j = |s: &str| serde_json::from_str::<serde_json::Value>(s).unwrap();
    let mut models = HashMap::new();
    for e in [
        r#"{"key": "red", "file": "red.glb", "lift_m": 0.1}"#,
        r#"{"key": "ponyta", "file": "ponyta.glb", "dex": 77, "rideable": true, "ride_speed": 3.0}"#,
        r#"{"key": "a_ponyta_galar", "file": "g.glb", "dex": 77, "rideable": true, "ride_speed": 9.0, "form_of": "ponyta", "form": "galar"}"#,
        r#"{"key": "charizard", "file": "c.glb", "dex": 6}"#,
        r#"{"key": "a_charizard_mega_x", "file": "m.glb", "dex": 6, "mega_of": "charizard", "shiny_file": "ms.glb"}"#,
        r#"{"key": "rattata_alola", "file": "r.glb", "dex": 19, "form_of": "rattata", "form": "alola"}"#,
    ] {
        let e = j(e);
        models.extend(super::shiny_model(&e));
        models.insert(e["key"].as_str().unwrap().into(), super::model_from_entry(&e));
    }
    assert_eq!(super::kind_of_dex_in(&models, 6).as_deref(), Some("charizard"));
    assert_eq!(super::kind_of_dex_in(&models, 77).as_deref(), Some("ponyta"));
    assert_eq!(super::kind_of_dex_in(&models, 19), None, "a number only a form holds is no kind's");
    assert_eq!(super::kind_of_dex_in(&models, 0), None);
    let mount = super::land_mount_in(&models, 77).expect("the kind's mount");
    assert_eq!((mount.key.as_str(), mount.speed), ("ponyta", 3.0), "the kind's ride speed, not the form's");
    // The shiny model is one more entry under its own key: never a kind (number 0), never a form, on the shiny file.
    let shiny = &models["a_charizard_mega_x_shiny"];
    assert_eq!((shiny.dex, shiny.form, shiny.path.as_str()), (0, false, "ms.glb"));
    assert_eq!(models["a_charizard_mega_x"].path, "m.glb");
    assert!(!models.contains_key("charizard_shiny"), "a kind with no shiny file has no shiny model");
}

use super::Lru;

#[test]
fn cache_keeps_recent_models_and_never_drops_the_team_or_one_on_screen() {
    let mut lru = Lru::default();
    for k in ["a", "b", "c", "d", "e"] {
        lru.touch(k);
    }
    lru.touch("b"); // used again: now the most recent
    assert_eq!(lru.trim(3), vec!["a".to_string(), "c".to_string()], "least recently used go first");
    lru.pinned = ["d".to_string(), "e".to_string()].into();
    assert_eq!(lru.trim(1), vec!["b".to_string()], "the team and models on screen stay, over budget if need be");
    assert_eq!(lru.trim(0), Vec::<String>::new());
    assert_eq!(lru.first().map(String::as_str), Some("e"));
}
