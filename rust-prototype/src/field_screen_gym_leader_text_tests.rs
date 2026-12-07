//! `mod gym_leader_text_tests` of `field_screen.rs`, moved out of it whole (tools/split_hot_files.py): nothing here changed.
use super::*;
use firered_native_prototype::{core::{OtId, Pokemon}, Cell, Game, Input};

/// The player talks to a gym leader (the cell below him, facing up, A) in a Story game, the lines are read (A every fourth frame):
/// the battle with that leader starts. FireRed's two leaders' intros end with {PLAY_BGM}{MUS_ENCOUNTER_GYM_LEADER}.
fn talk_to(map: &str, script: &str, key: &str) {
    let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
    let intro = firered_native_prototype::intro::Intro::load(std::path::Path::new("data/intro.json")).unwrap();
    let core = firered_native_prototype::core::Data::source();
    let leader: u16 = core.trainers.iter().find(|(_, t)| t.key == key).map(|(id, _)| id.parse().unwrap()).expect("the leader's trainer number");
    let mut game = Game::new(&world, map);
    game.map = map.into();
    let mut session = Session::open(Default::default(), false, &mut game, &world);
    let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 60, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
    session.state.party.push(mon);
    // The other trainers of the gym have been fought (none of them stops the player); the leader has not.
    let probe = Field::new(0);
    for npc in &world.map(map).npcs {
        if let Some(id) = Vm::start(&probe.data, &npc.script).ok().and_then(|vm| vm.peek_trainer(&probe.data)) {
            if id != leader {
                session.state.events.flag_set(0x500 + id);
            }
        }
    }
    let at = world.map(map).npcs.iter().find(|n| n.script == script).expect("the leader stands in his gym").at;
    game.position = Cell(at.0, at.1 + 1);
    game.facing = Cell(0, -1);
    let mut prefs = Preferences::load(Default::default());
    prefs.field_scripts = true;
    prefs.actor_scenes = true;
    prefs.battle_slice = true;
    prefs.music = false;
    let dir = std::env::temp_dir().join(format!("fr3d-gym-leader-{}-{}", key, std::process::id()));
    std::fs::create_dir_all(dir.join("music")).unwrap();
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
    let frame = |app: &mut App, press: bool| {
        app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_micros(16_667));
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.reset_all();
        if press {
            keys.press(KeyCode::Space);
        }
        drop(keys);
        app.update();
    };
    // The map's entry is over before A is pressed on him.
    for _ in 0..200 {
        frame(&mut app, false);
    }
    {
        let mut sim = app.world_mut().resource_mut::<Simulation>();
        let sim = &mut *sim;
        sim.game.tick(&sim.world, Input { interact: true, ..Default::default() });
        assert!(sim.game.pending_script.as_ref().is_some_and(|s| s.0 == script), "A on {key}: {:?}", sim.game.pending_script);
    }
    let mut began = false;
    for n in 0..6000u32 {
        frame(&mut app, n % 4 == 0);
        if app.world().resource::<super::super::battle_screen::Screen>().active {
            began = true;
            break;
        }
    }
    let field = app.world().resource::<Field>();
    let game = &app.world().resource::<Simulation>().game;
    assert!(
        began,
        "{key}'s battle never began: script {:?} waits on {}; line {:?}; error {:?}",
        field.script_label,
        field.waiting_on(),
        game.dialogue.as_ref().map(|d| d.1.clone()),
        app.world().resource::<Session>().error
    );
    assert!(field.waiting_on().contains(&format!("trainer: {leader}")), "the battle is {key}'s: {}", field.waiting_on());
    let _ = std::fs::remove_dir_all(dir);
}

