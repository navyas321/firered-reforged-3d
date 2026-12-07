//! `mod trainer_music_tests` of `field_screen.rs`, moved out of it whole (tools/split_hot_files.py): nothing here changed.
use super::*;
use firered_native_prototype::{core::{OtId, Pokemon}, Cell, Game, Input};

/// Every trainer in the game's data has the song PlayTrainerEncounterMusic's switch gives his kind (battle_setup.c: FEMALE, GIRL
/// and TWINS play 284; MALE, INTENSE, COOL, SWIMMER, ELITE_FOUR, HIKER, INTERVIEWER and RICH 285; every other kind 283), by one
/// assertion over all of them: the imported table is FireRed's own, this is the C's switch written once as the oracle.
#[test]
fn every_trainer_has_the_song_the_switch_gives_his_kind() {
    let core = firered_native_prototype::core::Data::source();
    let switch = |kind: &str| match kind {
        "TRAINER_ENCOUNTER_MUSIC_FEMALE" | "TRAINER_ENCOUNTER_MUSIC_GIRL" | "TRAINER_ENCOUNTER_MUSIC_TWINS" => 284,
        "TRAINER_ENCOUNTER_MUSIC_MALE" | "TRAINER_ENCOUNTER_MUSIC_INTENSE" | "TRAINER_ENCOUNTER_MUSIC_COOL" | "TRAINER_ENCOUNTER_MUSIC_SWIMMER" | "TRAINER_ENCOUNTER_MUSIC_ELITE_FOUR"
        | "TRAINER_ENCOUNTER_MUSIC_HIKER" | "TRAINER_ENCOUNTER_MUSIC_INTERVIEWER" | "TRAINER_ENCOUNTER_MUSIC_RICH" => 285,
        _ => 283,
    };
    let wrong: Vec<String> = core
        .trainers
        .iter()
        .filter(|(id, t)| core.encounter_song(id.parse().unwrap()) != Some(switch(&t.encounter)))
        .map(|(id, t)| format!("{id} {} {}", t.key, t.encounter))
        .collect();
    assert!(!core.trainers.is_empty() && wrong.is_empty(), "{wrong:?}");
}

/// A spotting trainer whose own `trainerbattle` is a NO_MUSIC mode plays none (the mode is read from his command), and one in an
/// ordinary mode plays his song: one decision for a spotted and a talked-to trainer.
#[test]
fn the_modes_that_play_no_song_play_none() {
    let core = firered_native_prototype::core::Data::source();
    let mut field = Field::new(0);
    for mode in [1, 8] {
        field.encounter = None;
        field.start_encounter_music(&core, 102, mode);
        assert_eq!(field.encounter, None, "mode {mode}");
    }
    field.start_encounter_music(&core, 102, 0);
    assert_eq!(field.encounter, core.encounter_song(102));
    // LT. SURGE's and the gym leaders' own commands (TRAINER_BATTLE_CONTINUE_SCRIPT_NO_MUSIC) are read from the script itself.
    let data = Data::source();
    let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
    let mut modes = std::collections::BTreeSet::new();
    for map in &world.maps {
        for npc in &map.npcs {
            if let Ok(vm) = Vm::start(&data, &npc.script) {
                if let Some(mode) = vm.peek_battle_mode(&data) {
                    modes.insert(mode);
                }
            }
        }
    }
    assert!(modes.contains(&0), "{modes:?}");
}

