//! BUG-5e1a7c78: MEW did not answer A. The body had stopped just inside the cell below her, a cell and a half from her middle.
use super::*;

/// The nine legends of the later games (legend.rs): each answers A from anywhere in the cell before it, the far edge too.
#[test]
fn every_later_legend_answers_from_anywhere_in_the_cell_before_it() {
    let world = World::load(&crate::game_data("world.json")).unwrap();
    let legends: Vec<_> = crate::own_scenes::file().people.iter().filter(|p| p.id.starts_with("LEGEND_") && (230..=238).contains(&p.local_id)).collect();
    assert_eq!(legends.len(), 9);
    for person in legends {
        for edge in [-0.48_f32, 0., 0.49] {
            // The person on an open floor of its own map, RED below facing north (the made cellar is such a floor about MEW).
            let mut w = world.clone();
            let m = w.maps.iter_mut().find(|m| m.id == person.map).unwrap();
            m.cells.fill(0x3000);
            m.behaviors.fill(0);
            m.npcs.clear();
            m.signs.clear();
            m.hidden.clear();
            let mut npc = world.maps.iter().flat_map(|m| m.npcs.iter()).next().unwrap().clone();
            (npc.at, npc.script, npc.invisible, npc.leaving) = (person.at, person.script.clone(), false, None);
            m.npcs.push(npc);
            let mut game = Game::new(&w, &person.map);
            game.field_scripts = true;
            game.position = Cell(person.at.0, person.at.1 + 1);
            game.facing = Cell(0, -1);
            let mut body = Controller::new(&game);
            body.position[1] += edge;
            body.interact(&mut game, &w);
            assert_eq!(game.pending_script.as_ref().map(|s| s.0.as_str()), Some(person.script.as_str()), "{} from {edge}", person.id);
        }
    }
}
