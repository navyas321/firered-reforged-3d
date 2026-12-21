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
    for s in FLOOR_SWITCHES {
        let (mut app, id) = rig_on(s.map);
        assert_eq!(cells_off(&app, &id, s.closed), Vec::<String>::new(), "{}: the barrier is up on entering", s.script);
        assert_ne!(var(&app, s.var), 100);
        run(&mut app, s.script, true);
        assert_eq!(var(&app, s.var), 100, "{}: pressed", s.script);
        assert_eq!(cells_off(&app, &id, s.open), Vec::<String>::new(), "{}: the barrier opens", s.script);
        enter_again(&mut app);
        assert_eq!(cells_off(&app, &id, s.open), Vec::<String>::new(), "{}: open on entering", s.script);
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

/// Seafoam Islands B4F's current (data/maps/SeafoamIslands_B4F/scripts.inc, EnterByFalling): a player who falls onto the water at (8, 17) or (9, 17) is carried on by the
/// current (up three, right, up: RideCurrentFar / RideCurrentClose, then dumped on land to the north) unless both boulders of the floor are in place (FLAG_HIDE_SEAFOAM_B4F_BOULDER_1
/// and _2 clear), when the current is stopped and he stays surfing where he fell, the way to ARTICUNO open (walked in credits_walks.rs).
#[test]
fn a_fall_onto_b4fs_water_is_carried_off_unless_both_boulders_are_in() {
    const STOPPED: u16 = 0x2D3;
    const HIDE_1: u16 = 0x4C;
    const HIDE_2: u16 = 0x4D;
    for landing in [Cell(8, 17), Cell(9, 17)] {
        // (the boulders hidden, so absent) -> (RED stays where he fell)
        for (hidden, stays) in [(&[][..], true), (&[HIDE_1][..], false), (&[HIDE_2][..], false), (&[HIDE_1, HIDE_2][..], false)] {
            let (mut app, _id) = rig_on("SeafoamIslands_B4F");
            app.world_mut().resource_mut::<Session>().state.events.flag_clear(STOPPED);
            for f in [HIDE_1, HIDE_2] {
                app.world_mut().resource_mut::<Session>().state.events.flag_clear(f);
            }
            for f in hidden {
                set_flag(&mut app, *f);
            }
            {
                let mut sim = app.world_mut().resource_mut::<Simulation>();
                let sim = &mut *sim;
                sim.game.position = landing;
                sim.game.elevation = sim.world.map(&sim.game.map).elevation(landing);
                sim.game.previous = (sim.game.map.clone(), landing);
                sim.game.surf = None;
                sim.game.fell = true;
            }
            enter_again(&mut app);
            let (map, at, surfing) = {
                let sim = app.world().resource::<Simulation>();
                (sim.game.map.clone(), sim.game.position, sim.game.surf.is_some())
            };
            let what = format!("fallen at {landing:?}, boulders hidden {hidden:?}: on {map} at {at:?}, surfing {surfing}");
            assert_eq!(map, "seafoam_islands_b4f", "{what}");
            if stays {
                // (whether the surf Pokemon is under him depends on a made model, which this rig has none of: where he stands is the current's answer)
                assert_eq!(at, landing, "{what}");
            } else {
                assert_ne!(at, landing, "{what}: the current carries him on");
                assert!(!surfing, "{what}: the current leaves him on land");
            }
        }
    }
}
