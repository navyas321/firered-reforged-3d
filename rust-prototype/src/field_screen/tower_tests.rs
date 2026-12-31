//! The Pokemon Tower (0.15.0 R-6) through the field's own path: FireRed's scripts and steps, the battles they start, and what a
//! battle's end leaves for the script. One test for each rule.
use super::*;
use firered_native_prototype::{
    battle::Ghost,
    core::{OtId, Pokemon},
    Cell, Game, Input,
};

pub(super) const VAR_TEMP_1: u16 = 0x4001;
const VAR_MAP_SCENE_POKEMON_TOWER_6F: u16 = 0x4059;
const FLAG_HIDE_TOWER_FUJI: u16 = 0x34;
const FLAG_HIDE_POKEHOUSE_FUJI: u16 = 0x35;
const FLAG_RESCUED_MR_FUJI: u16 = 0x23C;

/// The game on `map` with a level 60 CHARMANDER in the team, the SILPH SCOPE in the bag when `scope`, every trainer of the map
/// already fought but those in `leave` (by script label); the entry is over and the player stands on `at`.
pub(super) fn rig(map: &str, at: Cell, scope: bool, leave: &[&str]) -> (App, firered_native_prototype::TestPath) {
    let (mut app, dir) = rig_unentered(map, at, scope, leave);
    // The map's entry is over before anything else: the game's own signal (`quiet`), not a count of frames.
    // A scene the entry starts (the player lands on a trigger tile) that stops at a message goes on when the player presses A, as in play.
    for _ in 0..6000u32 {
        let on_message = matches!(app.world().resource::<Field>().waiting, Some(Host::WaitMessage | Host::WaitButton));
        frame(&mut app, on_message);
        // (there is no sound device here: the sound player's clock is advanced by hand, or an entry's fanfare is waited for for ever)
        app.world_mut().resource_mut::<super::super::sound_device::SoundPlayer>().sounds.advance(1. / 60.);
        if quiet(&app) {
            return (app, dir);
        }
    }
    panic!("{map}: the entry never ended, waiting on {}", app.world().resource::<Field>().waiting_on());
}

/// The map is taken in and nothing runs: the game's own record of the map it entered is this map, its entry (map scripts, the ON_FRAME table,
/// a fade) is over (`Field::in_transition`), and no script, sighting, line or step is under way.
pub(super) fn quiet(app: &App) -> bool {
    let field = app.world().resource::<Field>();
    let sim = app.world().resource::<Simulation>();
    field.taken_in == sim.game.map && !field.in_transition() && idle(app) && sim.game.motion.is_none()
}

/// `rig` before any frame has run: the map's entry has not begun (a caller waits for it by the game's own signals).
pub(super) fn rig_unentered(map: &str, at: Cell, scope: bool, leave: &[&str]) -> (App, firered_native_prototype::TestPath) {
    let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
    let intro = firered_native_prototype::intro::Intro::load(&firered_native_prototype::game_data("intro.json")).unwrap();
    let mut game = Game::new(&world, map);
    game.map = map.into();
    let mut session = Session::open(Default::default(), false, &mut game, &world);
    let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 60, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
    session.state.party.push(mon);
    if scope {
        let Session { data, state, .. } = &mut session;
        let item = data.ids["ITEM_SILPH_SCOPE"];
        let firered_native_prototype::core::State { bag, events, .. } = &mut *state;
        assert!(bag.add(data, events, item, 1), "the SILPH SCOPE goes in the bag");
    }
    let probe = Field::new(0);
    for npc in &world.map(map).npcs {
        if leave.contains(&npc.script.as_str()) {
            continue;
        }
        if let Some(id) = Vm::start(&probe.data, &npc.script).ok().and_then(|vm| vm.peek_trainer(&probe.data)) {
            session.state.events.flag_set(0x500 + id);
        }
    }
    let mut prefs = Preferences::load(Default::default());
    prefs.field_scripts = true;
    prefs.actor_scenes = true;
    prefs.battle_slice = true;
    prefs.music = false;
    // One folder per rig: tests that share a map and a scope run side by side in one process (test_run_id tells them apart).
    let dir = firered_native_prototype::TestPath::new(format!("fr3d-tower-{}-{}-{}", map, scope, firered_native_prototype::test_run_id()));
    std::fs::create_dir_all(dir.join("music")).unwrap();
    game.position = at;
    // The Tower's floors are at height 3 (its coordinate events and its people say so).
    game.elevation = 3;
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
    .init_resource::<super::super::field_hud::BoxPrinter>()
    .insert_resource(super::super::shop_screen::ShopScreen::new(firered_native_prototype::shops::Shops::default()))
    .insert_resource(ButtonInput::<KeyCode>::default())
    .insert_resource(Time::<()>::default())
    .insert_resource(super::super::music::Music::new(dir.clone(), true))
    .init_resource::<super::super::battle_director::Director>()
    .init_resource::<super::super::evolution_screen::Evolution>()
    .insert_resource(super::super::welcome_screen::WelcomeScreen::new(intro))
    .add_systems(Update, (update, super::super::music::update).chain());
    app.world_mut().spawn((Window::default(), bevy::window::PrimaryWindow));
    (app, dir)
}