/// The real update path (the field's system and the music's, as the game runs them): a trainer in the Viridian Forest sees the
/// player, and the encounter song is asked for at the "!", the battle's song when the battle begins, and the field's after it.
#[test]
fn a_trainer_who_spots_the_player_plays_his_song_then_the_battles_then_the_fields() {
    let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
    let intro = firered_native_prototype::intro::Intro::load(std::path::Path::new("data/intro.json")).unwrap();
    let mut game = Game::new(&world, "viridian_forest");
    game.map = "viridian_forest".into();
    let mut session = Session::open(Default::default(), false, &mut game, &world);
    let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 40, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
    session.state.party.push(mon);
    // A trainer of the forest who sees two or more cells and has not been fought, and the cell he sees the player from.
    let mut probe = Field::new(0);
    probe.actors.load(&probe.actor_data, "viridian_forest", &session.state, &[]).unwrap();
    let (at, facing, sight, trainer) = probe
        .actors
        .actors
        .iter()
        .filter(|a| a.present && a.object.trainer_type != 0 && a.object.trainer_sight >= 2)
        .find_map(|a| Vm::start(&probe.data, &a.object.script).ok().and_then(|vm| vm.peek_trainer(&probe.data)).map(|t| (a.at, a.facing, a.object.trainer_sight as i32, t)))
        .expect("a trainer with sight 2 or more in the forest");
    let song = session.data.encounter_song(trainer).unwrap();
    let spotted = super::super::music::encounter_file(song).unwrap();
    game.position = Cell(at.0 + facing.0 * sight, at.1 + facing.1 * sight);
    game.facing = Cell(-facing.0, -facing.1);
    let mut prefs = Preferences::load(Default::default());
    prefs.field_scripts = true;
    prefs.actor_scenes = true;
    prefs.battle_slice = true;
    prefs.music = false;
    let dir = std::env::temp_dir().join(format!("fr3d-trainer-music-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("music")).unwrap();
    let forest = super::super::music::map_song(world.map("viridian_forest").music);
    for f in [spotted, "battle_trainer", forest] {
        std::fs::write(dir.join("music").join(format!("{f}.wav")), b"").unwrap();
    }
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
    .insert_resource(super::super::battle_screen::Screen::new(false))
    .insert_resource(super::super::roaming::Roamers::new(1))
    .insert_resource(super::super::sound_device::SoundPlayer::new(std::path::PathBuf::from("no-such-folder"), true))
    .init_resource::<super::super::team_screen::Team>()
    .init_resource::<super::super::script_music::ScriptMusic>()
    .insert_resource(super::super::shop_screen::ShopScreen::new(firered_native_prototype::shops::Shops::default()))
    .init_resource::<super::super::boxes_screen::BoxesScreen>()
    .insert_resource(ButtonInput::<KeyCode>::default())
    .insert_resource(Time::<()>::default())
    .insert_resource(super::super::music::Music::new(dir.clone(), true))
    .init_resource::<super::super::battle_director::Director>()
    .init_resource::<super::super::evolution_screen::Evolution>()
    .insert_resource(super::super::welcome_screen::WelcomeScreen::new(intro))
    .add_systems(Update, (update, super::super::music::update).chain());
    app.world_mut().spawn((Window::default(), bevy::window::PrimaryWindow));
    let mut heard: Vec<(u32, &'static str)> = Vec::new();
    let mut battle_at = None;
    for frame in 0..6000u32 {
        app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_micros(16_667));
        {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.release(KeyCode::Space);
            if frame % 12 == 0 {
                keys.press(KeyCode::Space);
            }
        }
        app.update();
        let wanted = app.world().resource::<super::super::music::Music>().wanted.unwrap_or("");
        if heard.last().map(|h| h.1) != Some(wanted) {
            heard.push((frame, wanted));
        }
        if app.world().resource::<super::super::battle_screen::Screen>().active {
            battle_at = Some(frame);
            break;
        }
    }
    assert!(battle_at.is_some(), "the trainer never began a battle: {heard:?}");
    // The battle runs a while (the battle's song), then the player wins: the script goes on and the field's own song is asked
    // for again.
    for _ in 0..30 {
        app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_micros(16_667));
        app.update();
    }
    {
        let mut screen = app.world_mut().resource_mut::<super::super::battle_screen::Screen>();
        screen.battle.winner = Some(0);
        screen.active = false;
    }
    for frame in 0..600u32 {
        app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_micros(16_667));
        app.update();
        let wanted = app.world().resource::<super::super::music::Music>().wanted.unwrap_or("");
        if heard.last().map(|h| h.1) != Some(wanted) {
            heard.push((10_000 + frame, wanted));
        }
    }
    let names: Vec<&str> = heard.iter().map(|h| h.1).collect();
    // The forest's song, the trainer's at the "!", the battle's at its start, the forest's again after it.
    assert_eq!(names, [forest, spotted, "battle_trainer", forest], "{heard:?}");
    let _ = std::fs::remove_dir_all(dir);
}
