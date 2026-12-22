//! The Safari Zone game and the Cycling Road (0.17.0) through the field's own path: the player's steps, FireRed's scripts, and what
//! they leave. One test for each system.
use super::tower_tests::{battle_on, flag, frame, idle, rig, var};
use super::*;
use firered_native_prototype::{riding::Mount, Cell, Game, Input};

const FLAG_SYS_SAFARI_MODE: u16 = 0x800;
const FLAG_SYS_ON_CYCLING_ROAD: u16 = 0x830;
const FLAG_GOT_BICYCLE: u16 = 0x271;
const VAR_MAP_SCENE_ROUTE16: u16 = 0x405E;
const UP: Cell = Cell(0, -1);

/// The player holds `direction` for up to `ticks` of the game's own tick, the field's frame between: it stops once a script has begun.
fn walk(app: &mut App, direction: Cell, ticks: u32, said: &mut Vec<String>) {
    for _ in 0..ticks {
        frame(app, false);
        said_now(app, said);
        let mut sim = app.world_mut().resource_mut::<Simulation>();
        let sim = &mut *sim;
        if sim.game.pending_script.is_some() || sim.game.script_locked {
            return;
        }
        sim.game.tick(&sim.world, Input { direction: Some(direction), ..Default::default() });
    }
}

/// One step `direction` with the game's own tick and the field's frame between: it ends on the frame after the tick the step ends on
/// (`Game::step_ended_at`), so the field has seen him stand on the new cell (its step, and the encounter roll of it), or on a battle or a
/// script begun. A step the game refuses (facing that way, nothing under way, and the tick starts none) fails the test by name.
fn step_once(app: &mut App, direction: Cell, said: &mut Vec<String>) {
    let ended = app.world().resource::<Simulation>().game.step_ended_at;
    loop {
        frame(app, false);
        said_now(app, said);
        if battle_on(app) {
            return;
        }
        let mut sim = app.world_mut().resource_mut::<Simulation>();
        let sim = &mut *sim;
        if sim.game.pending_script.is_some() || sim.game.script_locked || (sim.game.step_ended_at != ended && sim.game.motion.is_none()) {
            return;
        }
        let ready = sim.game.facing == direction && !sim.game.busy();
        let at = (sim.game.map.clone(), sim.game.position);
        sim.game.tick(&sim.world, Input { direction: Some(direction), ..Default::default() });
        assert!(!(ready && sim.game.motion.is_none() && sim.game.step_ended_at == ended), "the step {direction:?} from {at:?} was refused");
    }
}

/// The line on the screen now, once.
fn said_now(app: &App, said: &mut Vec<String>) {
    if let Some((_, pages, at)) = &app.world().resource::<Simulation>().game.dialogue {
        if let Some(line) = pages.get(*at) {
            if said.last() != Some(line) {
                said.push(line.clone());
            }
        }
    }
}

/// Runs frames, A on every fourth, until nothing is going on; a YES/NO box is answered `yes`. The lines said are collected.
fn play(app: &mut App, said: &mut Vec<String>, yes: bool) {
    for n in 0..8000u32 {
        frame(app, n % 4 == 0);
        said_now(app, said);
        if app.world().resource::<Field>().waiting_on().contains("YesNo") {
            app.world_mut().resource_mut::<Field>().answer_choice(u16::from(yes), true);
        }
        if n > 4 && idle(app) {
            return;
        }
    }
    panic!("the game never settled: {said:?} waiting on {}", app.world().resource::<Field>().waiting_on());
}

fn here(app: &App) -> (String, Cell) {
    let game = &app.world().resource::<Simulation>().game;
    (game.map.clone(), game.position)
}

fn safari(app: &App) -> (bool, u8, u16) {
    let state = &app.world().resource::<Session>().state;
    (state.events.flag_get(FLAG_SYS_SAFARI_MODE), state.safari_balls, state.safari_steps)
}

