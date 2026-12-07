//! `mod scripted_walk_tests` of `field_screen.rs`, moved out of it whole (tools/split_hot_files.py): nothing here changed.
use super::*;

/// BL-3243 (the owner's photo): in Pewter City the Gym guide's script walks the player. On a map whose ground is not 0
/// the player is drawn on that ground at every step of the script's walk (the walk once kept him at 0, three below the
/// street, with the camera on the ground), no box is up empty and the field is not free (so no controls bar) while
/// the script runs. Through the field's own update, the script's own lines turned with the confirm key.
#[test]
fn a_scripts_walk_keeps_the_player_on_the_ground_with_no_empty_box_and_no_controls_bar() {
    let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
    let mut game = firered_native_prototype::Game::new(&world, "pewter");
    game.map = "pewter".into();
    game.position = firered_native_prototype::Cell(41, 22);
    game.facing = firered_native_prototype::Cell(1, 0);
    let session = Session::new_game_as(Default::default(), &mut game, &world, firered_native_prototype::core::Play::Story);
    let mut prefs = Preferences::load(Default::default());
    prefs.field_scripts = true;
    prefs.actor_scenes = true;
    prefs.music = false;
    prefs.letsgo_scenery = true;
    prefs.quick_start = false;
    // Pewter's streets are 3.0 above the sea, as the installed import has them (the map's base height).
    let mut scenery = super::super::models::Scenery::default();
    scenery.bases.insert("pewter".into(), 3.0);
    let mut app = App::new();
    app.insert_resource(Simulation {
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
    })
    .insert_resource(session)
    .insert_resource(prefs)
    .insert_resource(scenery)
    .insert_resource(Field::new(0))
    .insert_resource(Replay::new(true, Default::default(), true))
    .insert_resource(super::super::battle_screen::Screen::new(false))
    .insert_resource(super::super::roaming::Roamers::new(1))
    .insert_resource(super::super::sound_device::SoundPlayer::new(std::path::PathBuf::from("no-such-folder"), true))
    .init_resource::<super::super::team_screen::Team>()
    .init_resource::<super::super::script_music::ScriptMusic>()
    .insert_resource(super::super::shop_screen::ShopScreen::new(firered_native_prototype::shops::Shops::default()))
    .init_resource::<super::super::boxes_screen::BoxesScreen>()
    .init_resource::<super::super::evolution_screen::Evolution>()
    .insert_resource(ButtonInput::<KeyCode>::default())
    .insert_resource(Time::<()>::default())
    .add_systems(Update, update);
    // The map loads; then the player steps onto the guide's trigger (42, 22).
    for _ in 0..600 {
        app.update();
        if !app.world().resource::<Field>().entering() {
            break;
        }
    }
    app.world_mut().resource_mut::<Simulation>().game.position = firered_native_prototype::Cell(42, 22);
    let (mut walked, mut ran, mut ended) = (0, false, false);
    for frame in 0..9000 {
        if app.world().resource::<Simulation>().game.dialogue.is_some() && frame % 8 == 0 {
            app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::Space);
        }
        app.update();
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.release(KeyCode::Space);
        keys.clear();
        let world = app.world();
        let (field, simulation, session, prefs) = (world.resource::<Field>(), world.resource::<Simulation>(), world.resource::<Session>(), world.resource::<Preferences>());
        if field.active() {
            ran = true;
            if simulation.game.dialogue.is_none() {
                assert!(!super::super::text_box_needed(prefs, simulation, session, field), "frame {frame}: a box is up with nothing in it");
                assert!(!super::super::field_free(prefs, simulation, session, field), "frame {frame}: the controls bar would show during the script");
            }
            if field.player_walked {
                walked += 1;
                assert!((simulation.displayed.y - 3.0).abs() < 1e-4, "frame {frame}: drawn at {} on a street at 3", simulation.displayed.y);
                // The camera the presentation builds from that drawn position (one frame of reference): its boom stays in
                // the rig's range and its eye above his head's height, on every frame of the walk.
                let target = simulation.displayed + Vec3::Y * 1.15;
                let scenery = world.resource::<super::super::models::Scenery>();
                let (pitch, boom) = super::super::presentation::clear_view(&simulation.world, &simulation.game.map, scenery, true, target, 0., 0.42, firered_native_prototype::riding::CAMERA_BOOM);
                let direction = super::super::presentation::boom_direction(0., pitch);
                assert!((super::super::presentation::MIN_BOOM..=4.6).contains(&boom), "frame {frame}: boom {boom}");
                let eye = super::super::presentation::eye_of(target, direction, boom, |x, z| scenery.ground(true, &simulation.game.map, x, z));
                assert!(eye.y - simulation.displayed.y >= 1.2, "frame {frame}: the eye is {} above his feet", eye.y - simulation.displayed.y);
                assert!(eye.distance(target) < 5., "frame {frame}: the eye is {} from what it follows", eye.distance(target));
            }
        } else if ran {
            ended = true;
            break;
        }
    }
    { let w = app.world(); let (f, sim) = (w.resource::<Field>(), w.resource::<Simulation>()); assert!(ran && ended, "the guide's script did not run to its end: ran {ran} ended {ended} walked {walked} entering {} label {} map {} pos {:?} dialogue {:?} locked {} waiting {}", f.entering(), f.script_label, sim.game.map, sim.game.position, sim.game.dialogue, sim.game.script_locked, f.waiting.is_some()); }
    assert!(walked > 100, "the script walked the player only {walked} frames");
}
