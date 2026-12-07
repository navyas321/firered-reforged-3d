//! `mod script_music_tests` of `field_screen.rs`, moved out of it whole (tools/split_hot_files.py): nothing here changed.
use super::*;
use firered_native_prototype::{core::{OtId, Pokemon}, Game, Input};

/// An app with the field's own update system for `map` (the stand-in for the whole game: the world, a saved game, the actors),
/// whose clock the test moves one FireRed frame at a time.
fn script_app(world: &firered_native_prototype::World, map: &str) -> App {
    let mut game = Game::new(world, map);
    game.map = map.into();
    let mut session = Session::open(Default::default(), false, &mut game, world);
    let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 5, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
    session.state.party.push(mon);
    let mut prefs = Preferences::load(Default::default());
    prefs.field_scripts = true;
    prefs.actor_scenes = true;
    prefs.battle_slice = true;
    prefs.music = false;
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
        controls: Input::default(),
        moving: false,
        dirty: false,
    })
    .insert_resource(session)
    .insert_resource(prefs)
    .insert_resource(Field::new(0))
    .insert_resource(Replay::new(false, Default::default(), false))
    .insert_resource(crate::battle_screen::Screen::new(false))
    .insert_resource(crate::roaming::Roamers::new(1))
    .insert_resource(crate::sound_device::SoundPlayer::new(std::path::PathBuf::from("no-such-folder"), true))
    .init_resource::<crate::team_screen::Team>()
    .init_resource::<crate::boxes_screen::BoxesScreen>()
    .init_resource::<crate::evolution_screen::Evolution>()
    .init_resource::<crate::script_music::ScriptMusic>()
    .insert_resource(crate::shop_screen::ShopScreen::new(firered_native_prototype::shops::Shops::default()))
    .insert_resource(ButtonInput::<KeyCode>::default())
    .insert_resource(Time::<()>::default())
    // The sound player's clock runs (a fanfare's wait ends), as in the game.
    .add_systems(Update, (crate::sound_device::advance, update).chain());
    app
}

/// One FireRed frame: the clock moves by it, A is pressed when a line waits for it (every fourth frame, as a player taps).
fn frame(app: &mut App, press: bool) {
    app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f64(1. / firered_native_prototype::TICK_HZ));
    {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.release(KeyCode::Space);
        keys.clear();
        if press {
            keys.press(KeyCode::Space);
        }
    }
    app.update();
}

/// The scripts' music and fades through the real update (BL-3335 STUBS "the scripts' music and fades"): Pewter's singing
/// JIGGLYPUFF (`fadeoutbgm 0`, `playbgm MUS_JIGGLYPUFF`, `delay 455`, `playbgm MUS_POKE_CENTER, 1`) asks its songs at its
/// commands, waits the 64 frames of the pause fade, and leaves the Center's song saved; Cerulean's Rocket grunt fades the
/// screen to black and back (`fadescreen FADE_TO_BLACK`, `FADE_FROM_BLACK`) in FireRed's 23 frames each, the script waiting.
#[test]
fn a_scripts_songs_and_fades_come_at_their_commands_and_last_firereds_frames() {
    let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
    // -- the song
    let mut app = script_app(&world, "pewter_center");
    app.world_mut().resource_mut::<Simulation>().game.pending_script = Some(("PewterCity_PokemonCenter_1F_EventScript_Jigglypuff".into(), String::new()));
    let (mut asked, mut at) = (Vec::new(), 0usize);
    for n in 0..1500 {
        let waiting = app.world().resource::<Simulation>().game.dialogue.is_some();
        frame(&mut app, waiting && n % 4 == 0);
        let log = &app.world().resource::<crate::script_music::ScriptMusic>().log;
        while at < log.len() {
            asked.push((n, log[at].clone()));
            at += 1;
        }
        if asked.iter().any(|(_, l)| l.contains("Save") || l.contains("save: true")) && !app.world().resource::<Field>().active() {
            break;
        }
    }
    let lines: Vec<&str> = asked.iter().map(|(_, l)| l.as_str()).collect();
    assert!(lines[0].contains("FadeOut(0)") && lines[1].contains("Play { song: 276, save: false }") && lines[2].contains("Play { song: 303, save: true }"), "{asked:?}");
    let fade_wait = asked[1].0 - asked[0].0;
    assert!((64..=66).contains(&fade_wait), "the pause fade is 64 frames, the script waits for it: {fade_wait}");
    let sung = asked[2].0 - asked[1].0;
    assert!(sung >= 455, "`delay 455` after the song starts: {sung}");
    let music = app.world().resource::<crate::script_music::ScriptMusic>();
    assert_eq!((music.saved(), music.field_song(0)), (303, (303, true)), "the Center's song is the saved one");
    // -- the fade
    let mut app = script_app(&world, "cerulean");
    app.world_mut().resource_mut::<Simulation>().game.pending_script = Some(("CeruleanCity_EventScript_GruntDefeated".into(), String::new()));
    let (mut started, mut ended, mut frames_seen) = (Vec::new(), Vec::new(), 0u32);
    let mut was_active = false;
    for n in 0..3000 {
        let waiting = app.world().resource::<Simulation>().game.dialogue.is_some();
        frame(&mut app, waiting && n % 4 == 0);
        let fade = &app.world().resource::<Field>().fade;
        if fade.count as usize > started.len() {
            started.push(n);
        }
        if was_active && !fade.active() {
            ended.push(n);
        }
        was_active = fade.active();
        frames_seen = n;
        if started.len() == 2 && ended.len() == 1 {
            break;
        }
    }
    let (field, game) = (app.world().resource::<Field>(), &app.world().resource::<Simulation>().game);
    assert_eq!((started.len(), ended.len()), (2, 1), "two fades in {frames_seen} frames; the script {:?} waits on {}; line {:?}; error {:?}", field.script_label, field.waiting_on(), game.dialogue.as_ref().map(|d| d.1.clone()), app.world().resource::<Session>().error);
    // The first fade ends in the very update the script goes on with the second (nothing takes a frame between them: removeobject).
    assert_eq!(started[1] - started[0], 23, "to black: BeginNormalPaletteFade 0 to 16 at delay 0 is 23 frames");
    assert_eq!(ended[0] - started[1], 23, "and back from black: 23 frames");
}