/// The SAFARI ZONE game, from the player's own steps: at the counter FireRed's attendant asks for 500 and, on YES, the player is given 30
/// SAFARI BALLs, the count of 600 steps begins and he is taken into the park (data/maps/FuchsiaCity_SafariZone_Entrance, safari_zone.c
/// EnterSafariMode); each step he takes counts one down (SafariZoneTakeStep); when the count is out the warden's PA says so, he is
/// taken back to the gate (SafariZone_EventScript_TimesUp, ..._Exit) and the game is over (ExitSafariMode): no flag, no balls, no steps.
/// (The 590-odd steps between are not walked: the count is set to 1 before the last step, the one shortcut.)
#[test]
fn the_safari_game_runs_from_the_counter_to_the_end_of_the_steps() {
    let (mut app, dir) = rig("safari_zone_entrance", Cell(4, 6), false, &[]);
    // The fanfare the attendant's script waits for runs on the sound player's clock.
    app.add_systems(Update, super::super::sound_device::advance.before(update));
    app.world_mut().resource_mut::<Preferences>().wild_encounters = false;
    app.world_mut().resource_mut::<Session>().state.money = 1000;
    assert_eq!(safari(&app), (false, 0, 0), "not in the Safari Zone game");
    // He walks up to the counter: the trigger row asks, he says YES.
    let mut said = Vec::new();
    walk(&mut app, UP, 80, &mut said);
    play(&mut app, &mut said, true);
    assert!(said.iter().any(|l| l.contains("500")), "the fee is asked: {said:?}");
    assert!(said.iter().any(|l| l.contains("30 SAFARI BALLS")), "{said:?}");
    assert_eq!(app.world().resource::<Session>().state.money, 500, "the fee is taken");
    assert_eq!(safari(&app), (true, 30, 600), "30 balls and 600 steps");
    assert_eq!(here(&app), ("safari_zone_center".to_string(), Cell(26, 30)), "taken into the park");
    // Each step counts one down.
    let start = here(&app).1 .1;
    walk(&mut app, UP, 120, &mut Vec::new());
    let moved = u16::try_from(start - here(&app).1 .1).unwrap();
    assert!(moved >= 3, "he walked up the path: {moved}");
    assert_eq!(safari(&app).2, 600 - moved, "one step, one count");
    // The last steps: the PA, the way back to the gate, the game over.
    app.world_mut().resource_mut::<Session>().state.safari_steps = 3;
    let mut said = Vec::new();
    walk(&mut app, Cell(0, 1), 200, &mut said);
    play(&mut app, &mut said, true);
    assert!(said.iter().any(|l| l.contains("Time's up!")) && said.iter().any(|l| l.contains("Your SAFARI GAME is over!")), "{said:?} at {:?} with {:?}", here(&app), safari(&app));
    assert_eq!(here(&app).0, "safari_zone_entrance", "back at the gate");
    assert_eq!(safari(&app), (false, 0, 0), "the game is over");
    let _ = std::fs::remove_dir_all(dir);
}

