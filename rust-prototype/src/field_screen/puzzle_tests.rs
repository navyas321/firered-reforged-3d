//! 0.18.2 puzzle-solving-tests, the puzzles FireRed makes with scripts: each is solved through the game's own script runner, in the field's own
//! path, and the cells the scripts set, the flags and the variables are compared with what the decomp's scripts say (puzzle_cells.rs holds the
//! decomp's numbers, read from data/scripts and data/maps/<Map>/scripts.inc and include/constants). The puzzles of the map data alone (the spinner
//! floors, the pads, the holes) are in src/puzzle_tests.rs.
use super::puzzle_cells::*;
use super::tower_tests::{battle_on, end_battle, flag, idle, rig, settle, start, var};
use super::*;
use firered_native_prototype::Cell;

fn world() -> &'static firered_native_prototype::World {
    static WORLD: std::sync::OnceLock<firered_native_prototype::World> = std::sync::OnceLock::new();
    WORLD.get_or_init(|| firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap())
}

/// The id of the map the decomp calls `source` (data/maps/<source>).
fn id_of(source: &str) -> String {
    world().maps.iter().find(|m| m.source == source).unwrap_or_else(|| panic!("no map from {source}")).id.clone()
}

/// The game on the map the decomp calls `source`, entry over, the player on the map's first walkable spawn.
fn rig_on(source: &str) -> (App, String) {
    let id = id_of(source);
    let (mut app, dir) = rig(&id, world().map(&id).spawn, false, &[]);
    // A place of its own for the test's files, kept until the process ends.
    std::mem::forget(dir);
    (app, id)
}

/// The cells of `want` that are not as the decomp's script sets them: the metatile, and a blocked cell where it says impassable.
fn cells_off(app: &App, map: &str, want: &[Cell4]) -> Vec<String> {
    let sim = app.world().resource::<Simulation>();
    let m = sim.world.map(map);
    let mut bad = Vec::new();
    for &(x, y, metatile, impassable) in want {
        let c = Cell(x, y);
        if m.cell(c) & 0x3ff != metatile {
            bad.push(format!("({x},{y}) is metatile {:#x}, not {metatile:#x}", m.cell(c) & 0x3ff));
        } else if impassable && m.terrain_walkable(c) {
            bad.push(format!("({x},{y}) {metatile:#x} should block"));
        } else if !impassable && !m.terrain_walkable(c) {
            bad.push(format!("({x},{y}) {metatile:#x} should be open"));
        }
    }
    bad
}

/// The map is entered again (FireRed's LoadMapFromWarp, also onto the same map): the field loads it afresh.
fn enter_again(app: &mut App) {
    app.world_mut().resource_mut::<Simulation>().game.warps += 1;
    let mut said = Vec::new();
    settle(app, &mut said);
}

fn set_flag(app: &mut App, id: u16) {
    app.world_mut().resource_mut::<Session>().state.events.flag_set(id);
}

/// The keys of the choice list (choice_screen::controls) run before the field's update, as the game orders them.
fn with_choices(app: &mut App) {
    app.init_resource::<super::super::menu_repeat::MenuRepeat>()
        .init_resource::<super::super::choice_screen::ChoiceDraw>()
        .init_resource::<ButtonInput<MouseButton>>()
        .add_message::<bevy::window::CursorMoved>()
        .add_systems(Update, super::super::choice_screen::controls.before(update));
    let window = app.world_mut().query_filtered::<Entity, With<bevy::window::PrimaryWindow>>().single(app.world()).unwrap();
    app.world_mut().entity_mut(window).insert(bevy::window::CursorOptions::default());
}

fn key(app: &mut App, k: Option<KeyCode>) {
    app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_micros(16_667));
    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    keys.reset_all();
    if let Some(k) = k {
        keys.press(k);
    }
    drop(keys);
    // The sound player's own clock: a fanfare is waited for by the frames it has played (there is no device here to run it).
    app.world_mut().resource_mut::<super::super::sound_device::SoundPlayer>().sounds.advance(1. / 60.);
    app.update();
}