pub(super) fn frame(app: &mut App, press: bool) {
    app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_micros(16_667));
    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    keys.reset_all();
    if press {
        keys.press(KeyCode::Space);
    }
    drop(keys);
    app.update();
}

pub(super) fn idle(app: &App) -> bool {
    let field = app.world().resource::<Field>();
    let game = &app.world().resource::<Simulation>().game;
    !field.active() && !field.entering() && !field.sighting() && game.dialogue.is_none() && !game.script_locked && game.pending_script.is_none()
}

pub(super) fn battle_on(app: &App) -> bool {
    app.world().resource::<super::super::battle_screen::Screen>().active
}

/// Runs frames, A on every fourth, until nothing is going on or a battle has begun; the lines said are collected.
pub(super) fn settle(app: &mut App, said: &mut Vec<String>) {
    for n in 0..6000u32 {
        frame(app, n % 4 == 0);
        if let Some((_, pages, at)) = &app.world().resource::<Simulation>().game.dialogue {
            if let Some(line) = pages.get(*at) {
                if said.last() != Some(line) {
                    said.push(line.clone());
                }
            }
        }
        if battle_on(app) || (n > 4 && idle(app)) {
            return;
        }
    }
    panic!("the game never settled: {said:?} waiting on {}", app.world().resource::<Field>().waiting_on());
}

/// The script starts as a coordinate trigger or a person's would start it.
pub(super) fn start(app: &mut App, label: &str) {
    let mut sim = app.world_mut().resource_mut::<Simulation>();
    sim.game.pending_script = Some((label.to_string(), "Original map scene".into()));
    sim.game.script_locked = true;
}

pub(super) fn at(app: &mut App, cell: Cell) {
    let mut sim = app.world_mut().resource_mut::<Simulation>();
    let sim = &mut *sim;
    sim.game.position = cell;
    // As a step sets it: a tile of height 0 or 15 keeps the height the player had.
    let e = sim.world.map(&sim.game.map).elevation(cell);
    if e != 0 && e != 15 {
        sim.game.elevation = e;
    }
    sim.game.motion = None;
}

pub(super) fn var(app: &App, id: u16) -> u16 {
    app.world().resource::<Session>().state.events.var_get(id).unwrap()
}

pub(super) fn flag(app: &App, id: u16) -> bool {
    app.world().resource::<Session>().state.events.flag_get(id)
}

