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

/// `collision` with the player's field moves on, as the game reads them. SURF is begun from land of height 3 (`kept`, `Game::elevation`) at the water he faces
/// when that is what `surf::facing` answers `Ask::Surf` for: the cell is water to surf on (`Map::water`, not fast water, not the waterfall, nobody on it) and
/// only the elevation stops a walker there (`Collision::Elevation`); water walled by its own bits is never surfable. A surfer then moves by plain `collision`
/// (the water cell to the next, and ashore as `Game::stop_surfing` lets him: CanStopSurfing, land of height 3 with no object of height 0 or 3). CUT or ROCK SMASH
/// make the tree or the rock on the cell he faces none. Any other object, wall, ledge or edge stays what `collision` says.
#[allow(clippy::too_many_arguments)]
pub fn collision_with(world: &World, id: &str, p: Cell, elevation: u8, kept: u8, d: Cell, can: Abilities, surfing: bool) -> Collision {
    let base = collision(world, id, p, elevation, d);
    let Some((target, q)) = world.destination(id, p.offset(d)) else { return base };
    let m = world.map(&target);
    let here: Vec<_> = m.npcs.iter().filter(|n| n.claims(q)).collect();
    if can.surf && !surfing && kept == crate::surf::LAND && base == Collision::Elevation && m.water(q) && m.behavior(q) != crate::surf::MB_FAST_WATER && here.is_empty() {
        return Collision::None;
    }
    // Game::stop_surfing (surf.rs, CanStopSurfing): only land of height 3 with no object of height 0 or 3 on it.
    if can.surf && surfing && base == Collision::Elevation && m.elevation(q) == 3 && !m.water(q) && !m.npcs.iter().any(|n| n.claims(q) && (n.elevation == 0 || n.elevation == 3)) {
        return Collision::None;
    }
    if base == Collision::Npc
        && !here.is_empty()
        && here.iter().all(|n| (can.cut && n.script == "EventScript_CutTree") || (can.rock_smash && n.script == "EventScript_RockSmash"))
    {
        return Collision::None;
    }
    base
}

fn e_or(current: u8, cell: u8) -> u8 {
    if cell == 0 || cell == 15 { current } else { cell }
}

/// Where the player stands: the map, his cell, his elevation, and whether he surfs.
type Stand = (String, Cell, u8, bool);

/// Where one press of `d` leaves the player (None when it does not move him). A ledge is jumped: he lands two cells on when that cell is walkable.
fn press(world: &World, (id, at, elevation, surfing): &Stand, d: Cell, can: Abilities) -> Option<Stand> {
    let arrive = |target: String, q: Cell| -> Stand {
        let m = world.map(&target);
        let on_water = can.surf && m.water(q) && !m.npcs.iter().any(|n| n.claims(q));
        let e = e_or(*elevation, m.elevation(q));
        (target, q, e, on_water)
    };
    // The elevation a step is checked against is FireRed's currentElevation, from the game's own rule (step_elevation, also Game::collision_elevation).
    let checked = |map: &str, cell: Cell| crate::step_elevation(world, map, cell, *elevation);
    match collision_with(world, id, *at, checked(id, *at), *elevation, d, can, *surfing) {
        Collision::None => {
            let (target, q) = world.destination(id, at.offset(d))?;
            Some(arrive(target, q))
        }
        // The jump (Game::advance): two cells on, and the landing must be walkable; nothing else about it is looked at.
        Collision::Ledge => {
            let (target, q) = world.destination(id, at.offset(Cell(d.0 * 2, d.1 * 2)))?;
            if !world.map(&target).walkable(q) {
                return None;
            }
            Some(arrive(target, q))
        }
        _ => None,
    }
}