/// Runs the script as a sign's reading starts it, answering each YES/NO box with `yes` and pressing A for the messages, until the field is idle
/// or a battle has begun; the lines said are returned.
fn run(app: &mut App, label: &str, yes: bool) -> Vec<String> {
    start(app, label);
    let mut said: Vec<String> = Vec::new();
    let mut quiet = 0u32;
    for n in 0..6000u32 {
        let want = {
            let field = app.world().resource::<Field>();
            if field.wants_choice() {
                let list = field.choice().unwrap();
                let row = list.rows.iter().position(|r| r.left.eq_ignore_ascii_case(if yes { "yes" } else { "no" })).unwrap_or_else(|| panic!("no YES/NO in {:?}", list.rows.iter().map(|r| r.left.clone()).collect::<Vec<_>>()));
                Some(if list.cursor() < row { KeyCode::ArrowDown } else if list.cursor() > row { KeyCode::ArrowUp } else { KeyCode::Space })
            } else {
                None
            }
        };
        if want.is_some() && n % 4 != 0 {
            key(app, None);
        } else {
            key(app, want.or(if n % 4 == 0 { Some(KeyCode::Space) } else { None }));
        }
        if let Some((_, pages, at)) = &app.world().resource::<Simulation>().game.dialogue {
            if let Some(line) = pages.get(*at) {
                if said.last() != Some(line) {
                    said.push(line.clone());
                }
            }
        }
        quiet = if n > 4 && idle(app) { quiet + 1 } else { 0 };
        // Quiet for a good while: a movement or a sound between two lines of a script is not its end.
        if battle_on(app) || quiet > 90 {
            return said;
        }
    }
    panic!("{label} never settled: {said:?} waiting on {}", app.world().resource::<Field>().waiting_on());
}

/// Silph Co.'s CARD KEY doors (data/scripts/silphco_doors.inc): shut when the floor is loaded, until the door's script is read with the CARD KEY
/// taken (FLAG_HIDE_SILPH_CO_5F_CARD_KEY, the item ball's hide flag): then its flag is set, its cells are the open floor, and they stay open when the floor is entered again.
#[test]
fn every_silph_door_stays_shut_without_the_card_key_and_opens_with_it() {
    for d in SILPH_DOORS {
        let (mut app, id) = rig_on(d.map);
        assert_eq!(cells_off(&app, &id, d.closed), Vec::<String>::new(), "{}: shut on entering", d.script);
        assert!(!flag(&app, d.flag));
        run(&mut app, d.script, true);
        assert!(!flag(&app, d.flag), "{}: no CARD KEY, no flag", d.script);
        assert_eq!(cells_off(&app, &id, d.closed), Vec::<String>::new(), "{}: still shut without the key", d.script);
        set_flag(&mut app, FLAG_HIDE_SILPH_CO_5F_CARD_KEY);
        run(&mut app, d.script, true);
        assert!(flag(&app, d.flag), "{}: the key opens the door", d.script);
        assert_eq!(cells_off(&app, &id, d.open), Vec::<String>::new(), "{}: open", d.script);
        enter_again(&mut app);
        assert_eq!(cells_off(&app, &id, d.open), Vec::<String>::new(), "{}: open again on entering", d.script);
    }
    assert_eq!(SILPH_DOORS.len(), 20, "Silph Co.'s doors: 2F 2, 3F 2, 4F 2, 5F 3, 6F 1, 7F 3, 8F 1, 9F 4, 10F 1, 11F 1");
}

/// The Pokemon Mansion's secret switch (data/scripts/pokemon_mansion.inc): a statue on any floor, pressed (YES), flips FLAG_POKEMON_MANSION_SWITCH_STATE and
/// swaps the doors of every floor; pressed again it swaps them back; NO leaves them. The floors load with the doors the flag says.
#[test]
fn the_mansions_statues_swap_the_doors_of_every_floor() {
    for floor in MANSION {
        let (mut app, id) = rig_on(floor.map);
        with_choices(&mut app);
        assert_eq!(cells_off(&app, &id, floor.reset), Vec::<String>::new(), "{}: the doors as the layout has them", floor.map);
        for statue in floor.statues {
            run(&mut app, statue, false);
            assert!(!flag(&app, FLAG_POKEMON_MANSION_SWITCH_STATE), "{statue}: NO leaves the switch");
            assert_eq!(cells_off(&app, &id, floor.reset), Vec::<String>::new(), "{statue}: NO leaves the doors");
            run(&mut app, statue, true);
            assert!(flag(&app, FLAG_POKEMON_MANSION_SWITCH_STATE), "{statue}: the switch is pressed");
            assert_eq!(cells_off(&app, &id, floor.pressed), Vec::<String>::new(), "{statue}: the doors swap");
            // The floors load with the switch's state: this one again, and every other.
            enter_again(&mut app);
            assert_eq!(cells_off(&app, &id, floor.pressed), Vec::<String>::new(), "{statue}: pressed on entering");
            run(&mut app, statue, true);
            assert!(!flag(&app, FLAG_POKEMON_MANSION_SWITCH_STATE), "{statue}: pressed again, it is back");
            assert_eq!(cells_off(&app, &id, floor.reset), Vec::<String>::new(), "{statue}: the doors swap back");
        }
    }
    // Every other floor loads with the doors swapped while the switch is down.
    for floor in MANSION {
        let (mut app, id) = rig_on(floor.map);
        set_flag(&mut app, FLAG_POKEMON_MANSION_SWITCH_STATE);
        enter_again(&mut app);
        assert_eq!(cells_off(&app, &id, floor.pressed), Vec::<String>::new(), "{}: loaded with the switch down", floor.map);
    }
}

