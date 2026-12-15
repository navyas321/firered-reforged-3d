//! A static check of every leg of the play test against the data the game ships (no game is started): the legs K03 to K20 and S01 to S03 have
//! never been played at the published pin, and a leg that stops costs a PC run. The route of a leg is the acts of its beats (`story_smoke::chain`,
//! cut into legs by `playtest-route.json`'s `end` beats); each leg's made state (`makes.place`) stands the player on a map's spawn cell
//! (state_maker.rs), where the next leg starts. For every leg the check says, by leg and beat:
//! - a map an act names, or the map the made state stands on, is no map of world.json;
//! - a cell an act names, or the spawn the made state stands on, is not a cell to stand on (`Map::terrain_walkable`, the same test state_maker.rs asks);
//! - the map the made state stands on is not the map the leg's last act leaves the player on, so the next leg would start from a place the real run
//!   never reaches (an act that leaves the map by a ferry or by sea names no map after it and is not compared; a leg whose last beat has no acts
//!   ends where a script of the story carries the player after the last act (the Hall of Fame, the credits and home), which no act names, so
//!   that leg's place is checked as a cell to stand on and not against the last act).
//! Persons and signs are read by `story_order.rs`, and a walk's reach by the story smoke itself: a way a script opens (a lift, a ferry, a cut tree)
//! is no plain walk, so no plain-walk check is made here.
#[cfg(test)]
mod tests {
    use super::super::story_route::route as legs_file;
    use super::super::story_smoke::{chain, Act};
    use firered_native_prototype::{Cell, World};

    /// One leg as the check reads it: its id, the map its made state stands on, and the acts of its beats, each with its beat's name.
    struct Leg {
        id: String,
        place: Option<String>,
        acts: Vec<(&'static str, Act)>,
        /// The leg's last beat has no acts: a script carries the player on from the last act, so the made state's map is not the last act's.
        script_end: bool,
    }

    /// The faults of every leg, each as "<leg> <beat>: <what>", and the legs that read clean.
    fn check(world: &World, legs: &[Leg]) -> (Vec<String>, Vec<String>) {
        let (mut faults, mut clean) = (Vec::new(), Vec::new());
        for leg in legs {
            let before = faults.len();
            if let Some(place) = &leg.place {
                match world.maps.iter().find(|m| &m.id == place) {
                    None => faults.push(format!("{} made state: {place} is no map", leg.id)),
                    Some(m) if !m.terrain_walkable(m.spawn) => faults.push(format!("{} made state: {place}'s spawn {:?} is not a cell to stand on", leg.id, m.spawn)),
                    Some(_) => {}
                }
            }
            // The map the last act leaves the player on; None where the act leaves the map by sea or ferry.
            let mut left: Option<&str> = None;
            for (beat, act) in &leg.acts {
                let (map, cell, stays) = match *act {
                    Act::Go(map, cell) | Act::Sprint(map, cell) => (Some(map), cell.map(|(x, y)| Cell(x, y)), true),
                    Act::Clear(map, (x, y)) => (Some(map), Some(Cell(x, y)), true),
                    Act::Talk(map, _) | Act::Meet(map, _) | Act::Read(map, _) | Act::Heal(map) | Act::Train(map, ..) | Act::Push(map) | Act::Unlock(_, _, map, _) => (Some(map), None, true),
                    Act::Sail(map, _) | Act::Ferry(map, _, _) => (Some(map), None, false),
                    _ => (None, None, true),
                };
                let Some(map) = map else { continue };
                match world.maps.iter().find(|m| m.id == map) {
                    None => faults.push(format!("{} {beat}: {map} is no map", leg.id)),
                    Some(m) => {
                        if let Some(c) = cell {
                            if !m.terrain_walkable(c) {
                                faults.push(format!("{} {beat}: {map} {c:?} is not a cell to stand on", leg.id));
                            }
                        }
                    }
                }
                left = stays.then_some(map);
            }
            if let (Some(place), Some(left), false) = (&leg.place, left, leg.script_end) {
                if place != left {
                    faults.push(format!("{} made state: stands on {place}, the leg's last act leaves the player on {left}", leg.id));
                }
            }
            if faults.len() == before {
                clean.push(leg.id.clone());
            }
        }
        (faults, clean)
    }

    fn world() -> World {
        World::load(&firered_native_prototype::game_data("world.json")).expect("world.json")
    }

    /// The check's own test: a made route with one fault of each kind, against the real world.
    #[test]
    fn the_check_names_each_kind_of_fault_on_a_made_route() {
        let world = world();
        let pallet = world.maps.iter().find(|m| m.id == "pallet").expect("pallet");
        // A cell far outside the map is not one to stand on.
        let far = (pallet.spawn.0 + 10_000, pallet.spawn.1 + 10_000);
        let legs = vec![
            Leg { id: "OK".into(), place: Some("route1".into()), acts: vec![("b", Act::Go("pallet", None)), ("b", Act::Go("route1", None))], script_end: false },
            Leg { id: "NOMAP".into(), place: Some("pallet".into()), acts: vec![("b", Act::Go("no_such_map", None))], script_end: false },
            Leg { id: "CELL".into(), place: Some("pallet".into()), acts: vec![("b", Act::Go("pallet", Some(far)))], script_end: false },
            Leg { id: "PLACE".into(), place: Some("route1".into()), acts: vec![("b", Act::Go("pallet", None))], script_end: false },
            Leg { id: "SPAWN".into(), place: Some("no_such_place".into()), acts: vec![], script_end: false },
            Leg { id: "SCRIPT".into(), place: Some("pallet".into()), acts: vec![("b", Act::Go("route1", None))], script_end: true },
            Leg { id: "SEA".into(), place: Some("pallet".into()), acts: vec![("b", Act::Go("route1", None)), ("b", Act::Sail("route21_south", None))], script_end: false },
        ];
        let (faults, clean) = check(&world, &legs);
        let of = |id: &str| faults.iter().filter(|f| f.starts_with(&format!("{id} "))).cloned().collect::<Vec<_>>();
        assert_eq!(clean, ["OK", "SCRIPT", "SEA"], "only the legs with no fault read clean (a sail is not compared, nor the place of a leg a script carries on); faults: {faults:#?}");
        assert!(of("NOMAP").iter().any(|f| f.contains("no_such_map is no map")), "{faults:#?}");
        assert!(of("CELL").iter().any(|f| f.contains("is not a cell to stand on")), "{faults:#?}");
        assert!(of("PLACE").iter().any(|f| f.contains("stands on route1, the leg's last act leaves the player on pallet")), "{faults:#?}");
        assert!(of("SPAWN").iter().any(|f| f.contains("no_such_place is no map")), "{faults:#?}");
    }

    /// Every leg of the file, K01 to P15: its acts and made state against the world. The faults are listed by leg and beat; none may stand.
    #[test]
    fn every_leg_s_route_reads_clean_against_the_data_the_game_ships() {
        let world = world();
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
                    script_end: chain[s.last].acts.is_empty(),
                }
            })
            .collect();
        let (faults, clean) = check(&world, &legs);
        assert!(faults.is_empty(), "legs clean: {}\nfaults:\n{}", clean.join(" "), faults.join("\n"));
    }
}
