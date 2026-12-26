//! A trainer's line ends at the cell the player stands on unless that cell is at the trainer's own height (trainer_see.c
//! CheckPathBetweenTrainerAndPlayer: the last cell must answer COLLISION_OBJECT_EVENT, and GetCollisionAtCoords answers an
//! elevation mismatch before it looks for who stands there). So a swimmer does not see a walker on the shore.
use super::*;

#[test]
fn a_swimmer_does_not_see_a_walker_on_the_shore() {
    let mut world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
    let mut game = firered_native_prototype::Game::new(&world, "viridian_forest");
    let session = Session::open(Default::default(), false, &mut game, &world);
    let mut field = Field::new(0);
    field.actors.load(&field.actor_data, "viridian_forest", &session.state, &[]).unwrap();
    let (i, at, facing) = field.actors.actors.iter().enumerate()
        .find(|(_, a)| a.present && a.object.trainer_type != 0 && a.object.trainer_sight >= 1)
        .map(|(i, a)| (i, a.at, a.facing))
        .expect("a trainer in the forest");
    let ahead = firered_native_prototype::Cell(at.0 + facing.0, at.1 + facing.1);
    let put = |world: &mut firered_native_prototype::World, cell: firered_native_prototype::Cell, height: u16| {
        let map = world.maps.iter_mut().find(|m| m.id == "viridian_forest").unwrap();
        let k = cell.1 as usize * map.width() + cell.0 as usize;
        map.cells[k] = map.cells[k] & 0x0fff | height << 12;
    };
    let sees = |world: &firered_native_prototype::World| first_seeing(&field.actors, &field.data, world, "viridian_forest", ahead, &session.state).map(|x| x.0) == Some(i);
    for (his, theirs, seen) in [(1, 3, false), (3, 1, false), (1, 1, true), (3, 3, true), (1, 0, true)] {
        put(&mut world, at, his);
        put(&mut world, ahead, theirs);
        assert_eq!(sees(&world), seen, "a trainer at height {his}, the player at {theirs}");
    }
}
