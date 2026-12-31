//! card free-walk-a-press (BUG-5e1a7c78's family): the free walk asked by a distance where FireRed asks by the cell.
use super::*;
use crate::Sign;

/// An open floor of PALLET TOWN, nobody and nothing on it.
fn open() -> World {
    let mut w = World::load(&crate::game_data("world.json")).unwrap();
    for m in &mut w.maps {
        m.cells.fill(0x3000);
        m.behaviors.fill(0);
        m.npcs.clear();
        m.signs.clear();
        m.hidden.clear();
        m.warps.clear();
    }
    w
}
fn mark(w: &mut World, at: Cell, cell: u16, behavior: u16) {
    let m = w.maps.iter_mut().find(|m| m.id == "pallet").unwrap();
    let i = at.1 as usize * m.width() + at.0 as usize;
    (m.cells[i], m.behaviors[i]) = (cell, behavior);
}
fn npc(w: &mut World, at: Cell, script: &str) {
    let mut n = World::load(&crate::game_data("world.json")).unwrap().maps.iter().flat_map(|m| m.npcs.iter()).next().unwrap().clone();
    (n.at, n.script, n.invisible, n.leaving, n.elevation) = (at, script.to_string(), false, None, 3);
    w.maps.iter_mut().find(|m| m.id == "pallet").unwrap().npcs.push(n);
}
/// RED in cell (10, 10), his body at `body`, facing `way`.
fn stood(w: &World, body: [f32; 2], way: Cell) -> (Controller, Game) {
    let mut g = Game::new(w, "pallet");
    g.position = Cell(10, 10);
    g.facing = way;
    g.elevation = 3;
    g.field_scripts = true;
    let mut c = Controller::new(&g);
    c.position = body;
    c.warp_ready = true;
    (c, g)
}

fn walk(c: &mut Controller, g: &mut Game, w: &World, v: [f32; 2], done: impl Fn(&Game) -> bool) -> bool {
    (0..40).any(|_| {
        c.tick(g, w, v, false, false);
        done(g)
    })
}

#[test]
fn a_boulder_is_pushed_from_anywhere_across_his_cell() {
    let mut w = open();
    npc(&mut w, Cell(11, 10), "EventScript_StrengthBoulder");
    let (mut c, mut g) = stood(&w, [10., 10.4], crate::EAST);
    g.strength = true;
    assert!(walk(&mut c, &mut g, &w, [1., 0.], |g| g.pending_push.is_some()));
}

#[test]
fn a_ledge_is_jumped_from_anywhere_across_his_cell() {
    let mut w = open();
    mark(&mut w, Cell(10, 11), 0x3400, 0x3b);
    let (mut c, mut g) = stood(&w, [10.4, 10.], crate::SOUTH);
    assert!(walk(&mut c, &mut g, &w, [0., 1.], |g| g.motion.as_ref().is_some_and(|m| m.jump)));
}

/// An exit mat (MB_SOUTH_ARROW_WARP) and a ladder (MB_LADDER), taken by a body off the middle of the cell.
#[test]
fn a_mat_and_a_ladder_take_him_off_the_middle_of_their_cell() {
    let real = World::load(&crate::game_data("world.json")).unwrap();
    for (behavior, at, body, v) in [(0x65u16, Cell(10, 10), [10.4, 10.], [0f32, 1.]), (0x61, Cell(10, 9), [10.4, 10.], [0., -1.])] {
        let warp = real.maps.iter().filter(|m| m.id != "pallet").flat_map(|m| m.warps.iter().filter(move |w| m.behavior(w.at) == behavior)).find(|w| w.map != "pallet").unwrap();
        let mut w = open();
        let mut warp = warp.clone();
        warp.at = at;
        mark(&mut w, at, 0x3000, behavior);
        if behavior == 0x65 {
            mark(&mut w, Cell(10, 11), 0x3400, 0);
        }
        w.maps.iter_mut().find(|m| m.id == "pallet").unwrap().warps.push(warp);
        let (mut c, mut g) = stood(&w, body, facing(v));
        assert!(walk(&mut c, &mut g, &w, v, |g| g.map != "pallet" || g.door_warp.is_some()), "behaviour {behavior:#x}");
    }
}

/// Passing by a door, a ladder, a mat, a ledge or a boulder, at either side of his own cell, sets off nothing.
#[test]
fn walking_past_sets_off_nothing() {
    let real = World::load(&crate::game_data("world.json")).unwrap();
    let like = |behavior: u16| real.maps.iter().filter(|m| m.id != "pallet").flat_map(|m| m.warps.iter().filter(move |w| m.behavior(w.at) == behavior)).find(|w| w.map != "pallet").unwrap().clone();
    let mut w = open();
    // beside his row: a door and a ladder above it, a ledge and a boulder below it; in it: an exit mat whose way is south
    for (behavior, at) in [(0x69u16, Cell(10, 9)), (0x61, Cell(12, 9)), (0x65, Cell(11, 10))] {
        mark(&mut w, at, 0x3000, behavior);
        let mut warp = like(behavior);
        warp.at = at;
        w.maps.iter_mut().find(|m| m.id == "pallet").unwrap().warps.push(warp);
    }
    mark(&mut w, Cell(13, 11), 0x3400, 0x3b);
    npc(&mut w, Cell(14, 11), "EventScript_StrengthBoulder");
    for y in [9.55_f32, 10.25] {
        let (mut c, mut g) = stood(&w, [8., y], crate::EAST);
        g.position = Cell(8, 10);
        g.strength = true;
        for _ in 0..140 {
            c.tick(&mut g, &w, [1., 0.], false, false);
            assert!(g.map == "pallet" && g.door_warp.is_none() && g.pending_push.is_none() && g.motion.is_none(), "set off at {:?}", c.position);
        }
        assert!(c.position[0] > 14.5, "walked past them all, not to {:?}", c.position);
    }
}

#[test]
fn a_sign_beside_the_cell_ahead_is_not_read() {
    let mut w = open();
    w.maps.iter_mut().find(|m| m.id == "pallet").unwrap().signs.push(Sign { at: Cell(11, 9), lines: vec![], script: "Beside".into(), facing: None });
    let (c, mut g) = stood(&w, [10.4, 9.6], crate::NORTH);
    c.interact(&mut g, &w);
    assert_eq!(g.pending_script, None, "FireRed asks the cell ahead alone");
}

#[test]
fn a_clerk_answers_across_the_counter_from_the_far_edge_of_his_cell() {
    let mut w = open();
    mark(&mut w, Cell(10, 9), 0x3400, crate::MB_COUNTER);
    npc(&mut w, Cell(10, 8), "Clerk");
    let (c, mut g) = stood(&w, [10.4, 10.49], crate::NORTH);
    c.interact(&mut g, &w);
    assert_eq!(g.pending_script.map(|s| s.0), Some("Clerk".to_string()));
}

/// The Pokemon that follows is talked to in the free walk too: A facing it, by the cell.
#[test]
fn the_follower_is_talked_to_in_the_free_walk() {
    let talk = include_str!("follow_field.rs");
    assert!(!talk.contains("s.free_active || field.active()") && talk.contains("s.free.ahead()"));
    let w = open();
    let (c, _) = stood(&w, [10.4, 10.49], crate::NORTH);
    assert_eq!(c.ahead(), Cell(10, 9));
}
