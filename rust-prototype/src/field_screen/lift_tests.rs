//! The lifts through the field's own path (0.18.2 hideout-lift-floor-list): FireRed's lift script runs, its floor list opens on the
//! screen, the player's keys move its cursor and answer it, the lift's script sets the dynamic warp, and the doors take him to the
//! floor he chose. One test for every row of the Rocket Hideout's list, from every floor it can be entered from.
use super::*;
use super::tower_tests::{battle_on, flag, idle, rig};
use firered_native_prototype::Cell;

const FLAG_CAN_USE_ROCKET_HIDEOUT_LIFT: u16 = 0x2A5;

/// One frame with the key pressed (or none).
fn key(app: &mut App, k: Option<KeyCode>) {
    app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_micros(16_667));
    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    keys.reset_all();
    if let Some(k) = k {
        keys.press(k);
    }
    drop(keys);
    app.update();
}

/// Runs the lift's floor script as a sign's reading starts it, answering its list at `floor` (the row whose text is `floor`) with the
/// arrow keys and A as a player does, A on every fourth frame for the messages; returns the rows the list showed and how many lists
/// were opened.
fn ride(app: &mut App, script: &str, floor: &str) -> (Vec<String>, usize) {
    super::tower_tests::start(app, script);
    let (mut rows, mut opened, mut was_open) = (Vec::new(), 0, false);
    for n in 0..6000u32 {
        let want = {
            let field = app.world().resource::<Field>();
            if field.wants_choice() {
                let list = field.choice().unwrap();
                if !was_open {
                    opened += 1;
                    rows = list.rows.iter().map(|r| r.left.clone()).collect();
                }
                was_open = true;
                let row = list.rows.iter().position(|r| r.left.eq_ignore_ascii_case(floor)).unwrap_or_else(|| panic!("{floor} is not a row of {rows:?}"));
                Some(if list.cursor() < row { KeyCode::ArrowDown } else if list.cursor() > row { KeyCode::ArrowUp } else { KeyCode::Space })
            } else {
                was_open = false;
                None
            }
        };
        let k = want.or(if n % 4 == 0 { Some(KeyCode::Space) } else { None });
        // A key per four frames for a list (its cursor moves on a press), so the same press is not read twice.
        if want.is_some() && n % 4 != 0 {
            key(app, None);
        } else {
            key(app, k);
        }
        if battle_on(app) {
            panic!("a battle began in the lift");
        }
        if n > 8 && idle(app) {
            return (rows, opened);
        }
    }
    let field = app.world().resource::<Field>();
    panic!("the lift never settled choosing {floor}: {rows:?}, {opened} lists, waiting on {}", field.waiting_on());
}

/// FireRed's Rocket Hideout lift (RocketHideout_Elevator_EventScript_FloorSelect, MULTICHOICE_ROCKET_HIDEOUT_ELEVATOR: B1F, B2F, B4F, Exit):
/// from each floor the lift is entered from, with the LIFT KEY, the list opens once with FireRed's four rows, the cursor answers each of
/// the three floors by the keys, and the doors take the player to the floor chosen (the one he is on, and Exit, leave the doors as they were).
#[test]
fn the_hideouts_lift_rides_to_every_floor_its_list_offers() {
    let lift = "rocket_hideout_elevator";
    let floors = [("B1F", "rocket_hideout_b1f"), ("B2F", "rocket_hideout_b2f"), ("B4F", "rocket_hideout_b4f")];
    for (_, from) in floors {
        // The list's four rows: the three floors, and Exit, which leaves the doors where they were.
        for (name, to) in floors.into_iter().chain([("Exit", from)]) {
            let (mut app, _dir) = rig(lift, Cell(2, 4), false, &[]);
            // The list's keys are the game's own system (choice_screen::controls), run before the field's update as the game orders them.
            app.init_resource::<super::super::menu_repeat::MenuRepeat>()
                .init_resource::<super::super::choice_screen::ChoiceDraw>()
                .init_resource::<ButtonInput<MouseButton>>()
                .add_message::<bevy::window::CursorMoved>()
                .add_systems(Update, super::super::choice_screen::controls.before(update));
            let window = app.world_mut().query_filtered::<Entity, With<bevy::window::PrimaryWindow>>().single(app.world()).unwrap();
            app.world_mut().entity_mut(window).insert(bevy::window::CursorOptions::default());
            // The way in remembers the floor it was taken from (Game::arrive's own rule): the doors lead there until the script sets another.
            let door = {
                let mut sim = app.world_mut().resource_mut::<Simulation>();
                sim.game.dynamic_warp = Some((from.to_string(), Cell(0, 0)));
                sim.world.map(lift).dynamic_warps[0]
            };
            app.world_mut().resource_mut::<Session>().state.events.flag_set(FLAG_CAN_USE_ROCKET_HIDEOUT_LIFT);
            let (rows, opened) = ride(&mut app, "RocketHideout_Elevator_EventScript_FloorSelect", name);
            let rows: Vec<String> = rows.iter().map(|r| r.to_uppercase()).collect();
            assert_eq!((rows.as_slice(), opened), (&["B1F".to_string(), "B2F".into(), "B4F".into(), "EXIT".into()][..], 1), "from {from}: FireRed's list, once");
            assert!(flag(&app, FLAG_CAN_USE_ROCKET_HIDEOUT_LIFT));
            let mut sim = app.world_mut().resource_mut::<Simulation>();
            let sim = &mut *sim;
            assert_eq!(sim.game.dynamic_warp.as_ref().map(|(m, _)| m.as_str()), Some(to), "from {from}, {name}: the doors lead to the floor chosen");
            // Out through the doors as a player does: standing in front of them, walking on.
            sim.game.position = Cell(door.0, door.1 - 1);
            sim.game.motion = None;
            for _ in 0..120 {
                sim.game.tick(&sim.world, firered_native_prototype::Input { direction: Some(Cell(0, 1)), run: false, interact: false });
                if sim.game.map != lift {
                    break;
                }
            }
            assert_eq!(sim.game.map, to, "from {from}, {name}: out of the doors");
        }
    }
}
