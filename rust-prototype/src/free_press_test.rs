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
