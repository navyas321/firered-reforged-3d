//! AUDIO-CENSUS must-fix 13: the Pokemon of a field move cries as its picture comes in (field_effect.c 2938-2942, SpriteCB_FieldMoveMonSlideOnscreen: PlayCry_Normal when it reaches
//! its place), once, for CUT, SURF, STRENGTH and the rest alike.
use super::chooser_tests::app_in;
use super::*;
use firered_native_prototype::sound::{CryMode, Request};

#[test]
fn the_pokemon_of_a_field_move_cries_once_as_it_comes_out() {
    let mut app = app_in("PalletTown", &[("CHARMANDER", 8)], &[], &[]);
    let (species, move_id, target) = {
        let session = app.world().resource::<Session>();
        let sim = app.world().resource::<Simulation>();
        (session.state.party[0].species, firered_native_prototype::field_move::move_id(&session.data, firered_native_prototype::field_move::CUT), sim.game.position.offset(sim.game.facing))
    };
    app.world_mut().resource_mut::<Field>().fx = Some(FieldMoveFx { slot: 0, species, move_id, target, frames: 0, released: false, flying: false, bird: None });
    app.world_mut().resource_mut::<super::super::sound_device::SoundPlayer>().sounds.take_requests();
    for _ in 0..60 {
        app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(17));
        app.update();
    }
    let asked = app.world_mut().resource_mut::<super::super::sound_device::SoundPlayer>().sounds.take_requests();
    let cries: Vec<_> = asked.iter().filter(|r| matches!(r, Request::Cry { .. })).collect();
    assert_eq!(cries, [&Request::Cry { species, mode: CryMode::Normal, pan: 0 }], "one cry of the Pokemon that came out: {asked:?}");
}