/// The Cinnabar Gym's quiz machines (data/maps/CinnabarIsland_Gym/scripts.inc): the right answer opens the quiz's door and sets its flag; the wrong
/// answer opens nothing and the quiz's trainer battles the player, whose defeat opens it; the doors are open on entering once the flag is set.
#[test]
fn every_quiz_door_of_the_cinnabar_gym_opens_by_the_right_answer_or_the_trainer() {
    for q in QUIZZES {
        for label in [q.left, q.right] {
            // The right answer.
            let (mut app, id) = rig_on("CinnabarIsland_Gym");
            with_choices(&mut app);
            run(&mut app, label, q.yes_is_right);
            assert!(flag(&app, q.flag), "{label}: the right answer sets the flag");
            assert_eq!(cells_off(&app, &id, q.open), Vec::<String>::new(), "{label}: the door opens");
            enter_again(&mut app);
            assert_eq!(cells_off(&app, &id, q.open), Vec::<String>::new(), "{label}: open on entering");
            // The wrong one.
            let (mut app, id) = rig_on("CinnabarIsland_Gym");
            with_choices(&mut app);
            // The rig marks every person's trainer beaten; this one is waiting for the wrong answer.
            {
                let mut session = app.world_mut().resource_mut::<Session>();
                let trainer: u16 = session.data.trainers.iter().find(|(_, t)| t.key == q.trainer).map(|(n, _)| n.parse().unwrap()).expect(q.trainer);
                session.state.events.flag_clear(0x500 + trainer);
            }
            let before = cells_off(&app, &id, q.open);
            assert!(!before.is_empty(), "{label}: the door is shut at first");
            run(&mut app, label, !q.yes_is_right);
            assert!(!flag(&app, q.flag), "{label}: the wrong answer opens nothing");
            assert_eq!(cells_off(&app, &id, q.open), before, "{label}: the door stays shut");
            assert!(battle_on(&app), "{label}: the quiz's trainer ({}) battles him", q.trainer);
            // Beaten, the trainer's quiz is complete.
            end_battle(&mut app, 0);
            let mut said = Vec::new();
            settle(&mut app, &mut said);
            assert!(flag(&app, q.flag), "{label}: the trainer beaten opens the door");
            assert_eq!(cells_off(&app, &id, q.open), Vec::<String>::new(), "{label}: open");
        }
    }
}

/// Victory Road's floor switches (data/maps/VictoryRoad_*/scripts.inc): the rock barrier is up on entering; the switch's script (a boulder on the
/// switch runs it) opens it, sets the floor's variable to 100, and the barrier stays open on entering again.
#[test]
fn every_floor_switch_of_victory_road_opens_its_barrier_and_keeps_it_open() {
    floor_switches(false);
}

#[test]
fn a_floor_switch_opens_its_barrier_on_a_made_zone_and_keeps_it_open_on_entering_again() {
    floor_switches(true);
}

/// The made world takes the old one's place, also as what the field loads a map afresh from (in the game it is the world from the start).
fn made_world(app: &mut App, made: firered_native_prototype::World) {
    app.world_mut().resource_mut::<Simulation>().world = made;
    app.world_mut().resource_mut::<Field>().fixture = None;
}

