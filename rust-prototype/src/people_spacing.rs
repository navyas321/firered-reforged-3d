//! Two people standing close are drawn a little apart (common issue C35).
//!
//! Let's Go's people are bodies about a cell wide, where FireRed's sprites are narrower: two people standing on
//! cells that touch overlap on screen. When two standing people's drawn bodies come within half a cell of each
//! other, each is eased away from the other, by at most a quarter cell, so the gap between the bodies is half a cell
//! again. Only where a person is DRAWN moves: collision, the cells they stand on, who the player talks to and every
//! script keep FireRed's own cells (`Actors::displayed` is what the rest of the game asks; only the model of a
//! person, and the marks above it, ask `Actors::displayed_apart`).
use std::collections::HashMap;

/// How wide a person's drawn body is, in cells.
pub const BODY: f32 = 1.0;
/// Bodies closer than this (the gap between them, not the distance between their middles) are eased apart.
pub const NEAR: f32 = 0.5;
/// The most a person is eased, in cells.
pub const EASE_MAX: f32 = 0.25;

/// Where each of the standing people (`id`, drawn position in cells) is drawn: the same place, or eased away from the
/// people who stand too close. Every pair is judged on the places given (not on places already eased), and a person
/// pushed by several is moved by the sum of the pushes, never more than `EASE_MAX` in all.
pub fn eased_apart(people: &[(u16, [f32; 2])]) -> HashMap<u16, [f32; 2]> {
    let mut push: HashMap<u16, [f32; 2]> = people.iter().map(|&(id, _)| (id, [0., 0.])).collect();
    for (i, &(a, pa)) in people.iter().enumerate() {
        for &(b, pb) in &people[i + 1..] {
            let (dx, dz) = (pb[0] - pa[0], pb[1] - pa[1]);
            let distance = dx.hypot(dz);
            let gap = distance - BODY;
            if gap >= NEAR {
                continue;
            }
            // Two in the very same place are parted along the cells' own east-west line, the lower id to the west.
            let (ux, uz) = if distance > 1e-4 { (dx / distance, dz / distance) } else { (1., 0.) };
            let each = ((NEAR - gap) / 2.).min(EASE_MAX);
            let pa_push = push.entry(a).or_default();
            pa_push[0] -= ux * each;
            pa_push[1] -= uz * each;
            let pb_push = push.entry(b).or_default();
            pb_push[0] += ux * each;
            pb_push[1] += uz * each;
        }
    }
    people
        .iter()
        .map(|&(id, p)| {
            let mut d = push[&id];
            let length = d[0].hypot(d[1]);
            if length > EASE_MAX {
                d = [d[0] / length * EASE_MAX, d[1] / length * EASE_MAX];
            }
            (id, [p[0] + d[0], p[1] + d[1]])
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actors::{self, Data, Kind};

    fn spread(before: &[(u16, [f32; 2])]) -> HashMap<u16, [f32; 2]> {
        eased_apart(before)
    }

    #[test]
    fn people_a_cell_apart_are_eased_a_quarter_cell_each_and_people_two_apart_stay() {
        let near = spread(&[(1, [3., 3.]), (2, [4., 3.])]);
        assert_eq!(near[&1], [2.75, 3.]);
        assert_eq!(near[&2], [4.25, 3.]);
        let far = spread(&[(1, [3., 3.]), (2, [5., 3.])]);
        assert_eq!(far[&1], [3., 3.]);
        assert_eq!(far[&2], [5., 3.]);
        let corner = spread(&[(1, [3., 3.]), (2, [4., 4.])]);
        assert!(corner[&1][0] < 3. && corner[&2][0] > 4., "people at a corner part a little: {corner:?}");
        let between = spread(&[(1, [3., 3.]), (2, [3.5, 3.])]);
        assert!((between[&1][0] - 2.75).abs() < 1e-6 && (between[&2][0] - 3.75).abs() < 1e-6, "no more than a quarter cell each");
        let same = spread(&[(7, [2., 2.]), (9, [2., 2.])]);
        assert!(same[&7][0] < same[&9][0], "two on one spot are parted");
    }

    #[test]
    fn a_person_pushed_by_two_is_moved_no_more_than_a_quarter_cell() {
        let crowd = spread(&[(1, [3., 3.]), (2, [4., 3.]), (3, [2., 3.])]);
        for (id, p) in &crowd {
            let from = [[3., 3.], [4., 3.], [2., 3.]][*id as usize - 1];
            assert!((p[0] - from[0]).hypot(p[1] - from[1]) <= EASE_MAX + 1e-6, "{id} moved too far: {p:?}");
        }
    }

    /// On every map, the people who stand (a type that does not walk) on the cells the game puts them on: the pairs this rule moves.
    /// Prints them (cargo test -- --nocapture); the same list is in the pull request.
    #[test]
    fn on_every_map_the_pairs_it_moves_move_little_and_never_closer() {
        let data = Data::source();
        let mut names: Vec<&String> = data.maps.keys().collect();
        names.sort();
        let mut moved: Vec<String> = Vec::new();
        for name in names {
            let map = &data.maps[name];
            let standing: Vec<(u16, [f32; 2])> = map
                .objects
                .iter()
                .filter(|o| o.movement != 0x4c && matches!(actors::kind(o.movement), Kind::Stand | Kind::Look { .. }))
                .map(|o| (o.local_id, [o.at.0 as f32, o.at.1 as f32]))
                .collect();
            let eased = eased_apart(&standing);
            for (i, &(a, pa)) in standing.iter().enumerate() {
                for &(b, pb) in &standing[i + 1..] {
                    let (ea, eb) = (eased[&a], eased[&b]);
                    let before = (pb[0] - pa[0]).hypot(pb[1] - pa[1]);
                    let after = (eb[0] - ea[0]).hypot(eb[1] - ea[1]);
                    // A pair with a third person beside it is pushed by both of them; only a pair alone is judged.
                    let alone = standing.iter().all(|&(c, pc)| {
                        c == a || c == b || ((pc[0] - pa[0]).hypot(pc[1] - pa[1]) >= BODY + NEAR && (pc[0] - pb[0]).hypot(pc[1] - pb[1]) >= BODY + NEAR)
                    });
                    if alone {
                        assert!(after >= before - 1e-4, "{name}: {a} and {b} drawn closer: {before} to {after}");
                    }
                    if before < BODY + NEAR {
                        moved.push(format!("{name}: {a} ({},{}) and {b} ({},{})", pa[0], pa[1], pb[0], pb[1]));
                    }
                }
            }
            for &(id, p) in &standing {
                let e = eased[&id];
                assert!((e[0] - p[0]).hypot(e[1] - p[1]) <= EASE_MAX + 1e-5, "{name}: {id} eased more than a quarter cell");
            }
        }
        println!("{} pairs moved:\n{}", moved.len(), moved.join("\n"));
    }
}
