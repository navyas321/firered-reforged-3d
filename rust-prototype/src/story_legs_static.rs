//! A static check of every leg of the play test against the data the game ships (no game is started): the legs K03 to K20 and S01 to S03 have
//! never been played at the published pin, and a leg that stops costs a PC run. The route of a leg is the acts of its beats (`story_smoke::chain`,
//! cut into legs by `playtest-route.json`'s `end` beats); each leg starts from its made state, which stands the player on `makes.place`'s map
//! (state_maker.rs: that map's spawn cell). For every leg the check walks the acts in order and says, by leg and beat:
//! - a map an act names is no map of world.json;
//! - a cell an act names, or the spawn a made state stands on, is not a cell to stand on (`Map::terrain_walkable`);
//! - there is no way over the world's own movement rules (`route::route`: warps, map edges, doors, ledges, people and props in the way) from where the
//!   player stands to the map or cell the act names;
//! - a person or sign an act talks to, meets or reads is on no such map (an npc or a sign whose script ends so, or one of the game's own people in
//!   own-scenes.json);
//! - a leg's made state stands the player on another map than the one the leg before it leaves the player on (so the leg's first act would start from
//!   a place the real run never reaches).
//! What it does not read: a way that needs a script's help (a gate a flag opens, a lift, a ferry; the walk is a plain one) is reported as a fault only
//! when the plain world has no way, and a leg whose act is a `Sail` or a `Ferry` starts the next walk from where that act names.
#[cfg(test)]
mod tests {
    use super::super::story_route::route as legs_file;
    use super::super::story_smoke::{chain, Act};
    use firered_native_prototype::route::{route, step, At};
    use firered_native_prototype::{Cell, World};

    /// One leg as the check reads it: its id, the map its made state stands on, and the acts of its beats, each with its beat's name.
    struct Leg<'a> {
        id: String,
        place: Option<String>,
        acts: Vec<(&'a str, Act)>,
    }

    fn norm(s: &str) -> String {
        s.chars().filter(|c| *c != '_').flat_map(char::to_lowercase).collect()
    }

    /// Where the player stands after the plain walk `way` from `at`.
    fn walked(world: &World, at: &At, way: &[Cell]) -> Option<At> {
        way.iter().try_fold(at.clone(), |at, d| step(world, &at, *d))
    }

    fn stand(world: &World, map: &str, cell: Cell) -> At {
        At { map: map.to_string(), cell, elevation: world.map(map).elevation(cell) }
    }

    /// The faults of every leg, each as "<leg> <beat>: <what>", and the legs that read clean.
    fn check(world: &World, legs: &[Leg], own: &[(String, String)]) -> (Vec<String>, Vec<String>) {
        let (mut faults, mut clean) = (Vec::new(), Vec::new());
        // Where the leg before leaves the player: the map and cell, when the walk says.
        let mut left: Option<At> = None;
        for leg in legs {
            let before = faults.len();
            let mut at: Option<At> = None;
            if let Some(place) = &leg.place {
                match world.maps.iter().find(|m| &m.id == place) {
                    None => faults.push(format!("{} made state: {place} is no map", leg.id)),
                    Some(m) if !m.terrain_walkable(m.spawn) => faults.push(format!("{} made state: {place}'s spawn {:?} is not a cell to stand on", leg.id, m.spawn)),
                    Some(m) => at = Some(stand(world, place, m.spawn)),
                }
                if let Some(l) = &left {
                    if &l.map != place {
                        faults.push(format!("{} made state: stands on {place}, the leg before it leaves the player on {}", leg.id, l.map));
                    }
                }
            }
            for (beat, act) in &leg.acts {
                let map_of = |map: &str, faults: &mut Vec<String>| -> bool {
                    let there = world.maps.iter().any(|m| m.id == map);
                    if !there {
                        faults.push(format!("{} {beat}: {map} is no map", leg.id));
                    }
                    there
                };
                // Walk to the map (to the cell, or anywhere on it).
                let mut go = |map: &str, cell: Option<Cell>, at: &mut Option<At>, faults: &mut Vec<String>| {
                    let m = world.map(map);
                    if let Some(c) = cell {
                        if !m.terrain_walkable(c) {
                            faults.push(format!("{} {beat}: {map} {c:?} is not a cell to stand on", leg.id));
                            *at = None;
                            return;
                        }
                    }
                    match at.take() {
                        Some(from) => match route(world, &from, map, cell) {
                            Some(way) => *at = walked(world, &from, &way),
                            None => {
                                faults.push(format!("{} {beat}: no way on foot from {} {:?} to {map} {cell:?}", leg.id, from.map, from.cell));
                                *at = cell.map(|c| stand(world, map, c));
                            }
                        },
                        None => *at = Some(stand(world, map, cell.unwrap_or(m.spawn))),
                    }
                };
                let person = |map: &str, who: &str, faults: &mut Vec<String>| {
                    let m = world.map(map);
                    let ends = |s: &str| s.ends_with(who);
                    let (npc, sign) = (m.npcs.iter().any(|p| ends(&p.script)), m.signs.iter().any(|p| ends(&p.script)));
                    if !npc && !sign && !own.iter().any(|(m2, id)| m2 == map && norm(id) == norm(who)) {
                        faults.push(format!("{} {beat}: {who} is no person or sign of {map}", leg.id));
                    }
                };
                match *act {
                    Act::Go(map, cell) | Act::Sprint(map, cell) => {
                        if map_of(map, &mut faults) {
                            go(map, cell.map(|(x, y)| Cell(x, y)), &mut at, &mut faults);
                        } else {
                            at = None;
                        }
                    }
                    Act::Talk(map, who) | Act::Meet(map, who) | Act::Read(map, who) => {
                        if map_of(map, &mut faults) {
                            go(map, None, &mut at, &mut faults);
                            person(map, who, &mut faults);
                        } else {
                            at = None;
                        }
                    }
                    Act::Unlock(_, _, map, who) => {
                        if map_of(map, &mut faults) {
                            go(map, None, &mut at, &mut faults);
                            if let Some(who) = who {
                                person(map, who, &mut faults);
                            }
                        } else {
                            at = None;
                        }
                    }
                    Act::Heal(map) | Act::Train(map, ..) | Act::Push(map) => {
                        if map_of(map, &mut faults) {
                            go(map, None, &mut at, &mut faults);
                        } else {
                            at = None;
                        }
                    }
                    // The sea and the ferry leave the plain world: the next walk starts from the map they name.
                    Act::Sail(map, _) => {
                        map_of(map, &mut faults);
                        at = None;
                    }
                    Act::Ferry(map, who, _) => {
                        if map_of(map, &mut faults) {
                            go(map, None, &mut at, &mut faults);
                            person(map, who, &mut faults);
                        }
                        at = None;
                    }
                    _ => {}
                }
            }
            // A leg that ends where the walk lost track of the player leaves nothing to compare.
            left = at;
            if faults.len() == before {
                clean.push(leg.id.clone());
            }
        }
        (faults, clean)
    }