/// A gate of a made-up zone that a script opens (`setmetatile`) is walkable, and shut again when the map is entered again, as FireRed
/// loads its layout afresh (that it is drawn while shut and gone while open: zone_scene's gate tests).
#[test]
fn a_gate_a_script_opens_on_a_made_up_zone_is_shut_again_on_entering() {
    let (car, gate) = ("silph_co_elevator".to_string(), Cell(5, 1));
    let (mut app, dir) = rig("pallet", world().map("pallet").spawn, false, &[]);
    std::mem::forget(dir);
    let yard = firered_native_prototype::made_grids::yard(world());
    made_world(&mut app, yard);
    let mut sim = app.world_mut().resource_mut::<Simulation>();
    (sim.game.map, sim.game.position) = (car.clone(), Cell(4, 2));
    enter_again(&mut app);
    let open = |app: &App| app.world().resource::<Simulation>().world.map(&car).terrain_walkable(gate);
    assert!(!open(&app), "shut as the zone is made");
    app.world_mut().resource_mut::<Simulation>().world.maps.iter_mut().find(|m| m.id == car).unwrap().set_metatile(gate, 1, false);
    assert!(open(&app), "opened: it is walked");
    enter_again(&mut app);
    assert!(!open(&app), "shut again on entering");
}

/// A gate that opens by beaten trainers (the Rocket Hideout's barrier, GRUNT_12: trainer 362) on a made zone: the map's own OnLoad shuts it
/// on the zone's cells while he stands, and leaves it walked once he is beaten.
#[test]
fn a_barrier_on_a_made_zone_is_shut_until_its_trainer_is_beaten() {
    let (mut app, id) = rig_on("RocketHideout_B1F");
    made_world(&mut app, firered_native_prototype::made_grids::laid(world(), &[&id], Cell(1, 1)));
    enter_again(&mut app);
    let walked = |app: &App| {
        let m = app.world().resource::<Simulation>().world.map(&id);
        [(20, 19), (21, 19), (20, 20), (21, 20)].map(|(x, y)| m.terrain_walkable(Cell(x + 1, y + 1)))
    };
    assert_eq!(walked(&app), [false; 4], "shut while the grunt stands");
    set_flag(&mut app, 0x500 + 362);
    enter_again(&mut app);
    assert_eq!(walked(&app), [true; 4], "open once he is beaten");
}

/// Seafoam's B3F on a made zone: the current runs while its boulders are away and is stopped, by FireRed's own script and flags, once
/// both lie in it.
#[test]
fn seafoam_s_current_on_a_made_zone_stops_when_its_boulders_are_in() {
    let (mut app, id) = rig_on("SeafoamIslands_B3F");
    let fire_red = world().map(&id).clone();
    let by = Cell(1, 1);
    let currents = |behaviors: &[u16]| {
        use firered_native_prototype::world_layer::Current;
        let width = fire_red.width() as i32;
        behaviors.iter().enumerate().filter_map(|(i, b)| {
            let way = match b {
                0x50 => Current::East,
                0x51 => Current::West,
                0x52 => Current::North,
                0x53 => Current::South,
                0x13 => Current::Waterfall,
                _ => return None,
            };
            Some((i as i32 % width + by.0, i as i32 / width + by.1, way))
        }).collect::<Vec<_>>()
    };
    let stopped = fire_red.alt_layouts.iter().find(|a| a.name == "current_stopped").expect("the stopped layout");
    let (running, left) = (currents(&fire_red.behaviors), currents(&stopped.behaviors));
    assert!(left.len() < running.len());
    let laid = firered_native_prototype::made_grids::laid_with(world(), &[&id], by, &|l| (l.currents, l.currents_stopped) = (running.clone(), left.clone()));
    made_world(&mut app, laid);
    let pushing = |app: &App| {
        let m = app.world().resource::<Simulation>().world.map(&id);
        (0..m.height() as i32).flat_map(|y| (0..m.width() as i32).map(move |x| Cell(x, y))).filter(|c| firered_native_prototype::surf::current_direction(m.behavior(*c)).is_some()).count()
    };
    // (The boulders' flags hide them: set, neither has come down.)
    for flag in [0x046, 0x047] {
        set_flag(&mut app, flag);
    }
    // (FLAG_STOPPED_SEAFOAM_B3F_CURRENT: the rig's first entry had no flag, so both boulders lay in the current and it was stopped)
    app.world_mut().resource_mut::<Session>().state.events.flag_clear(0x2D2);
    enter_again(&mut app);
    assert_eq!(pushing(&app), running.len(), "no boulder in: the current runs");
    for flag in [0x046, 0x047] {
        app.world_mut().resource_mut::<Session>().state.events.flag_clear(flag);
    }
    enter_again(&mut app);
    assert_eq!(pushing(&app), left.len(), "both in: stopped");
}

