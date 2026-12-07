//! A part of `field_screen.rs` moved out of it whole (tools/split_hot_files.py): nothing here changed but visibility.
use super::*;


/// E-1d (D-370), packaged --check: the game plays a battle on the engine. The Oak-lab rival battle (trainer 326) starts
/// as the field starts it, as FireRed's first battle, and one turn of SCRATCH plays on the engine with OAK's own line.
/// Without the engine's data (battle_all.json) it fails, so an install that cannot battle fails Setup's update test.
pub(crate) fn check_first_battle(world: &firered_native_prototype::World) -> Result<(), String> {
    use firered_native_prototype::core::{OtId, Pokemon};
    if firered_native_prototype::engine::active().is_none() {
        return Err("the battle engine's data (battle_all.json) is not loaded".into());
    }
    let mut game = firered_native_prototype::Game::new(world, "route1");
    let mut session = Session::open(Default::default(), false, &mut game, world);
    let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 5, 31, Some(0), OtId::Player, session.state.trainer_id)?;
    session.state.party.push(mon);
    let mut field = Field::new(0);
    let mut screen = super::super::battle_screen::Screen::new(false);
    start_trainer_battle(&mut field, &mut screen, &mut session, 326)?;
    let b = &mut screen.battle;
    if !(b.first_battle && b.flags == 0 && firered_native_prototype::engine::abilities_whole(b)) {
        return Err(format!("the Oak-lab battle is not FireRed's first battle on the engine (flags {})", b.flags));
    }
    let slot = b.mons[0].moves.iter().position(|m| m == "MOVE_SCRATCH").ok_or("CHARMANDER does not know SCRATCH")?;
    b.play(&screen.data, slot)?;
    if !screen.battle.log.iter().any(|l| Some(l) == firered_native_prototype::engine::string_pages("gText_InflictingDamageIsKey", "").first()) {
        return Err(format!("no OAK lesson after the first hit: {:?}", screen.battle.log));
    }
    Ok(())
}

/// BL-2926, packaged --check: white out on Route 1 in free movement (the default), then the
/// player must be able to walk. Before the fix the whiteout set the tile but left free movement on
/// Route 1's coordinates, which inside the small Pokemon Center are wall: every step was blocked.
pub(crate) fn check_whiteout(world: &firered_native_prototype::World) -> Result<(), String> {
    use firered_native_prototype::{core::{OtId, Pokemon}, Cell, Game, Input};
    // Free movement (the default) and grid movement, each for a Pokemon Center, home, a place this
    // game does not have yet (Cinnabar) and an unknown index.
    for (respawn, free_active) in [2u16, 1, 9, 99].into_iter().flat_map(|r| [(r, true), (r, false)]) {
        let mut game = Game::new(world, "route1");
        game.map = "route1".into();
        game.position = Cell(12, 30);
        let mut session = Session::open(Default::default(), false, &mut game, world);
        let mut mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 5, 31, Some(0), OtId::Player, session.state.trainer_id)?;
        mon.hp = 0;
        session.state.party.push(mon);
        session.state.respawn = respawn;
        let mut simulation = Simulation {
            went_through: false,
            free: firered_native_prototype::free::Controller::new(&game),
            free_vector: [0.; 2],
            free_active,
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
        };
        let mut field = Field::new(0);
        let (pages, problem) = {
            let Session { data, state, .. } = &mut session;
            white_out(&mut simulation, state, data, &mut field)
        };
        let (map, cell) = world.respawn(respawn);
        let g = &simulation.game;
        if g.map != map || g.position != cell || pages.len() != 2 || problem.is_some() {
            return Err(format!("whiteout {respawn}: at {} {:?}, {} lines, {problem:?}", g.map, g.position, pages.len()));
        }
        if session.state.party.iter().any(|m| m.hp == 0) {
            return Err(format!("whiteout {respawn}: the team was not healed"));
        }
        let p = simulation.free.position;
        if (p[0] - cell.0 as f32).abs() > 0.5 || (p[1] - cell.1 as f32).abs() > 0.5 {
            return Err(format!("whiteout {respawn}: free movement at {p:?}, tile {cell:?}"));
        }
        if !free_active {
            continue; // grid movement steps from game.position, checked above
        }
        // Walk: at least one direction must move the player (the counter blocks the nurse's side).
        let moved = [[0., 1.], [1., 0.], [-1., 0.], [0., -1.]].into_iter().any(|v| {
            let (mut free, mut game) = (simulation.free.clone(), simulation.game.clone());
            for _ in 0..30 {
                free.tick(&mut game, world, v, false, false);
            }
            (free.position[0] - p[0]).hypot(free.position[1] - p[1]) > 0.5
        });
        if !moved {
            return Err(format!("whiteout {respawn}: the player cannot take a step at {map} {cell:?}"));
        }
    }
    Ok(())
}

