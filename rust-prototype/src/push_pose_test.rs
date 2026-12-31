//! BUG-5e1a7c71, the truck's push seen half: his arms hung at his sides, and the dust was three flat discs in a row.
use super::*;

#[test]
fn an_arm_that_hangs_is_pointed_the_way_he_faces() {
    // He faces east; the arm's far end hangs straight down from it.
    let turn = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
    let (child, want) = (Vec3::new(0., -0.3, 0.), turn * UPPER);
    let own = reach(turn, Quat::IDENTITY, child, want, 1.);
    let along = (turn * own * child).normalize();
    assert!(along.dot(want.normalize()) > 0.999 && along.x > 0.9, "{along:?}");
    assert!(reach(turn, Quat::IDENTITY, child, want, 0.).abs_diff_eq(Quat::IDENTITY, 1e-5), "not pushing, the walk's own arm");
}

#[test]
fn he_goes_on_after_the_truck_a_little_and_no_more() {
    assert_eq!(follow(0.1), 0.1);
    assert_eq!(follow(1.0), FOLLOW);
}

#[test]
fn the_push_draws_no_disc_of_dust() {
    let drawn = include_str!("truck_draw.rs");
    assert!(!drawn.contains("Sphere::new") && !drawn.contains("Dust"), "no made field dust can be played there: none at all, never a disc");
}

#[test]
fn the_statue_is_not_a_piece_the_map_s_making_anew_takes_away() {
    // The truck's coming to rest makes the map anew (surf_field::truck_comes_to_rest sets dirty): what is shown stays drawn.
    assert!(!include_str!("truck_draw.rs").contains("presentation::geo()"));
}