/// Oak's aides are checked at the script's level (field.rs); here the CYCLING ROAD, through the player's steps: the gate stops a player with no BICYCLE
/// (FireRed's two lines, Route16_NorthEntrance_1F's NeedBikeTrigger) and lets one with it through; a warp onto the road with the scene set puts
/// him on the bike (special ForcePlayerOntoBike) and the road's flag is set (Route16_OnTransition).
#[test]
fn the_cycling_road_turns_back_a_walker_and_puts_a_rider_on_the_bike() {
    // No BICYCLE: the gate's attendant calls after him.
    let (mut app, dir) = rig("route16_gate_1f", Cell(7, 14), false, &[]);
    let mut said = Vec::new();
    walk(&mut app, Cell(-1, 0), 40, &mut said);
    play(&mut app, &mut said, true);
    assert!(said.iter().any(|l| l.contains("Wait up")), "{said:?}");
    assert!(said.iter().any(|l| l.contains("No pedestrians are allowed on") && l.contains("CYCLING ROAD")), "{said:?}");
    // With the BICYCLE (the gate is entered afresh: its OnTransition lifts the trigger): nothing stops him.
    app.world_mut().resource_mut::<Session>().state.events.flag_set(FLAG_GOT_BICYCLE);
    {
        let mut sim = app.world_mut().resource_mut::<Simulation>();
        sim.game.position = Cell(7, 14);
        sim.game.motion = None;
        sim.game.warps += 1;
    }
    let mut said = Vec::new();
    play(&mut app, &mut said, true);
    assert_eq!(var(&app, 0x4001), 1, "the trigger is off for one with the BICYCLE");
    let mut said = Vec::new();
    walk(&mut app, Cell(-1, 0), 40, &mut said);
    play(&mut app, &mut said, true);
    assert!(said.is_empty(), "nobody calls after him: {said:?}");
    assert!(here(&app).1 .0 <= 6, "he walks on, past the trigger column: {:?}", here(&app));
    let _ = std::fs::remove_dir_all(dir);

    // On the road with the scene set: the OnWarp script puts him on the bike, the flag is set, and the road keeps him on it.
    let (mut app, dir) = rig("route16", Cell(27, 7), false, &[]);
    app.world_mut().resource_mut::<Session>().state.events.var_set(VAR_MAP_SCENE_ROUTE16, 1).unwrap();
    assert!(app.world().resource::<Simulation>().game.mount.is_none(), "on foot to begin with");
    app.world_mut().resource_mut::<Simulation>().game.warps += 1;
    let mut said = Vec::new();
    play(&mut app, &mut said, true);
    assert!(app.world().resource::<Simulation>().game.mount.is_some(), "put on the bike");
    assert!(flag(&app, FLAG_SYS_ON_CYCLING_ROAD), "the road's flag is set");
    let _ = std::fs::remove_dir_all(dir);
}

/// The ticks of one drawn frame as the game runs them (`run_ticks`), the step's events on the tick a step ends.
fn ticks_of_a_frame(app: &mut App, ticks: u8) {
    use bevy::ecs::system::RunSystemOnce;
    app.world_mut()
        .run_system_once(
            move |mut field: ResMut<Field>,
                  mut sim: ResMut<Simulation>,
                  mut session: ResMut<Session>,
                  prefs: Res<Preferences>,
                  replay: Res<Replay>,
                  mut battle: ResMut<super::super::battle_screen::Screen>,
                  roamers: Res<super::super::roaming::Roamers>,
                  mut sound: ResMut<super::super::sound_device::SoundPlayer>| {
                sim.accumulator = (f64::from(ticks) + 0.5) / crate::TICK_HZ;
                let mut started = false;
                crate::run_ticks(&mut sim, |s| {
                    started = tick_step_events(&mut field, s, &mut session, &prefs, &replay, &mut battle, &roamers, &mut sound, started);
                    started
                }, |_| {});
            },
        )
        .expect("the frame's ticks run");
}

/// Holds `direction` over drawn frames of `ticks` game ticks each (the first frame holds one, so a step's end falls inside a frame and not on its
/// last tick), the field's frame between, until a script or a sighting takes him.
fn walk_in_frames(app: &mut App, direction: Cell, ticks: u8, said: &mut Vec<String>) {
    {
        let mut sim = app.world_mut().resource_mut::<Simulation>();
        sim.game.facing = direction;
        sim.controls = Input { direction: Some(direction), ..Default::default() };
    }
    for n in 0..40 {
        ticks_of_a_frame(app, if n == 0 { 1 } else { ticks });
        frame(app, false);
        said_now(app, said);
        let game = &app.world().resource::<Simulation>().game;
        if game.pending_script.is_some() || game.script_locked {
            return;
        }
    }
}