/// Headless host integration exercised by packaged --check; never opens user saves.
pub(crate) fn check_walking(world: &firered_native_prototype::World) -> Result<(), String> {
    use firered_native_prototype::{
        core::{OtId, Pokemon},
        Cell, Game, Input,
    };
    let map = world.map("route1");
    let index = map
        .encounter_types
        .iter()
        .enumerate()
        .find(|(i, kind)| **kind == 1 && i % map.width() > 0)
        .map(|(i, _)| i)
        .ok_or("Route 1 has no land encounter cell")?;
    let target = Cell((index % map.width()) as i32, (index / map.width()) as i32);
    let before = Cell(target.0 - 1, target.1);
    let mut game = Game::new(world, "route1");
    game.map = "route1".into();
    game.position = before;
    let mut session = Session::open(Default::default(), false, &mut game, world);
    let mon = Pokemon::create(
        &session.data,
        &mut session.state.rng,
        4,
        5,
        31,
        Some(0),
        OtId::Player,
        session.state.trainer_id,
    )?;
    session.state.party.push(mon);
    session.state.events.var_set(0x4020, 1)?;
    let mut prefs = Preferences::load(Default::default());
    prefs.field_scripts = true;
    prefs.battle_slice = true;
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
    .insert_resource(super::super::battle_screen::Screen::new(false))
    .insert_resource(super::super::roaming::Roamers::new(1))
    // The sound player the update asks for (a test run's: it plays nothing and opens nothing).
    .insert_resource(super::super::sound_device::SoundPlayer::new(std::path::PathBuf::from("no-such-folder"), true))
    .init_resource::<super::super::team_screen::Team>()
    .init_resource::<super::super::evolution_screen::Evolution>()
    .init_resource::<super::super::script_music::ScriptMusic>()
    .insert_resource(super::super::shop_screen::ShopScreen::new(firered_native_prototype::shops::Shops::default()))
    .init_resource::<super::super::boxes_screen::BoxesScreen>()
    .insert_resource(ButtonInput::<KeyCode>::default())
    .insert_resource(Time::<()>::default())
    .add_systems(Update, update);
    app.update();
    assert_eq!(
        app.world()
            .resource::<Session>()
            .state
            .events
            .var_get(0x4020)?,
        1
    );
    app.world_mut().resource_mut::<Simulation>().game.position = target;
    app.update();
    assert_eq!(
        app.world()
            .resource::<Session>()
            .state
            .events
            .var_get(0x4020)?,
        0
    );
    assert_eq!(
        app.world()
            .resource::<Simulation>()
            .game
            .pending_script
            .as_ref()
            .map(|s| s.0.as_str()),
        Some("EventScript_RepelWoreOff")
    );
    assert!(
        !app.world()
            .resource::<super::super::battle_screen::Screen>()
            .active
    );
    app.update();
    assert!(app.world().resource::<Simulation>().game.dialogue.is_some());

    // BL-3217 (read): a finished ledge jump is ONE step for every step counter (the same detection): two cells straight
    // over a ledge tile raise the step counter by one.
    {
        let width = map.width() as i32;
        let height = (map.encounter_types.len() as i32) / width;
        let over = (1..height - 1)
            .flat_map(|y| (0..width).map(move |x| Cell(x, y)))
            .find(|c| map.behavior(*c) == 0x3b)
            .ok_or("Route 1 has no south ledge")?;
        let (from, to) = (Cell(over.0, over.1 - 1), Cell(over.0, over.1 + 1));
        let steps = |app: &App| app.world().resource::<Session>().state.events.var_get(0x4025);
        let mut field = Field::new(0);
        field.last_step_cell = Some(("route1".into(), from));
        app.insert_resource(field);
        {
            let mut simulation = app.world_mut().resource_mut::<Simulation>();
            simulation.game.dialogue = None;
            simulation.game.script_locked = false;
            simulation.game.pending_script = None;
            simulation.game.position = to;
        }
        let before_steps = steps(&app)?;
        app.update();
        assert_eq!(steps(&app)?, before_steps + 1, "a ledge jump is one step");
        app.world_mut().resource_mut::<super::super::battle_screen::Screen>().active = false;
    }
    // BL-3217: a battle's start ends the pulse. With the pulse asked for, a wild battle starts at once (no wait), and
    // the pulse that was asked for never begins.
    {
        let mut field = Field::new(0);
        field.last_step_cell = Some(("route1".into(), before));
        field.encounters.previous_behavior = map.behavior(target);
        field.encounters.steps_since_encounter = 8;
        for slot in &mut field.encounter_data.encounters.get_mut("route1").unwrap().land.as_mut().unwrap().slots {
            slot.species = "Charmander".into();
        }
        field.poison_fx = true;
        app.insert_resource(field);
        {
            let mut simulation = app.world_mut().resource_mut::<Simulation>();
            simulation.game.map = "route1".into();
            simulation.game.position = target;
            simulation.game.dialogue = None;
            simulation.game.script_locked = false;
            simulation.game.pending_script = None;
        }
        app.world_mut().resource_mut::<super::super::battle_screen::Screen>().active = false;
        app.update();
        assert!(app.world().resource::<super::super::battle_screen::Screen>().active, "the battle starts at once, the pulse does not hold it");
        app.update();
        assert!(!app.world().resource::<Field>().poison_fx, "the battle's start ended the pulse");
        app.world_mut().resource_mut::<super::super::battle_screen::Screen>().active = false;
        let mut simulation = app.world_mut().resource_mut::<Simulation>();
        simulation.game.script_locked = false;
        simulation.game.dialogue = None;
    }
    // Force a successful rate roll to test the real battle bridge, not the UI replay bypass.
    for supported in [true, false] {
        let mut field = Field::new(0);
        field.last_step_cell = Some(("route1".into(), before));
        field.encounters.previous_behavior = map.behavior(target);
        field.encounters.steps_since_encounter = 8;
        for slot in &mut field
            .encounter_data
            .encounters
            .get_mut("route1")
            .unwrap()
            .land
            .as_mut()
            .unwrap()
            .slots
        {
            slot.species = if supported { "Charmander" } else { "MISSING" }.into();
        }
        app.insert_resource(field);
        {
            let mut simulation = app.world_mut().resource_mut::<Simulation>();
            simulation.game.dialogue = None;
            simulation.game.script_locked = false;
            simulation.game.pending_script = None;
        }
        app.world_mut()
            .resource_mut::<super::super::battle_screen::Screen>()
            .active = false;
        app.update();
        assert_eq!(
            app.world()
                .resource::<super::super::battle_screen::Screen>()
                .active,
            supported
        );
        if supported {
            assert!(app.world().resource::<Simulation>().game.script_locked);
            assert!(app.world().resource::<Field>().wild_mon.is_some());
            let context = app
                .world()
                .resource::<super::super::battle_screen::Screen>()
                .battle
                .catch_context;
            assert!(!context.target_is_water_or_bug);
            assert!(!context.underwater);
            assert!(!context.target_previously_caught);
            let (world_rng_state, world_rng_calls) = {
                let session = app.world().resource::<Session>();
                assert!(session.state.pokedex.seen(4));
                assert!(!session.state.pokedex.caught(4));
                (session.state.rng.state, session.state.rng.calls)
            };
            // The battle continues the world's stream (seeded with its state), then its start draws as FireRed's
            // TryDoEventsBeforeFirstTurn does on the engine (E-1d): gRandomTurnNumber, and the speed tie's draw first
            // when there is one; nothing else.
            let start = app.world().resource::<super::super::battle_screen::Screen>().battle.rng;
            let draws = start.calls; // seeded with the world's state, its own count from 0
            let mut replay = firered_native_prototype::battle::Rng { state: world_rng_state, calls: 0 };
            for _ in 0..draws.min(8) {
                replay.next();
            }
            if !(1..=2).contains(&draws) || replay.state != start.state {
                return Err(format!(
                    "the wild battle's random stream does not continue the world's: {draws} draws at its start, state {} not {}",
                    start.state, replay.state
                ));
            }
            {
                let mut session = app.world_mut().resource_mut::<Session>();
                let template = session.state.party[0].clone();
                while session.state.party.len() < 6 {
                    session.state.party.push(template.clone());
                }
            }
            let (resolved_rng_state, resolved_rng_calls) = {
                let mut battle = app
                    .world_mut()
                    .resource_mut::<super::super::battle_screen::Screen>();
                if !battle.battle.catch(1)? {
                    return Err("Master Ball capture check failed".into());
                }
                battle.active = false;
                (battle.battle.rng.state, battle.battle.rng.calls)
            };
            // The world's stream goes on from where the battle left it, then the draws the return to the world makes
            // (ReturnFromBattleToOverworld, battle_main.c 3915-3921: Modern's POKeRUS, one roll of infection and one of
            // spread, more when it infects), on the party as it stands.
            let mut after = firered_native_prototype::core::Rng { state: resolved_rng_state, calls: 0 };
            {
                let session = app.world().resource::<Session>();
                if session.state.rules().modern_extras() {
                    let mut party = session.state.party.clone();
                    firered_native_prototype::pokerus::after_battle(&mut party, &mut after);
                }
            }
            app.update();
            let session = app.world().resource::<Session>();
            assert_eq!(
                (session.state.rng.state, session.state.rng.calls),
                (after.state, world_rng_calls + u64::from(resolved_rng_calls) + after.calls),
                "the world's random stream continues the battle's after a capture, then the return's POKeRUS draws"
            );
            assert!(session.state.pokedex.caught(4));
            assert!(session.state.storage.boxes[0][0].is_some());
            assert_eq!(
                session.state.storage.boxes[0][0]
                    .as_ref()
                    .map(|mon| mon.poke_ball),
                Some(1)
            );
            assert!(!app.world().resource::<Simulation>().game.script_locked);
        } else {
            assert!(app.world().resource::<Session>().error.contains("MISSING"));
            assert!(app.world().resource::<Field>().wild_mon.is_none());
        }
    }

    // Resolve another walking battle as a loss to cover the source whiteout bridge.
    let mut field = Field::new(0);
    field.last_step_cell = Some(("route1".into(), before));
    field.encounters.previous_behavior = map.behavior(target);
    field.encounters.steps_since_encounter = 8;
    for slot in &mut field
        .encounter_data
        .encounters
        .get_mut("route1")
        .unwrap()
        .land
        .as_mut()
        .unwrap()
        .slots
    {
        slot.species = "Charmander".into();
    }
    app.insert_resource(field);
    {
        let mut simulation = app.world_mut().resource_mut::<Simulation>();
        simulation.game.dialogue = None;
        simulation.game.script_locked = false;
        simulation.game.pending_script = None;
        simulation.game.map = "route1".into();
        simulation.game.position = target;
    }
    let expected_loss = {
        let mut session = app.world_mut().resource_mut::<Session>();
        session.error.clear();
        session.state.respawn = 2;
        session.state.money = 3000;
        session.state.whiteout_money_loss()
    };
    app.world_mut()
        .resource_mut::<super::super::battle_screen::Screen>()
        .active = false;
    app.update();
    assert!(
        app.world()
            .resource::<super::super::battle_screen::Screen>()
            .active
    );
    assert!(
        app.world()
            .resource::<super::super::battle_screen::Screen>()
            .battle
            .catch_context
            .target_previously_caught
    );
    {
        let mut battle = app
            .world_mut()
            .resource_mut::<super::super::battle_screen::Screen>();
        battle.battle.winner = Some(1);
        battle.active = false;
    }
    app.update();
    let session = app.world().resource::<Session>();
    assert_eq!(session.state.money, 3000 - expected_loss);
    assert!(session.state.party.iter().all(|mon| mon.hp == mon.stats[0]));
    let simulation = app.world().resource::<Simulation>();
    assert_eq!(simulation.game.map, "viridian_center");
    assert_eq!(simulation.game.position, Cell(7, 4));
    assert!(!simulation.game.script_locked);

    // Sammy's one-Pokémon source party is safe for the current trainer slice.
    // Starting the battle registers Weedle as seen, and winning pays the exact
    // Bug Catcher reward with the participating Amulet Coin multiplier.
    let weedle = {
        let mut session = app.world_mut().resource_mut::<Session>();
        let amulet_coin = session.data.id("ITEM_AMULET_COIN")?;
        let weedle = session.data.id("SPECIES_WEEDLE")?;
        session.state.money = 1000;
        session.state.party[0].held_item = amulet_coin;
        weedle
    };
    let mut trainer_field = Field::new(0);
    trainer_field.vm = Some(Vm::start(&trainer_field.data, "EventScript_Return")?);
    trainer_field.waiting = Some(Host::TrainerBattle {
        mode: 0,
        trainer: 104,
        flags: 0,
    });
    app.insert_resource(trainer_field);
    app.world_mut()
        .resource_mut::<Simulation>()
        .game
        .script_locked = true;
    let started: Result<(), String> =
        app.world_mut()
            .resource_scope(|world, mut field: Mut<Field>| {
                world.resource_scope(|world, mut battle: Mut<super::super::battle_screen::Screen>| {
                    let mut session = world.resource_mut::<Session>();
                    start_trainer_battle(&mut field, &mut battle, &mut session, 104)
                })
            });
    started?;
    {
        let session = app.world().resource::<Session>();
        assert!(session.state.pokedex.seen(weedle));
    }
    {
        let mut battle = app
            .world_mut()
            .resource_mut::<super::super::battle_screen::Screen>();
        assert!(battle.battle.mons[0].double_prize && battle.battle.prize_doubled);
        battle.battle.winner = Some(0);
        battle.active = false;
    }
    app.update();
    {
        let session = app.world().resource::<Session>();
        assert_eq!(session.state.money, 1216);
        assert_eq!(session.state.events.var_get(0x800d)?, 1);
        assert!(session.state.events.flag_get(0x500 + 104));
    }
    assert!(!app.world().resource::<Simulation>().game.script_locked);

    // The lab rival is an early-rival battle with HEAL_AFTER. A loss resumes
    // its script, heals the selected party mon, sets the trainer flag and
    // returns the battle's exact RNG tail to the field stream.
    let battle_data = firered_native_prototype::battle::Data::source();
    let (player, seed, calls) = {
        let session = app.world().resource::<Session>();
        (
            firered_native_prototype::battle::Mon::from_pokemon(
                &battle_data,
                &session.data,
                &session.state.party[0],
            )?,
            session.state.rng.state,
            session.state.rng.calls,
        )
    };
    let rival = firered_native_prototype::battle::Mon::create_at_level(
        &battle_data,
        1,
        5,
        [0; 6],
        [0; 6],
        battle_data.rival_personality,
    )?;
    let mut resolved =
        firered_native_prototype::battle::Battle::from_matchup(&battle_data, player, rival, seed);
    resolved.mons[0].hp = 0;
    resolved.rng.next();
    resolved.winner = Some(1);
    let resolved_state = resolved.rng.state;
    let resolved_calls = resolved.rng.calls;
    {
        let mut screen = app
            .world_mut()
            .resource_mut::<super::super::battle_screen::Screen>();
        screen.battle = resolved;
        screen.active = false;
    }
    let (current_map, current_cell) = {
        let simulation = app.world().resource::<Simulation>();
        (simulation.game.map.clone(), simulation.game.position)
    };
    let mut trainer_field = Field::new(0);
    trainer_field.vm = Some(Vm::start(&trainer_field.data, "EventScript_Return")?);
    trainer_field.waiting = Some(Host::TrainerBattle {
        mode: 9,
        trainer: 326,
        flags: 3,
    });
    trainer_field.trainer_party_slot = 0;
    trainer_field.last_step_cell = Some((current_map.clone(), current_cell));
    app.insert_resource(trainer_field);
    app.world_mut()
        .resource_mut::<Simulation>()
        .game
        .script_locked = true;
    // The return to the world draws POKeRUS's rolls (Modern) after the battle's own draws.
    let mut after = firered_native_prototype::core::Rng { state: resolved_state, calls: 0 };
    {
        let session = app.world().resource::<Session>();
        if session.state.rules().modern_extras() {
            let mut party = session.state.party.clone();
            firered_native_prototype::pokerus::after_battle(&mut party, &mut after);
        }
    }
    app.update();
    let session = app.world().resource::<Session>();
    assert_eq!(
        (session.state.rng.state, session.state.rng.calls),
        (after.state, calls + u64::from(resolved_calls) + after.calls),
        "the world's random stream after the lab battle"
    );
    assert_eq!(session.state.events.var_get(0x800d)?, 1);
    assert!(session.state.events.flag_get(0x500 + 326));
    assert!(session.state.party.iter().all(|mon| mon.hp == mon.stats[0]));
    let simulation = app.world().resource::<Simulation>();
    assert_eq!(simulation.game.map, current_map);
    assert_eq!(simulation.game.position, current_cell);
    assert!(!simulation.game.script_locked);

    // field_control_avatar.c runs the five-step poison counter before Repel and
    // encounter checks. A final poisoned party member follows FieldPoison into
    // the same source whiteout state/warp already used by battle losses.
    let poison_from = Cell(7, 4);
    let poison_to = Cell(8, 4);
    let poison_loss = {
        let mut session = app.world_mut().resource_mut::<Session>();
        session.state.party.truncate(1);
        session.state.party[0].hp = 1;
        session.state.party[0].status = 1 << 3;
        session.state.party[0].friendship = 200; // a check's starting value, not a change
        session.state.money = 3000;
        session.state.respawn = 2;
        session.state.events.var_set(0x4022, 4)?;
        session.state.whiteout_money_loss()
    };
    app.world_mut().resource_mut::<Preferences>().battle_slice = false;
    // BL-3217, field_control_avatar.c UpdatePoisonStepCounter (every fifth step) and field_poison.c DoPoisonFieldEffect (1 HP
    // each, then FldEffPoison_Start: SE_FIELD_POISON and the mosaic). POISON IN THE FIELD OFF (Modern): the same five steps
    // change nothing and play nothing; ON (FireRed original): the fifth takes the 1 HP, asks for the sound by its name and
    // starts the effect. Every step is a real walk through the field's update.
    for (scripts, rules, hurts) in [
        (true, firered_native_prototype::core::Rules::modern(), false),
        (true, firered_native_prototype::core::Rules::firered(), true),
        (false, firered_native_prototype::core::Rules::modern(), false),
        (false, firered_native_prototype::core::Rules::firered(), true),
    ] {
        // Story (scripts on) and Free Play (scripts off) alike: the row decides.
        app.world_mut().resource_mut::<Preferences>().field_scripts = scripts;
        {
            let mut session = app.world_mut().resource_mut::<Session>();
            session.state.rules = Some(rules);
            session.state.party[0].hp = 3;
            session.state.events.var_set(0x4022, 0)?;
        }
        let mut walking = Field::new(0);
        walking.last_step_cell = Some(("viridian_center".into(), poison_from));
        app.insert_resource(walking);
        app.world_mut().resource_mut::<super::super::sound_device::SoundPlayer>().sounds.take_requests();
        for step in 1..=5 {
            {
                let mut simulation = app.world_mut().resource_mut::<Simulation>();
                simulation.game.map = "viridian_center".into();
                simulation.game.position = if step % 2 == 1 { poison_to } else { poison_from };
                simulation.game.dialogue = None;
                simulation.game.script_locked = false;
            }
            app.update();
            let hp = app.world().resource::<Session>().state.party[0].hp;
            let fifth = hurts && step == 5;
            assert_eq!(hp, if fifth { 2 } else { 3 }, "step {step}, poison in the field {hurts}");
            assert_eq!(app.world().resource::<Field>().poison_fx, fifth, "step {step}: the mosaic starts on the fifth step only");
        }
        let asked = app.world_mut().resource_mut::<super::super::sound_device::SoundPlayer>().sounds.take_requests();
        let poison_sound = firered_native_prototype::sound::song_number("SE_FIELD_POISON").ok_or("no SE_FIELD_POISON")?;
        assert_eq!(asked, if hurts { vec![firered_native_prototype::sound::Request::Effect(poison_sound)] } else { vec![] });
        assert_eq!(app.world().resource::<Session>().state.party[0].status, 1 << 3, "a poison that did not faint stays");
    }
    app.world_mut().resource_mut::<Preferences>().field_scripts = true;
    {
        let mut session = app.world_mut().resource_mut::<Session>();
        session.state.party[0].hp = 1;
        session.state.events.var_set(0x4022, 4)?;
    }
    let mut poison_field = Field::new(0);
    poison_field.last_step_cell = Some(("viridian_center".into(), poison_from));
    app.insert_resource(poison_field);
    {
        let mut simulation = app.world_mut().resource_mut::<Simulation>();
        simulation.game.map = "viridian_center".into();
        simulation.game.position = poison_to;
        simulation.game.dialogue = None;
        simulation.game.script_locked = false;
    }
    app.update();
    {
        let session = app.world().resource::<Session>();
        assert_eq!(session.state.events.var_get(0x4022)?, 0);
        assert_eq!(session.state.money, 3000 - poison_loss);
        assert_eq!(session.state.party[0].friendship, 190);
        assert_eq!(session.state.party[0].status, 0);
        assert_eq!(session.state.party[0].hp, session.state.party[0].stats[0]);
    }
    let simulation = app.world().resource::<Simulation>();
    assert_eq!(simulation.game.map, "viridian_center");
    assert_eq!(simulation.game.position, poison_from);
    assert_eq!(
        simulation
            .game
            .dialogue
            .as_ref()
            .map(|dialogue| dialogue.1.len()),
        Some(3)
    );
    // Task_TryFieldPoisonWhiteOut: the faint's line is FireRed's gText_PkmnFainted3 with the nickname or the kind's name.
    let line = &simulation.game.dialogue.as_ref().ok_or("no dialogue")?.1[0];
    assert!(line.ends_with(" fainted…") && !line.starts_with(' '), "{line}");
    Ok(())
}

