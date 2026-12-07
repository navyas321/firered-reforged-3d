//! `mod vermilion_gym_tests` of `field_screen.rs`, moved out of it whole (tools/split_hot_files.py): nothing here changed.
use super::*;
use firered_native_prototype::{
    core::{OtId, Pokemon},
    gym_beams::{Beams, Glow},
    Cell, Game, Input,
};

const GYM: &str = "vermilion_gym";
const BOTH_FOUND: u16 = 0x264;
const FIRST_FOUND: u16 = 1;

/// One frame of the game as it runs: the field's system and the music's.
fn frame(app: &mut App, keys: bool) {
    app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_micros(16_667));
    let mut input = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    input.reset_all();
    if keys {
        input.press(KeyCode::Space);
    }
    app.update();
}
fn idle(app: &App) -> bool {
    let field = app.world().resource::<Field>();
    let game = &app.world().resource::<Simulation>().game;
    !field.active() && !field.entering() && !field.sighting() && game.dialogue.is_none() && !game.script_locked && game.pending_script.is_none()
}
/// Runs the game until nothing is going on, pressing A on every line (the lines said are collected).
fn settle(app: &mut App, said: &mut Vec<String>) {
    for n in 0..4000 {
        frame(app, n % 4 == 0);
        if let Some((_, pages, at)) = &app.world().resource::<Simulation>().game.dialogue {
            if let Some(line) = pages.get(*at) {
                if said.last() != Some(line) {
                    said.push(line.clone());
                }
            }
        }
        if n > 4 && idle(app) {
            return;
        }
    }
    panic!("the game never settled: {said:?} waiting on {}", app.world().resource::<Field>().waiting_on());
}
/// The player stands below the can and presses A facing it (the game's own `tick` with the A button), then the lines are answered.
fn press_a_on_can(app: &mut App, can: u16) -> Vec<String> {
    let at = {
        let sim = app.world().resource::<Simulation>();
        sim.world.map(GYM).signs.iter().find(|s| s.script == format!("VermilionCity_Gym_EventScript_TrashCan{can}")).expect("the can").at
    };
    {
        let mut sim = app.world_mut().resource_mut::<Simulation>();
        let sim = &mut *sim;
        sim.game.position = Cell(at.0, at.1 + 1);
        sim.game.facing = Cell(0, -1);
        sim.game.motion = None;
        sim.game.tick(&sim.world, Input { interact: true, ..Default::default() });
        assert!(sim.game.pending_script.is_some(), "A on can {can} starts its script");
    }
    let mut said = Vec::new();
    settle(app, &mut said);
    said
}
fn cans(app: &App) -> (u16, u16) {
    let events = &app.world().resource::<Session>().state.events;
    (events.var_get(0x4000).unwrap(), events.var_get(0x4001).unwrap())
}
/// What the player sees of the beams, and whether the map asked to be drawn again since the last look.
fn seen(app: &mut App) -> (Option<Glow>, bool) {
    let mut sim = app.world_mut().resource_mut::<Simulation>();
    let glow = Beams::of(sim.world.map(GYM)).expect("the gym").state();
    (glow, std::mem::replace(&mut sim.dirty, false))
}
/// Cells FireRed blocks in the beams' rows between the posts: x 4 to 6, y 6 and 7.
fn way_open(app: &App) -> bool {
    let map = app.world().resource::<Simulation>().world.map(GYM);
    (4..=6).all(|x| (6..=7).all(|y| map.walkable(Cell(x, y))))
}
fn flag(app: &App, id: u16) -> bool {
    app.world().resource::<Session>().state.events.flag_get(id)
}
/// The map is entered again (FireRed's LoadMapFromWarp, also onto the same map): the field loads it afresh.
fn enter_again(app: &mut App) {
    app.world_mut().resource_mut::<Simulation>().game.warps += 1;
    let mut said = Vec::new();
    settle(app, &mut said);
}
/// The player walks up the middle (the game's own `tick` with the Up key) as far as he can in `ticks`.
fn walk_up(app: &mut App, from: Cell, ticks: u32) -> Cell {
    {
        let mut sim = app.world_mut().resource_mut::<Simulation>();
        sim.game.position = from;
        sim.game.facing = Cell(0, -1);
        sim.game.motion = None;
    }
    for _ in 0..ticks {
        frame(app, false);
        let mut sim = app.world_mut().resource_mut::<Simulation>();
        let sim = &mut *sim;
        sim.game.tick(&sim.world, Input { direction: Some(Cell(0, -1)), ..Default::default() });
    }
    app.world().resource::<Simulation>().game.position
}

