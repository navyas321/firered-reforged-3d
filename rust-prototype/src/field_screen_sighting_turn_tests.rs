//! `mod sighting_turn_tests` of `field_screen.rs`, moved out of it whole (tools/split_hot_files.py): nothing here changed.
use super::*;

/// TS-5, through the field's own scene: a trainer who sees the player turns him to face it under every preset, FireRed original's
/// rules included (the owner: Modern's turn is the one to keep everywhere).
#[test]
fn a_trainer_who_sees_him_turns_him_under_every_preset() {
    use firered_native_prototype::core::{Play, Rules};
    use firered_native_prototype::Cell;
    let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
    for (name, rules) in [("FireRed", Rules::firered()), ("Modern", Rules::modern())] {
        let mut game = firered_native_prototype::Game::new(&world, "viridian_forest");
        let mut session = Session::new_game_as(Default::default(), &mut game, &world, Play::Story);
        session.state.rules = Some(rules);
        let mut simulation = Simulation {
            went_through: false,
            free: firered_native_prototype::free::Controller::new(&game),
            free_vector: [0.; 2],
            free_active: false,
            free_prev: None,
            world: world.clone(),
            game,
            displayed: Vec3::ZERO,
            blend: true,
            ticks: 0,
            accumulator: 0.,
            controls: firered_native_prototype::Input::default(),
            moving: false,
            dirty: false,
        };
        let mut field = Field::new(0);
        field.scene(&mut simulation, &mut session, true).unwrap();
        let (at, facing, sight) = field
            .actors
            .actors
            .iter()
            .filter(|a| a.present && a.object.trainer_type != 0 && a.object.trainer_sight >= 2)
            .map(|a| (a.at, a.facing, a.object.trainer_sight as i32))
            .next()
            .expect("a trainer with sight 2 or more in the forest");
        let player = Cell(at.0 + facing.0 * sight, at.1 + facing.1 * sight);
        // He stands in the trainer's line, looking the way the trainer looks (so the turn is a real one).
        simulation.place("viridian_forest", player, Some(facing));
        simulation.game.script_locked = false;
        simulation.game.pending_script = None;
        for _ in 0..40 {
            field.scene(&mut simulation, &mut session, true).unwrap();
            if field.sighting.is_some() {
                break;
            }
        }
        assert!(field.sighting.is_some(), "{name}: the trainer sees him");
        assert_eq!(simulation.game.facing, Cell(-facing.0, -facing.1), "{name}: he turns to face the trainer");
    }
}
