//! The ITEMFINDER's search (BL-3258 R-9): where the nearest hidden item is and how strongly the ITEMFINDER answers. Rules only: the
//! game plays the dings, turns RED and says the lines (itemfinder_scene.rs).
//!
//! Source (pokefirered at the pin): item_use.c ItemUseOutOfBattle_Itemfinder (330); itemfinder.c ItemUseOnFieldCB_Itemfinder (131),
//! HiddenItemIsWithinRangeOfPlayer, SetUnderfootHiddenItem, SetNormalHiddenItem, HiddenItemAtPos, HiddenItemInConnectedMapAtPos,
//! FindHiddenItemsInConnectedMaps, RegisterHiddenItemRelativeCoordsIfCloser, GetPlayerDirectionTowardsHiddenItem; the lines are
//! gText_ItemfinderResponding, gText_ItemfinderShakingWildly and gText_NopeTheresNoResponse (strings.c 190-192).
//!
//! A hidden item whose flag is clear counts. One underfoot (the cell RED stands on) answers at once, three dings and the shaking line,
//! and RED digs it up (EventScript_ItemfinderDigUpUnderfootItem). Any other within 7 cells either side and 5 up or down answers, the
//! nearest one (the sum of the two distances; a tie goes to the one lower on the screen, then the one further down the list), also
//! across a map connection. Four dings when it is within 3 cells along its longer axis (or on his own cell), two otherwise.
use crate::actors::Data;
use crate::{Cell, HiddenItem, World};

/// What the ITEMFINDER found.
#[derive(Clone, Debug, PartialEq)]
pub enum Response {
    /// "...Nope! There's no response."
    None,
    /// An item buried around here: how far away (to the east and to the south, in cells), and how many dings.
    Near { dx: i32, dy: i32, dings: u8 },
    /// An item buried underfoot, to be dug up.
    Underfoot(HiddenItem),
}

pub const NO_RESPONSE: &str = "... ... ... ...Nope!\nThere's no response.";
pub const RESPONDING: [&str; 2] = ["Huh?\nThe ITEMFINDER's responding!", "There's an item buried around here!"];
pub const SHAKING: [&str; 3] = ["Oh!\nThe ITEMFINDER's shaking wildly!", "There's an item buried underfoot!", "... ... ... ... ... ..."];

/// The dings of an answer, a ding every 25 frames (Task_ItemfinderResponseSoundsAndAnims).
pub const DING_FRAMES: u32 = 25;

/// RegisterHiddenItemRelativeCoordsIfCloser: the nearest (|dx| + |dy|) wins; on a tie the one with the smaller |dy|, and with
/// equal |dy| the one with the larger dy than the kept one's.
fn register(best: &mut Option<(i32, i32)>, dx: i32, dy: i32) {
    let Some((kx, ky)) = *best else {
        *best = Some((dx, dy));
        return;
    };
    let (dx2, dy2, dx3, dy3) = (kx.abs(), ky.abs(), dx.abs(), dy.abs());
    if dx2 + dy2 > dx3 + dy3 || (dx2 + dy2 == dx3 + dy3 && (dy2 > dy3 || (dy2 == dy3 && ky < dy))) {
        *best = Some((dx, dy));
    }
}

/// HiddenItemAtPos: a hidden item that is not underfoot and whose flag is clear stands at the cell.
fn hidden_at(hidden: &[HiddenItem], at: Cell, flag: &dyn Fn(u16) -> bool) -> bool {
    hidden.iter().find(|h| h.at == at).is_some_and(|h| !h.underfoot && !flag(h.flag))
}

/// ItemUseOnFieldCB_Itemfinder's search from the cell `at` of `map`. `flag` reads a flag by number.
pub fn search(world: &World, actors: &Data, map: &str, at: Cell, flag: &dyn Fn(u16) -> bool) -> Response {
    let mut best: Option<(i32, i32)> = None;
    if let Some(m) = actors.maps.get(map) {
        for h in &m.hidden {
            if flag(h.flag) || world.laid.as_deref().is_some_and(|laid| !laid.one_ground(map, at, h.at)) {
                continue;
            }
            let (dx, dy) = (h.at.0 - at.0, h.at.1 - at.1);
            if h.underfoot {
                if (dx, dy) == (0, 0) {
                    return Response::Underfoot(h.clone());
                }
            } else if (-7..=7).contains(&dx) && (-5..=5).contains(&dy) {
                register(&mut best, dx, dy);
            }
        }
    }
    // FindHiddenItemsInConnectedMaps: the cells of the window that lie outside this map, in the neighbour the map connects to there.
    let (w, h) = (world.map(map).width() as i32, world.map(map).height() as i32);
    for cx in at.0 - 7..=at.0 + 7 {
        for cy in at.1 - 5..=at.1 + 5 {
            if cx >= 0 && cx < w && cy >= 0 && cy < h {
                continue;
            }
            if let Some((other, cell)) = world.destination(map, Cell(cx, cy)) {
                if other != map && actors.maps.get(&other).is_some_and(|m| hidden_at(&m.hidden, cell, flag)) {
                    register(&mut best, cx - at.0, cy - at.1);
                }
            }
        }
    }
    let Some((dx, dy)) = best else { return Response::None };
    // SetNormalHiddenItem: the response strengthens with the nearness along the longer axis.
    let far = if dx.abs() > dy.abs() { dx.abs() > 3 } else { dy.abs() > 3 };
    Response::Near { dx, dy, dings: if (dx, dy) != (0, 0) && far { 2 } else { 4 } }
}