/// T-5 (R4): LT. SURGE's trash-can puzzle PLAYED through the real path (A pressed on cans, the field and music systems running as
/// the game runs them): the first right can gives FireRed's line and half-opens the beams; a wrong second can resets them with
/// FireRed's line and new cans; the right second can opens the way (cells x 4 to 6, y 6 and 7) and LT. SURGE can be reached and
/// talked to; his battle starts with no encounter song (his own command is NO_MUSIC). What the player SEES of the beams is the map's
/// own tile state, read as the drawing reads it (gym_beams): on at entry, half after the first switch, gone after both; a re-entry
/// shows what FireRed would (a layout loaded afresh, the OnLoad script putting back what the flags say).
#[test]
fn the_trash_can_puzzle_opens_the_way_to_lt_surge_and_his_battle_has_no_encounter_song() {
    let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
    let intro = firered_native_prototype::intro::Intro::load(std::path::Path::new("data/intro.json")).unwrap();
    let mut game = Game::new(&world, GYM);
    game.map = GYM.into();
    let mut session = Session::open(Default::default(), false, &mut game, &world);
    let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 60, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
    session.state.party.push(mon);
    // The gym's three trainers have been fought (so none of them stops the player); LT. SURGE's script starts with a famechecker, so he is not among them.
    let probe = Field::new(0);
    let trainers: Vec<u16> = world.map(GYM).npcs.iter().filter_map(|npc| Vm::start(&probe.data, &npc.script).ok().and_then(|vm| vm.peek_trainer(&probe.data))).collect();
    for id in &trainers {
        session.state.events.flag_set(0x500 + id);
    }
    assert_eq!(trainers.len(), 3, "the gym's three trainers: {trainers:?}");
    let mut prefs = Preferences::load(Default::default());
    prefs.field_scripts = true;
    prefs.actor_scenes = true;
    prefs.battle_slice = true;
    prefs.music = false;
    let dir = std::env::temp_dir().join(format!("fr3d-vermilion-gym-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("music")).unwrap();
    let gym_song = super::super::music::map_song(world.map(GYM).music);
    let encounter_files: Vec<&str> = [283, 284, 285].iter().filter_map(|s| super::super::music::encounter_file(*s)).collect();
    for f in encounter_files.iter().copied().chain(["battle_trainer", "battle_gym_leader", "song-342", gym_song]) {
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
    .init_resource::<super::super::boxes_screen::BoxesScreen>()
    .init_resource::<super::super::script_music::ScriptMusic>()
    .insert_resource(super::super::shop_screen::ShopScreen::new(firered_native_prototype::shops::Shops::default()))
    .insert_resource(ButtonInput::<KeyCode>::default())
    .insert_resource(Time::<()>::default())
    .insert_resource(super::super::music::Music::new(dir.clone(), true))
    .init_resource::<super::super::battle_director::Director>()
    .init_resource::<super::super::evolution_screen::Evolution>()
    .insert_resource(super::super::welcome_screen::WelcomeScreen::new(intro))
    .add_systems(Update, (update, super::super::music::update).chain());
    app.world_mut().spawn((Window::default(), bevy::window::PrimaryWindow));
    let mut said = Vec::new();
    settle(&mut app, &mut said);

    // ENTRY: both beams on, the way blocked; two cans are the switches (FireRed's SetVermilionTrashCans: the second is beside the first).
    let (first, second) = cans(&app);
    assert!((1..=15).contains(&first) && matches!(first.abs_diff(second), 1 | 5), "{first} {second}");
    assert_eq!(seen(&mut app).0, Some(Glow::Full));
    assert!(!way_open(&app));
    let wrong_of = |not: &[u16]| (1..=15u16).find(|c| !not.contains(c)).unwrap();
    // Not a switch: FireRed's line, nothing changes.
    let said = press_a_on_can(&mut app, wrong_of(&[first, second]));
    assert!(said.iter().any(|l| l.contains("Nope!") && l.contains("only trash here")), "{said:?}");
    assert_eq!(seen(&mut app).0, Some(Glow::Full));
    // The first switch: FireRed's line and the half-open beams (the map asks to be drawn again); the way is still shut.
    let said = press_a_on_can(&mut app, first);
    assert!(said.iter().any(|l| l.contains("There's a switch under the")) && said.iter().any(|l| l.contains("The first electric lock opened!")), "{said:?}");
    assert_eq!(seen(&mut app), (Some(Glow::Half), true));
    assert!(flag(&app, FIRST_FOUND) && !way_open(&app));
    // Leaving and coming back: FireRed's layout is loaded afresh, the first lock is not remembered (a temporary flag): the beams are on.
    enter_again(&mut app);
    assert_eq!(seen(&mut app).0, Some(Glow::Full), "re-entry with one lock found shows what FireRed shows");
    assert!(!flag(&app, FIRST_FOUND) && !way_open(&app));
    // The first switch again, then a wrong second can: FireRed's reset line, the beams on, new cans.
    let (first, second) = cans(&app);
    let said = press_a_on_can(&mut app, first);
    assert!(said.iter().any(|l| l.contains("The first electric lock opened!")), "{said:?}");
    assert_eq!(seen(&mut app).0, Some(Glow::Half));
    let said = press_a_on_can(&mut app, wrong_of(&[second]));
    assert!(said.iter().any(|l| l.contains("only trash here")) && said.iter().any(|l| l.contains("The electric locks were reset!")), "{said:?}");
    assert_eq!(seen(&mut app), (Some(Glow::Full), true));
    assert!(!flag(&app, FIRST_FOUND) && !way_open(&app));
    let (first, second) = cans(&app);
    assert!((1..=15).contains(&first) && matches!(first.abs_diff(second), 1 | 5), "new cans: {first} {second}");
    // The way is shut for the player too: walking up the middle stops below the beams.
    let stopped = walk_up(&mut app, Cell(5, 9), 120);
    assert_eq!(stopped, Cell(5, 8), "the beams stop him");
    // The two right cans: the second lock opens, the motorized door opens: nothing is drawn, the cells are free.
    press_a_on_can(&mut app, first);
    let said = press_a_on_can(&mut app, second);
    assert!(said.iter().any(|l| l.contains("The second electric lock opened!")) && said.iter().any(|l| l.contains("The motorized door opened!")), "{said:?}");
    assert_eq!(seen(&mut app), (Some(Glow::Off), true));
    assert!(way_open(&app) && flag(&app, BOTH_FOUND));
    // Re-entry: the OnLoad script puts the open way back from the flag.
    enter_again(&mut app);
    assert_eq!(seen(&mut app).0, Some(Glow::Off));
    assert!(way_open(&app));
    // LT. SURGE is reachable: the player walks up the middle through the beams' cells to the cell below him.
    let reached = walk_up(&mut app, Cell(5, 9), 400);
    assert_eq!(reached, Cell(5, 3), "the way to LT. SURGE is open");
    // He is talked to (A facing him): his own line, then the battle; no encounter song is asked for at any point.
    {
        let mut sim = app.world_mut().resource_mut::<Simulation>();
        let sim = &mut *sim;
        sim.game.facing = Cell(0, -1);
        sim.game.tick(&sim.world, Input { interact: true, ..Default::default() });
        assert!(sim.game.pending_script.as_ref().is_some_and(|s| s.0 == "VermilionCity_Gym_EventScript_LtSurge"), "{:?}", sim.game.pending_script);
    }
    let mut heard: Vec<&'static str> = Vec::new();
    let mut began = false;
    let mut trail: Vec<String> = Vec::new();
    for n in 0..6000u32 {
        frame(&mut app, n % 4 == 0);
        let state = {
            let game = &app.world().resource::<Simulation>().game;
            let line = game.dialogue.as_ref().and_then(|(_, pages, at)| pages.get(*at).cloned()).unwrap_or_default();
            format!("{} | {} | locked {} | pending {:?}", app.world().resource::<Field>().waiting_on(), line, game.script_locked, game.pending_script.as_ref().map(|s| s.0.clone()))
        };
        if trail.last() != Some(&state) {
            trail.push(format!("{n}: {state}"));
        }
        let wanted = app.world().resource::<super::super::music::Music>().wanted.unwrap_or("");
        if heard.last() != Some(&wanted) {
            heard.push(wanted);
        }
        if app.world().resource::<super::super::battle_screen::Screen>().active {
            began = true;
            break;
        }
    }
    assert!(began, "LT. SURGE's battle never began: {heard:?} ended because: {} {:?}", app.world().resource::<Field>().ended_because, &trail[..trail.len().min(8)]);
    assert_eq!(app.world().resource::<Field>().encounter, None, "NO_MUSIC: no encounter song for LT. SURGE");
    assert!(!heard.iter().any(|h| encounter_files.contains(h)), "an encounter song was asked for: {heard:?}");
    // The gym leader's song is the text's own, at the end of his intro ({PLAY_BGM}{MUS_ENCOUNTER_GYM_LEADER}), not the script's.
    assert!(heard.contains(&"song-342"), "his intro's own song (MUS_ENCOUNTER_GYM_LEADER): {heard:?}");
    let _ = std::fs::remove_dir_all(dir);
}