/// Lance's room, Mt. Ember and the Trainer Tower's lobby on made zones: the gates their variables open (FireRed's own scripts).
#[test]
fn the_variable_s_gates_of_lance_ember_and_the_tower_work_on_made_zones() {
    let by = Cell(1, 1);
    let walked = |app: &App, id: &str, x: i32, y: i32| app.world().resource::<Simulation>().world.map(id).terrain_walkable(Cell(x + by.0, y + by.1));
    let enter_with = |source: &str, var: u16, value: u16| {
        let (mut app, id) = rig_on(source);
        // (the made grid walks Mt. Ember's door, as Let's Go's zone does: the layer's gate on it is what is shut there)
        let door = |l: &mut firered_native_prototype::world_layer::Layer| if source == "MtEmber_Exterior" {
            l.gates.push(firered_native_prototype::world_layer::Gate { cells: vec![Cell(42 + by.0, 39 + by.1)], model: None, at: [0.; 3], turn: 0., opens: vec![] });
        };
        made_world(&mut app, firered_native_prototype::made_grids::laid_with(world(), &[&id], by, &door));
        app.world_mut().resource_mut::<Session>().state.events.var_set(var, value).unwrap();
        enter_again(&mut app);
        (app, id)
    };
    for (value, open) in [(0, true), (4, false)] {
        let (app, id) = enter_with("PokemonLeague_LancesRoom", 0x4068, value);
        assert_eq!(walked(&app, &id, 6, 14), open, "Lance's way in at {value}");
    }
    for (value, open) in [(0, false), (4, true)] {
        let (app, id) = enter_with("MtEmber_Exterior", 0x4076, value);
        assert_eq!(walked(&app, &id, 42, 39), open, "Mt. Ember's cave at {value}");
    }
    // The lobby's is a temporary variable: OnTransition puts the player's x in it (FireRed's cell, whatever the zone's), so only one who steps out
    // of the elevator (FireRed's (17, 8)) finds the barrier open: he walks two down through it and it shuts.
    // (This ran the OnLoad script by hand with the variable set; the map's own OnFrame table takes that value first and clears it, so the script
    // then found 0. The real way in runs both, in FireRed's order.)
    let (mut app, id) = enter_with("TrainerTower_Lobby", 0x400D, 0);
    assert!(!walked(&app, &id, 17, 10), "shut for one who did not come by the elevator");
    let mut sim = app.world_mut().resource_mut::<Simulation>();
    sim.game.position = Cell(17 + by.0, 8 + by.1);
    sim.game.warps += 1;
    let mut opened = false;
    for _ in 0..900 {
        key(&mut app, None);
        opened |= walked(&app, &id, 17, 10);
    }
    let at = app.world().resource::<Simulation>().game.position;
    assert_eq!((opened, walked(&app, &id, 17, 10), at), (true, false, Cell(17 + by.0, 10 + by.1)), "opened for him, walked down, shut again");
}

