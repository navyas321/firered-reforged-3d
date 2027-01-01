//! BUG-5e1a7c71, the truck's push seen half: it was over in half a second.
use super::*;
use crate::actors::{Around, Data};
use crate::core::{Data as Core, Rules};
use crate::field::Data as Scripts;
use crate::{Game, Input, World, EAST};

#[test]
fn red_has_the_truck_for_the_strain_and_lets_go_when_it_gives() {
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
    let (mut rolled, mut pushed, mut followed) = (0, Vec::new(), 0.0_f32);
    for frame in 1..200 {
        game.tick(&world, Input::default());
        actors.tick(&scripts, &mut game, &Around { world: &world, frozen: false, selected: 0 }).unwrap();
        let Some(share) = rolling(&actors) else { continue };
        rolled += 1;
        followed = followed.max(share.min(crate::mew_truck::HANDS));
        if crate::strength::push_pace(&game).is_some() {
            pushed.push(frame);
        }
    }
    assert!((80..=100).contains(&rolled), "40 to 50 pictures at 30 a second: {rolled} ticks");
    assert!((35..=36).contains(&pushed.len()) && pushed.windows(2).all(|w| w[1] == w[0] + 1), "in his hands to the give, then no more: {pushed:?}");
    assert!(followed <= 0.25, "{followed}");
    assert!(game.pushing == 0 && game.motion.is_none() && game.position == Cell(54, 3), "no key held: he stands");
}

/// BUG-5e1a7cad: after the truck had left his hands he walked on the spot, his feet sliding, until it came to rest.
#[test]
fn red_stands_once_the_truck_has_left_his_hands() {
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
    let mut free = crate::free::Controller::new(&game);
    let (mut stepped, mut stood) = (0, 0);
    for frame in 1..200 {
        free.tick(&mut game, &world, [0., 0.], false, false);
        actors.tick(&scripts, &mut game, &Around { world: &world, frozen: false, selected: 0 }).unwrap();
        if game.pushing == 0 {
            continue;
        }
        let holds = crate::strength::push_pace(&game).is_some();
        assert_eq!(free.moving, holds, "frame {frame}: his feet go only while it is in his hands");
        (stepped, stood) = (stepped + i32::from(holds), stood + i32::from(!holds));
    }
    assert!(stepped > 30 && stood > 40, "{stepped} {stood}");
}
