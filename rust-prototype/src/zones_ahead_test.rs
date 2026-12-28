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
