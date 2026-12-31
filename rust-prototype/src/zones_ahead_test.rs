//! BUG-24511ded: the next view's files were read and parsed on the frame the border came near. They are read on a background task.
use super::tests::five_frames_of;
use super::*;

#[test]
fn the_frame_a_border_comes_near_reads_none_of_the_next_views_files() {
    let dir = firered_native_prototype::TestPath::new(format!("zone-task-{}", firered_native_prototype::test_run_id()));
    std::fs::create_dir_all(dir.join("world").join("models")).unwrap();
    for zone in ["pallet", "route1"] {
        std::fs::write(dir.join("world").join("models").join(format!("{zone}.glb")), b"fixture").unwrap();
    }
    let mut world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
    for map in world.maps.iter_mut().filter(|m| m.id == "pallet" || m.id == "route1") {
        map.heights = vec![0.; map.width() * map.height()];
    }
    let (mut app, _dir) = five_frames_of(world, "pallet", Default::default(), dir);
    app.init_resource::<ZonesAhead>().add_systems(Update, ask_zones_ahead);
    app.world_mut().resource_mut::<crate::Simulation>().game.position = firered_native_prototype::Cell(12, 2);
    app.update();
    let ahead = app.world().resource::<ZonesAhead>();
    assert!(ahead.held.is_empty() && ahead.waiting.is_empty(), "read on the frame itself: {} held, {} waiting", ahead.held.len(), ahead.waiting.len());
    let held = (0..2000).any(|_| {
        std::thread::sleep(std::time::Duration::from_millis(2));
        app.update();
        !app.world().resource::<ZonesAhead>().held.is_empty()
    });
    assert!(held, "Route 1 lies two cells north and its model is never asked");
}