/// A "(catch)" row: the catch by the game's own path. A MASTER BALL goes into the BAG, is the chosen ball, and the battle's ball
/// button throws it (the one path the BAG's choice takes too); the field then takes the Pokemon as in play. The rig runs no
/// battle director, so the Dex page and the nickname question are not shown: it is kept with no nickname, as after "No".
fn catch_battle(app: &mut App) {
    app.world_mut().resource_scope(|world, mut screen: Mut<super::super::battle_screen::Screen>| {
        let mut session = world.resource_mut::<Session>();
        let session = &mut *session;
        let ball = *session.data.ids.get("ITEM_MASTER_BALL").expect("the game's data names the MASTER BALL");
        {
            let Session { data, state, .. } = &mut *session;
            let firered_native_prototype::core::State { bag, events, .. } = &mut *state;
            assert!(bag.add(data, events, ball, 1), "no room in the BAG for the ball");
        }
        session.state.selected_ball = ball;
        screen.act(super::super::battle_screen::Action::Catch, session);
        assert!(screen.battle.caught, "the ball did not catch: {}", screen.error);
        println!("PROOF NOT PLAYED the Dex page and the nickname question are not played (no battle director in the windowless player)");
        screen.active = false;
    });
}

/// The battle on screen is over with `winner` (0 the player's, 2 a run), as the battle screen leaves it when it closes.
pub(super) fn end_battle(app: &mut App, winner: usize) {
    // (B_OUTCOME_CAUGHT)
    if winner == 7 {
        return catch_battle(app);
    }
    let mut screen = app.world_mut().resource_mut::<super::super::battle_screen::Screen>();
    match winner {
        2 => {
            screen.battle.run();
        }
        w => screen.battle.winner = Some(w),
    }
    screen.active = false;
}

