//! `mod pc_back_out_tests` of `field_screen.rs`, moved out of it whole (tools/split_hot_files.py): nothing here changed.
use super::*;
use bevy::input::gamepad::GamepadButton as Gb;
use super::super::team_screen::Team;
use firered_native_prototype::{core::{OtId, Pokemon}, Game, Input};

#[test]
fn b_backs_out_of_every_level_of_the_pc() {
    let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
    let mut game = Game::new(&world, "viridian_center");
    let mut session = Session::open(Default::default(), false, &mut game, &world);
    let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 8, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
    session.state.party.push(mon);
    game.pending_script = Some(("EventScript_PC".into(), String::new()));
    let mut prefs = Preferences::load(Default::default());
    prefs.field_scripts = true;
    prefs.actor_scenes = false;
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
    .init_resource::<super::super::script_music::ScriptMusic>()
    .insert_resource(super::super::battle_screen::Screen::new(false))
    .insert_resource(super::super::roaming::Roamers::new(1))
    .insert_resource(super::super::sound_device::SoundPlayer::new(std::path::PathBuf::from("no-such-folder"), true))
    .init_resource::<Team>()
    .insert_resource(super::super::shop_screen::ShopScreen::new(firered_native_prototype::shops::Shops::default()))
    .init_resource::<super::super::boxes_screen::BoxesScreen>()
    .insert_resource(ButtonInput::<KeyCode>::default())
    .insert_resource(Time::<()>::default())
    .init_resource::<bevy::input::mouse::AccumulatedMouseMotion>()
    .init_resource::<ButtonInput<MouseButton>>()
    .init_resource::<super::super::gamepad::Pad>()
    .init_resource::<super::super::battle_director::Director>()
    .init_resource::<super::super::start_menu::StartMenu>()
    .init_resource::<super::super::bag_screen::BagScreen>()
    .init_resource::<super::super::trainer_card::TrainerCard>()
    .init_resource::<super::super::fame_screen::FameScreen>()
    .init_resource::<super::super::ride_field::SelectPicker>()
    .init_resource::<super::super::town_map_screen::TownMapScreen>()
    .init_resource::<super::super::hall_of_fame_screen::HallOfFameScreen>()
    .init_resource::<super::super::pokedex_screen::PokedexScreen>()
    .init_resource::<super::super::evolution_screen::Evolution>()
    .init_resource::<super::super::report::ReportScreen>()
    .init_resource::<super::super::launcher::Launcher>()
    .init_resource::<super::super::menu_repeat::MenuRepeat>()
    .init_resource::<super::super::choice_screen::ChoiceDraw>()
    .insert_resource(super::super::welcome_screen::WelcomeScreen::new(firered_native_prototype::intro::Intro::load(std::path::Path::new("data/intro.json")).unwrap()))
    .add_message::<AppExit>()
    .add_message::<bevy::window::CursorMoved>()
    .add_systems(
        Update,
        (super::super::choice_screen::controls, super::super::boxes_screen::controls, update, super::super::input).chain(),
    );
    app.world_mut().spawn((Window::default(), bevy::window::CursorOptions::default(), bevy::window::PrimaryWindow));

    // One frame with `keys` pressed (and nothing else), or none.
    fn frame(app: &mut App, keys: &[KeyCode]) {
        app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(17));
        {
            let mut input = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            input.reset_all();
            for k in keys {
                input.press(*k);
            }
        }
        app.world_mut().resource_mut::<super::super::sound_device::SoundPlayer>().sounds.advance(0.05);
        app.update();
    }
    // The controller's button as the game's own context turns it into keys, for the screen that is up.
    fn pad(app: &mut App, button: Gb) {
        let keys = {
            let w = app.world();
            let ctx = super::super::gamepad::context(
                &w.resource::<Preferences>(),
                &w.resource::<Simulation>(),
                &w.resource::<super::super::battle_screen::Screen>(),
                &w.resource::<Field>(),
                &w.resource::<Session>(),
                &w.resource::<super::super::start_menu::StartMenu>(),
                &w.resource::<super::super::launcher::Launcher>(),
                &w.resource::<super::super::boxes_screen::BoxesScreen>(),
                false,
            );
            super::super::gamepad::button_keys(ctx, button)
        };
        assert!(!keys.is_empty(), "{button:?} does something on this screen");
        frame(app, &keys);
        frame(app, &[]);
    }
    // Until `done` holds (the script's lines are passed with A), at most 3000 frames.
    fn until(app: &mut App, what: &str, done: fn(&App) -> bool) {
        for _ in 0..3000 {
            if done(app) {
                return;
            }
            let reading = app.world().resource::<Simulation>().game.dialogue.is_some();
            frame(app, if reading { &[KeyCode::Space] } else { &[] });
            frame(app, &[]);
        }
        panic!("never reached: {what}; waiting on {}", app.world().resource::<Field>().waiting_on());
    }
    let boxes = |a: &App| a.world().resource::<super::super::boxes_screen::BoxesScreen>().open;
    let menu_up = |a: &App| a.world().resource::<Field>().wants_choice() && a.world().resource::<Field>().choice().is_some_and(|l| l.rows.len() == 3);

    // Level 1: the PC's list is up; A on row 0 opens the storage.
    until(&mut app, "the PC's list", menu_up);
    frame(&mut app, &[KeyCode::Space]);
    frame(&mut app, &[]);
    until(&mut app, "the boxes open", |a| a.world().resource::<super::super::boxes_screen::BoxesScreen>().open);
    // Level 3: the action list opens on a Pokemon; B shuts it, the boxes stay.
    frame(&mut app, &[KeyCode::Space]);
    assert!(app.world().resource::<super::super::boxes_screen::BoxesScreen>().actions.is_some());
    pad(&mut app, Gb::East);
    assert!(app.world().resource::<super::super::boxes_screen::BoxesScreen>().actions.is_none() && boxes(&app), "B shuts the action list");
    // MOVE picks it up; B puts it back; the boxes stay.
    frame(&mut app, &[KeyCode::Space]);
    frame(&mut app, &[KeyCode::Space]);
    assert!(app.world().resource::<super::super::boxes_screen::BoxesScreen>().held.is_some(), "MOVE holds it");
    pad(&mut app, Gb::East);
    assert!(app.world().resource::<super::super::boxes_screen::BoxesScreen>().held.is_none() && boxes(&app), "B puts it back");
    // B again leaves the boxes: back to the PC's list.
    pad(&mut app, Gb::East);
    assert!(!boxes(&app), "B leaves the boxes");
    until(&mut app, "the PC's list again", menu_up);
    // The list's B is LOG OFF: the visit ends.
    pad(&mut app, Gb::East);
    until(&mut app, "the visit ends", |a| !a.world().resource::<Field>().active() && a.world().resource::<Simulation>().game.dialogue.is_none());
    assert!(!app.world().resource::<Field>().pc.lit(), "the screen is dark again");
}
