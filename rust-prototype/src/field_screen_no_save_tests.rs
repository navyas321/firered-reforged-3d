//! `mod no_save_tests` of `field_screen.rs`, moved out of it whole (tools/split_hot_files.py): nothing here changed.
use super::*;
use super::super::team_screen::{self, Mode, Press, Team};
use firered_native_prototype::{core::{OtId, Pokemon}, Game, Input};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug)]
enum Case {
    /// A line is up and the script waits for a button.
    Message,
    /// The script's own pause (`delay 20`): time stands still, so it waits.
    Delay,
    /// Daisy's chooser: the team screen opened by the script, the script waiting on it.
    Chooser,
    /// No script at all: the player stands free in the field (the menu may open).
    Free,
}

struct Rig {
    app: App,
    file: PathBuf,
    recovery: PathBuf,
    before: Vec<u8>,
    hp: u16,
}

fn press(app: &mut App, key: KeyCode) {
    {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.reset_all();
        keys.press(key);
    }
    app.update();
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().reset_all();
    app.update();
}
fn tick(app: &mut App, keys: bool) {
    app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(17));
    {
        let mut input = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        input.reset_all();
        if keys {
            input.press(KeyCode::Space);
        }
    }
    app.world_mut().resource_mut::<super::super::sound_device::SoundPlayer>().sounds.advance(0.05);
    app.update();
}

