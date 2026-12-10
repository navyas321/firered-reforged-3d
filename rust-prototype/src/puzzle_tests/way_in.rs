//! The way in to Tanoby Key on foot, with the field moves the route may use. FireRed's Sevault Canyon (data/maps/SevenIsland_SevaultCanyon) is entered from
//! its Entrance map (the canyon's left connection, offset -20) and its warp at (7, 17) leads to Tanoby Key (warp_def 0, to (7, 13)); on the way a player may
//! SURF on water (field_control_avatar.c GetInteractedWaterScript: the water he faces, EventScript_UseSurf) and CUT a tree (EventScript_CutTree) or ROCK SMASH
//! a rock (EventScript_RockSmash) that stands in the way: each is an object that blocks `collision` until the move removes it. `collision` itself knows none of
//! the moves (the boulder solver's rig walks with it as it is), so this rig wraps it: `collision_with` answers what `collision` answers, except where a move the
//! player has takes the block away, and nowhere else.
use super::*;
use std::collections::{HashSet, VecDeque};

const DIRS: [Cell; 4] = [NORTH, SOUTH, EAST, WEST];

/// The field moves the player has (and may use wherever the game lets him: the badges and the team Pokemon are the field moves' own tests, hm_census.rs).
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Abilities {
    pub surf: bool,
    pub cut: bool,
    pub rock_smash: bool,
}

impl Abilities {
    pub const ALL: Abilities = Abilities { surf: true, cut: true, rock_smash: true };
}

/// `collision` with the player's field moves on: SURF makes the water he faces no collision (a surfer also swims on from one water cell to the next), and CUT or
/// ROCK SMASH make the tree or the rock on the cell he faces none; any other object, wall, ledge or edge stays what `collision` says.
pub fn collision_with(world: &World, id: &str, p: Cell, elevation: u8, d: Cell, can: Abilities) -> Collision {
    let base = collision(world, id, p, elevation, d);
    let Some((target, q)) = world.destination(id, p.offset(d)) else { return base };
    let m = world.map(&target);
    let here: Vec<_> = m.npcs.iter().filter(|n| n.claims(q)).collect();
    match base {
        Collision::Impassable if can.surf && m.water(q) && here.is_empty() => Collision::None,
        Collision::Npc
            if !here.is_empty() && here.iter().all(|n| (can.cut && n.script == "EventScript_CutTree") || (can.rock_smash && n.script == "EventScript_RockSmash")) =>
        {
            Collision::None
        }
        _ => base,
    }
}

fn e_or(current: u8, cell: u8) -> u8 {
    if cell == 0 || cell == 15 { current } else { cell }
}

/// Where one press of `d` leaves the player who stands on `at` of map `id` at `elevation` (the map he is then on, his cell, his elevation), or None when it
/// does not move him. A ledge is jumped: he lands two cells on when that cell has no collision.
fn press(world: &World, id: &str, at: Cell, elevation: u8, d: Cell, can: Abilities) -> Option<(String, Cell, u8)> {
    match collision_with(world, id, at, elevation, d, can) {
        Collision::None => {
            let (target, q) = world.destination(id, at.offset(d))?;
            Some((target.clone(), q, e_or(elevation, world.map(&target).elevation(q))))
        }
        Collision::Ledge => {
            let (over, ledge) = world.destination(id, at.offset(d))?;
            if collision_with(world, &over, ledge, elevation, d, can) != Collision::None {
                return None;
            }
            let (target, q) = world.destination(&over, ledge.offset(d))?;
            Some((target.clone(), q, e_or(elevation, world.map(&target).elevation(q))))
        }
        _ => None,
    }
}

/// Every (map, cell) the player can walk to from `from`; a warp cell is reached and not left (the way through it is the warp's own).
pub fn reach(world: &World, from: (&str, Cell), can: Abilities) -> HashSet<(String, Cell)> {
    let start_elevation = e_or(0, world.map(from.0).elevation(from.1));
    let mut seen: HashSet<(String, Cell, u8)> = HashSet::new();
    let mut queue = VecDeque::new();
    seen.insert((from.0.to_string(), from.1, start_elevation));
    queue.push_back((from.0.to_string(), from.1, start_elevation));
    while let Some((id, p, e)) = queue.pop_front() {
        if (id != from.0 || p != from.1) && world.map(&id).warps.iter().any(|w| w.at == p) {
            continue;
        }
        for d in DIRS {
            if let Some(next) = press(world, &id, p, e, d, can) {
                if seen.insert(next.clone()) {
                    queue.push_back(next);
                }
            }
        }
    }
    seen.into_iter().map(|(id, p, _)| (id, p)).collect()
}

/// From the Entrance map's own start, with SURF, CUT and ROCK SMASH, the player reaches Sevault Canyon's warp to Tanoby Key at (7, 17): the way in is open to
/// a player who has the moves.
#[test]
fn the_way_in_to_tanoby_key_is_open_from_the_canyons_entrance() {
    let world = world();
    let entrance = id_of(&world, "SevenIsland_SevaultCanyon_Entrance");
    let canyon = id_of(&world, "SevenIsland_SevaultCanyon");
    let key = id_of(&world, "SevenIsland_SevaultCanyon_TanobyKey");
    let warp = world.map(&canyon).warps.iter().find(|w| w.map == key).expect("the canyon has a warp to Tanoby Key").at;
    assert_eq!(warp, Cell(7, 17), "the decomp's warp to Tanoby Key stands at (7, 17)");
    let start = world.map(&entrance).spawn;
    let seen = reach(&world, (&entrance, start), Abilities::ALL);
    assert!(seen.contains(&(canyon.clone(), warp)), "the canyon's warp to Tanoby Key {warp:?} is not reached from the Entrance's start {start:?} ({} cells reached)", seen.len());
}

/// The rig changes nothing it does not name: with no field move it answers exactly what `collision` does at every cell and way of the three maps, and with the
/// moves it differs only where the cell faced is water (SURF) or holds a tree or a rock (CUT, ROCK SMASH).
#[test]
fn the_rig_with_no_moves_is_collision_and_with_moves_differs_only_at_water_trees_and_rocks() {
    let world = world();
    for source in ["SevenIsland_SevaultCanyon_Entrance", "SevenIsland_SevaultCanyon", "SevenIsland_SevaultCanyon_TanobyKey"] {
        let id = id_of(&world, source);
        let m = world.map(&id);
        for y in 0..m.height() as i32 {
            for x in 0..m.width() as i32 {
                let p = Cell(x, y);
                for d in DIRS {
                    for e in [0u8, 3] {
                        let plain = collision(&world, &id, p, e, d);
                        assert_eq!(collision_with(&world, &id, p, e, d, Abilities::default()), plain, "{source} {p:?} {d:?}: no moves must be `collision`");
                        let with = collision_with(&world, &id, p, e, d, Abilities::ALL);
                        if with != plain {
                            let (target, q) = world.destination(&id, p.offset(d)).unwrap();
                            let tm = world.map(&target);
                            let tree_or_rock = tm.npcs.iter().any(|n| n.claims(q) && (n.script == "EventScript_CutTree" || n.script == "EventScript_RockSmash"));
                            assert!(with == Collision::None && (tm.water(q) || tree_or_rock), "{source} {p:?} {d:?}: {plain:?} became {with:?} at {q:?} with no water, tree or rock");
                        }
                    }
                }
            }
        }
    }
}