/// FORM.md's `gates`, each kind of them, on a zone that walks the gate's cells as Let's Go's ground does: shut and opened by FireRed's own
/// layout, script and flag or variable.
#[test]
fn each_kind_of_gate_is_shut_and_opened_by_firered_s_own_condition_on_a_made_zone() {
    let by = Cell(1, 1);
    // (place, FireRed cell, what FireRed's script reads, its value in the second state, walked before, walked after)
    let rows: [(&str, (i32, i32), u16, u16, bool, bool); 7] = [
        ("VermilionCity_Gym", (5, 6), 0x264, 1, false, true),          // the electric beams, both switches found
        ("CinnabarIsland_Gym", (17, 9), 0x267, 1, false, true),        // a quiz's barrier
        ("PokemonLeague_LoreleisRoom", (6, 2), 0x4B8, 1, false, true), // a League door
        // The counter the errand takes away: the cell is shut in FireRed's own layout too (its script only draws it), so never walked.
        ("ViridianCity_Mart", (1, 4), 0x829, 1, false, false),
        ("SilphCo_3F", (20, 12), 0x27D, 1, false, true),               // a card key's door (open in the layout, shut by the script)
        ("PokemonMansion_1F", (31, 18), 0x26C, 1, true, false),        // a switch's gate, shut by the switch
        ("VictoryRoad_1F", (12, 14), 0x4064, 100, false, true),        // a rock barrier a boulder's switch lifts
    ];
    let mut wrong = Vec::new();
    for (source, (x, y), id_, value, before, after) in rows {
        let (mut app, id) = rig_on(source);
        let cell = Cell(x + by.0, y + by.1);
        let gate = move |l: &mut firered_native_prototype::world_layer::Layer| {
            l.open.push(cell);
            l.gates.push(firered_native_prototype::world_layer::Gate { cells: vec![cell], model: None, at: [0.; 3], turn: 0., opens: vec![] });
        };
        made_world(&mut app, firered_native_prototype::made_grids::laid_with(world(), &[&id], by, &gate));
        let walked = |app: &App| app.world().resource::<Simulation>().world.map(&id).terrain_walkable(cell);
        enter_again(&mut app);
        let first = walked(&app);
        if id_ >= 0x4000 {
            app.world_mut().resource_mut::<Session>().state.events.var_set(id_, value).unwrap();
        } else {
            set_flag(&mut app, id_);
        }
        // (the room's own layout afresh, as FireRed loads it)
        made_world(&mut app, firered_native_prototype::made_grids::laid_with(world(), &[&id], by, &gate));
        enter_again(&mut app);
        let then = walked(&app);
        if (first, then) != (before, after) {
            wrong.push(format!("{source}: walked {first} then {then}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// D-1670: a holder's gate opens in the field the moment his flag is set, with no script and no new entry.
#[test]
fn a_holder_s_gate_opens_in_the_field_when_his_flag_is_set() {
    let (mut app, id) = rig_on("RocketHideout_B1F");
    let cell = Cell(21, 20);
    let gate = move |l: &mut firered_native_prototype::world_layer::Layer| {
        l.named.retain(|n| (n[2], n[3]) != (cell.0, cell.1));
        l.open.push(cell);
        let opens = vec![firered_native_prototype::world_layer::Opens::Flag { flag: 0x2FE, set: true }];
        l.gates.push(firered_native_prototype::world_layer::Gate { cells: vec![cell], model: None, at: [0.; 3], turn: 0., opens });
    };
    made_world(&mut app, firered_native_prototype::made_grids::laid_with(world(), &[&id], Cell(1, 1), &gate));
    enter_again(&mut app);
    let walked = |app: &App| app.world().resource::<Simulation>().world.map(&id).terrain_walkable(cell);
    assert!(!walked(&app), "shut while he stands");
    set_flag(&mut app, 0x2FE);
    let mut said = Vec::new();
    settle(&mut app, &mut said);
    assert!(walked(&app), "open once his flag is set");
}

/// A gate's cell no script names (the path check's wider cells, layers/close.py) shuts and opens with the gate.
#[test]
fn a_gate_s_unnamed_cell_shuts_and_opens_with_the_gate() {
    let (mut app, id) = rig_on("RocketHideout_B1F");
    let by = Cell(1, 1);
    let (named, plain) = (Cell(20 + by.0, 19 + by.1), Cell(21 + by.0, 19 + by.1));
    let gate = move |l: &mut firered_native_prototype::world_layer::Layer| {
        l.named.retain(|n| (n[2], n[3]) != (plain.0, plain.1));
        l.open.extend([named, plain]);
        l.gates.push(firered_native_prototype::world_layer::Gate { cells: vec![named, plain], model: None, at: [0.; 3], turn: 0., opens: vec![] });
    };
    made_world(&mut app, firered_native_prototype::made_grids::laid_with(world(), &[&id], by, &gate));
    enter_again(&mut app);
    let walked = |app: &App| [named, plain].map(|c| app.world().resource::<Simulation>().world.map(&id).terrain_walkable(c));
    assert_eq!(walked(&app), [false; 2], "shut while the grunt stands");
    set_flag(&mut app, 0x500 + 362);
    enter_again(&mut app);
    assert_eq!(walked(&app), [true; 2], "open once he is beaten");
}

/// A script's cell the layer does not name stays as the zone has it.
#[test]
fn a_script_s_cell_with_no_name_is_not_set() {
    let (mut app, id) = rig_on("RocketHideout_B1F");
    let by = Cell(1, 1);
    made_world(&mut app, firered_native_prototype::made_grids::laid_with(world(), &[&id], by, &|l| l.named.retain(|n| (n[0], n[1]) != (20, 19))));
    enter_again(&mut app);
    let m = app.world().resource::<Simulation>().world.map(&id);
    assert_eq!([(20, 19), (21, 19)].map(|(x, y)| m.terrain_walkable(Cell(x + by.0, y + by.1))), [true, false]);
}

fn floor_switches(made: bool) {
    for s in FLOOR_SWITCHES {
        let (mut app, id) = rig_on(s.map);
        if made {
            let laid = firered_native_prototype::made_grids::laid(world(), &[&id], Cell(0, 0));
            made_world(&mut app, laid);
            enter_again(&mut app);
        }
        assert_eq!(cells_off(&app, &id, s.closed), Vec::<String>::new(), "{}: the barrier is up on entering", s.script);
        assert_ne!(var(&app, s.var), 100);
        run(&mut app, s.script, true);
        assert_eq!(var(&app, s.var), 100, "{}: pressed", s.script);
        assert_eq!(cells_off(&app, &id, s.open), Vec::<String>::new(), "{}: the barrier opens", s.script);
        enter_again(&mut app);
        if made {
            // The open way is the layout as it loads (no script writes it), and a made zone's cells have no metatiles: whether they block tells.
            let m = app.world().resource::<Simulation>().world.map(&id);
            for &(x, y, _, impassable) in s.open {
                assert_eq!(m.terrain_walkable(Cell(x, y)), !impassable, "{}: open on entering, at ({x}, {y})", s.script);
            }
        } else {
            assert_eq!(cells_off(&app, &id, s.open), Vec::<String>::new(), "{}: open on entering", s.script);
        }
    }
}

/// The second can for each first (SetVermilionTrashCans, src/field_specials.c 552-: the first is Random() % 15 + 1, the second one of its neighbours in the 5-wide
/// grid of 15 cans), read from the decomp's switch.
const CAN_PAIRS: [(u16, &[u16]); 15] = [
    (1, &[2, 6]),
    (2, &[1, 3, 7]),
    (3, &[2, 4, 8]),
    (4, &[3, 5, 9]),
    (5, &[4, 10]),
    (6, &[1, 7, 11]),
    (7, &[2, 6, 8, 12]),
    (8, &[3, 7, 9, 13]),
    (9, &[4, 8, 10, 14]),
    (10, &[5, 9, 15]),
    (11, &[6, 12]),
    (12, &[7, 11, 13]),
    (13, &[8, 12, 14]),
    (14, &[9, 13, 15]),
    (15, &[10, 14]),
];

fn can(n: u16) -> String {
    format!("VermilionCity_Gym_EventScript_TrashCan{n}")
}

/// LT. SURGE's cans (data/maps/VermilionCity_Gym/scripts.inc): every first can the decomp's rule can pick, with every second it can pick beside it, opens
/// the way when both are pressed in order: the first lock half opens the beams, the second opens them whole and sets FLAG_FOUND_BOTH_VERMILION_GYM_SWITCHES,
/// and the gym enters with them open after.
#[test]
fn every_pair_of_vermilion_cans_the_decomp_can_pick_opens_the_way() {
    for (first, seconds) in CAN_PAIRS {
        for &second in seconds {
            let (mut app, id) = rig_on("VermilionCity_Gym");
            assert_eq!(cells_off(&app, &id, BEAMS_ON), Vec::<String>::new(), "the beams are on at first");
            app.world_mut().resource_mut::<Session>().state.events.var_set(0x4000, first).unwrap();
            app.world_mut().resource_mut::<Session>().state.events.var_set(0x4001, second).unwrap();
            run(&mut app, &can(first), true);
            assert!(flag(&app, FLAG_FOUND_FIRST) && !flag(&app, FLAG_FOUND_BOTH), "{first}+{second}: the first lock is open");
            assert_eq!(cells_off(&app, &id, HALF), Vec::<String>::new(), "{first}+{second}: half the beams");
            run(&mut app, &can(second), true);
            assert!(flag(&app, FLAG_FOUND_BOTH), "{first}+{second}: the second lock is open");
            assert_eq!(cells_off(&app, &id, OFF), Vec::<String>::new(), "{first}+{second}: the way is open");
            enter_again(&mut app);
            assert_eq!(cells_off(&app, &id, OFF), Vec::<String>::new(), "{first}+{second}: open on entering");
        }
    }
}

/// A wrong second can (OnlyTrashLocksWereReset) clears the first lock, rolls a new pair the decomp's rule can pick, and puts the beams back on; and whatever the
/// seed, the gym is entered with a pair the rule can pick.
#[test]
fn a_wrong_second_can_resets_the_locks_and_every_seed_rolls_a_legal_pair() {
    let legal = |a: u16, b: u16| CAN_PAIRS.iter().any(|(f, s)| *f == a && s.contains(&b));
    let (mut app, id) = rig_on("VermilionCity_Gym");
    for seed in 0..120u32 {
        app.world_mut().resource_mut::<Session>().state.rng.state = seed.wrapping_mul(2_654_435_761).wrapping_add(seed);
        enter_again(&mut app);
        let (a, b) = (var(&app, 0x4000), var(&app, 0x4001));
        assert!(legal(a, b), "seed {seed}: {a} and {b}");
        assert!(!flag(&app, FLAG_FOUND_FIRST));
        run(&mut app, &can(a), true);
        assert!(flag(&app, FLAG_FOUND_FIRST));
        let wrong = (1..=15).find(|c| *c != b).unwrap();
        run(&mut app, &can(wrong), true);
        assert!(!flag(&app, FLAG_FOUND_FIRST), "seed {seed}: the wrong second can resets the first lock");
        assert_eq!(cells_off(&app, &id, BEAMS_ON), Vec::<String>::new(), "seed {seed}: the beams are back on");
        let (c, d) = (var(&app, 0x4000), var(&app, 0x4001));
        assert!(legal(c, d), "seed {seed}: the new pair {c} and {d}");
    }
}

/// Seafoam Islands B3F's current (data/maps/SeafoamIslands_B3F/scripts.inc, OnTransition): while FLAG_STOPPED_SEAFOAM_B3F_CURRENT is clear, entering counts the
/// boulders present (FLAG_HIDE_SEAFOAM_B3F_BOULDER_1/_2 clear); both there sets the flag; the flag set, the floor loads with LAYOUT_SEAFOAM_ISLANDS_B3F_CURRENT_STOPPED
/// (no current). With one boulder or none the current runs on.
#[test]
fn both_boulders_down_stop_the_current_of_seafoam_b3f() {
    const STOPPED: u16 = 0x2D2;
    const HIDE_1: u16 = 0x046;
    const HIDE_2: u16 = 0x047;
    let cells = |app: &App, id: &str| app.world().resource::<Simulation>().world.map(id).behaviors.clone();
    let stopped_cells = |id: &str| {
        let w = world();
        let m = w.map(id);
        m.alt_layouts.iter().find(|a| a.name == "current_stopped").expect("the stopped layout").behaviors.clone()
    };
    // (the boulders hidden, so absent) -> (does the current stop)
    for (hidden, stops) in [(&[][..], true), (&[HIDE_1][..], false), (&[HIDE_2][..], false), (&[HIDE_1, HIDE_2][..], false)] {
        let (mut app, id) = rig_on("SeafoamIslands_B3F");
        // The rig built the floor with both boulders there (and so, as below, with the current already stopped): a new game's flags again.
        app.world_mut().resource_mut::<Session>().state.events.flag_clear(STOPPED);
        for f in hidden {
            set_flag(&mut app, *f);
        }
        // OnTransition (scripts.inc 8-10) runs both calls in order: CheckStoppedCurrent sets the flag when both boulders are there, and the call after it
        // sees the flag set, so the floor loads with the stopped layout on that same entry; with the flag clear it loads with the current running.
        enter_again(&mut app);
        assert_eq!(flag(&app, STOPPED), stops, "boulders hidden {hidden:?}: the flag");
        assert_eq!(cells(&app, &id) == stopped_cells(&id), stops, "boulders hidden {hidden:?}: the layout the floor loads with");
        enter_again(&mut app);
        assert_eq!(flag(&app, STOPPED), stops, "boulders hidden {hidden:?}: the flag stays");
        assert_eq!(cells(&app, &id) == stopped_cells(&id), stops, "boulders hidden {hidden:?}: the layout on the next entry");
    }
}