#[derive(Resource)]
pub(crate) struct Replay {
    pub(crate) active: bool,
    pub(crate) frame: u32,
    pub(crate) phase: u8,
    pub(crate) started: bool,
    pub(crate) path: std::path::PathBuf,
    pub(crate) scene: bool,
}
impl Replay {
    pub fn new(active: bool, path: std::path::PathBuf, scene: bool) -> Self {
        Self {
            active,
            frame: 0,
            phase: 0,
            started: false,
            path,
            scene,
        }
    }
}
pub(crate) fn replay(
    mut replay: ResMut<Replay>,
    field: Res<Field>,
    mut simulation: ResMut<Simulation>,
    session: Res<Session>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut exit: MessageWriter<AppExit>,
) {
    if !replay.active {
        return;
    }
    replay.frame += 1;
    keys.reset_all();
    if replay.frame > 600 {
        let _ = crate::smoke_report::write(&replay.path, "{\"passed\":false,\"reason\":\"timeout\"}");
        replay.active = false;
        exit.write(AppExit::Error(std::num::NonZeroU8::new(1).unwrap()));
        return;
    }
    if replay.frame < 30 {
        return;
    }
    if replay.scene {
        let mut fail = None;
        match replay.phase {
            0 if !field.active() && simulation.game.dialogue.is_none() => {
                if field.actors.actors.iter().any(|a| {
                    a.object.local_id == 1 && a.at == firered_native_prototype::Cell(5, 15)
                }) {
                    keys.press(KeyCode::Space);
                    replay.phase = 1;
                }
            }
            1 => {
                if field.active() {
                    if replay.frame % 4 == 0 {
                        keys.press(KeyCode::Space);
                    }
                } else if simulation.game.dialogue.is_some() {
                    fail = Some("Original sign-lady event failed");
                } else if session.state.events.flag_get(2) {
                    let moved = field.actors.actors.iter().any(|a| {
                        a.object.local_id == 1 && a.at == firered_native_prototype::Cell(6, 15)
                    });
                    let saved = session.actors.get("pallet").is_some_and(|v| {
                        v.iter().any(|a| {
                            a.local_id == 1 && a.at == firered_native_prototype::Cell(6, 15)
                        })
                    });
                    if !moved || !saved {
                        fail = Some("Actor movement/template save failed");
                    } else {
                        simulation.game.position = firered_native_prototype::Cell(5, 15);
                        simulation.game.facing = firered_native_prototype::Cell(1, 0);
                        simulation.free =
                            firered_native_prototype::free::Controller::new(&simulation.game);
                        keys.press(KeyCode::Space);
                        replay.phase = 2;
                    }
                }
            }
            2 => {
                if field.active() {
                    if replay.frame % 4 == 0 {
                        keys.press(KeyCode::Space);
                    }
                } else if simulation.game.dialogue.is_some() {
                    fail = Some("Repeat sign-lady event failed");
                } else {
                    // Exercise automatic original coordinate dispatch: Oak's trigger starts by itself (the safe end of a
                    // script that cannot finish (Y-11) has its own test, a_script_that_cannot_finish_ends_safely_keeping_what_it_did).
                    simulation.game.position = firered_native_prototype::Cell(13, 1);
                    simulation.game.facing = firered_native_prototype::Cell(0, -1);
                    simulation.free =
                        firered_native_prototype::free::Controller::new(&simulation.game);
                    replay.phase = 3;
                }
            }
            3 if field.active() && field.script_label.starts_with("PalletTown_EventScript_OakTrigger") => {
                if !session.state.events.flag_get(2) {
                    fail = Some("Coordinate script's dispatch failed");
                } else {
                    let _=crate::smoke_report::write(&replay.path,serde_json::json!({"passed":true,"sign_lady_first_and_repeat":true,"actor_step_and_template":true,"map_transition":true,"coordinate_dispatch":true,"frames":replay.frame}).to_string());
                    replay.active = false;
                    exit.write(AppExit::Success);
                }
            }
            _ => {}
        }
        if let Some(reason) = fail {
            let _ = crate::smoke_report::write(
                &replay.path,
                serde_json::json!({"passed":false,"reason":reason,"phase":replay.phase})
                    .to_string(),
            );
            replay.active = false;
            exit.write(AppExit::Error(std::num::NonZeroU8::new(1).unwrap()));
        }
        return;
    }
    let game = &simulation.game;
    if replay.phase == 0 {
        keys.press(KeyCode::Space);
        replay.phase = 1;
        return;
    }
    if field.active() {
        replay.started = true;
        if replay.frame % 4 == 0 {
            keys.press(KeyCode::Space);
        }
        return;
    }
    if !replay.started {
        if replay.frame % 4 == 0 {
            keys.press(KeyCode::Space);
        }
        return;
    }
    let id = session.data.ids["ITEM_POTION"];
    let quantity = session.state.bag.pockets[0]
        .iter()
        .find(|s| s.item == id)
        .map_or(0, |s| s.quantity);
    let passed = game.dialogue.is_none()
        && quantity == 1
        && session.state.events.flag_get(0x230)
        && game.inventory.get("ITEM_POTION") == Some(&1)
        && !game.script_locked;
    if !passed || replay.frame > 600 {
        let _ = crate::smoke_report::write(&replay.path, "{\"passed\":false}");
        replay.active = false;
        exit.write(AppExit::Error(std::num::NonZeroU8::new(1).unwrap()));
        return;
    }
    if replay.phase == 1 {
        keys.press(KeyCode::Space);
        replay.phase = 2;
        replay.started = false;
        return;
    }
    let report = serde_json::json!({"passed":true,"frames":replay.frame,"original_script":"Route1_EventScript_MartClerk",
        "branches":2,"potions":quantity,"behaviour":"unverified against original C"});
    crate::smoke_report::write(&replay.path, serde_json::to_vec_pretty(&report).unwrap())
        .expect("Field integration report");
    replay.active = false;
    exit.write(AppExit::Success);
}