/// Every (map, cell) the player can walk to from `from`; a warp cell is reached and not left (the way through it is the warp's own).
pub fn reach(world: &World, from: (&str, Cell), can: Abilities) -> HashSet<(String, Cell)> {
    let start: Stand = (from.0.to_string(), from.1, e_or(0, world.map(from.0).elevation(from.1)), false);
    let mut seen: HashSet<Stand> = HashSet::new();
    let mut queue = VecDeque::new();
    seen.insert(start.clone());
    queue.push_back(start);
    while let Some(here) = queue.pop_front() {
        if (here.0 != from.0 || here.1 != from.1) && world.map(&here.0).warps.iter().any(|w| w.at == here.1) {
            continue;
        }
        for d in DIRS {
            if let Some(next) = press(world, &here, d, can) {
                if seen.insert(next.clone()) {
                    queue.push_back(next);
                }
            }
        }
    }
    seen.into_iter().map(|(id, p, _, _)| (id, p)).collect()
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

/// The rig has an effect on the canyon and changes nothing it does not name: with no move it answers what `collision` does at every cell and way of the three
/// maps; with the moves it differs only where the cell faced is water (SURF, begun where `surf::facing` says Ask::Surf), holds a tree or a rock (CUT, ROCK SMASH), or a surfer comes ashore; and on the
/// canyon the moves reach no cell the walker cannot (482 against 482).
#[test]
fn the_rig_with_no_moves_is_collision_and_the_moves_open_only_what_they_name() {
    let world = world();
    for source in ["SevenIsland_SevaultCanyon_Entrance", "SevenIsland_SevaultCanyon", "SevenIsland_SevaultCanyon_TanobyKey"] {
        let id = id_of(&world, source);
        let m = world.map(&id);
        for y in 0..m.height() as i32 {
            for x in 0..m.width() as i32 {
                let p = Cell(x, y);
                for d in DIRS {
                    for e in [0u8, 3] {
                        for surfing in [false, true] {
                            let checked = crate::step_elevation(&world, &id, p, e);
                            let plain = collision(&world, &id, p, checked, d);
                            assert_eq!(collision_with(&world, &id, p, checked, e, d, Abilities::default(), surfing), plain, "{source} {p:?} {d:?}: no moves must be `collision`");
                            let checked = crate::step_elevation(&world, &id, p, e);
                            let with = collision_with(&world, &id, p, checked, e, d, Abilities::ALL, surfing);
                            if with != plain {
                                let (target, q) = world.destination(&id, p.offset(d)).unwrap();
                                let tm = world.map(&target);
                                let tree_or_rock = tm.npcs.iter().any(|n| n.claims(q) && (n.script == "EventScript_CutTree" || n.script == "EventScript_RockSmash"));
                                let ashore = surfing && plain == Collision::Elevation && !tm.water(q) && tm.elevation(q) == 3;
                                assert!(with == Collision::None && (tm.water(q) || tree_or_rock || ashore), "{source} {p:?} {d:?}: {plain:?} became {with:?} at {q:?}");
                                // The surf start is the game's own answer: `surf::facing` says Ask::Surf exactly where the rig lets him step on to the water.
                                if !surfing && e == 3 && tm.water(q) {
                                    let mut game = Game::new(&world, &id);
                                    (game.position, game.facing, game.elevation) = (p, d, e);
                                    assert!(crate::surf::facing(&world, &game) == Some(crate::surf::Ask::Surf), "{source} {p:?} {d:?}: the rig opens the water at {q:?} and the game does not ask SURF");
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    let entrance = id_of(&world, "SevenIsland_SevaultCanyon_Entrance");
    let canyon = id_of(&world, "SevenIsland_SevaultCanyon");
    let start = world.map(&entrance).spawn;
    let on_foot = reach(&world, (&entrance, start), Abilities::default());
    let with_moves = reach(&world, (&entrance, start), Abilities::ALL);
    assert!(on_foot.is_subset(&with_moves), "a player with the moves reaches everything a walker does");
    let count = |set: &HashSet<(String, Cell)>| set.iter().filter(|(id, _)| *id == canyon).count();
    // With the game's own rules (surf::facing, stop_surfing, the jump) the moves open nothing more on this data: the canyon's way in to Tanoby Key is open to a
    // walker from the Entrance's start (the row's premise, that it needs SURF and CUT, does not hold).
    assert_eq!((count(&with_moves), count(&on_foot)), (482, 482), "the cells of the canyon reached with and without the moves");
    let key_warp = world.map(&canyon).warps.iter().find(|w| w.map == id_of(&world, "SevenIsland_SevaultCanyon_TanobyKey")).unwrap().at;
    assert!(on_foot.contains(&(canyon.clone(), key_warp)), "a walker with no move reaches the canyon's warp to Tanoby Key {key_warp:?}");
}
