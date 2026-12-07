//! `mod map_load_tests` of `field_screen.rs`, moved out of it whole (tools/split_hot_files.py): nothing here changed.
use super::*;

/// BL-3200 (the owner: "red teleports if talking to someone / something while being a little off center from a cell"):
/// in free movement a script that does not move the player leaves him exactly where he stood, facing what it left him
/// facing; a script that walked him, or that put him on another cell, leaves him on the cell it left him on.
#[test]
fn a_script_that_does_not_move_the_player_leaves_him_where_he_stood() {
    let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
    let game = firered_native_prototype::Game::new(&world, "pallet");
    let mut simulation = Simulation {
        went_through: false,
        free: firered_native_prototype::free::Controller::new(&game),
        free_vector: [0.; 2],
        free_active: true,
        free_prev: None,
        world: world.clone(),
        game,
        displayed: Vec3::ZERO,
        blend: true,
        ticks: 0,
        accumulator: 0.,
        controls: firered_native_prototype::Input::default(),
        moving: false,
        dirty: false,
    };
    let cell = simulation.game.position;
    let between = [cell.0 as f32 + 0.31, cell.1 as f32 - 0.27];
    let mut field = Field::new(0);
    // He stands between cells and reads a sign: the script takes him, turns him, and ends.
    simulation.free.position = between;
    field.stood = Some((simulation.game.map.clone(), cell));
    field.player_walked = false;
    assert!(field.stands_where_he_stood(&simulation.game));
    simulation.game.facing = firered_native_prototype::Cell(1, 0);
    free_after_script(&field, &mut simulation);
    assert_eq!(simulation.free.position, between, "pressing A moved nobody");
    assert!((simulation.free.yaw - std::f32::consts::FRAC_PI_2).abs() < 1e-5, "he faces what the script left him facing");
    // (A movement that only turns him or makes him wait never sets `player_walked`: the field's update sets it when
    // his own movement first takes him off the cell the script found him on.)
    // A script that gave him a walk of his own leaves him on the cell that walk ended on.
    field.player_walked = true;
    free_after_script(&field, &mut simulation);
    assert_eq!(simulation.free.position, [cell.0 as f32, cell.1 as f32]);
    // A walk that ended before the gap was walked off: he stands where he is drawn, not a jump away; asked twice
    // (the script's end asks twice in one frame) it is the same place.
    field.slide = [0.2, -0.1];
    free_after_script(&field, &mut simulation);
    free_after_script(&field, &mut simulation);
    assert_eq!(simulation.free.position, [cell.0 as f32 + 0.2, cell.1 as f32 - 0.1]);
    field.slide = [0.; 2];
    // A script that put him on another cell (a warp, a new place) does too.
    simulation.free.position = between;
    field.player_walked = false;
    simulation.game.position = firered_native_prototype::Cell(cell.0 + 2, cell.1);
    free_after_script(&field, &mut simulation);
    assert_eq!(simulation.free.position, [cell.0 as f32 + 2., cell.1 as f32]);
    // On the grid nothing changes: he is on his cell.
    simulation.free_active = false;
    simulation.free.position = between;
    field.stood = Some((simulation.game.map.clone(), simulation.game.position));
    free_after_script(&field, &mut simulation);
    assert_eq!(simulation.free.position, [cell.0 as f32 + 2., cell.1 as f32]);
}

/// BL-3199: the field's map load clears the temporary flags and variables FIRST, before the map's people are made and its entry
/// scripts queued: a temporary value left behind on the map before is gone after the scene's load, in both modes.
#[test]
fn the_field_clears_the_temporaries_as_the_first_thing_of_a_map_load() {
    let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
    for scripts in [true, false] {
        let mut game = firered_native_prototype::Game::new(&world, "pallet");
        let mut session = Session::new_game_as(Default::default(), &mut game, &world, firered_native_prototype::core::Play::Story);
        let mut simulation = Simulation {
            went_through: false,
            free: firered_native_prototype::free::Controller::new(&game),
            free_vector: [0.; 2],
            free_active: false,
            free_prev: None,
            world: world.clone(),
            game,
            displayed: Vec3::ZERO,
            blend: true,
            ticks: 0,
            accumulator: 0.,
            controls: firered_native_prototype::Input::default(),
            moving: false,
            dirty: false,
        };
        let mut field = Field::new(0);
        field.scene(&mut simulation, &mut session, scripts).unwrap();
        // A temporary flag and variable left on the map behind; the player walks into the next.
        session.state.events.flag_set(2);
        session.state.events.var_set(0x4002, 7).unwrap();
        // ... and templates a script set on the next map's people on an earlier visit, or that an old save kept.
        session.actors.insert("route1".into(), Vec::new());
        let at = simulation.world.map("route1").spawn;
        simulation.place("route1", at, None);
        // (This test runs no script: the entry script Pallet Town's load asked for is dropped, so it holds nothing here.)
        simulation.game.pending_script = None;
        // A line is up as the map loads (the whiteout's, after a lost battle).
        simulation.game.dialogue = Some(("Whiteout".into(), vec!["a line".into()], 0));
        field.scene(&mut simulation, &mut session, scripts).unwrap();
        assert!(!session.actors.contains_key("route1"), "scripts {scripts}: the entered map's templates are fresh from its header");
        // The hold waits behind that line without locking the player, or A could never close it; once it is closed the
        // entry scripts are looked at and the hold ends (Route 1 has none).
        assert!(!simulation.game.script_locked, "scripts {scripts}: a line up at a map load can be answered");
        simulation.game.dialogue = None;
        field.scene(&mut simulation, &mut session, scripts).unwrap();
        assert!(!field.entering() && !simulation.game.script_locked, "scripts {scripts}: the hold ends after the line");
        assert!(!session.state.events.flag_get(2) && session.state.events.var_get(0x4002).unwrap() == 0, "scripts {scripts}: cleared by the load");
        // A warp that lands on the SAME map is a map load too (FireRed's LoadMapFromWarp runs at every warp).
        session.state.events.flag_set(2);
        simulation.game.warps += 1;
        field.scene(&mut simulation, &mut session, scripts).unwrap();
        assert!(!session.state.events.flag_get(2), "scripts {scripts}: a warp onto the same map clears the temporaries");
        // Standing on the map is not a map load: a value a script sets now lives on.
        session.state.events.flag_set(2);
        field.scene(&mut simulation, &mut session, scripts).unwrap();
        assert!(session.state.events.flag_get(2), "scripts {scripts}: only a load clears");
    }
}