/// C19: a frame that holds several ticks (a slow frame, a raised game speed) walks through no trigger: the step that ends on the gate's row is looked at
/// before the held key begins the next, at both gates, and the attendant still calls after one on foot ("Excuse me!": Route 18's says no "Wait up").
#[test]
fn a_frame_of_several_ticks_walks_through_no_trigger_at_either_gate() {
    for (gate, from) in [("route16_gate_1f", Cell(8, 12)), ("route18_gate_1f", Cell(8, 6))] {
        for ticks in [2u8, 4] {
            let (mut app, dir) = rig(gate, from, false, &[]);
            let mut said = Vec::new();
            walk_in_frames(&mut app, Cell(-1, 0), ticks, &mut said);
            play(&mut app, &mut said, true);
            assert!(said.iter().any(|l| l.contains("Excuse me")), "{gate} at {ticks} ticks a frame: walked through: {said:?} at {:?}", here(&app));
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

/// C19, the same rule for a trainer's sight: BEN on Route 3 looks down two cells, and one who crosses them on frames of several ticks is seen there.
#[test]
fn a_frame_of_several_ticks_walks_through_no_trigger_of_a_trainers_sight() {
    for ticks in [2u8, 4] {
        let (mut app, dir) = rig("route3", Cell(19, 5), false, &["Route3_EventScript_Ben"]);
        app.world_mut().resource_mut::<Preferences>().wild_encounters = false;
        let mut said = Vec::new();
        walk_in_frames(&mut app, Cell(-1, 0), ticks, &mut said);
        assert_eq!(here(&app).1, Cell(17, 5), "{ticks} ticks a frame: walked through BEN's sight");
        assert!(app.world().resource::<Simulation>().game.script_locked, "{ticks} ticks a frame: he is not held");
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// C19, the order on one cell (field_control_avatar.c ProcessPlayerFieldInput): a trigger or a sight comes before the step's wild part, so the step
/// that fires one counts no Repel step and rolls no wild Pokemon.
#[test]
fn a_trigger_comes_before_the_steps_wild_part_and_walks_through_no_trigger_order() {
    let (mut app, dir) = rig("route16_gate_1f", Cell(8, 12), false, &[]);
    app.world_mut().resource_mut::<Session>().state.events.var_set(0x4020, 5).unwrap();
    let mut said = Vec::new();
    walk_in_frames(&mut app, Cell(-1, 0), 1, &mut said);
    assert_eq!(var(&app, 0x4020), 4, "the plain step counted, the trigger's did not: at {:?}", here(&app));
    let _ = std::fs::remove_dir_all(dir);
}

/// The slope (bike.c BikeInputHandler_Normal, BikeTransition_Downhill and _Uphill): on a pull-down tile of Route 17 a rider with no key
/// held is taken south, four ticks a tile; DOWN does the same; any other direction, or B held with a direction, is a walk of sixteen ticks
/// a tile the way he asked; one on foot, or a rider on an ordinary tile, is not pulled at all. (A step is its ticks, counting the tick of the
/// key: event_object_movement.c's Step0 moves the sprite its first frame in the frame it starts.)
#[test]
fn the_slope_pulls_a_rider_south_and_a_walker_is_not_pulled() {
    let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
    let on = |cell: Cell, rider: bool| {
        let mut g = Game::new(&world, "route17");
        g.position = cell;
        g.elevation = world.map("route17").elevation(cell).max(1);
        if rider {
            g.mount = Some(Mount::bicycle());
        }
        g
    };
    // The ticks one step takes, and where it ends, from the key the player holds.
    let step = |mut g: Game, input: Input| {
        let from = g.position;
        let mut ticks = 0;
        while g.position == from && ticks < 100 {
            g.tick(&world, input);
            ticks += 1;
        }
        (g.position, ticks)
    };
    let slope = Cell(5, 4);
    assert!(firered_native_prototype::is_pull_down(world.map("route17").behavior(slope)), "Route 17's cell {slope:?} is the slope");
    // No key: down the slope, fast. DOWN: the same.
    assert_eq!(step(on(slope, true), Input::default()), (Cell(5, 5), 4), "no key: south in four ticks");
    assert_eq!(step(on(slope, true), Input { direction: Some(Cell(0, 1)), ..Default::default() }), (Cell(5, 5), 4), "DOWN is the same");
    // UP: the way back is a walk (sixteen ticks a tile), also with B held; B held with DOWN walks down at that pace too.
    assert_eq!(step(on(Cell(5, 5), true), Input { direction: Some(UP), ..Default::default() }), (slope, 16), "UP walks");
    assert_eq!(step(on(Cell(5, 5), true), Input { direction: Some(UP), run: true, ..Default::default() }), (slope, 16), "B and UP walk too");
    assert_eq!(step(on(slope, true), Input { direction: Some(Cell(0, 1)), run: true, ..Default::default() }).1, 16, "B and DOWN: no pull, a walk");
    // On foot nothing pulls him; off the slope a rider rides as he does.
    let mut walker = on(slope, false);
    for _ in 0..40 {
        walker.tick(&world, Input::default());
    }
    assert_eq!(walker.position, slope, "a walker stays where he stands");
    // A rider on a Pokemon (Let's Go's ride) is not on a bike: the slope does not take him.
    let mut mounted = on(slope, false);
    mounted.mount = Some(Mount::new(25, 1.0, 0, 7));
    for _ in 0..40 {
        mounted.tick(&world, Input::default());
    }
    assert_eq!(mounted.position, slope, "a Pokemon's rider is not pulled down the slope");
    let ordinary = Cell(15, 4);
    assert!(!firered_native_prototype::is_pull_down(world.map("route17").behavior(ordinary)));
    let mut rider = on(ordinary, true);
    for _ in 0..40 {
        rider.tick(&world, Input::default());
    }
    assert_eq!(rider.position, ordinary, "off the slope nothing pulls him");
}

/// FireRed's Safari battle has none of the player's Pokemon in it (DoSafariBattle), so a team that has all fainted still meets the park's
/// Pokemon: the player walks on the grass of the Safari Zone's centre, with every team Pokemon at 0 HP, and the SAFARI battle begins (its
/// menu, no Pokemon of his in it), the team left as it was.
#[test]
fn a_fainted_team_still_meets_the_safari_zones_pokemon() {
    let (mut app, dir) = rig("safari_zone_center", Cell(26, 30), false, &[]);
    let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
    // Two grass cells side by side to walk between.
    let map = world.map("safari_zone_center");
    let grass = |c: Cell| map.encounter_type(c) == 1 && map.walkable(c);
    let (a, b) = (0..map.height() as i32)
        .flat_map(|y| (0..map.width() as i32 - 1).map(move |x| (Cell(x, y), Cell(x + 1, y))))
        .find(|(a, b)| grass(*a) && grass(*b))
        .expect("the centre has grass");
    {
        let mut session = app.world_mut().resource_mut::<Session>();
        session.state.events.flag_set(FLAG_SYS_SAFARI_MODE);
        session.state.safari_balls = 30;
        session.state.safari_steps = 600;
        for p in session.state.party.iter_mut() {
            p.hp = 0;
        }
    }
    app.world_mut().resource_mut::<Preferences>().wild_encounters = true;
    {
        let mut sim = app.world_mut().resource_mut::<Simulation>();
        sim.game.position = a;
        sim.game.motion = None;
        sim.game.elevation = map.elevation(a).max(1);
    }
    let mut said = Vec::new();
    for n in 0..400 {
        step_once(&mut app, if n % 2 == 0 { Cell(1, 0) } else { Cell(-1, 0) }, &mut said);
        if battle_on(&app) {
            break;
        }
    }
    let _ = b;
    assert!(battle_on(&app), "a battle begins though the whole team has fainted: {said:?}");
    let screen = app.world().resource::<super::super::battle_screen::Screen>();
    assert!(screen.battle.safari.is_some(), "it is the Safari battle");
    assert!(screen.battle.mons[0].hp > 0, "the stand-in is not a fainted one, so the battle does not end on it");
    assert!(app.world().resource::<Session>().state.party.iter().all(|p| p.hp == 0), "his team is left as it was");
    let _ = std::fs::remove_dir_all(dir);
}