    fn own_people() -> Vec<(String, String)> {
        let own: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(std::path::Path::new(firered_native_prototype::PROJECT_ROOT).join("own-scenes.json")).expect("own-scenes.json cannot be read")).expect("own-scenes.json is not JSON");
        own["people"].as_array().expect("people").iter().map(|p| (p["map"].as_str().unwrap().to_string(), p["id"].as_str().unwrap().to_string())).collect()
    }

    fn world() -> World {
        World::load(&firered_native_prototype::game_data("world.json")).expect("world.json")
    }

    /// The check's own test: a made route with one fault of each kind, against the real world.
    #[test]
    fn the_check_names_each_kind_of_fault_on_a_made_route() {
        let world = world();
        let own = own_people();
        let pallet = world.maps.iter().find(|m| m.id == "pallet_town").expect("pallet_town");
        // A cell that is no cell of the map at all (far outside it) is not one to stand on.
        let far = (pallet.spawn.0 + 10_000, pallet.spawn.1 + 10_000);
        let good = [("b", Act::Go("pallet_town", None)), ("b", Act::Go("route1", None)), ("b", Act::Talk("pallet_town", "Oak"))];
        let legs = vec![
            Leg { id: "OK".into(), place: Some("pallet_town".into()), acts: good.to_vec() },
            Leg { id: "START".into(), place: Some("route1".into()), acts: vec![] },
            Leg { id: "NOMAP".into(), place: Some("pallet_town".into()), acts: vec![("b", Act::Go("no_such_map", None))] },
            Leg { id: "CELL".into(), place: Some("pallet_town".into()), acts: vec![("b", Act::Go("pallet_town", Some(far)))] },
            Leg { id: "WAY".into(), place: Some("pallet_town".into()), acts: vec![("b", Act::Go("cinnabar_island", None))] },
            Leg { id: "WHO".into(), place: Some("pallet_town".into()), acts: vec![("b", Act::Talk("pallet_town", "Nobody At All"))] },
            Leg { id: "SPAWN".into(), place: Some("no_such_place".into()), acts: vec![] },
        ];
        let (faults, clean) = check(&world, &legs, &own);
        let of = |id: &str| faults.iter().filter(|f| f.starts_with(&format!("{id} "))).cloned().collect::<Vec<_>>();
        assert_eq!(clean, ["OK"], "only the leg with no fault reads clean; faults: {faults:#?}");
        assert!(of("NOMAP").iter().any(|f| f.contains("no_such_map is no map")), "{faults:#?}");
        assert!(of("CELL").iter().any(|f| f.contains("is not a cell to stand on")), "{faults:#?}");
        assert!(of("WAY").iter().any(|f| f.contains("no way on foot from pallet_town")), "{faults:#?}");
        assert!(of("WHO").iter().any(|f| f.contains("Nobody At All is no person or sign of pallet_town")), "{faults:#?}");
        assert!(of("SPAWN").iter().any(|f| f.contains("no_such_place is no map")), "{faults:#?}");
        assert!(of("START").iter().any(|f| f.contains("stands on route1")), "{faults:#?}");
    }

    /// Every leg of the file, K01 to P15: its acts against the world. The faults are listed by leg and beat; none may stand.
    #[test]
    fn every_leg_s_route_reads_clean_against_the_data_the_game_ships() {
        let world = world();
        let own = own_people();
        let file = legs_file();
        let chain = chain();
        let names: Vec<&str> = chain.iter().map(|b| b.name).collect();
        let spans = file.spans(&names).unwrap_or_else(|e| panic!("{e}"));
        let legs: Vec<Leg> = spans
            .iter()
            .map(|s| {
                let leg = &file.legs[s.leg];
                Leg {
                    id: leg.id.clone(),
                    place: leg.makes.place.as_ref().map(|p| p.map.clone()),
                    acts: chain[s.first..=s.last].iter().flat_map(|b| b.acts.iter().map(move |a| (b.name, *a))).collect(),
                }
            })
            .collect();
        let (faults, clean) = check(&world, &legs, &own);
        println!("legs clean: {}", clean.join(" "));
        assert!(faults.is_empty(), "legs clean: {}\nfaults:\n{}", clean.join(" "), faults.join("\n"));
    }
}
