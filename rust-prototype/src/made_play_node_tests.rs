//! A Let's Go move's number 4 is over the head (BUG-5e1a7be9: ROCK THROW's stars were born in SNORLAX's shoulders, where its
//! "Head" bone stands); Brilliant Diamond's number 4 is that bone, by its own name for it.
use super::{anchor_at, over_head_for_4, take};
use bevy::prelude::Vec3;

/// SNORLAX's two bones, as its model holds them (metres).
const BONES: [(&str, Vec3); 2] = [("Head", Vec3::new(0., 1.34, -0.01)), ("EffOverHead01", Vec3::new(0., 1.94, 0.2))];

fn four(lets_go: bool) -> Vec3 {
    let (mut at, mut by_name, mut over) = ([None; 16], [false; 16], None);
    for (name, place) in BONES {
        take(&mut at, &mut by_name, name, place);
        if name == "EffOverHead01" {
            over = Some(place);
        }
    }
    over_head_for_4(&mut at, lets_go, over);
    at[4].expect("the model names number 4")
}

#[test]
fn rock_throws_stars_are_born_at_the_top_of_snorlaxs_head() {
    // ROCK THROW's hit (ew088_hit): placed at the target's number 4, 5 cm down and 5 cm ahead.
    let born = anchor_at(Vec3::ZERO, 1, 2.1, 4, Some(four(true))).place([0., -5., 5.]);
    assert!(born[1] >= 1.85, "{born:?}");
}

#[test]
fn brilliant_diamonds_number_4_stays_the_head() {
    assert_eq!(four(false), BONES[0].1);
}

#[test]
fn a_model_with_no_point_over_its_head_keeps_the_head() {
    let (mut at, mut by_name) = ([None; 16], [false; 16]);
    take(&mut at, &mut by_name, "Head", BONES[0].1);
    over_head_for_4(&mut at, true, None);
    assert_eq!(at[4], Some(BONES[0].1));
}
