//! `mod ss_anne_tests` of `field_screen.rs`, moved out of it whole (tools/split_hot_files.py): nothing here changed.
use super::*;
use firered_native_prototype::sound::Request;
use firered_native_prototype::Cell;

/// VAR_MAP_SCENE_VERMILION_CITY (include/constants/vars.h) and FLAG_HIDE_SS_ANNE (flags.h).
const SCENE: u16 = 0x407E;
const HIDE_SS_ANNE: u16 = 0x087;

/// The player comes out of the ship onto the harbour with the CUT in his bag (the scene variable at 1), and the field's own
/// update plays SSAnne_Exterior_ExitSSAnne: `getplayerxy` reads where he stands, the 50 frames' wait, the horn, the ship slides
/// a fifth of a pixel a frame until its x is below -120 pixels (FireRed's `Task_SSAnneRun` on the screen's x the camera gives
/// it), the horn again, 40 frames, the ship's object is taken off the map (FLAG_HIDE_SS_ANNE), RED walks up and is warped to
/// Vermilion, where the scene variable goes on to 3 (the sailor says the ship set sail).
#[test]
fn the_ship_leaves_as_the_player_sees_firered_s_script_play() {
    let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
    let mut game = firered_native_prototype::Game::new(&world, "ssanne_exterior");
    game.map = "ssanne_exterior".into();
    // The cell he comes out on: the corridor's door (32, 14), south of FireRed's y 7, so the script has him turn in place.
    game.position = Cell(32, 14);
    game.facing = Cell(0, 1);
    let mut session = Session::new_game_as(Default::default(), &mut game, &world, firered_native_prototype::core::Play::Story);
    session.state.events.var_set(SCENE, 1).unwrap();
    let mut prefs = Preferences::load(Default::default());
    prefs.field_scripts = true;
    prefs.actor_scenes = true;
    prefs.music = false;
    prefs.quick_start = false;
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
    let (mut began, mut slid, mut wake_seen, mut puffs_seen, mut waited) = (None, 0, false, 0usize, 0u32);
    let mut boat_cell = None;
    for frame in 0..30_000u32 {
        app.update();
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.release(KeyCode::Space);
        keys.clear();
        let world = app.world();
        let (field, simulation) = (world.resource::<Field>(), world.resource::<Simulation>());
        if boat_cell.is_none() {
            boat_cell = field.actors.actors.iter().find(|a| a.object.local_id == 1 && a.present).map(|a| a.at.0);
        }
        let d = &field.departure;
        if d.active() {
            began.get_or_insert(frame);
            slid = slid.min(d.boat_offset());
            wake_seen |= d.wake_offset().is_some();
            puffs_seen = puffs_seen.max(d.smoke_offsets().len());
            // The script holds (`waitstate`) while the task runs: the player has not been warped away.
            assert_eq!(simulation.game.map, "ssanne_exterior", "frame {frame}");
        } else if began.is_none() {
            waited += 1;
        }
        if simulation.game.map == "vermilion" && !field.active() && !field.entering() && world.resource::<Session>().state.events.var_get(SCENE).unwrap() == 3 {
            break;
        }
    }
    let world = app.world();
    let (field, simulation, session) = (world.resource::<Field>(), world.resource::<Simulation>(), world.resource::<Session>());
    let boat = boat_cell.expect("the ship's object stood on the harbour");
    // The ship began after the script's wait of 50 frames, and slid until its x on the screen was below -120 pixels: the camera on
    // the player (cell 32) puts the boat's cell at 120 + 16 * (boat - 32); the first x2 that takes it below is -(that + 121).
    assert!(began.is_some() && waited >= 50, "the departure began after {waited} frames of the script: {began:?}");
    let start = 120 + 16 * (boat - 32);
    assert_eq!(slid, -(start + 121), "the boat slid a pixel every five frames, to the frame its x was below -120");
    assert!(wake_seen && puffs_seen >= 1, "the wake and the smoke were there (wake {wake_seen}, puffs {puffs_seen})");
    // The horn at the special and again when the ship is gone: SE_SS_ANNE_HORN twice, none of its own at any other time.
    let horns = session_horns(app.world());
    assert_eq!(horns, 2, "the horn sounded {horns} times");
    // Afterwards: the object is off the map, the player stands in Vermilion where the scene walked him, the scene variable is 3.
    assert!(session.state.events.flag_get(HIDE_SS_ANNE), "the ship's object was removed");
    assert_eq!(session.state.events.var_get(SCENE).unwrap(), 3);
    assert_eq!(simulation.game.map, "vermilion");
    assert_eq!(simulation.game.position, Cell(23, 32), "warped to (23, 34) and walked up two");
    assert!(!field.departure.begun(), "the scene is over with the script");
}

/// How many times SE_SS_ANNE_HORN was asked for.
fn session_horns(world: &bevy::prelude::World) -> usize {
    let sound = world.resource::<super::super::sound_device::SoundPlayer>();
    sound.sounds.requests().iter().filter(|r| **r == Request::Effect(firered_native_prototype::ss_anne_scene::SE_SS_ANNE_HORN)).count()
}