/// {PLAY_BGM}{MUS_x} (and Erika's {PLAY_BGM MUS_x}) is the song of the text's end and leaves the words; the pauses and {KUN} leave
/// nothing; a control not known stays an error.
#[test]
fn a_text_s_song_and_pauses_leave_the_words() {
    let (words, song) = split_text_song("Hi.\\p{PLAY_BGM}{MUS_ENCOUNTER_GYM_LEADER}$");
    assert_eq!((words.as_str(), song), ("Hi.\\p$", firered_native_prototype::sound::song_number("MUS_ENCOUNTER_GYM_LEADER")));
    let (words, song) = split_text_song("Fine.{PLAY_BGM MUS_ENCOUNTER_GYM_LEADER}$");
    assert_eq!((words.as_str(), song.is_some()), ("Fine.$", true));
    assert_eq!(split_text_song("Hi{PLAY_BGM}{MUS_NOT_A_SONG}$"), ("Hi{PLAY_BGM}{MUS_NOT_A_SONG}$".to_string(), None));
    let names = ["RED".to_string(), "BLUE".to_string()];
    let said = decode_pages("{PLAYER}{KUN}!{PAUSE_MUSIC}{PLAY_BGM}{MUS_OBTAIN_BADGE}{PAUSE 0xFE}{RESUME_MUSIC}$", &[], &names);
    assert!(said.is_err(), "a song inside a text that is not split first stays an error: {said:?}");
    let said = decode_pages("{PLAYER}{KUN}!{PAUSE_MUSIC}{PAUSE 0xFE}{PAUSE 0x56}{RESUME_MUSIC}$", &[], &names).unwrap();
    assert_eq!(said, ["RED!"]);
    assert!(decode_pages("A {PLUS} B$", &[], &names).is_err());
}

/// Every gym leader built so far (BROCK, MISTY, LT. SURGE, ERIKA) is fought through the real path: A on the leader, his intro read,
/// and the battle that begins is his, with his team. ERIKA's gym's trainers are fought already and its cut trees are not in the way.
#[test]
fn every_gym_leader_built_so_far_can_be_fought() {
    talk_to("pewter_gym", "PewterCity_Gym_EventScript_Brock", "TRAINER_LEADER_BROCK");
    talk_to("cerulean_gym", "CeruleanCity_Gym_EventScript_Misty", "TRAINER_LEADER_MISTY");
    talk_to("vermilion_gym", "VermilionCity_Gym_EventScript_LtSurge", "TRAINER_LEADER_LT_SURGE");
    talk_to("celadon_gym", "CeladonCity_Gym_EventScript_Erika", "TRAINER_LEADER_ERIKA");
}

/// Every text of the maps from Pallet Town to Cerulean City and Routes 24 and 25 (their buildings, and the shared texts the
/// scripts call) decodes as the game shows it: with no placeholder or control left that the game does not know.
#[test]
fn every_text_of_the_first_maps_decodes() {
    let data = Data::source();
    let prefixes = [
        "PalletTown", "Route1_", "ViridianCity", "Route2_", "ViridianForest", "Route22_", "PewterCity", "Route3_", "MtMoon", "Route4_", "CeruleanCity", "Route24_",
        "Route25_", "Text_",
    ];
    let strings: Vec<String> = ["one", "two", "three", "four"].iter().map(|s| s.to_string()).collect();
    let names = ["RED".to_string(), "BLUE".to_string()];
    let mut failures: Vec<String> = Vec::new();
    let mut checked = 0;
    let mut labels: Vec<(&String, &u32)> = data.labels.iter().collect();
    labels.sort();
    for (label, at) in labels {
        let Some(raw) = data.texts.get(at) else { continue };
        // (The Dodrio berry-picking game's text is no map's script: its {PLUS} is not a story text.)
        if !prefixes.iter().any(|p| label.starts_with(p)) || label == "Text_DodrioBerryPickingInfo" {
            continue;
        }
        checked += 1;
        let raw = split_text_song(raw).0;
        if let Err(e) = decode_pages(&raw, &strings, &names) {
            let mut left = Vec::new();
            let mut rest = strip_look_controls(&raw);
            while let Some(open) = rest.find('{') {
                match rest[open..].find('}') {
                    Some(close) => {
                        left.push(rest[open..open + close + 1].to_string());
                        rest = rest[open + close + 1..].to_string();
                    }
                    None => break,
                }
            }
            failures.push(format!("{label}: {e} {left:?}"));
        }
    }
    assert!(checked > 500, "the texts are looked at: {checked}");
    assert!(failures.is_empty(), "{} of {checked} texts do not decode:\n{}", failures.len(), failures.join("\n"));
}