/// R-6, rules 1 and 2 (battle_setup.c StartWildBattle, CheckSilphScopeInPokemonTower): a step on the Tower's floors meets a
/// GHOST named "GHOST" without the SILPH SCOPE, and an ordinary wild Pokemon with it.
#[test]
fn a_step_in_the_tower_meets_a_ghost_without_the_scope_and_a_real_pokemon_with_it() {
    let map = "pokemon_tower_3f";
    for scope in [false, true] {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        // Two neighbouring cells of the floor where the game rolls wild encounters.
        let m = world.map(map);
        let (a, b) = (0..m.height() as i32)
            .flat_map(|y| (0..m.width() as i32 - 1).map(move |x| (Cell(x, y), Cell(x + 1, y))))
            .find(|(a, b)| m.encounter_type(*a) == 1 && m.encounter_type(*b) == 1)
            .expect("the Tower's 3F has cells with wild encounters");
        let (mut app, dir) = rig(map, a, scope, &[]);
        let mut began = false;
        for n in 0..40_000u32 {
            at(&mut app, if n % 2 == 0 { b } else { a });
            frame(&mut app, false);
            if battle_on(&app) {
                began = true;
                break;
            }
        }
        assert!(began, "scope {scope}: no encounter in 40000 steps: {:?}", app.world().resource::<Session>().error);
        let screen = app.world().resource::<super::super::battle_screen::Screen>();
        let foe = &screen.battle.mons[1];
        assert!(["Gastly", "Haunter", "Cubone"].contains(&foe.species.as_str()), "the 3F table's kinds: {}", foe.species);
        if scope {
            assert_eq!(screen.battle.ghost, Ghost::None);
            assert_ne!(foe.name.to_uppercase(), "GHOST");
            assert_eq!(screen.opening, vec![format!("Wild {} appeared!", foe.name.to_uppercase())]);
        } else {
            assert_eq!(screen.battle.ghost, Ghost::Unknown);
            assert_eq!(foe.name, "GHOST");
            assert_eq!(screen.opening, ["The GHOST appeared!", "Darn!\nThe GHOST can't be ID'd!"]);
            assert_eq!(screen.battle.shown_species(1), "Ghost", "its picture is the GHOST's own");
            let seen = app.world().resource::<Session>().state.pokedex.seen(app.world().resource::<Session>().data.ids[&format!("SPECIES_{}", foe.species.to_uppercase())]);
            assert!(!seen, "a GHOST is not seen");
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// R-6, rule 3 (PokemonTower_5F_EventScript_PurifiedZone): stepping on the zone's cell heals the team, once until the player
/// leaves it (VAR_TEMP_1).
#[test]
fn the_purified_zone_heals_the_team_once() {
    let (mut app, dir) = rig("pokemon_tower_5f", Cell(10, 7), false, &[]);
    {
        let mut session = app.world_mut().resource_mut::<Session>();
        session.state.party[0].hp = 1;
    }
    let max = app.world().resource::<Session>().state.party[0].stats[0];
    assert!(max > 1);
    at(&mut app, Cell(10, 8));
    let mut said = Vec::new();
    settle(&mut app, &mut said);
    assert_eq!(app.world().resource::<Session>().state.party[0].hp, max, "healed: {said:?}");
    assert_eq!(var(&app, VAR_TEMP_1), 1, "once");
    assert!(!said.is_empty(), "FireRed's line is said");
    // Hurt again and a step inside the zone does not heal again (VAR_TEMP_1 is 1).
    app.world_mut().resource_mut::<Session>().state.party[0].hp = 1;
    at(&mut app, Cell(11, 8));
    settle(&mut app, &mut said);
    assert_eq!(app.world().resource::<Session>().state.party[0].hp, 1, "no second heal inside the zone");
    // Leaving it by the exit cells sets VAR_TEMP_1 back.
    at(&mut app, Cell(13, 8));
    settle(&mut app, &mut said);
    assert_eq!(var(&app, VAR_TEMP_1), 0);
    let _ = std::fs::remove_dir_all(dir);
}

/// R-6, rule 4 (PokemonTower_6F_EventScript_MarowakGhost, StartMarowakBattle, CB2_EndMarowakBattle): without the SILPH SCOPE
/// the ghost cannot be fought: the player runs and is forced back; with it, a MAROWAK at level 30 that is fought, and the
/// win ends the ghost's hold on the stairs.
#[test]
fn the_marowak_battle_is_a_ghost_without_the_scope_and_marowak_with_it() {
    // Without the scope: a run is the only way out, VAR_RESULT is TRUE and the scene stays unfinished.
    let (mut app, dir) = rig("pokemon_tower_6f", Cell(11, 14), false, &[]);
    at(&mut app, Cell(11, 15));
    let mut said = Vec::new();
    settle(&mut app, &mut said);
    assert!(battle_on(&app), "the ghost's battle begins: {said:?} / {:?}", app.world().resource::<Session>().error);
    {
        let screen = app.world().resource::<super::super::battle_screen::Screen>();
        assert_eq!(screen.battle.ghost, Ghost::Unknown);
        assert_eq!(screen.battle.mons[1].name, "GHOST");
        assert_eq!(screen.battle.mons[1].species, "Marowak");
    }
    assert!(said.iter().any(|l| l.contains("Be gone")), "{said:?}");
    end_battle(&mut app, 2);
    let mut after = Vec::new();
    settle(&mut app, &mut after);
    assert_eq!(var(&app, 0x800d), 1, "the player did not win");
    assert_eq!(var(&app, VAR_MAP_SCENE_POKEMON_TOWER_6F), 0, "the ghost is still there");
    assert!(!after.iter().any(|l| l.contains("CUBONE")), "{after:?}");
    let y = app.world().resource::<Simulation>().game.position.1;
    assert_eq!(y, 14, "forced back from the stairs");
    let _ = std::fs::remove_dir_all(dir);

    // With the scope: MAROWAK itself, level 30, a female with the SERIOUS nature; it is won, and the scene is over.
    let (mut app, dir) = rig("pokemon_tower_6f", Cell(11, 14), true, &[]);
    at(&mut app, Cell(11, 15));
    let mut said = Vec::new();
    settle(&mut app, &mut said);
    assert!(battle_on(&app), "the battle begins: {said:?} / {:?}", app.world().resource::<Session>().error);
    {
        let screen = app.world().resource::<super::super::battle_screen::Screen>();
        assert_eq!(screen.battle.ghost, Ghost::Unveiled);
        assert_eq!((screen.battle.mons[1].species.as_str(), screen.battle.mons[1].level), ("Marowak", 30));
        assert_eq!(screen.opening.first().map(String::as_str), Some("The GHOST appeared!"));
        assert_eq!(screen.opening.last().map(String::as_str), Some("The GHOST was MAROWAK!"));
    }
    end_battle(&mut app, 0);
    let mut after = Vec::new();
    settle(&mut app, &mut after);
    assert_eq!(var(&app, VAR_MAP_SCENE_POKEMON_TOWER_6F), 1);
    assert!(after.iter().any(|l| l.contains("CUBONE's mother")), "{after:?}");
    assert!(after.iter().any(|l| l.contains("mother's spirit was calmed")), "{after:?}");
    let _ = std::fs::remove_dir_all(dir);
}

/// The map's people as the import wrote them: World::load keeps only the ones free play places (no hide flag), and the Tower's
/// grunts and MR. FUJI are hidden behind story flags.
pub(super) fn raw_npcs(map: &str) -> Vec<(String, Cell)> {
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(firered_native_prototype::game_data("world.json")).unwrap()).unwrap();
    let m = v["maps"].as_array().unwrap().iter().find(|m| m["id"] == map).expect("the map");
    m["npcs"].as_array().unwrap().iter().map(|n| (n["script"].as_str().unwrap_or("").to_string(), Cell(n["at"][0].as_i64().unwrap() as i32, n["at"][1].as_i64().unwrap() as i32))).collect()
}

/// R-6, rule 5 (PokemonTower_7F_EventScript_Grunt1 to 3): each of the three ROCKET grunts battles the player, and the one who
/// loses leaves the floor.
#[test]
fn the_three_grunts_battle_and_leave() {
    let grunts: Vec<(String, Cell)> = raw_npcs("pokemon_tower_7f").into_iter().filter(|(s, _)| s.contains("_EventScript_Grunt")).collect();
    assert_eq!(grunts.len(), 3, "{grunts:?}");
    for (script, place) in grunts {
        let (mut app, dir) = rig("pokemon_tower_7f", Cell(place.0, place.1 + 1), false, &[script.as_str()]);
        let id = {
            let probe = Field::new(0);
            Vm::start(&probe.data, &script).unwrap().peek_trainer(&probe.data).expect("a trainer's script")
        };
        start(&mut app, &script);
        let mut said = Vec::new();
        settle(&mut app, &mut said);
        assert!(battle_on(&app), "{script}: the battle begins: {said:?} / {:?}", app.world().resource::<Session>().error);
        assert!(app.world().resource::<Field>().waiting_on().contains(&format!("trainer: {id}")), "{script}: {}", app.world().resource::<Field>().waiting_on());
        end_battle(&mut app, 0);
        let mut after = Vec::new();
        settle(&mut app, &mut after);
        assert!(flag(&app, 0x500 + id), "{script}: fought");
        let still_there = app.world().resource::<Field>().actors.actors.iter().any(|a| a.object.script == script && a.present);
        assert!(!still_there, "{script}: the grunt left the floor ({after:?})");
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// R-6, rule 6 (PokemonTower_7F_EventScript_MrFuji): MR. FUJI is rescued, leaves the Tower for his house, and the player is
/// taken to the volunteer house (4, 7). (The POKe FLUTE is the next piece's.)
#[test]
fn mr_fuji_is_rescued_and_the_player_is_taken_to_his_house() {
    let fuji = raw_npcs("pokemon_tower_7f").into_iter().find(|(s, _)| s == "PokemonTower_7F_EventScript_MrFuji").expect("MR. FUJI stands on 7F").1;
    let (mut app, dir) = rig("pokemon_tower_7f", Cell(fuji.0, fuji.1 + 1), true, &[]);
    start(&mut app, "PokemonTower_7F_EventScript_MrFuji");
    let mut said = Vec::new();
    settle(&mut app, &mut said);
    assert!(said.iter().any(|l| l.contains("FUJI") || l.contains("Follow") || l.contains("follow")), "{said:?}");
    assert!(flag(&app, FLAG_RESCUED_MR_FUJI) && flag(&app, FLAG_HIDE_TOWER_FUJI) && !flag(&app, FLAG_HIDE_POKEHOUSE_FUJI));
    let sim = app.world().resource::<Simulation>();
    assert_eq!((sim.game.map.as_str(), sim.game.position), ("lavender_volunteer_house", Cell(4, 7)));
    let _ = std::fs::remove_dir_all(dir);
}

/// A story battle that ends in "caught": the ball is thrown by the game's own code and the field keeps the Pokemon.
#[test]
fn a_battle_a_row_catches_is_thrown_and_the_pokemon_is_kept() {
    let map = "pokemon_tower_3f";
    let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
    let m = world.map(map);
    let (a, b) = (0..m.height() as i32)
        .flat_map(|y| (0..m.width() as i32 - 1).map(move |x| (Cell(x, y), Cell(x + 1, y))))
        .find(|(a, b)| m.encounter_type(*a) == 1 && m.encounter_type(*b) == 1)
        .expect("the Tower's 3F has cells with wild encounters");
    let (mut app, _dir) = rig(map, a, true, &[]);
    for n in 0..40_000u32 {
        at(&mut app, if n % 2 == 0 { b } else { a });
        frame(&mut app, false);
        if battle_on(&app) {
            break;
        }
    }
    assert!(battle_on(&app), "no encounter in 40000 steps");
    end_battle(&mut app, 7);
    let screen = app.world().resource::<super::super::battle_screen::Screen>();
    assert!(screen.battle.log.iter().any(|l| l.ends_with("used MASTER BALL!")), "{:?}", screen.battle.log);
    for _ in 0..8 {
        frame(&mut app, false);
    }
    assert_ne!(app.world().resource::<Session>().state.party[1].species, 0, "the caught Pokemon is in the team");
}

/// BUG-24511ded (D-2173): he comes out of a door standing outside, with no step of his own onto that cell; a map script of the cell (an
/// ambush, a rival's call) still runs.
#[test]
fn a_script_on_the_cell_outside_a_door_runs_when_he_comes_out_of_it() {
    let (mut app, _dir) = rig("saffron_house", Cell(4, 7), false, &[]);
    let (door, out) = (Cell(27, 21), Cell(27, 22));
    {
        let mut field = app.world_mut().resource_mut::<Field>();
        let coords = &mut field.actor_data.maps.get_mut("saffron").unwrap().coords;
        coords.push(firered_native_prototype::actors::Coord { at: out, elevation: 0, variable: 0, value: 0, script: "EventScript_RepelWoreOff".into() });
    }
    {
        let mut sim = app.world_mut().resource_mut::<Simulation>();
        let Simulation { game, world, .. } = &mut *sim;
        game.door_cells.entry("saffron".to_string()).or_default().push((door, firered_native_prototype::door_anim::DoorSound::Normal));
        for _ in 0..100 {
            game.tick(world, Input { direction: Some(firered_native_prototype::SOUTH), run: false, interact: false });
            if game.map == "saffron" {
                break;
            }
        }
        assert_eq!((game.map.as_str(), game.position), ("saffron", out));
        game.screen_held = false;
    }
    for _ in 0..600 {
        frame(&mut app, false);
        if app.world().resource::<Simulation>().game.dialogue.is_some() {
            return;
        }
    }
    panic!("the script of the cell outside the door never ran, waiting on {}", app.world().resource::<Field>().waiting_on());
}