/// A game with saving ON and a real save file in a temp folder, a script started and left waiting as `case` says.
fn waiting(case: Case) -> Rig {
    let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
    let dir = std::env::temp_dir().join(format!("fr3d-nosave-{}-{case:?}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("test-save.json");
    let mut game = Game::new(&world, "pallet");
    let mut session = Session::open(file.clone(), true, &mut game, &world);
    session.autosave = true;
    for _ in 0..2 {
        let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 8, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
        session.state.party.push(mon);
    }
    let hp = session.state.party[0].hp;
    session.state.party[0].hp = 1;
    session.state.events.var_set(0x4025, 500).unwrap();
    session.save_now(&game).unwrap();
    let before = std::fs::read(&file).unwrap();
    // Anything that saved again would differ from these bytes (the money is part of the file).
    session.state.money += 1;
    let label = match case {
        Case::Chooser => ("PalletTown_RivalsHouse_EventScript_GroomMon", "DAISY"),
        _ => ("PalletTown_EventScript_SignLadyShowSign", ""),
    };
    if !matches!(case, Case::Free) {
        game.pending_script = Some((label.0.into(), label.1.into()));
    }
    let mut prefs = Preferences::load(Default::default());
    prefs.field_scripts = true;
    prefs.actor_scenes = false;
    prefs.music = false;
    let intro = firered_native_prototype::intro::Intro::load(std::path::Path::new("data/intro.json")).unwrap();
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
    .insert_resource(ButtonInput::<KeyCode>::default())
    .insert_resource(Time::<()>::default())
    .insert_resource(Time::<Real>::default())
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
    .init_resource::<super::super::boxes_screen::BoxesScreen>()
    .init_resource::<super::super::report::ReportScreen>()
    .init_resource::<super::super::launcher::Launcher>()
    .init_resource::<super::super::hand_back::HandBack>()
    .init_resource::<super::super::ride_field::RideAsk>()
    .insert_resource(super::super::welcome_screen::WelcomeScreen::new(intro))
    .add_message::<AppExit>()
    .add_message::<bevy::input::keyboard::KeyboardInput>()
    .add_systems(Update, (super::super::team_screen::controls, super::super::launcher::controls, super::super::start_menu::controls, update, super::super::input, super::super::persistence::update).chain())
    .add_systems(Last, super::super::persistence::on_exit);
    app.world_mut().spawn((Window::default(), bevy::window::CursorOptions::default(), bevy::window::PrimaryWindow));
    // The script is started and runs to its wait.
    let mut still = false;
    for n in 0..4000 {
        let waiting = match case {
            Case::Message => app.world().resource::<Simulation>().game.dialogue.is_some() && app.world().resource::<Field>().active(),
            Case::Delay => matches!(app.world().resource::<Field>().waiting, Some(Host::Delay(_))),
            Case::Free => n >= 4,
            Case::Chooser => {
                if app.world().resource::<Field>().wants_choice() {
                    app.world_mut().resource_mut::<Field>().answer_choice(1, true);
                }
                app.world().resource::<Team>().open
            }
        };
        if waiting {
            still = true;
            break;
        }
        // The message case never presses a button; the others answer what comes before their wait.
        tick(&mut app, !matches!(case, Case::Message) && n % 4 == 0);
    }
    assert!(still, "{case:?}: the script never reached its wait");
    let recovery = file.with_extension("recovery.json");
    Rig { app, file, recovery, before, hp }
}

/// What the player does on a screen: A, B, right, down, or the menu button.
#[derive(Clone, Copy)]
enum Act {
    A,
    B,
    Right,
    Down,
    Menu,
}

/// One act as the player makes it: on the keyboard, or on a controller (its button goes through the gamepad's own
/// context and mapping, the keys it stands for on the screen that is up, gamepad.rs).
fn act(app: &mut App, pad: bool, a: Act) {
    use bevy::input::gamepad::GamepadButton as B;
    if !pad {
        let key = match a {
            Act::A => KeyCode::Space,
            Act::B => KeyCode::Escape,
            Act::Right => KeyCode::ArrowRight,
            Act::Down => KeyCode::ArrowDown,
            Act::Menu => KeyCode::Enter,
        };
        return press(app, key);
    }
    let button = match a {
        Act::A => B::South,
        Act::B => B::East,
        Act::Right => B::DPadRight,
        Act::Down => B::DPadDown,
        Act::Menu => B::Start,
    };
    let ctx = {
        let w = app.world();
        super::super::gamepad::context(
            w.resource::<Preferences>(),
            w.resource::<Simulation>(),
            w.resource::<super::super::battle_screen::Screen>(),
            w.resource::<Field>(),
            w.resource::<Session>(),
            w.resource::<super::super::start_menu::StartMenu>(),
            w.resource::<super::super::launcher::Launcher>(),
            w.resource::<super::super::boxes_screen::BoxesScreen>(),
            false,
        )
    };
    for key in super::super::gamepad::button_keys(ctx, button) {
        press(app, key);
    }
}

/// The owner's report (0.17.0): EXIT, TO THE TITLE SCREEN, then NO on the save question did nothing, and EXIT again
/// closed the game. From the player's own input, on the keyboard and on a controller: the menu button, EXIT, TO THE TITLE
/// SCREEN, and each answer. NO (A on it), YES and B (which is NO) reach the title screen, NO and B without a save; a
/// second try after CANCEL does too; nothing closes the game, B in the field with nothing open included; QUIT THE GAME,
/// its own entry, still closes it.
#[test]
fn exit_to_the_title_screen_works_for_every_answer_and_never_closes_the_game() {
    use super::super::{launcher::Launcher, start_menu::{Entry, StartMenu}};
    fn to_exit(app: &mut App, pad: bool) {
        let at = {
            let state = &app.world().resource::<Session>().state;
            super::super::start_menu::menu_list(state).iter().position(|e| *e == Entry::Exit).expect("EXIT is in the menu")
        };
        // The menu opens where it was left (on EXIT after a first try): walk down until EXIT is highlighted.
        for _ in 0..30 {
            if app.world().resource::<StartMenu>().highlighted() == at {
                break;
            }
            act(app, pad, Act::Down);
        }
        act(app, pad, Act::A);
        assert!(app.world().resource::<StartMenu>().leaving.is_some(), "{}: EXIT asks its question", if pad { "controller" } else { "keyboard" });
    }
    // The menu opened, EXIT chosen, TO THE TITLE SCREEN taken: the save question is up.
    fn to_the_question(app: &mut App, pad: bool) {
        act(app, pad, Act::Menu);
        assert!(app.world().resource::<StartMenu>().open, "the menu button opens the menu");
        to_exit(app, pad);
        act(app, pad, Act::A);
        assert!(app.world().resource::<Launcher>().asking(), "TO THE TITLE SCREEN asks the save question");
    }
    let exits = |app: &App| app.world().resource::<bevy::ecs::message::Messages<AppExit>>().len();
    for pad in [false, true] {
        let how = if pad { "controller" } else { "keyboard" };
        // YES (A, as it stands), NO (right, A) and B: each reaches the title; only YES writes the save.
        for (answer, saves) in [("YES", true), ("NO", false), ("B", false)] {
            let mut rig = waiting(Case::Free);
            to_the_question(&mut rig.app, pad);
            match answer {
                "NO" => {
                    act(&mut rig.app, pad, Act::Right);
                    act(&mut rig.app, pad, Act::A);
                }
                "B" => act(&mut rig.app, pad, Act::B),
                _ => act(&mut rig.app, pad, Act::A),
            }
            for _ in 0..3 {
                rig.app.update();
            }
            let title = rig.app.world().resource::<Launcher>();
            assert!(title.open && !title.asking(), "{how} {answer}: the title screen is up");
            assert!(!rig.app.world().resource::<StartMenu>().open, "{how} {answer}: the menu is not left open behind it");
            assert_eq!(exits(&rig.app), 0, "{how} {answer}: the game was not closed");
            let written = std::fs::read(&rig.file).unwrap() != rig.before;
            assert_eq!(written, saves, "{how} {answer}: saved or not saved wrongly");
            let _ = std::fs::remove_dir_all(rig.file.parent().unwrap());
        }
        // The owner's second attempt: the first one is left through CANCEL, the menu opens again, and NO reaches the title.
        let mut rig = waiting(Case::Free);
        act(&mut rig.app, pad, Act::Menu);
        to_exit(&mut rig.app, pad);
        act(&mut rig.app, pad, Act::Down);
        act(&mut rig.app, pad, Act::Down);
        act(&mut rig.app, pad, Act::A);
        let title = rig.app.world().resource::<Launcher>();
        assert!(!title.open && !title.asking(), "{how} CANCEL: back in the game");
        assert_eq!(exits(&rig.app), 0, "{how} CANCEL: the game was not closed");
        assert!(rig.app.world().resource::<StartMenu>().open, "{how} CANCEL: back at the menu");
        act(&mut rig.app, pad, Act::B);
        assert!(!rig.app.world().resource::<StartMenu>().open, "{how}: B closes the menu");
        to_the_question(&mut rig.app, pad);
        act(&mut rig.app, pad, Act::Right);
        act(&mut rig.app, pad, Act::A);
        for _ in 0..3 {
            rig.app.update();
        }
        assert!(rig.app.world().resource::<Launcher>().open, "{how} second try: NO reaches the title screen");
        assert_eq!(exits(&rig.app), 0, "{how} second try: the game was not closed");
        let _ = std::fs::remove_dir_all(rig.file.parent().unwrap());
        // B in the field with nothing open never closes the game.
        let mut rig = waiting(Case::Free);
        act(&mut rig.app, pad, Act::B);
        rig.app.update();
        assert_eq!(exits(&rig.app), 0, "{how}: B with nothing open closed the game");
        let _ = std::fs::remove_dir_all(rig.file.parent().unwrap());
        // QUIT THE GAME is its own entry and closes the game when chosen (and B on its question stays in the game).
        let mut rig = waiting(Case::Free);
        act(&mut rig.app, pad, Act::Menu);
        to_exit(&mut rig.app, pad);
        act(&mut rig.app, pad, Act::Down);
        act(&mut rig.app, pad, Act::A);
        if rig.app.world().resource::<Launcher>().asking() {
            act(&mut rig.app, pad, Act::B);
            assert_eq!(exits(&rig.app), 0, "{how}: B on QUIT THE GAME's question closed the game");
            act(&mut rig.app, pad, Act::Menu);
            to_exit(&mut rig.app, pad);
            act(&mut rig.app, pad, Act::Down);
            act(&mut rig.app, pad, Act::A);
            act(&mut rig.app, pad, Act::Right);
            act(&mut rig.app, pad, Act::A);
        }
        assert!(exits(&rig.app) > 0, "{how}: QUIT THE GAME closes the game");
        let _ = std::fs::remove_dir_all(rig.file.parent().unwrap());
    }
}

/// Nothing the game writes is written while a script waits (field_control_avatar.c: input is not processed while a script's context
/// is enabled; saving is the start menu's or a script's own): with saving ON and a real file, F5, the start menu's key and the
/// team's key leave the file's bytes as they were; RETURN TO TITLE's save (YES) leaves them; the autosave and the save on exit
/// write nothing until the script ends, and the autosave writes then.
#[test]
fn nothing_saves_while_a_script_waits_and_the_autosave_writes_when_it_ends() {
    for case in [Case::Message, Case::Delay, Case::Chooser] {
        let mut rig = waiting(case);
        // Time stands still while the checks run: the script cannot end under them.
        let same = |rig: &Rig, what: &str| {
            assert_eq!(std::fs::read(&rig.file).unwrap(), rig.before, "{case:?}: {what} wrote the save file");
            assert!(!rig.recovery.exists(), "{case:?}: {what} wrote the autosave");
            assert!(rig.app.world().resource::<Field>().active(), "{case:?}: the script stands after {what}");
        };
        press(&mut rig.app, KeyCode::F5);
        same(&rig, "F5");
        assert!(rig.app.world().resource::<Session>().notice.is_none(), "{case:?}: F5 showed a notice");
        assert!(!rig.app.world().resource::<super::super::start_menu::StartMenu>().open, "{case:?}: F5 opened SAVE's menu");
        if !matches!(case, Case::Chooser) {
            press(&mut rig.app, KeyCode::Enter);
            same(&rig, "the menu key");
            assert!(!rig.app.world().resource::<super::super::start_menu::StartMenu>().open, "{case:?}: the menu key opened the menu");
            press(&mut rig.app, KeyCode::KeyT);
            same(&rig, "the team key");
            assert!(!rig.app.world().resource::<Team>().open, "{case:?}: the team key opened the team screen");
        } else {
            assert!(rig.app.world().resource::<Team>().mode == Mode::Choose, "the chooser is as it was");
        }
        // The autosave's moment comes (a heal) and the game is asked to close: neither writes while the script waits.
        rig.app.world_mut().resource_mut::<Session>().state.party[0].hp = rig.hp;
        rig.app.update();
        rig.app.world_mut().write_message(AppExit::Success);
        rig.app.update();
        rig.app.update();
        same(&rig, "the autosave and the save on exit");
        // The script ends; the autosave is written once the field is free.
        for n in 0..4000 {
            if matches!(case, Case::Chooser) && rig.app.world().resource::<Team>().open {
                let mut world = rig.app.world_mut();
                let mut team = std::mem::take(&mut *world.resource_mut::<Team>());
                let effect = team.press(Press::Back, 2, "");
                team_screen::answer_choice(&mut world.resource_mut::<Session>().state, &effect);
                *world.resource_mut::<Team>() = team;
            }
            if rig.app.world().resource::<Field>().wants_choice() {
                rig.app.world_mut().resource_mut::<Field>().answer_choice(1, true);
            }
            // A line left up after the script (a sign's) is closed the way the player does: A through Game::tick.
            if !rig.app.world().resource::<Field>().active() && rig.app.world().resource::<Simulation>().game.dialogue.is_some() {
                let mut sim = rig.app.world_mut().resource_mut::<Simulation>();
                let sim = &mut *sim;
                sim.game.tick(&sim.world, Input { interact: true, ..Default::default() });
            }
            tick(&mut rig.app, n % 4 == 0);
            if rig.recovery.exists() {
                break;
            }
        }
        {
            let field = rig.app.world().resource::<Field>();
            let game = &rig.app.world().resource::<Simulation>().game;
            assert!(rig.recovery.exists(), "{case:?}: the autosave never came after the script (active {}, waiting on {}, sighting {}, entering {}, locked {}, line {}, busy {}, pending {}, motion {}, battle {}, returning {}, may_save {})", field.active(), field.waiting_on(), field.sighting(), field.entering(), game.script_locked, game.dialogue.is_some(), game.busy(), game.pending_script.is_some(), game.motion.is_some(), rig.app.world().resource::<super::super::battle_screen::Screen>().active, rig.app.world().resource::<super::super::battle_director::Director>().returning(), may_save(field, game, false, false));
        }
        assert_eq!(std::fs::read(&rig.file).unwrap(), rig.before, "{case:?}: the autosave is not the manual save");
        let _ = std::fs::remove_dir_all(rig.file.parent().unwrap());

        // RETURN TO TITLE with YES (the launcher's own answer) while a script waits: the live game is not saved.
        let mut rig = waiting(case);
        rig.app.world_mut().resource_mut::<super::super::launcher::Launcher>().pending = Some(super::super::launcher::Act::Title { save: true });
        rig.app.update();
        rig.app.update();
        assert_eq!(std::fs::read(&rig.file).unwrap(), rig.before, "{case:?}: RETURN TO TITLE saved the game in the middle of a script");
        let _ = std::fs::remove_dir_all(rig.file.parent().unwrap());
    }
}
