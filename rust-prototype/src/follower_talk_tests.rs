//! BUG-5e1a7c9b: the Pokemon that follows can be talked to: it waits while he comes back to it.
use super::*;

/// The player walks in small steps from where the trail's head is to `to`; the Pokemon's places on the way.
fn walk(trail: &mut Trail, to: [f32; 2]) -> Vec<[f32; 2]> {
    let from = trail.head().expect("begun");
    (1..=20)
        .map(|i| {
            let t = i as f32 / 20.;
            trail.observe("m", [from[0] + (to[0] - from[0]) * t, from[1] + (to[1] - from[1]) * t], false, None);
            trail.at()
        })
        .collect()
}

fn near(a: [f32; 2], b: [f32; 2]) -> bool {
    gap_between(a, b) < 0.02
}

#[test]
fn a_step_toward_it_leaves_it_standing() {
    let mut trail = Trail::default();
    trail.reset("m", [0., 0.]);
    walk(&mut trail, [3., 0.]);
    assert!(near(trail.at(), [2., 0.]), "{:?}", trail.at());
    for at in walk(&mut trail, [2.6, 0.]) {
        assert!(near(at, [2., 0.]), "it waits where it stands: {at:?}");
    }
    assert!(!trail.moving());
    for at in walk(&mut trail, [1.4, 0.]) {
        assert!(near(at, [2., 0.]), "while he goes through it: {at:?}");
    }
    walk(&mut trail, [0., 0.]);
    assert!(near(trail.at(), [1., 0.]), "a cell past it, it follows from the other side: {:?}", trail.at());
}

#[test]
fn walking_back_the_way_he_came_it_follows_again() {
    let mut trail = Trail::default();
    trail.reset("m", [0., 0.]);
    walk(&mut trail, [3., 0.]);
    walk(&mut trail, [2.6, 0.]);
    walk(&mut trail, [5., 0.]);
    assert!(near(trail.at(), [4., 0.]), "{:?}", trail.at());
}

#[test]
fn a_corner_does_not_stop_it() {
    let mut trail = Trail::default();
    trail.reset("m", [0., 0.]);
    walk(&mut trail, [3., 0.]);
    walk(&mut trail, [3., 3.]);
    assert!(near(trail.at(), [3., 2.]), "{:?}", trail.at());
}

#[test]
fn a_speaks_to_the_one_in_front_of_him() {
    let east = (1, 0);
    assert!(spoken_to([3., 0.], [2., 0.], east), "on the cell ahead");
    assert!(spoken_to([2., 0.], [1.7, 0.], east), "on his own cell, in front of him");
    assert!(!spoken_to([2., 0.], [2.3, 0.], east), "behind him on his own cell");
    assert!(!spoken_to([1., 0.], [2., 0.], east), "behind him");
    assert!(!spoken_to([4., 0.], [2., 0.], east), "two cells off");
}

/// A big one walks more than a cell behind him: in a one-wide lane he turns on the spot and presses A, no step taken.
#[test]
fn a_speaks_down_the_lane_to_a_big_one_when_he_only_turns() {
    let west = (-1, 0);
    let mut trail = Trail::default();
    trail.reset("m", [0., 0.]);
    trail.set_gap(1.8);
    walk(&mut trail, [2., 0.]);
    walk(&mut trail, [4., 0.]);
    assert!(near(trail.at(), [2.2, 0.]), "{:?}", trail.at());
    assert!(down_the_lane(trail.at(), [4., 0.], west, trail.gap()), "behind him, turned to");
    assert!(!down_the_lane(trail.at(), [4., 0.], (1, 0), trail.gap()), "his back to it");
    assert!(!down_the_lane(trail.at(), [4., 1.], west, trail.gap()), "in the next lane");
    assert!(!down_the_lane([0., 0.], [4., 0.], west, trail.gap()), "farther than it ever walks behind");
}