/// BUG-24511ded: the head of a door's or a gate's file (its motions) was read on the frame RED crossed: those pieces are not made ahead,
/// and nothing read their heads on the way.
#[test]
fn a_moving_piece_s_head_is_read_on_the_way_and_not_on_the_crossing_s_frame() {
    let dir = firered_native_prototype::TestPath::new(format!("zone-heads-{}", firered_native_prototype::test_run_id()));
    for sub in ["models", "pieces"] {
        std::fs::create_dir_all(dir.join(sub)).unwrap();
    }
    let json = br#"{"animations": [{"name": "start"}]}"#;
    let mut glb = b"glTF".to_vec();
    for word in [2, 20 + json.len() as u32, json.len() as u32, 0x4E4F534A] {
        glb.extend(word.to_le_bytes());
    }
    glb.extend(json);
    let door = dir.join("pieces/gate.glb");
    std::fs::write(&door, glb).unwrap();
    std::fs::write(dir.join("models/next.json"), r#"{"pieces": [{"model": "pieces/gate.glb", "at": [1, 0, 1]}]}"#).unwrap();
    let gate = Vec3::from(firered_native_prototype::world_zone::placed([1., 0., 1.]));
    let made = can_wait(&dir, "next", Default::default(), &[gate]);
    assert!(made.is_empty(), "the gate's piece is the crossing's own");
    assert!(firered_native_prototype::world_zone::head_kept(&door), "its head is read on the way");
}

/// BUG-24511ded, a door: nothing of the room behind it was asked before the screen was black, so the black lasted as long as its files.
#[test]
fn the_room_behind_a_door_is_asked_for_as_red_walks_up_to_it() {
    let dir = firered_native_prototype::TestPath::new(format!("zone-door-{}", firered_native_prototype::test_run_id()));
    std::fs::create_dir_all(dir.join("world").join("models")).unwrap();
    let mut world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
    let door = world.map("pallet").warps.iter().find(|w| w.to_indoor == Some(true)).expect("a house in Pallet").clone();
    for zone in ["pallet", door.map.as_str()] {
        std::fs::write(dir.join("world").join("models").join(format!("{zone}.glb")), b"fixture").unwrap();
    }
    for map in world.maps.iter_mut().filter(|m| m.id == "pallet" || m.id == door.map) {
        map.heights = vec![0.; map.width() * map.height()];
    }
    let (mut app, _dir) = five_frames_of(world, "pallet", Default::default(), dir);
    app.init_resource::<ZonesAhead>().add_systems(Update, ask_zones_ahead);
    app.world_mut().resource_mut::<crate::Simulation>().game.position = firered_native_prototype::Cell(door.at.0, door.at.1 + 2);
    let wanted = format!("{}.glb", door.map);
    let held = (0..2000).any(|_| {
        std::thread::sleep(std::time::Duration::from_millis(2));
        app.update();
        let server = app.world().resource::<AssetServer>();
        app.world().resource::<ZonesAhead>().held.iter().any(|h| server.get_path(h.id()).is_some_and(|p| p.to_string().contains(&wanted)))
    });
    assert!(held, "two cells before the door of {} and its model is not asked", door.map);
    assert!(app.world().resource::<ZonesAhead>().waiting.is_empty(), "a room's pieces are not stood in the open ahead");
}

/// BUG-24511ded: the crossing's picture read every drawn zone's files again (6 to 11 ms of it on the walks of record).
#[test]
fn a_zone_read_on_the_walk_up_is_not_read_again_on_the_crossing() {
    let dir = firered_native_prototype::TestPath::new(format!("zone-reads-{}", firered_native_prototype::test_run_id()));
    std::fs::create_dir_all(dir.join("models")).unwrap();
    std::fs::write(dir.join("models/next.json"), r#"{"pieces": [{"model": "pieces/a.glb", "at": [1, 0, 1]}]}"#).unwrap();
    let mut reads = Reads::default();
    reads.insert(("next".to_string(), Default::default(), None), read_zone(&dir, "next", Default::default(), None).expect("read"));
    std::fs::remove_file(dir.join("models/next.json")).unwrap();
    let kept = take_read(&mut reads, &dir, "next", Default::default(), None).expect("held");
    assert_eq!(kept.placed.len(), 1, "read again on the crossing");
    assert!(take_read(&mut reads, &dir, "next", Default::default(), None).is_some_and(|r| r.placed.is_empty()), "taken once; then read from disk");
}

/// BUG-24511ded, the black through a door: the people of the room behind it were first asked under the black, and the darkness held for
/// their models (up to 2 s). Their files are asked on the walk up, with the room's.
#[test]
fn the_people_behind_a_door_are_among_what_is_asked_on_the_walk_up() {
    let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
    let door = world.map("pallet").warps.iter().find(|w| w.to_indoor == Some(true) && !world.map(&w.map).npcs.is_empty()).expect("a house with people").clone();
    let keys = people_keys(&world, &door.map);
    assert!(!keys.is_empty(), "nobody's model is asked for {}", door.map);
}

/// (a warp's own frames: what was asked stands until the arrival is drawn)
#[test]
fn what_was_asked_ahead_is_not_let_go_while_the_new_place_is_not_drawn() {
    let dir = firered_native_prototype::TestPath::new(format!("zone-dirty-{}", firered_native_prototype::test_run_id()));
    std::fs::create_dir_all(dir.join("world").join("models")).unwrap();
    let mut world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
    let door = world.map("pallet").warps.iter().find(|w| w.to_indoor == Some(true)).expect("a house in Pallet").clone();
    for zone in ["pallet", door.map.as_str()] {
        std::fs::write(dir.join("world").join("models").join(format!("{zone}.glb")), b"fixture").unwrap();
    }
    for map in world.maps.iter_mut().filter(|m| m.id == "pallet" || m.id == door.map) {
        map.heights = vec![0.; map.width() * map.height()];
    }
    let (mut app, _dir) = five_frames_of(world, "pallet", Default::default(), dir);
    app.init_resource::<ZonesAhead>().add_systems(Update, ask_zones_ahead);
    app.world_mut().resource_mut::<crate::Simulation>().game.position = firered_native_prototype::Cell(door.at.0, door.at.1 + 2);
    let asked = (0..2000).any(|_| {
        std::thread::sleep(std::time::Duration::from_millis(2));
        app.update();
        !app.world().resource::<ZonesAhead>().held.is_empty()
    });
    assert!(asked);
    let mut sim = app.world_mut().resource_mut::<crate::Simulation>();
    sim.game.position = firered_native_prototype::Cell(0, 0);
    sim.dirty = true;
    app.update();
    assert!(!app.world().resource::<ZonesAhead>().held.is_empty(), "let go before the rebuild took it");
}
