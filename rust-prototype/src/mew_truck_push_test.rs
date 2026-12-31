//! BUG-5e1a7c71, the truck's push seen half: it was over in half a second.
use super::*;
use crate::actors::{Around, Data};
use crate::core::{Data as Core, Rules};
use crate::field::Data as Scripts;
use crate::{Game, Input, World, EAST};

#[test]
fn the_truck_rolls_for_a_second_and_a_half_red_pushing_all_the_way_and_then_stands() {
    let (data, scripts, core) = (Data::source(), Scripts::source(), Core::source());
    let mut world = World::load(&crate::game_data("world.json")).unwrap();
    let mut state = State::new(&core, 5, 6);
    state.rules = Some(Rules::modern());
    state.events.flag_set(NATIONAL_DEX);
    let mut actors = Actors::default();
    actors.load(&data, DOCK, &state, &[]).unwrap();
    actors.sync(&mut world, &state);
    let mut game = Game::new(&world, DOCK);
    (game.position, game.facing, game.strength) = (Cell(54, 3), EAST, true);
    game.tick(&world, Input { direction: Some(EAST), run: false, interact: false });
    let (from, way) = game.pending_push.take().expect("the push begins");
    assert!(actors.push_boulder(from, way));
    let (mut rolled, mut pushed) = (0, 0);
    for _ in 0..200 {
        game.tick(&world, Input::default());
        actors.tick(&scripts, &mut game, &Around { world: &world, frozen: false, selected: 0 }).unwrap();
        rolled += u32::from(rolling(&actors).is_some());
        pushed += u32::from(crate::strength::push_pace(&game).is_some());
    }
    assert!((80..=100).contains(&rolled), "40 to 50 pictures at 30 a second: {rolled} ticks");
    assert!((15..=30).contains(&pushed), "he pushes while it is in his hands, then stands: {pushed} of {rolled}");
    // His hands reach half a cell ahead of where he is drawn; the plinth's front face stands a cell less its half depth from his cell.
    assert!(0.5 + crate::mew_truck::HANDS <= 1. - crate::mew_truck::PLINTH_FRONT, "hands short of the statue");
    assert!(game.pushing == 0 && game.motion.is_none() && game.position == Cell(54, 3), "no key held: he stands");
}