/// The way an arrow would point (GetPlayerDirectionTowardsHiddenItem, the direction the arrow flies): along the longer axis, down
/// or up on a tie. None when the item is on his own cell.
pub fn toward(dx: i32, dy: i32) -> Option<Cell> {
    if (dx, dy) == (0, 0) {
        None
    } else if dx.abs() > dy.abs() {
        Some(if dx < 0 { crate::WEST } else { crate::EAST })
    } else {
        Some(if dy < 0 { crate::NORTH } else { crate::SOUTH })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_wins_and_a_tie_goes_to_the_one_lower_down() {
        let mut best = None;
        register(&mut best, 5, 1);
        register(&mut best, -2, 2);
        assert_eq!(best, Some((-2, 2)));
        // The same distance: the smaller |dy| wins, then the one further down.
        register(&mut best, 4, 0);
        assert_eq!(best, Some((4, 0)));
        register(&mut best, 0, -4);
        assert_eq!(best, Some((4, 0)));
        let mut best = Some((3, -1));
        register(&mut best, 3, 1);
        assert_eq!(best, Some((3, 1)));
    }

    #[test]
    fn the_arrow_points_along_the_longer_axis() {
        assert_eq!(toward(0, 0), None);
        assert_eq!(toward(-4, 2), Some(crate::WEST));
        assert_eq!(toward(4, -2), Some(crate::EAST));
        assert_eq!(toward(1, -3), Some(crate::NORTH));
        assert_eq!(toward(2, 2), Some(crate::SOUTH));
        assert_eq!(toward(-2, -2), Some(crate::NORTH));
    }

    /// The search on real maps from the data: VIRIDIAN FOREST's hidden items answer by distance and not once found, and
    /// VIRIDIAN GYM's underfoot one answers only on its own cell.
    #[test]
    fn the_itemfinder_answers_on_the_real_maps_by_distance_and_by_flag() {
        let world = World::load(&crate::game_data("world.json")).unwrap();
        let actors = Data::source();
        let forest = &actors.maps["viridian_forest"];
        let h = forest.hidden.iter().find(|h| !h.underfoot).cloned().expect("the forest hides items");
        let only_it = |f: u16| f != h.flag;
        let from = |dx: i32, dy: i32, flag: &dyn Fn(u16) -> bool| search(&world, &actors, "viridian_forest", Cell(h.at.0 + dx, h.at.1 + dy), flag);
        assert_eq!(from(0, 0, &only_it), Response::Near { dx: 0, dy: 0, dings: 4 });
        // To its west and north: it is east and south of him (dx, dy are the item's); within 3 cells four dings, further two.
        assert_eq!(from(-2, -1, &only_it), Response::Near { dx: 2, dy: 1, dings: 4 });
        assert_eq!(from(-3, 5, &only_it), Response::Near { dx: 3, dy: -5, dings: 2 });
        assert_eq!(from(5, 2, &only_it), Response::Near { dx: -5, dy: -2, dings: 2 });
        // Out of range, either way, and once found.
        assert_eq!(from(8, 0, &only_it), Response::None);
        assert_eq!(from(0, 6, &only_it), Response::None);
        assert_eq!(from(0, 0, &|_| true), Response::None, "every flag set: 'Nope!'");
        assert!(matches!(from(0, 0, &|_| false), Response::Near { .. }));
        // Underfoot: only on its own cell, and not once dug up.
        let gym = &actors.maps["viridian_gym"];
        let u = gym.hidden.iter().find(|h| h.underfoot).cloned().expect("the gym hides one underfoot");
        let at = |dx: i32, flag: &dyn Fn(u16) -> bool| search(&world, &actors, "viridian_gym", Cell(u.at.0 + dx, u.at.1), flag);
        assert_eq!(at(0, &|_| false), Response::Underfoot(u.clone()));
        assert!(!matches!(at(1, &|_| false), Response::Underfoot(_)), "one cell over it is the nearby answer, not the digging");
        assert!(!matches!(at(0, &|f| f == u.flag), Response::Underfoot(_)));
    }
}
