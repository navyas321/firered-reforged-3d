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
        /// The map the leg starts on: the previous leg's made state (`makes.place` is where a leg ENDS and the next one starts); none for the first leg.
        from: Option<String>,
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
            Leg { id: "OK".into(), place: Some("route1".into()), from: Some("route1".into()), acts: vec![("b", Act::Go("pallet", None)), ("b", Act::Go("route1", None))], script_end: false },
            Leg { id: "NOMAP".into(), place: Some("pallet".into()), from: Some("pallet".into()), acts: vec![("b", Act::Go("no_such_map", None))], script_end: false },
            Leg { id: "CELL".into(), place: Some("pallet".into()), from: Some("pallet".into()), acts: vec![("b", Act::Go("pallet", Some(far)))], script_end: false },
            Leg { id: "PLACE".into(), place: Some("route1".into()), from: Some("route1".into()), acts: vec![("b", Act::Go("pallet", None))], script_end: false },
            Leg { id: "SPAWN".into(), place: Some("no_such_place".into()), from: Some("no_such_place".into()), acts: vec![], script_end: false },
            Leg { id: "SCRIPT".into(), place: Some("pallet".into()), from: Some("pallet".into()), acts: vec![("b", Act::Go("route1", None))], script_end: true },
            Leg { id: "SEA".into(), place: Some("pallet".into()), from: Some("pallet".into()), acts: vec![("b", Act::Go("route1", None)), ("b", Act::Sail("route21_south", None))], script_end: false },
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
            .enumerate()
            .map(|(i, s)| {
                let leg = &file.legs[s.leg];
                Leg {
                    id: leg.id.clone(),
                    place: leg.makes.place.as_ref().map(|p| p.map.clone()),
                    from: i.checked_sub(1).and_then(|j| file.legs[spans[j].leg].makes.place.as_ref().map(|p| p.map.clone())),
                    acts: chain[s.first..=s.last].iter().flat_map(|b| b.acts.iter().map(move |a| (b.name, *a))).collect(),
                    script_end: chain[s.last].acts.is_empty(),
                }
            })
            .collect();
        let (faults, clean) = check(&world, &legs);
        assert!(faults.is_empty(), "legs clean: {}\nfaults:\n{}", clean.join(" "), faults.join("\n"));
    }

    /// BUG-d61710df (P12): the world's copy of a map drops every person with a hide flag (ARTICUNO's), so a `Sail(map, Some(who))` from another map cannot find
    /// him there; the walker then sails to the MAP (story_smoke.rs `sail_route`) and only on the map is a missing person a stop. So every such act must name a person
    /// the game's own data puts on that map (a person who is in no map's objects would stop the sail for ever), and where the world's copy lacks him the player must
    /// not be on that map before the act without the person being there to find (the beat before puts him on the map = the person is looked up in the world as it stands).
    #[test]
    fn every_sail_to_a_person_names_one_the_map_has_and_the_walker_can_find() {
        let world = world();
        let people = actors::Data::source();
        let mut faults = Vec::new();
        let mut here: Option<String> = None;
        for beat in chain() {
            for act in beat.acts {
                if let Act::Sail(map, Some(who)) = *act {
                    let on_map: Vec<&actors::Object> = people_of(&people, map).into_iter().filter(|o| o.script.ends_with(who)).collect();
                    if on_map.is_empty() {
                        faults.push(format!("{}: Sail({map}, {who}): no such person on {map} in the game's data", beat.name));
                    }
                    let in_copy = world.maps.iter().find(|m| m.id == map).is_some_and(|m| m.npcs.iter().any(|n| n.script.ends_with(who)));
                    if !in_copy && here.as_deref() != Some(map) && here.is_none() {
                        faults.push(format!("{}: Sail({map}, {who}): the world's copy hides him and the player's map is unknown (after a ferry): the sail cannot start", beat.name));
                    }
                }
                match *act {
                    Act::Sail(map, _) => here = Some(map.to_string()),
                    Act::Ferry(..) => here = None,
                    _ => {
                        if let Some((map, _)) = target_of(act) {
                            here = Some(map.to_string());
                        }
                    }
                }
            }
        }
        assert!(faults.is_empty(), "{}", faults.join("\n"));
    }

    // ---------------------------------------------------------------------------------------------------------------------------------
    // The sweep of the post-game legs P09 to P15 (12-17, after five rounds that each found one walker fault with the next hidden behind it):
    // (a) acts the game forbids, (b) names that resolve against nothing, (c) destinations the start cannot reach. The beats are the ones of
    // story_smoke_after (the chain from "The ferry from One Island to Vermilion City after CELIO" on) and the League's second round.
    // ---------------------------------------------------------------------------------------------------------------------------------
    fn post_game() -> Vec<&'static super::super::story_smoke::Beat> {
        let all = chain();
        let from = all.iter().position(|b| b.name.starts_with("The ferry from One Island to Vermilion City after CELIO")).expect("the after chain");
        all[from..].to_vec()
    }

    /// The people a map has by name, wherever the game keeps them: the world's copy (hidden people dropped), the game's own object data (hide flags
    /// and all) and the own scenes' people (own-scenes.json, which the live field adds when their flags hold).
    fn names_on(world: &World, map: &str) -> Vec<String> {
        let mut v: Vec<String> = Vec::new();
        if let Some(m) = world.maps.iter().find(|m| m.id == map) {
            v.extend(m.npcs.iter().map(|n| n.script.clone()));
            v.extend(m.signs.iter().map(|g| g.script.clone()));
        }
        let people = actors::Data::source();
        v.extend(people_of(&people, map).into_iter().map(|o| o.script.clone()));
        let own: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../own-scenes.json")).unwrap()).unwrap();
        for p in own["people"].as_array().unwrap() {
            if p["map"] == map {
                v.push(p["script"].as_str().unwrap().to_string());
            }
        }
        v
    }

    /// (b) Every Talk, Meet and Read of the post-game beats names a person or sign its map has, and every Take one some map has, by the ending the walker
    /// matches (`ends_with`): the P15 stall (Take "PowerPlantMeltan" against OwnScene_PowerPlant_Meltan) was a name that resolved against nothing.
    #[test]
    fn every_post_game_name_resolves_against_the_maps_and_the_own_scenes() {
        let world = world();
        let mut faults = Vec::new();
        for beat in post_game() {
            for act in beat.acts {
                match *act {
                    Act::Talk(map, who) | Act::Meet(map, who) | Act::Read(map, who) => {
                        if !names_on(&world, map).iter().any(|s| s.ends_with(who)) {
                            faults.push(format!("{}: {map} has nobody and nothing with a script ending {who}", beat.name));
                        }
                    }
                    Act::Take(script) => {
                        if !world.maps.iter().any(|m| names_on(&world, &m.id).iter().any(|s| s.ends_with(script))) {
                            faults.push(format!("{}: Take({script}) resolves against no map", beat.name));
                        }
                    }
                    Act::Heal(center) => {
                        if !names_on(&world, center).iter().any(|s| s.ends_with("Nurse")) {
                            faults.push(format!("{}: Heal({center}): the map has no nurse", beat.name));
                        }
                    }
                    _ => {}
                }
            }
        }
        assert!(faults.is_empty(), "{}", faults.join("\n"));
    }

    /// (a) The League's second round shuts its doors behind the player: from the first room to the Champion the beats only buy (which the walker passes
    /// when no way leads to the Mart: story_smoke `no_way_to`), walk to a League room and talk in one. A heal, a fly, a sail or a ferry there leaves the League
    /// (BUG-1983d6ac: round 116 lost 25 minutes in a lose-and-restart loop).
    #[test]
    fn the_second_league_round_leaves_its_rooms_only_by_the_champion() {
        let mut inside = false;
        let mut faults = Vec::new();
        for beat in post_game() {
            if beat.name.starts_with("LORELEI beaten again") {
                inside = true;
            }
            if beat.name.starts_with("The Hall of Fame again") {
                inside = false;
            }
            if !inside {
                continue;
            }
            for act in beat.acts {
                let ok = match *act {
                    Act::Buy(_) => true,
                    Act::Go(map, _) | Act::Talk(map, _) => map.starts_with("league_"),
                    _ => false,
                };
                if !ok {
                    faults.push(format!("{}: {act:?} inside the League's rooms", beat.name));
                }
            }
        }
        assert!(faults.is_empty(), "{}", faults.join("\n"));
    }

    /// BUG-07c6b16b (P15, round 132): `Take("PowerPlantMeltan")` looked for a person whose script ENDS so; the Meltan ball's script is OwnScene_PowerPlant_Meltan, so
    /// the walker stood at the Power Plant's door for 45 s. EVERY Take of EVERY beat of the chain (not only the post-game ones) must name a script some map has by the
    /// ending the walker matches (`ends_with`), looked up where the game keeps its things: the world's copy, the game's object data and the own scenes' people
    /// (`names_on`; the first version searched the world's copy alone and stopped at the fossils and balls it drops).
    #[test]
    fn every_take_names_a_script_the_walker_can_match() {
        let world = world();
        // Every script the game has, once (names_on reads the own scenes' file each call).
        let all: Vec<String> = world.maps.iter().flat_map(|m| names_on(&world, &m.id)).collect();
        let mut faults = Vec::new();
        for beat in chain() {
            for act in beat.acts {
                if let Act::Take(script) = *act {
                    if !all.iter().any(|s| s.ends_with(script)) {
                        faults.push(format!("{}: Take({script}) resolves against no map's person, object or own scene", beat.name));
                    }
                }
            }
        }
        assert!(faults.is_empty(), "{}", faults.join("\n"));
    }

    /// (c) Every town an Act::Fly names is a place on the town map (the walker's own `can_fly` asks the map section; a town with none is never a fly spot and
    /// the act falls to the walk for ever). The visited flags and HM02 of the start are the state-maker's (state_maker tests, check-start).
    #[test]
    fn every_post_game_fly_names_a_town_on_the_town_map() {
        let world = world();
        let mut faults = Vec::new();
        for beat in post_game() {
            for act in beat.acts {
                if let Act::Fly(to) = *act {
                    if firered_native_prototype::town_map::section_of(&world, to).is_none() {
                        faults.push(format!("{}: Fly({to}): no town-map section", beat.name));
                    }
                }
            }
        }
        assert!(faults.is_empty(), "{}", faults.join("\n"));
    }


    // ---------------------------------------------------------------------------------------------------------------------------------
    // The three faults that cost P02 three play-test rounds (12-17), read from the data the game ships, for every leg: a Go over water
    // that needs SURF (and so a Sail), a Spar that cannot fight a person of the map (one behind boulders, or one whose script holds its
    // battle after other commands, trainerbattle_no_intro), and a Talk to a person that is hidden at that point (its hide flag is set by
    // the new game's reset and no script an earlier act runs clears it).
    // ---------------------------------------------------------------------------------------------------------------------------------
    use firered_native_prototype::route::{route, route_surfing, step, step_surfing, At};
    use firered_native_prototype::{actors, core, field};
    use std::collections::{BTreeSet, HashMap};

    /// Where the dirs lead from `from`, one step at a time as the game moves the player (SURF's jumps too when `surfing`).
    fn follow(world: &World, from: &At, dirs: &[Cell], surfing: bool) -> Option<At> {
        let mut at = from.clone();
        for d in dirs {
            at = if surfing { step_surfing(world, &at, *d)? } else { step(world, &at, *d)? };
        }
        Some(at)
    }

    fn standing(world: &World, map: &str, cell: Cell) -> At {
        At { map: map.to_string(), cell, elevation: world.map(map).elevation(cell) }
    }

    /// The map an act walks to, when it names one the player is taken to (the act's own walk goes there before it does its thing).
    fn target_of(act: &Act) -> Option<(&'static str, Option<Cell>)> {
        match *act {
            Act::Go(map, cell) | Act::Sprint(map, cell) => Some((map, cell.map(|(x, y)| Cell(x, y)))),
            Act::Talk(map, _) | Act::Meet(map, _) | Act::Read(map, _) | Act::Heal(map) | Act::Train(map, ..) | Act::Push(map) | Act::Buy(map) => Some((map, None)),
            _ => None,
        }
    }

    /// The faults of a Go (or any act that walks to a map) over water: the plain walk from where the player stands finds no way, and a walk that SURFs does.
    fn water_faults(world: &World, legs: &[Leg]) -> Vec<String> {
        let mut faults = Vec::new();
        for leg in legs {
            let mut at: Option<At> = leg.from.as_deref().and_then(|p| world.maps.iter().find(|m| m.id == p)).map(|m| standing(world, &m.id, m.spawn));
            for (beat, act) in &leg.acts {
                match *act {
                    Act::Sail(map, _) => {
                        // The way by sea: the player stands on land at the end of it, where the route says if the sea is crossed; else not known.
                        at = at.as_ref().and_then(|from| route_surfing(world, from, map, None).and_then(|d| follow(world, from, &d, true)));
                        continue;
                    }
                    Act::Ferry(..) => {
                        at = None;
                        continue;
                    }
                    _ => {}
                }
                let Some((map, cell)) = target_of(act) else { continue };
                if world.maps.iter().all(|m| m.id != map) {
                    continue;
                }
                let Some(from) = at.clone() else {
                    // No place known: a Go to a cell sets one.
                    at = cell.map(|c| standing(world, map, c));
                    continue;
                };
                if from.map == map && cell.is_none() {
                    continue;
                }
                match route(world, &from, map, cell) {
                    Some(d) => at = follow(world, &from, &d, false).or(Some(from)),
                    None => {
                        if let Some(d) = route_surfing(world, &from, map, cell) {
                            faults.push(format!("{} {beat}: the way from {} {:?} to {map}{} crosses water and needs SURF: use Act::Sail", leg.id, from.map, from.cell, cell.map_or(String::new(), |c| format!(" {c:?}"))));
                            at = follow(world, &from, &d, true);
                        } else {
                            at = cell.map(|c| standing(world, map, c));
                        }
                    }
                }
            }
        }
        faults
    }

    /// FireRed's scripts as the checks below read them: where each begins, and the commands by their byte.
    struct Scan<'a> {
        b: &'a [u8],
        starts: Vec<u32>,
        op: HashMap<&'a str, u8>,
        labels: &'a HashMap<String, u32>,
    }

    impl<'a> Scan<'a> {
        fn of(s: &'a field::Data) -> Self {
            let b = &s.bytes[..s.firered_len];
            let mut starts: Vec<u32> = s.labels.values().copied().filter(|a| (*a as usize) < b.len()).collect();
            starts.sort_unstable();
            starts.dedup();
            let op = s.handlers.iter().enumerate().filter_map(|(i, h)| h.strip_prefix("ScrCmd_").map(|n| (n, i as u8))).collect();
            Scan { b, starts, op, labels: &s.labels }
        }
        fn h(&self, i: usize) -> u16 {
            u16::from_le_bytes([self.b[i], self.b[i + 1]])
        }
        fn owner(&self, at: usize) -> u32 {
            self.starts[self.starts.partition_point(|s| *s as usize <= at).saturating_sub(1)]
        }
        fn body(&self, a: u32) -> &'a [u8] {
            if a as usize >= self.b.len() {
                return &[];
            }
            let i = self.starts.partition_point(|s| *s <= a);
            let end = self.starts.get(i).map_or(self.b.len(), |e| *e as usize);
            &self.b[a as usize..end]
        }
        /// Every script a script goes on to: goto, call, goto_if, call_if to a label.
        fn reach(&self, from: u32) -> BTreeSet<u32> {
            let (goto, call, goto_if, call_if) = (self.op["goto"], self.op["call"], self.op["goto_if"], self.op["call_if"]);
            let mut seen = BTreeSet::from([from]);
            let mut todo = vec![from];
            while let Some(a) = todo.pop() {
                let b = self.body(a);
                for i in 0..b.len().saturating_sub(4) {
                    let target = if b[i] == goto || b[i] == call {
                        u32::from_le_bytes(b[i + 1..i + 5].try_into().unwrap())
                    } else if (b[i] == goto_if || b[i] == call_if) && i + 6 <= b.len() {
                        u32::from_le_bytes(b[i + 2..i + 6].try_into().unwrap())
                    } else {
                        continue;
                    };
                    if self.starts.binary_search(&target).is_ok() && seen.insert(target) {
                        todo.push(target);
                    }
                }
            }
            seen
        }
        /// Whether a script it reaches holds a `trainerbattle` command (any kind: single, no intro, double) with a trainer number that exists.
        fn fights(&self, script: u32) -> bool {
            let tb = self.op["trainerbattle"];
            self.reach(script).into_iter().any(|a| {
                let b = self.body(a);
                (0..b.len().saturating_sub(6)).any(|i| b[i] == tb && b[i + 1] <= 9 && (1..=0x3ff).contains(&u16::from_le_bytes([b[i + 2], b[i + 3]])))
            })
        }
        /// The scripts that clear the flag.
        fn clearers(&self, flag: u16) -> BTreeSet<u32> {
            let clear = self.op["clearflag"];
            (0..self.b.len().saturating_sub(4)).filter(|i| self.b[*i] == clear && self.h(i + 1) == flag).map(|i| self.owner(i)).collect()
        }
        fn name_of(&self, a: u32) -> String {
            self.labels.iter().find(|(_, v)| **v == a).map_or(format!("{a:#x}"), |(k, _)| k.clone())
        }
    }

    /// The people of FireRed's maps, by the hide flag the new game's reset leaves: (script, cell, hide flag).
    fn people_of<'a>(a: &'a actors::Data, map: &str) -> Vec<&'a actors::Object> {
        a.maps.get(map).map(|m| m.objects.iter().collect()).unwrap_or_default()
    }

    /// The state the new game starts from (FireRed's first field frame: every hide flag the reset sets).
    fn new_game(scripts: &field::Data) -> core::State {
        let data = core::Data::source();
        let mut state = core::State::new(&data, 42, 1234);
        let mut reset = field::Vm::start(scripts, "EventScript_ResetAllMapFlags").expect("the reset script");
        assert_eq!(reset.run(scripts, &data, &mut state, 1024).expect("the reset runs"), field::Step::End);
        state
    }

    /// The map the player is on after each act (as the acts name it), for the acts that need it (a Spar fights where he stands).
    fn map_after(place: Option<&str>, acts: &[(&'static str, Act)], n: usize) -> Option<String> {
        let mut here: Option<String> = place.map(str::to_string);
        for (_, act) in &acts[..=n] {
            match *act {
                Act::Sail(map, _) => here = Some(map.to_string()),
                Act::Ferry(..) => here = None,
                _ => {
                    if let Some((map, _)) = target_of(act) {
                        here = Some(map.to_string());
                    }
                }
            }
        }
        here
    }

    /// The faults of every Spar: a trainer of the map that no plain walk reaches (a talk spot beside him is no way from where the player stands: boulders or
    /// water between), and a person of the map whose script fights after other commands (the Spar lists only those whose first command is the battle) that no
    /// act of the chain talks to.
    fn spar_faults(world: &World, legs: &[Leg], scripts: &field::Data, people: &actors::Data, start: &core::State) -> Vec<String> {
        let scan = Scan::of(scripts);
        let talked: BTreeSet<(String, String)> = legs
            .iter()
            .flat_map(|l| l.acts.iter())
            .filter_map(|(_, a)| match *a {
                Act::Talk(map, who) | Act::Meet(map, who) => Some((map.to_string(), who.to_string())),
                _ => None,
            })
            .collect();
        let mut faults = Vec::new();
        for leg in legs {
            let mut at: Option<At> = leg.from.as_deref().and_then(|p| world.maps.iter().find(|m| m.id == p)).map(|m| standing(world, &m.id, m.spawn));
            for (n, (beat, act)) in leg.acts.iter().enumerate() {
                if let Some((map, cell)) = target_of(act) {
                    if world.maps.iter().any(|m| m.id == map) {
                        at = match (&at, cell) {
                            (Some(from), _) if from.map == map => at.clone(),
                            (Some(from), c) => route(world, from, map, c).and_then(|d| follow(world, from, &d, false)).or_else(|| c.map(|c| standing(world, map, c))),
                            (None, Some(c)) => Some(standing(world, map, c)),
                            (None, None) => None,
                        };
                    }
                } else if matches!(act, Act::Sail(..) | Act::Ferry(..)) {
                    at = None;
                }
                if !matches!(act, Act::Spar) {
                    continue;
                }
                let Some(map) = map_after(leg.from.as_deref(), &leg.acts, n) else { continue };
                let map = map.as_str();
                let Some(m) = world.maps.iter().find(|m| m.id == map) else { continue };
                let from = at.clone().filter(|a| a.map == map).unwrap_or_else(|| standing(world, map, m.spawn));
                for o in people_of(people, map) {
                    let flag_clear = o.flag == 0 || !start.events.flag_get(o.flag);
                    let first = field::Vm::start(scripts, &o.script).ok().and_then(|vm| vm.peek_trainer(scripts)).is_some();
                    let who = o.script.rsplit('_').next().unwrap_or(&o.script).to_string();
                    // A trainer hidden when the game starts may be shown later: only the way to one that is shown now is read.
                    if first && !flag_clear {
                        continue;
                    }
                    if first {
                        // The Spar walks to him: some cell beside him must be a way.
                        let beside = [Cell(0, -1), Cell(0, 1), Cell(-1, 0), Cell(1, 0)].map(|d| Cell(o.at.0 + d.0, o.at.1 + d.1));
                        let reached = beside.iter().any(|c| m.terrain_walkable(*c) && route(world, &from, map, Some(*c)).is_some());
                        if !reached {
                            faults.push(format!("{} {beat}: Spar on {map} cannot reach {} at {:?}: no way to a cell beside him from {:?} (boulders or water between)", leg.id, o.script, o.at, from.cell));
                        }
                    } else if scan.labels.get(&o.script).is_some_and(|a| scan.fights(*a)) && !talked.iter().any(|(tm, tw)| tm == map && o.script.ends_with(tw.as_str())) {
                        faults.push(format!("{} {beat}: Spar on {map} does not fight {} (its script fights after other commands, as trainerbattle_no_intro does) and no act talks to {who}: add Act::Talk(\"{map}\", \"{who}\")", leg.id, o.script));
                    }
                }
            }
        }
        faults
    }

    /// The faults of every Talk or Meet to a person hidden at that point: the hide flag is set by the new game's reset, and no script that an act of the chain
    /// before it runs clears it (a script only a map's own scripts run is listed apart, not read).
    fn hidden_faults(legs: &[Leg], scripts: &field::Data, people: &actors::Data, start: &core::State) -> (Vec<String>, Vec<String>) {
        let scan = Scan::of(scripts);
        let (mut faults, mut unread) = (Vec::new(), Vec::new());
        // The scripts every act so far has run, in the chain's order (legs in order).
        let mut ran: BTreeSet<u32> = BTreeSet::new();
        // The scripts the game runs by itself as the player walks (a map's coordinate events): which act walks onto the cell is not read, so a hidden person
        // that one of these shows is listed apart, not named.
        let mut by_walk: BTreeSet<u32> = people.maps.values().flat_map(|m| m.coords.iter()).filter_map(|c| scan.labels.get(&c.script)).flat_map(|a| scan.reach(*a)).collect();
        // ... and a map's on-frame scenes (the table the field runs when a variable holds a value).
        for map in people.maps.keys() {
            for (_, _, a) in people.frame_scenes(scripts, map).unwrap_or_default() {
                by_walk.extend(scan.reach(a));
            }
        }
        for leg in legs {
            for (beat, act) in &leg.acts {
                let (Act::Talk(map, who) | Act::Meet(map, who) | Act::Read(map, who)) = *act else { continue };
                let found: Vec<&actors::Object> = people_of(people, map).into_iter().filter(|o| o.script.ends_with(who)).collect();
                let [o] = found.as_slice() else { continue };
                if o.flag != 0 && start.events.flag_get(o.flag) {
                    let clearers = scan.clearers(o.flag);
                    let by_acts: Vec<&u32> = clearers.iter().filter(|c| ran.contains(c)).collect();
                    if by_acts.is_empty() {
                        let names: Vec<String> = clearers.iter().map(|c| scan.name_of(*c)).collect();
                        let line = format!("{} {beat}: {} on {map} is hidden (flag {:#x} is set when the game starts) and no script an act before runs clears it; cleared by: {}", leg.id, o.script, o.flag, if names.is_empty() { "no script of FireRed's".to_string() } else { names.join(", ") });
                        let by_map = clearers.iter().any(|c| { let n = scan.name_of(*c); by_walk.contains(c) || n.contains("MapScripts") || n.contains("OnTransition") || n.contains("OnLoad") || n.contains("OnFrame") || n.contains("OnWarp") });
                        if by_map { unread.push(line) } else { faults.push(line) }
                    }
                }
                if let Some(a) = scan.labels.get(&o.script) {
                    ran.extend(scan.reach(*a));
                }
            }
        }
        (faults, unread)
    }


    /// Where the player stands before each act of a leg, as far as a static read knows (the same reading as `water_faults`).
    fn positions(world: &World, leg: &Leg) -> Vec<Option<At>> {
        let mut at: Option<At> = leg.from.as_deref().and_then(|p| world.maps.iter().find(|m| m.id == p)).map(|m| standing(world, &m.id, m.spawn));
        let mut out = Vec::new();
        for (_, act) in &leg.acts {
            out.push(at.clone());
            match *act {
                Act::Sail(map, _) => at = at.as_ref().and_then(|from| route_surfing(world, from, map, None).and_then(|d| follow(world, from, &d, true))),
                Act::Ferry(..) => at = None,
                _ => {
                    let Some((map, cell)) = target_of(act) else { continue };
                    if world.maps.iter().all(|m| m.id != map) {
                        continue;
                    }
                    at = match (&at, cell) {
                        (Some(from), _) if from.map == map && cell.is_none() => at.clone(),
                        (Some(from), c) => route(world, from, map, c).and_then(|d| follow(world, from, &d, false)).or_else(|| c.map(|c| standing(world, map, c))),
                        (None, Some(c)) => Some(standing(world, map, c)),
                        (None, None) => None,
                    };
                }
            }
        }
        out
    }

    /// The cells a map's ON_LOAD script (the map script table's tag 1, as the field finds it) opens, for each value of a variable the script compares:
    /// (map index, cell, metatile, the variable and value that made it). Only a change that makes a cell passable is kept.
    fn onload_openings(world: &World, scripts: &field::Data, people: &actors::Data, start: &core::State) -> Vec<(usize, Cell, u16, (u16, u16))> {
        let data = core::Data::source();
        let scan = Scan::of(scripts);
        let cmp = scan.op["compare_var_to_value"];
        let mut out = Vec::new();
        for (mi, m) in world.maps.iter().enumerate() {
            let Ok(Some(address)) = people.table(scripts, &m.id, 1, start) else { continue };
            // The variables the script (and what it goes on to) compares, with the values it compares them to.
            let mut pairs: BTreeSet<(u16, u16)> = BTreeSet::new();
            for a in scan.reach(address) {
                let b = scan.body(a);
                for i in 0..b.len().saturating_sub(5) {
                    if b[i] == cmp {
                        let (v, x) = (u16::from_le_bytes([b[i + 1], b[i + 2]]), u16::from_le_bytes([b[i + 3], b[i + 4]]));
                        if (0x4000..0x8000).contains(&v) {
                            pairs.insert((v, x));
                        }
                    }
                }
            }
            for (v, x) in pairs {
                let mut st = start.clone();
                if st.events.var_set(v, x).is_err() {
                    continue;
                }
                let Ok(Some(address)) = people.table(scripts, &m.id, 1, &st) else { continue };
                let Ok(mut vm) = field::Vm::at(scripts, address) else { continue };
                for _ in 0..256 {
                    match vm.run(scripts, &data, &mut st, 64) {
                        Ok(field::Step::End) | Err(_) => break,
                        Ok(field::Step::Host(field::Host::SetMetatile { x: cx, y: cy, metatile, impassable })) if !impassable => out.push((mi, Cell(i32::from(cx), i32::from(cy)), metatile, (v, x))),
                        Ok(field::Step::Host(field::Host::Choice(_))) => {
                            let _ = st.events.var_set(0x800D, 1);
                        }
                        Ok(_) => {}
                    }
                }
            }
        }
        out
    }

    /// The targets of a leg's acts that no plain walk reaches on the maps as shipped but one reaches once a map's ON_LOAD has opened a cell (Mt. Ember's cave
    /// mouth, shut until CELIO's variable is 4): the walker plans on the map as it stands when the walk starts, so the act must be one that loads the map first.
    fn onload_faults(world: &mut World, legs: &[Leg], scripts: &field::Data, people: &actors::Data, start: &core::State) -> Vec<String> {
        let opened = onload_openings(world, scripts, people, start);
        let mut faults = Vec::new();
        if opened.is_empty() {
            return faults;
        }
        for leg in legs {
            let at_before = positions(world, leg);
            for (n, (beat, act)) in leg.acts.iter().enumerate() {
                let (Some((map, cell)), Some(from)) = (target_of(act), at_before[n].clone()) else { continue };
                let Some(mi) = world.maps.iter().position(|m| m.id == map) else { continue };
                // The cells the act walks to: the cell it names, or the cells beside the person it talks to.
                let goals: Vec<Cell> = match (*act, cell) {
                    (_, Some(c)) => vec![c],
                    (Act::Talk(_, who) | Act::Meet(_, who) | Act::Read(_, who), None) => {
                        let found: Vec<&actors::Object> = people_of(people, map).into_iter().filter(|o| o.script.ends_with(who)).collect();
                        let [o] = found.as_slice() else { continue };
                        [Cell(0, -1), Cell(0, 1), Cell(-1, 0), Cell(1, 0)].iter().map(|d| Cell(o.at.0 + d.0, o.at.1 + d.1)).filter(|c| world.maps[mi].terrain_walkable(*c)).collect()
                    }
                    _ => continue,
                };
                if goals.is_empty() || goals.iter().any(|c| route(world, &from, map, Some(*c)).is_some()) {
                    continue;
                }
                // Open every cell any map's ON_LOAD opens, and try again (each map put back as it was).
                let touched: BTreeSet<usize> = opened.iter().map(|(oi, ..)| *oi).collect();
                let kept: Vec<(usize, firered_native_prototype::Map)> = touched.iter().map(|oi| (*oi, world.maps[*oi].clone())).collect();
                for (oi, c, metatile, _) in &opened {
                    world.maps[*oi].set_metatile(*c, *metatile, false);
                }
                let by = goals.iter().find_map(|c| route(world, &from, map, Some(*c)).map(|_| *c));
                for (oi, m) in kept {
                    world.maps[oi] = m;
                }
                if let Some(c) = by {
                    let how: Vec<String> = opened.iter().filter(|(oi, ..)| world.maps[*oi].id == map).map(|(_, c, _, (v, x))| format!("{c:?} by var {v:#x}={x}")).collect();
                    faults.push(format!("{} {beat}: {map} {c:?} is reached only after a map's ON_LOAD has opened a cell ({}): the walker plans on the map as it stands when the act starts", leg.id, if how.is_empty() { "on another map".to_string() } else { how.join(", ") }));
                }
            }
        }
        faults
    }

    /// The legs the three checks read: P03 to P15 (P02's three faults are fixed and its legs read clean too, so it is read as well).
    fn story_legs() -> Vec<Leg> {
        let file = legs_file();
        let chain = chain();
        let names: Vec<&str> = chain.iter().map(|b| b.name).collect();
        let spans = file.spans(&names).unwrap_or_else(|e| panic!("{e}"));
        spans
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let leg = &file.legs[s.leg];
                Leg {
                    id: leg.id.clone(),
                    place: leg.makes.place.as_ref().map(|p| p.map.clone()),
                    from: i.checked_sub(1).and_then(|j| file.legs[spans[j].leg].makes.place.as_ref().map(|p| p.map.clone())),
                    acts: chain[s.first..=s.last].iter().flat_map(|b| b.acts.iter().map(move |a| (b.name, *a))).collect(),
                    script_end: chain[s.last].acts.is_empty(),
                }
            })
            .collect()
    }

    /// Class 1 on a made route: One Island to Mt. Ember by Go is over water (fails today's rule), by Sail it is not; a walk by land is clean.
    #[test]
    fn a_go_over_water_is_a_fault_and_a_sail_is_not() {
        let world = world();
        let legs = vec![
            Leg { id: "WALK".into(), place: Some("pallet".into()), from: Some("pallet".into()), acts: vec![("b", Act::Go("route1", None)), ("b", Act::Go("viridian", None))], script_end: false },
            Leg { id: "WATER".into(), place: Some("one_island".into()), from: Some("one_island".into()), acts: vec![("b", Act::Go("mt_ember_exterior", None))], script_end: false },
            Leg { id: "SAIL".into(), place: Some("one_island".into()), from: Some("one_island".into()), acts: vec![("b", Act::Sail("mt_ember_exterior", None))], script_end: false },
        ];
        let faults = water_faults(&world, &legs);
        assert!(faults.iter().any(|f| f.starts_with("WATER b:") && f.contains("needs SURF")), "{faults:#?}");
        assert!(!faults.iter().any(|f| f.starts_with("WALK ") || f.starts_with("SAIL ")), "{faults:#?}");
    }

    /// Class 2 on a made route: a Spar on Mt. Ember's exterior does not fight the two Rockets whose scripts fight after other commands (trainerbattle_no_intro); a Talk to each in the chain makes it clean.
    #[test]
    fn a_spar_that_cannot_fight_a_person_of_the_map_is_named() {
        let world = world();
        let scripts = field::Data::source();
        let people = actors::Data::source();
        let start = new_game(&scripts);
        let spar = vec![Leg { id: "SPAR".into(), place: Some("mt_ember_exterior".into()), from: Some("mt_ember_exterior".into()), acts: vec![("b", Act::Spar)], script_end: false }];
        let faults = spar_faults(&world, &spar, &scripts, &people, &start);
        for who in ["Grunt1", "Grunt2"] {
            assert!(faults.iter().any(|f| f.starts_with("SPAR b:") && f.contains(who) && f.contains("trainerbattle_no_intro")), "{who} is named: {faults:#?}");
        }
        // With an act that talks to each of them in the chain, the Spar is clean of them.
        let talked = vec![Leg {
            id: "TALK".into(),
            place: Some("mt_ember_exterior".into()),
            from: Some("mt_ember_exterior".into()),
            acts: vec![("b", Act::Talk("mt_ember_exterior", "Grunt1")), ("b", Act::Talk("mt_ember_exterior", "Grunt2")), ("b", Act::Spar)],
            script_end: false,
        }];
        let faults = spar_faults(&world, &talked, &scripts, &people, &start);
        assert!(!faults.iter().any(|f| f.contains("Grunt1") || f.contains("Grunt2")), "{faults:#?}");
        // The reading behind it: the Rocket's script fights, and its first command is not the battle.
        let scan = Scan::of(&scripts);
        assert!(scan.fights(scan.labels["MtEmber_Exterior_EventScript_Grunt1"]), "the Rocket's script holds a trainerbattle");
        assert!(field::Vm::start(&scripts, "MtEmber_Exterior_EventScript_Grunt1").unwrap().peek_trainer(&scripts).is_none());
    }

    /// Class 3 on a made route: a person the new game hides (its hide flag set by the reset) and that a script clears is a fault to talk to with no act before it
    /// that runs the clearing script, and is clean after one that does.
    #[test]
    fn a_talk_to_a_hidden_person_is_a_fault_until_a_script_clears_the_flag() {
        let scripts = field::Data::source();
        let people = actors::Data::source();
        let start = new_game(&scripts);
        let scan = Scan::of(&scripts);
        // A hidden person with a person's script, and a person on some map whose script clears the flag (the first of each found in the data).
        let mut found = None;
        'maps: for (map, m) in &people.maps {
            for o in &m.objects {
                if o.flag == 0 || !start.events.flag_get(o.flag) || !scan.labels.contains_key(&o.script) {
                    continue;
                }
                let Some(who) = o.script.rsplit("EventScript_").next().filter(|w| !w.is_empty()) else { continue };
                if people_of(&people, map).iter().filter(|p| p.script.ends_with(who)).count() != 1 {
                    continue;
                }
                let clearers = scan.clearers(o.flag);
                // Clearing scripts that belong to a person or sign of a map (their label is an EventScript of some object), not a map's own.
                let by_person = people.maps.iter().find_map(|(cm, mm)| mm.objects.iter().find(|c| scan.labels.get(&c.script).is_some_and(|a| scan.reach(*a).iter().any(|r| clearers.contains(r))) && c.script != o.script).map(|c| (cm.clone(), c.script.clone())));
                if let Some((cm, cs)) = by_person {
                    let cwho = cs.rsplit("EventScript_").next().unwrap_or("").to_string();
                    if !cwho.is_empty() && people_of(&people, &cm).iter().filter(|p| p.script.ends_with(cwho.as_str())).count() == 1 {
                        found = Some((map.clone(), who.to_string(), cm, cwho));
                        break 'maps;
                    }
                }
            }
        }
        let (map, who, clear_map, clear_who) = found.expect("the data holds a hidden person that a person's script shows");
        let map: &'static str = Box::leak(map.into_boxed_str());
        let who: &'static str = Box::leak(who.into_boxed_str());
        let clear_map: &'static str = Box::leak(clear_map.into_boxed_str());
        let clear_who: &'static str = Box::leak(clear_who.into_boxed_str());
        let early = vec![Leg { id: "EARLY".into(), place: None, from: None, acts: vec![("b", Act::Talk(map, who))], script_end: false }];
        let (faults, unread) = hidden_faults(&early, &scripts, &people, &start);
        assert!(faults.iter().chain(unread.iter()).any(|f| f.starts_with("EARLY b:") && f.contains("is hidden")), "{map} {who}: {faults:#?} {unread:#?}");
        let late = vec![Leg { id: "LATE".into(), place: None, from: None, acts: vec![("b", Act::Talk(clear_map, clear_who)), ("b", Act::Talk(map, who))], script_end: false }];
        let (faults, unread) = hidden_faults(&late, &scripts, &people, &start);
        assert!(!faults.iter().chain(unread.iter()).any(|f| f.starts_with("LATE ") && f.contains(who)), "after {clear_map} {clear_who}: {faults:#?} {unread:#?}");
    }

    /// Class 4 on a made route: Mt. Ember's cave mouth (42, 39) is shut on the map as shipped and opened by the map's ON_LOAD when CELIO's variable is 4.
    #[test]
    fn a_target_behind_a_cell_a_map_s_on_load_opens_is_named() {
        let mut world = world();
        let scripts = field::Data::source();
        let people = actors::Data::source();
        let start = new_game(&scripts);
        let opened = onload_openings(&world, &scripts, &people, &start);
        let mt = world.maps.iter().position(|m| m.id == "mt_ember_exterior").expect("the map");
        assert!(opened.iter().any(|(mi, c, _, (_, x))| *mi == mt && *c == Cell(42, 39) && *x == 4), "the cave mouth is opened by a value of CELIO's variable: {:?}", opened.iter().filter(|o| o.0 == mt).collect::<Vec<_>>());
        // A leg that stands on the mountain's foot and walks to the cave mouth itself is named; one that walks to the cell below it is not.
        let leg = vec![
            Leg { id: "CAVE".into(), place: Some("mt_ember_exterior".into()), from: Some("mt_ember_exterior".into()), acts: vec![("b", Act::Go("mt_ember_exterior", Some((42, 39))))], script_end: false },
            Leg { id: "BELOW".into(), place: Some("mt_ember_exterior".into()), from: Some("mt_ember_exterior".into()), acts: vec![("b", Act::Go("mt_ember_exterior", Some((42, 41))))], script_end: false },
        ];
        let faults = onload_faults(&mut world, &leg, &scripts, &people, &start);
        assert!(faults.iter().any(|f| f.starts_with("CAVE b:") && f.contains("Cell(42, 39)") && f.contains("ON_LOAD")), "{faults:#?}");
        assert!(!faults.iter().any(|f| f.starts_with("BELOW ")), "{faults:#?}");
    }

    /// The three checks over the legs of the file: what they find is listed by leg and beat (the faults are what the driver is told).
    #[test]
    fn the_legs_read_clean_for_water_spars_and_hidden_people() {
        let world = world();
        let scripts = field::Data::source();
        let people = actors::Data::source();
        let start = new_game(&scripts);
        let legs = story_legs();
        let mut faults = water_faults(&world, &legs);
        faults.extend(spar_faults(&world, &legs, &scripts, &people, &start));
        let (hidden, unread) = hidden_faults(&legs, &scripts, &people, &start);
        faults.extend(hidden);
        let mut world = world;
        faults.extend(onload_faults(&mut world, &legs, &scripts, &people, &start));
        println!("not read (cleared only by a map's own scripts):\n{}", unread.join("\n"));
        assert!(faults.is_empty(), "faults:\n{}", faults.join("\n"));
    }
}
