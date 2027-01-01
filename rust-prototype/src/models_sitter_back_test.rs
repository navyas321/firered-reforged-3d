//! BUG-5e1a7c80: one on a seat with a back keeps the seat's facing (CERULEAN's woman sat against her chair's back).
use super::*;

/// A seat 0.45 high about (3, 5), a back 0.9 high a quarter cell west of its middle, and two small high things of a neighbour's
/// nearly half a cell east: counted, they hide the back.
fn crowded_chair() -> Vec<[[f32; 3]; 3]> {
    let seat = [[[2.6, 0.45, 4.6], [3.4, 0.45, 4.6], [3.4, 0.45, 5.4]], [[2.6, 0.45, 4.6], [3.4, 0.45, 5.4], [2.6, 0.45, 5.4]]];
    let back = [[[2.72, 0.85, 4.7], [2.72, 1.05, 4.7], [2.72, 1.05, 5.3]], [[2.72, 0.85, 4.7], [2.72, 1.05, 5.3], [2.72, 0.85, 5.3]]];
    let thing = |z: f32| [[3.47, 0.9, z], [3.49, 0.9, z], [3.48, 0.92, z + 0.02]];
    [seat.to_vec(), back.to_vec(), vec![thing(4.8), thing(5.2)]].concat()
}

#[test]
fn a_back_among_a_neighbour_s_things_is_still_the_sitter_s_back() {
    assert_eq!(seat_front(&crowded_chair(), 3., 5., 0., 0.45), Some((1, 0)), "his back to the west: he faces east");
}

#[test]
fn a_seat_with_nothing_high_about_it_stays_free() {
    let stool: Vec<_> = crowded_chair().into_iter().filter(|f| f[0][1] < 0.5).collect();
    assert_eq!(seat_front(&stool, 3., 5., 0., 0.45), None);
}