/// The checks the game runs at its start with `--check` (and Setup's installed-game test runs on CI) build their own small
/// app around `update`; a resource `update` asks for that they do not insert panics there, not in a test of `update`
/// itself. This runs them in the whole test set, so such a miss is found before CI.
/// ScrCmd_showmonpic shows the picture and plays that kind's cry (scrcmd.c: PlayCry_Script(species, CRY_MODE_NORMAL)):
/// each of OAK's three balls, shown with its own kind in PLAYER_STARTER_SPECIES, sounds its own cry (BL-3278).
pub(crate) fn mon_pic_cry(sound: &mut super::super::sound_device::SoundPlayer, species: u16) {
    sound.sounds.cry(species, firered_native_prototype::sound::CryMode::Normal, 0);
}

/// The first thing of every map load, however the map is entered (a door, a stair, a crossing between areas, a script's warp,
/// a whiteout, a loaded save): FireRed's LoadMapFromWarp and LoadMapFromCameraTransition (overworld.c 760-807) clear the
/// temporary flags and variables (ClearTempFieldEventData) and load the entered map's object templates fresh from its header
/// (LoadObjEventTemplatesFromHeader) BEFORE the map's ON_TRANSITION script runs and before its people are made. So the
/// people are made from clean temporaries, what the map's own entry script sets stays set, and what a script set on this
/// map's people on an earlier visit (or what a save from before 0.10.1 kept for ever) is gone before the entry script
/// places them again.
/// A warp the player's own effect makes (the ESCAPE ROPE, DIG): to `cell` on `map`, counted as any warp the player takes
/// (`Game::warps`), so the field loads the map as it does for every warp (LoadMapFromWarp: the people are made, the map's
/// scripts run on entering, the player is held until they are over) and lets him go afterwards.
pub(crate) fn warp_to(_field: &mut Field, _session: &mut Session, simulation: &mut Simulation, map: &str, cell: firered_native_prototype::Cell) -> Result<(), String> {
    simulation.place(map, cell, Some(firered_native_prototype::Cell(0, 1)));
    simulation.went_through = true;
    simulation.game.warps = simulation.game.warps.wrapping_add(1);
    simulation.game.script_locked = false;
    simulation.game.dialogue = None;
    Ok(())
}

pub(crate) fn begin_map_load(session: &mut Session, world: &firered_native_prototype::World, map: &str) {
    session.state.map_loaded();
    // LoadMapFromWarp: a warp into an outdoor map puts FLASH's light out (flash.rs).
    if let Some(m) = world.maps.iter().find(|m| m.id == map) {
        firered_native_prototype::flash::arrived(m, &mut session.state);
    }
    firered_native_prototype::actors::forget_templates(&mut session.actors, map);
}
