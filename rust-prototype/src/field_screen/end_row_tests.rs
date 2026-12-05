//! The story's end row after the RAINBOWBADGE and the POKe FLUTE (0.15.0 R-11) through the field's own path: the player walks off
//! the south edge of Route 12 and of Route 16 (the roads past the two sleeping SNORLAX) and the field says the line; Saffron
//! City's gates (0.19.0) refuse without the TEA and open to it.
use super::tower_tests::{at, flag, frame, rig, settle, start, var};
use super::*;
use firered_native_prototype::{Cell, Input};

const FLAG_HIDE_ROUTE_12_SNORLAX: u16 = 0x54;
const FLAG_HIDE_ROUTE_16_SNORLAX: u16 = 0x80;
const FLAG_GOT_TEA: u16 = 0x2A6;
const VAR_MAP_SCENE_GATES: u16 = 0x4062;

/// The player, on `from`'s south edge, walks off it onto `to` (the way a connection takes him), as the game's own `tick` and the field's
/// update run; the lines said there are collected. A cell that does not let him through is passed over for the next.
fn cross(app: &mut App, from: &str, to: &str, said: &mut Vec<String>) {
    let world = app.world().resource::<Simulation>().world.clone();
    let h = world.map(from).height() as i32;
    let cells: Vec<Cell> = (0..world.map(from).width() as i32)
        .filter(|x| {
            world.map(from).terrain_walkable(Cell(*x, h - 1))
                && world.destination(from, Cell(*x, h)).is_some_and(|(m, c)| m == to && world.map(to).terrain_walkable(c))
        })
        .map(|x| Cell(x, h - 1))
        .collect();
    assert!(!cells.is_empty(), "{from}'s south edge leads onto {to}");
    for cell in cells.iter().take(40) {
        {
            let mut sim = app.world_mut().resource_mut::<Simulation>();
            sim.game.map = from.into();
            sim.game.facing = Cell(0, 1);
        }
        at(app, *cell);
        for _ in 0..30 {
            frame(app, false);
        }
        for _ in 0..80 {
            frame(app, false);
            let mut sim = app.world_mut().resource_mut::<Simulation>();
            let sim = &mut *sim;
            sim.game.tick(&sim.world, Input { direction: Some(Cell(0, 1)), ..Default::default() });
            if sim.game.map == to {
                break;
            }
        }
        if app.world().resource::<Simulation>().game.map == to {
            // The line is no script's: the A key closes it through the game's own `tick`.
            for n in 0..600u32 {
                frame(app, false);
                let mut sim = app.world_mut().resource_mut::<Simulation>();
                let sim = &mut *sim;
                if let Some((_, pages, at)) = &sim.game.dialogue {
                    if let Some(line) = pages.get(*at) {
                        if said.last() != Some(line) {
                            said.push(line.clone());
                        }
                    }
                    if n % 4 == 0 {
                        sim.game.tick(&sim.world, Input { interact: true, ..Default::default() });
                    }
                } else if n > 10 {
                    break;
                }
            }
            return;
        }
    }
    panic!("nobody walked from {from} to {to}: {:?}", app.world().resource::<Session>().error);
}

/// R-11: after both SNORLAX are gone and the RAINBOWBADGE is held, walking past each far end says the line, once; before the badge
/// the field says nothing there. (The earlier rows are the table's tests; this is the walk.)
#[test]
fn walking_past_each_sleeper_says_where_the_story_ends_once() {
    for (from, to, sleeper, said_flag) in [
        ("route12", "route13", FLAG_HIDE_ROUTE_12_SNORLAX, "FLAG_GAME_STORY_END_SAID_RAINBOW_ROUTE13"),
        ("route16", "route17", FLAG_HIDE_ROUTE_16_SNORLAX, "FLAG_GAME_STORY_END_SAID_RAINBOW_ROUTE17"),
    ] {
        let said_flag = firered_native_prototype::game_flags::id(said_flag);
        let (mut app, dir) = rig(from, Cell(0, 0), false, &[]);
        {
            let mut session = app.world_mut().resource_mut::<Session>();
            session.state.play = Some(firered_native_prototype::core::Play::Story);
            // The FLUTE woke the sleeper and it is gone.
            session.state.events.flag_set(sleeper);
        }
        let mut said = Vec::new();
        // Before the RAINBOWBADGE (the first three held): the old rows stand, this road says nothing.
        for n in 0..3 {
            app.world_mut().resource_mut::<Session>().state.events.flag_set(super::super::trainer_card::FIRST_BADGE_FLAG + n);
        }
        cross(&mut app, from, to, &mut said);
        assert!(said.is_empty(), "{to} before the RAINBOWBADGE: {said:?}");
        assert!(!flag(&app, said_flag), "{to}: not said before the badge");
        // The RAINBOWBADGE is held: the line, once.
        app.world_mut().resource_mut::<Session>().state.events.flag_set(super::super::trainer_card::FIRST_BADGE_FLAG + 3);
        cross(&mut app, from, to, &mut said);
        assert_eq!(said, [STORY_END_LINE], "{to} after the RAINBOWBADGE: {:?}", app.world().resource::<Session>().error);
        assert!(flag(&app, said_flag), "{to}: the game remembers it was said");
        let mut again = Vec::new();
        cross(&mut app, from, to, &mut again);
        assert!(again.is_empty(), "{to}: said once, not again: {again:?}");
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// 0.19.0 (Route7_EastEntrance/scripts.inc 26-52 and its three twins): at each of the four gates the trigger tile, through the field's
/// own path, gives "thirsty ... the road's closed" and leaves the gate shut without the TEA (the scene variable stays 0); with the TEA the
/// guard says it looks tasty, takes it, and the one variable opens all four gates (1).
#[test]
fn a_saffron_gate_refuses_without_the_tea_and_opens_with_it() {
    for (map, cell, trigger) in [
        ("route5_gate_south", Cell(4, 5), "Route5_SouthEntrance_EventScript_GuardTriggerMid"),
        ("route6_gate_north", Cell(4, 5), "Route6_NorthEntrance_EventScript_GuardTriggerMid"),
        ("route7_gate_east", Cell(6, 5), "Route7_EastEntrance_EventScript_GuardTriggerMid"),
        ("route8_gate_west", Cell(6, 5), "Route8_WestEntrance_EventScript_GuardTriggerMid"),
    ] {
        for tea in [false, true] {
            let (mut app, dir) = rig(map, cell, false, &[]);
            if tea {
                app.world_mut().resource_mut::<Session>().state.events.flag_set(FLAG_GOT_TEA);
            }
            start(&mut app, trigger);
            let mut said = Vec::new();
            settle(&mut app, &mut said);
            let err = app.world().resource::<Session>().error.clone();
            if tea {
                assert!(said.iter().any(|l| l.contains("tasty")), "{map}: the guard looks at the TEA: {said:?} / {err:?}");
                assert!(!said.iter().any(|l| l.contains("road's closed")), "{map}: no refusal with the TEA: {said:?}");
                assert_eq!(var(&app, VAR_MAP_SCENE_GATES), 1, "{map}: the gate is open (all four share the one variable)");
            } else {
                assert!(said.iter().any(|l| l.contains("road's closed")), "{map}: {said:?} / {err:?}");
                assert!(!said.iter().any(|l| l.contains("tasty")), "{map}: nothing to take: {said:?}");
                assert_eq!(var(&app, VAR_MAP_SCENE_GATES), 0, "{map}: the gate stays shut");
            }
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}
