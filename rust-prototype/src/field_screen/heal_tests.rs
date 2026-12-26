//! The Center's heal through the field's own path: the nurse's script runs and her words stay out of the box while her machine works.
use super::*;
use super::tower_tests::{frame, rig, start};
use firered_native_prototype::Cell;

/// FireRed leaves her last line in the box through the effect; Let's Go draws no box while the machine works, and the line is not
/// put back into it.
#[test]
fn no_box_holds_her_line_once_the_machine_starts() {
    let (mut app, _dir) = rig("viridian_center", Cell(7, 4), false, &[]);
    start(&mut app, "ViridianCity_PokemonCenter_1F_EventScript_Nurse");
    for n in 0..4000u32 {
        frame(&mut app, n % 4 == 0);
        // Her yes-no list is the list's own to answer, not a press of the field's: yes (her script's case 0).
        if app.world().resource::<Field>().wants_choice() {
            app.world_mut().resource_mut::<Field>().answer_choice(0, true);
        }
        app.world_mut().resource_mut::<super::super::sound_device::SoundPlayer>().sounds.advance(1. / 60.);
        if app.world().resource::<super::super::sound_device::SoundPlayer>().sounds.heal_effect_waiting() {
            assert!(app.world().resource::<Simulation>().game.dialogue.is_none(), "a box over the effect");
            return;
        }
    }
    panic!("the machine never started: waiting on {}", app.world().resource::<Field>().waiting_on());
}
