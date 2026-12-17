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
                if let Act::Ferry(_, _, row) = *act {
                    let (to, cell) = ferry_landing(row);
                    match world.maps.iter().find(|m| m.id == to) {
                        None => faults.push(format!("{} {beat}: the ferry's row {row:?} lands on {to}, which is no map", leg.id)),
                        Some(m) if !m.terrain_walkable(cell) => faults.push(format!("{} {beat}: the ferry's row {row:?} lands on {to} {cell:?}, not a cell to stand on", leg.id)),
                        Some(_) => {}
                    }
                }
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
            // The sailor stands on the map: the walk there is the act's first part. A rock is smashed from beside it, a door cut from its cell.
            Act::Ferry(map, ..) | Act::Smash(map, _) | Act::Unlock(_, _, map, _) => Some((map, None)),
            Act::Clear(map, (x, y)) | Act::CutDoor(map, (x, y)) => Some((map, Some(Cell(x, y)))),
            _ => None,
        }
    }

    /// Where a Seagallop ferry lands the player (seagallop.c, sDestinations): the row's harbour and its cell (Vermilion's pier, Cinnabar's quay, an island's harbour).
    fn ferry_landing(row: &str) -> (String, Cell) {
        match row {
            "Vermilion" => ("vermilion".to_string(), Cell(0x17, 0x20)),
            "Cinnabar Island" => ("cinnabar_island".to_string(), Cell(0x15, 0x07)),
            r => (format!("{}_harbor", r.to_lowercase().replace(' ', "_")), Cell(8, 5)),
        }
    }

    /// Where the player stands after an act, as far as a static read knows (the one reading every check below shares): a walk ends where its route does (on the act's
    /// cell when no way is found, so a fault does not blind the rest of the leg), a Sail where the sea route lands, a Ferry on its row's landing; None where it
    /// is not known (a lift, a waterfall's climb).
    fn after(world: &World, at: &Option<At>, act: &Act) -> Option<At> {
        match *act {
            Act::Sail(map, _) => at.as_ref().and_then(|from| route_surfing(world, from, map, None).and_then(|d| follow(world, from, &d, true))).or_else(|| landing_of(world, map)),
            Act::Waterfall(_) | Act::Lift(_) | Act::LiftDoor => None,
            Act::Ferry(_, _, row) => {
                let (map, cell) = ferry_landing(row);
                world.maps.iter().any(|m| m.id == map).then(|| standing(world, &map, cell))
            }
            _ => {
                let Some((map, cell)) = target_of(act) else { return at.clone() };
                if world.maps.iter().all(|m| m.id != map) {
                    return at.clone();
                }
                match (at, cell) {
                    (Some(from), _) if from.map == map && cell.is_none() => at.clone(),
                    (Some(from), c) => route(world, from, map, c).and_then(|d| follow(world, from, &d, false)).or_else(|| c.map(|c| standing(world, map, c))).or_else(|| landing_of(world, map)),
                    (None, Some(c)) => Some(standing(world, map, c)),
                    (None, None) => landing_of(world, map),
                }
            }
        }
    }

    /// The map's spawn, as a place to stand when only the map is known.
    fn landing_of(world: &World, map: &str) -> Option<At> {
        world.maps.iter().find(|m| m.id == map && m.terrain_walkable(m.spawn)).map(|m| standing(world, &m.id, m.spawn))
    }

    /// The faults of a Go (or any act that walks to a map) over water: the plain walk from where the player stands finds no way, and a walk that SURFs does.
    fn water_faults(world: &World, legs: &[Leg]) -> Vec<String> {
        let mut faults = Vec::new();
        for leg in legs {
            let mut at: Option<At> = leg.from.as_deref().and_then(|p| landing_of(world, p));
            let mut climbed: BTreeSet<&'static str> = BTreeSet::new();
            for (beat, act) in &leg.acts {
                if let (Some((map, cell)), Some(from)) = (target_of(act), at.as_ref()) {
                    if world.maps.iter().any(|m| m.id == map) && !(from.map == map && cell.is_none()) && route(world, from, map, cell).is_none() && route_surfing(world, from, map, cell).is_some() {
                        faults.push(format!("{} {beat}: the way from {} {:?} to {map}{} crosses water and needs SURF: use Act::Sail", leg.id, from.map, from.cell, cell.map_or(String::new(), |c| format!(" {c:?}"))));
                    }
                }
                // A way by sea (a Sail, or a Go that needs SURF) over a waterfall (MB_WATERFALL) is no way: the fall pushes a surfer back, as it did on the Icefall Cave's
                // entrance (BUG-e63c5df0); only Act::Waterfall climbs one.
                if let (Some(from), Some(map)) = (at.as_ref(), match *act { Act::Sail(m, _) => Some(m), _ => target_of(act).map(|t| t.0) }) {
                    let cell = if matches!(act, Act::Sail(..)) { None } else { target_of(act).and_then(|t| t.1) };
                    let by_sea = matches!(act, Act::Sail(..)) || (world.maps.iter().any(|m| m.id == map) && route(world, from, map, cell).is_none());
                    if by_sea {
                        if let Some(d) = route_surfing(world, from, map, cell) {
                            if let Some((m, c)) = crosses_waterfall(world, from, &d).filter(|(m, _)| !climbed.contains(m.as_str())) {
                                faults.push(format!("{} {beat}: the way by sea from {} {:?} to {map} crosses a waterfall at {m} {c:?}: a surfer is pushed back there; the walk needs Act::Waterfall or another way", leg.id, from.map, from.cell));
                            }
                        }
                    }
                }
                if let Act::Waterfall(m) = *act {
                    climbed.insert(m);
                }
                at = after(world, &at, act);
            }
        }
        faults
    }

    /// The first waterfall cell (MB_WATERFALL, 0x13) the dirs step on from `from` as a surfer.
    fn crosses_waterfall(world: &World, from: &At, dirs: &[Cell]) -> Option<(String, Cell)> {
        let mut at = from.clone();
        for d in dirs {
            at = step_surfing(world, &at, *d)?;
            let m = world.map(&at.map);
            let (x, y) = (at.cell.0, at.cell.1);
            if x >= 0 && y >= 0 && (x as usize) < m.width() && (y as usize) < m.height() && m.behaviors[y as usize * m.width() + x as usize] == 0x13 {
                return Some((at.map.clone(), at.cell));
            }
        }
        None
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
                Act::Ferry(_, _, row) => here = Some(ferry_landing(row).0),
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
            let mut at: Option<At> = leg.from.as_deref().and_then(|p| landing_of(world, p));
            for (n, (beat, act)) in leg.acts.iter().enumerate() {
                at = after(world, &at, act);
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
        let mut at: Option<At> = leg.from.as_deref().and_then(|p| landing_of(world, p));
        let mut out = Vec::new();
        for (_, act) in &leg.acts {
            out.push(at.clone());
            at = after(world, &at, act);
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

    // ---------------------------------------------------------------------------------------------------------------------------------
    // Three more of what P02 hit (12-17), read before the legs are played: (a) a walk shut by a Strength boulder that no earlier act moves, (b) a way
    // that needs a ledge jumped against its direction, (c) a Go beat whose walk is long enough to meet the watch's circle clock.
    // ---------------------------------------------------------------------------------------------------------------------------------

    /// FireRed's jump behaviours (MB_JUMP_EAST 0x38 to MB_JUMP_SOUTH 0x3b): a cell one only goes over in its own direction.
    fn is_jump(behavior: u16) -> bool {
        (0x38..=0x3b).contains(&behavior)
    }

    /// The world with every pushable boulder of `map` taken away.
    fn without_boulders(world: &World, map: &str) -> World {
        let mut w = world.clone();
        if let Some(m) = w.maps.iter_mut().find(|m| m.id == map) {
            m.npcs.retain(|n| !n.pushable());
        }
        w
    }

    /// The world with every ledge a plain cell (a jump cell may be walked on from any side).
    fn without_ledges(world: &World) -> World {
        let mut w = world.clone();
        for m in &mut w.maps {
            for b in m.behaviors.iter_mut().filter(|b| is_jump(**b)) {
                *b = 0;
            }
        }
        w
    }

    /// The world with every breakable rock (ROCK SMASH) of `map` taken away.
    fn without_rocks(world: &World, map: &str) -> World {
        let mut w = world.clone();
        if let Some(m) = w.maps.iter_mut().find(|m| m.id == map) {
            m.npcs.retain(|n| !n.script.ends_with("RockSmash"));
        }
        w
    }

    /// The maps whose boulders an act moves: Act::Clear and Act::Push name the map.
    fn moves_boulders_of(act: &Act) -> Option<&'static str> {
        match *act {
            Act::Clear(map, _) | Act::Push(map) => Some(map),
            _ => None,
        }
    }

    /// The faults of a walk that has no way at all (not on foot, not by SURF; for a Sail, not by sea): the way exists once a map's Strength boulders are gone (and no
    /// act before has moved that map's and left them moved), or once a map's breakable rocks are gone (and no Act::Smash before it), or once every ledge may be jumped
    /// from any side. A Clear leaves its map's boulders moved only until the player leaves the map: FireRed puts them back home when the map is entered again
    /// (strength.rs), so the way back through a map is read with its boulders at home; a Push into a hole (Seafoam) is for good (the boulder is gone).
    /// Returns (faults, the walks with no way and no reason found).
    fn shut_faults(world: &World, legs: &[Leg]) -> (Vec<String>, Vec<String>) {
        let (mut faults, mut unexplained) = (Vec::new(), Vec::new());
        let boulder_maps: Vec<String> = world.maps.iter().filter(|m| m.npcs.iter().any(|n| n.pushable())).map(|m| m.id.clone()).collect();
        let rock_maps: Vec<String> = world.maps.iter().filter(|m| m.npcs.iter().any(|n| n.script.ends_with("RockSmash"))).map(|m| m.id.clone()).collect();
        let flat = without_ledges(world);
        let mut pushed: BTreeSet<&'static str> = BTreeSet::new();
        let mut smashed: BTreeSet<&'static str> = BTreeSet::new();
        for leg in legs {
            let at_before = positions(world, leg);
            // The map whose boulders a Clear moved, while the player has not left it.
            let mut fresh: Option<&'static str> = None;
            for (n, (beat, act)) in leg.acts.iter().enumerate() {
                let here = at_before[n].as_ref().map(|a| a.map.as_str());
                if fresh.is_some() && here != fresh {
                    fresh = None;
                }
                let own = moves_boulders_of(act);
                let (map, cell, sea) = match (target_of(act), act) {
                    (Some((m, c)), _) => (m, c, false),
                    (None, Act::Sail(m, _)) => (*m, None, true),
                    _ => ("", None, false),
                };
                if let Some(m) = own {
                    if matches!(act, Act::Push(_)) {
                        pushed.insert(m);
                    }
                }
                if let Act::Smash(m, _) = *act {
                    smashed.insert(m);
                }
                let Some(from) = at_before[n].clone() else {
                    if own.is_some() && matches!(act, Act::Clear(..)) {
                        fresh = own;
                    }
                    continue;
                };
                let skip = map.is_empty() || matches!(act, Act::Unlock(..)) || world.maps.iter().all(|m| m.id != map) || (from.map == map && cell.is_none() && !sea);
                if !skip {
                    let reach = |w: &World| route_surfing(w, &from, map, cell).is_some() || (!sea && route(w, &from, map, cell).is_some());
                    if !reach(world) {
                        let goal = format!("{} {:?} {} {map}{}", from.map, from.cell, if sea { "by sea to" } else { "to" }, cell.map_or(String::new(), |c| format!(" {c:?}")));
                        let shut_by: Vec<&String> = boulder_maps.iter().filter(|b| reach(&without_boulders(world, b))).collect();
                        let rocks: Vec<&String> = rock_maps.iter().filter(|b| reach(&without_rocks(world, b))).collect();
                        if !shut_by.is_empty() {
                            let open = shut_by.iter().any(|b| pushed.contains(b.as_str()) || fresh == Some(b.as_str()) || own == Some(b.as_str()));
                            if !open {
                                let back = if shut_by.iter().any(|b| leg_moved_before(legs, leg, n, b)) { " (an act before it moved them, but FireRed puts a map's boulders back when the player re-enters it: the way back needs its own Act::Clear)" } else { "" };
                                faults.push(format!("{} {beat}: the way from {goal} is shut by a Strength boulder of {}: no act before it moves one that stays (Act::Clear or Act::Push){back}", leg.id, shut_by.iter().map(|b| b.as_str()).collect::<Vec<_>>().join(", ")));
                            }
                        } else if !rocks.is_empty() {
                            if !rocks.iter().any(|r| smashed.contains(r.as_str())) {
                                faults.push(format!("{} {beat}: the way from {goal} is shut by a breakable rock of {}: no Act::Smash before it", leg.id, rocks.iter().map(|b| b.as_str()).collect::<Vec<_>>().join(", ")));
                            }
                        } else if !sea && route(&flat, &from, map, cell).is_some() {
                            faults.push(format!("{} {beat}: the way from {goal} needs a ledge jumped against its direction (MB_JUMP_*): the walk cannot go that way", leg.id));
                        } else if leg.acts[..n].iter().rev().take_while(|(b, _)| b == beat).any(|(_, a)| matches!(a, Act::CutDoor(..) | Act::Read(..) | Act::Unlock(..))) || SCRIPTED_WAYS.iter().any(|(a, b)| *a == from.map && *b == map) {
                            // A door cut or a sign read in the beat opens the way, or a script of the story carries the player (SCRIPTED_WAYS).
                        } else {
                            unexplained.push(format!("{} {beat}: no way from {goal} (a script opens one, or it is shut)", leg.id));
                        }
                    }
                }
                if matches!(act, Act::Clear(..)) {
                    fresh = own;
                }
            }
        }
        (faults, unexplained)
    }

    /// Ways no plain walk has and a script of the story makes (the checker cannot see a script open a door or carry the player): the League's doors open when
    /// the room's trainer is beaten, BILL's boat takes the player from Cinnabar's Center to One Island's, the credits end in Vermilion, Mt. Ember's cave mouth is
    /// opened by CELIO's variable (class 4).
    const SCRIPTED_WAYS: &[(&str, &str)] = &[
        ("league_lorelei", "league_bruno"),
        ("league_bruno", "league_agatha"),
        ("league_agatha", "league_lance"),
        ("league_lance", "league_champion"),
        ("cinnabar_center", "one_island_center"),
        ("hall_of_fame", "vermilion"),
        ("mt_ember_exterior", "mt_ember_ruby_path_b2f"),
    ];

    /// Whether an act of the leg before act `n` (or of an earlier leg) Cleared the map's boulders: for the message only.
    fn leg_moved_before(legs: &[Leg], leg: &Leg, n: usize, map: &str) -> bool {
        let mut seen = false;
        for l in legs {
            let upto = if std::ptr::eq(l, leg) { n } else { l.acts.len() };
            seen |= l.acts[..upto].iter().any(|(_, a)| matches!(a, Act::Clear(m, _) if *m == map));
            if std::ptr::eq(l, leg) {
                break;
            }
        }
        seen
    }

    /// Frames a step takes on foot and running (story_smoke: 16 ticks on foot, 8 running).
    const STEP_FRAMES: usize = 16;
    const SPRINT_FRAMES: usize = 8;

    /// Half of story_watch's CIRCLE_FRAMES: the leg clock ends a walk, so a Go beat should be well inside it. Read from the source, so a change there is seen here.
    fn half_circle() -> usize {
        let text = include_str!("story_watch.rs");
        let line = text.lines().find(|l| l.contains("const CIRCLE_FRAMES: u32")).expect("story_watch.rs holds CIRCLE_FRAMES");
        let number: String = line.split('=').nth(1).expect("a value").chars().filter(|c| c.is_ascii_digit()).collect();
        number.parse::<usize>().expect("a number") / 2
    }

    /// The frames of each beat's walks of a leg: the steps of each Go and Sprint route, from where the player stands, times the frames a step takes.
    fn beat_frames(world: &World, leg: &Leg) -> Vec<(&'static str, usize)> {
        let at_before = positions(world, leg);
        let mut totals: Vec<(&'static str, usize)> = Vec::new();
        for (n, (beat, act)) in leg.acts.iter().enumerate() {
            let (Act::Go(map, cell) | Act::Sprint(map, cell)) = *act else { continue };
            let Some(from) = at_before[n].clone() else { continue };
            if world.maps.iter().all(|m| m.id != map) {
                continue;
            }
            let Some(way) = route(world, &from, map, cell.map(|(x, y)| Cell(x, y))) else { continue };
            let frames = way.len() * if matches!(act, Act::Sprint(..)) { SPRINT_FRAMES } else { STEP_FRAMES };
            match totals.iter_mut().find(|t| t.0 == *beat) {
                Some(t) => t.1 += frames,
                None => totals.push((beat, frames)),
            }
        }
        totals
    }

    /// The beats whose Go and Sprint acts, walked one after the other along the plain way, take more than `limit` frames.
    fn long_walks(world: &World, legs: &[Leg], limit: usize) -> Vec<String> {
        let mut out = Vec::new();
        for leg in legs {
            for (beat, frames) in beat_frames(world, leg) {
                if frames > limit {
                    out.push(format!("{} {beat}: its walks take about {frames} frames, over {limit} (half of the watch's circle clock)", leg.id));
                }
            }
        }
        out
    }

    /// The leg clock (FR3D_STORY_LEG_SECONDS 1500 s) at the slowest rate the play test has run (about 80 frames a second): the frames a leg may take in all.
    const LEG_CLOCK_FRAMES: usize = 1500 * 80;

    /// Each leg's walking frames in all (the frames of its beats' routes): printed per leg; a leg whose walks alone take over the clock is named.
    fn leg_totals(world: &World, legs: &[Leg]) -> (Vec<String>, Vec<String>) {
        let (mut lines, mut faults) = (Vec::new(), Vec::new());
        for leg in legs {
            let total: usize = beat_frames(world, leg).iter().map(|b| b.1).sum();
            lines.push(format!("{}: about {total} frames of walking", leg.id));
            if total > LEG_CLOCK_FRAMES {
                faults.push(format!("{}: its walks alone take about {total} frames, over the leg clock's {LEG_CLOCK_FRAMES} (1500 s at 80 frames a second)", leg.id));
            }
        }
        (lines, faults)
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


    /// Class (a) on the real data: Mt. Ember's Ruby Path B2F, walked to its stairs with no act that moves its boulders, is shut; with Act::Clear before it is not.
    #[test]
    fn a_walk_shut_by_a_boulder_no_act_moves_is_named() {
        let world = world();
        // Any cell of B2F that a walk from the floor's stairs reaches only without its boulders: found in the data.
        let b2f = "mt_ember_ruby_path_b2f";
        let m = world.maps.iter().find(|m| m.id == b2f).expect("B2F");
        let from = standing(&world, b2f, m.spawn);
        let free = without_boulders(&world, b2f);
        let target = (0..m.height() as i32)
            .flat_map(|y| (0..m.width() as i32).map(move |x| Cell(x, y)))
            .find(|c| m.terrain_walkable(*c) && route(&world, &from, b2f, Some(*c)).is_none() && route_surfing(&world, &from, b2f, Some(*c)).is_none() && route(&free, &from, b2f, Some(*c)).is_some())
            .expect("a cell of B2F that only its boulders keep the walk from");
        let (x, y) = (target.0, target.1);
        let shut = vec![Leg { id: "SHUT".into(), place: Some(b2f.into()), from: Some(b2f.into()), acts: vec![("b", Act::Go(b2f, Some((x, y))))], script_end: false }];
        let (faults, _) = shut_faults(&world, &shut);
        assert!(faults.iter().any(|f| f.starts_with("SHUT b:") && f.contains("Strength boulder") && f.contains(b2f)), "{faults:#?}");
        let open = vec![Leg { id: "OPEN".into(), place: Some(b2f.into()), from: Some(b2f.into()), acts: vec![("b", Act::Clear(b2f, (x, y))), ("b", Act::Go(b2f, Some((x, y))))], script_end: false }];
        let (faults, _) = shut_faults(&world, &open);
        assert!(faults.is_empty(), "{faults:#?}");
    }

    /// The way back: Mt. Ember's B2F boulders, moved by a Clear, stand at home again once the player has left and come back (strength.rs), so a later walk through
    /// them is shut; the same walk with no map between is not.
    #[test]
    fn a_way_back_through_boulders_that_are_home_again_is_named() {
        let world = world();
        let b2f = "mt_ember_ruby_path_b2f";
        let m = world.maps.iter().find(|m| m.id == b2f).expect("B2F");
        let start = standing(&world, b2f, m.spawn);
        let free = without_boulders(&world, b2f);
        let cells: Vec<Cell> = (0..m.height() as i32).flat_map(|y| (0..m.width() as i32).map(move |x| Cell(x, y))).filter(|c| m.terrain_walkable(*c)).collect();
        // A neighbouring map X the player walks to from B2F's spawn, and a cell c of B2F that only its boulders keep the walk back from X.
        let mut found = None;
        'neighbours: for w in &m.warps {
            let Some(x) = world.maps.iter().find(|o| o.id == w.map && o.id != b2f) else { continue };
            let Some(from_x) = landing_of(&world, &x.id) else { continue };
            if route(&world, &start, &x.id, None).is_none() {
                continue;
            }
            for c in &cells {
                if route(&world, &from_x, b2f, Some(*c)).is_none() && route_surfing(&world, &from_x, b2f, Some(*c)).is_none() && route(&free, &from_x, b2f, Some(*c)).is_some() {
                    found = Some((x.id.clone(), *c));
                    break 'neighbours;
                }
            }
        }
        let (x, c) = found.expect("B2F holds a cell only its boulders keep the walk back from a neighbouring map");
        let x: &'static str = Box::leak(x.into_boxed_str());
        let mk = |id: &str, acts| Leg { id: id.into(), place: None, from: Some(b2f.into()), acts, script_end: false };
        let back = mk("BACK", vec![("b", Act::Clear(b2f, (c.0, c.1))), ("b", Act::Go(x, None)), ("b", Act::Go(b2f, Some((c.0, c.1))))]);
        let (faults, _) = shut_faults(&world, &[back]);
        assert!(faults.iter().any(|f| f.starts_with("BACK b:") && f.contains("Strength boulder") && f.contains("puts a map's boulders back")), "{faults:#?}");
        let again = mk("AGAIN", vec![("b", Act::Clear(b2f, (c.0, c.1))), ("b", Act::Go(x, None)), ("b", Act::Clear(b2f, (c.0, c.1))), ("b", Act::Go(b2f, Some((c.0, c.1))))]);
        let (faults, _) = shut_faults(&world, &[again]);
        assert!(faults.is_empty(), "a Clear in front of the way back opens it: {faults:#?}");
    }

    /// A Ferry puts the player on its row's landing (and a Go after it is read from there, not skipped); a Sail with no way by sea is named.
    #[test]
    fn a_ferry_lands_the_player_and_the_walk_after_it_is_read() {
        let world = world();
        let leg = Leg { id: "FERRY".into(), place: None, from: Some("vermilion".into()), acts: vec![("b", Act::Ferry("vermilion", "FerrySailor", "One Island")), ("b", Act::Go("one_island_harbor", None)), ("b", Act::Go("one_island", None))], script_end: false };
        let at = positions(&world, &leg);
        let landed = at[1].clone().expect("the ferry lands the player");
        assert_eq!((landed.map.as_str(), landed.cell), ("one_island_harbor", Cell(8, 5)));
        assert!(at[2].is_some(), "the walk after it is read from the landing");
        for row in ["Vermilion", "One Island", "Two Island", "Three Island", "Four Island", "Five Island", "Six Island", "Seven Island", "Navel Rock", "Birth Island", "Cinnabar Island"] {
            let (map, cell) = ferry_landing(row);
            let m = world.maps.iter().find(|m| m.id == map).unwrap_or_else(|| panic!("{row} lands on {map}, no map"));
            assert!(m.terrain_walkable(cell), "{row}: {map} {cell:?}");
        }
    }

    /// A walk shut by a breakable rock is named until an Act::Smash on the map stands in front of it (found in the data: a cell of a rock map that only its rocks keep the walk from).
    #[test]
    fn a_walk_shut_by_a_rock_is_named_until_a_smash() {
        let world = world();
        let mut found = None;
        'maps: for m in world.maps.iter().filter(|m| m.npcs.iter().any(|n| n.script.ends_with("RockSmash"))) {
            let free = without_rocks(&world, &m.id);
            // Any walkable start: the spawn and each warp's cell.
            let starts: Vec<Cell> = std::iter::once(m.spawn).chain(m.warps.iter().map(|w| w.at)).filter(|c| m.terrain_walkable(*c)).collect();
            for s in starts {
                let from = standing(&world, &m.id, s);
                for y in 0..m.height() as i32 {
                    for x in 0..m.width() as i32 {
                        let c = Cell(x, y);
                        if m.terrain_walkable(c) && route(&world, &from, &m.id, Some(c)).is_none() && route_surfing(&world, &from, &m.id, Some(c)).is_none() && route(&free, &from, &m.id, Some(c)).is_some() && !boulder_blocked(&world, &from, &m.id, c) {
                            found = Some((m.id.clone(), s, (x, y), m.npcs.iter().find(|n| n.script.ends_with("RockSmash")).map(|n| (n.at.0, n.at.1)).unwrap()));
                            break 'maps;
                        }
                    }
                }
            }
        }
        let Some((map, start, (x, y), rock)) = found else {
            eprintln!("no cell of any map is kept from a walk by its breakable rocks alone: the check has nothing to name on this data");
            return;
        };
        let map: &'static str = Box::leak(map.into_boxed_str());
        let shut = Leg { id: "ROCK".into(), place: None, from: Some(map.into()), acts: vec![("a", Act::Go(map, Some((start.0, start.1)))), ("b", Act::Go(map, Some((x, y))))], script_end: false };
        let (faults, _) = shut_faults(&world, &[shut]);
        assert!(faults.iter().any(|f| f.starts_with("ROCK b:") && f.contains("breakable rock") && f.contains(map)), "{map} ({x}, {y}): {faults:#?}");
        let open = Leg { id: "OPENED".into(), place: None, from: Some(map.into()), acts: vec![("a", Act::Go(map, Some((start.0, start.1)))), ("b", Act::Smash(map, rock)), ("b", Act::Go(map, Some((x, y))))], script_end: false };
        let (faults, _) = shut_faults(&world, &[open]);
        assert!(!faults.iter().any(|f| f.starts_with("OPENED ")), "{faults:#?}");
    }

    /// Class (b) on the real data: a cell a map's ledges keep the walk from (a ledge only goes one way) is named when walked to.
    #[test]
    fn a_way_that_needs_a_ledge_jumped_against_its_direction_is_named() {
        let world = world();
        let flat = without_ledges(&world);
        let mut found = None;
        'maps: for m in world.maps.iter().filter(|m| m.behaviors.iter().any(|b| is_jump(*b))) {
            let from = standing(&world, &m.id, m.spawn);
            // Only the cells within two of a ledge cell can be ones a ledge keeps the walk from (the search stays small).
            let w = m.width() as i32;
            let jumps: Vec<Cell> = m.behaviors.iter().enumerate().filter(|(_, b)| is_jump(**b)).map(|(i, _)| Cell(i as i32 % w, i as i32 / w)).take(40).collect();
            for j in jumps {
                for (dx, dy) in [(0, -2), (0, 2), (-2, 0), (2, 0), (0, -1), (0, 1), (-1, 0), (1, 0)] {
                    let c = Cell(j.0 + dx, j.1 + dy);
                    if c.0 >= 0 && c.1 >= 0 && c.0 < w && (c.1 as usize) < m.height()
                        && m.terrain_walkable(c) && route(&world, &from, &m.id, Some(c)).is_none() && route_surfing(&world, &from, &m.id, Some(c)).is_none() && route(&flat, &from, &m.id, Some(c)).is_some()
                        && !boulder_blocked(&world, &from, &m.id, c)
                    {
                        found = Some((m.id.clone(), (c.0, c.1)));
                        break 'maps;
                    }
                }
            }
        }
        let Some((map, (x, y))) = found else {
            eprintln!("no cell of any map is kept from a walk by a ledge's direction alone: the check has nothing to name on this data");
            return;
        };
        let map: &'static str = Box::leak(map.into_boxed_str());
        let legs = vec![Leg { id: "LEDGE".into(), place: Some(map.into()), from: Some(map.into()), acts: vec![("b", Act::Go(map, Some((x, y))))], script_end: false }];
        let (faults, _) = shut_faults(&world, &legs);
        assert!(faults.iter().any(|f| f.starts_with("LEDGE b:") && f.contains("ledge jumped against")), "{map} ({x}, {y}): {faults:#?}");
    }

    fn boulder_blocked(world: &World, from: &At, map: &str, c: Cell) -> bool {
        world.maps.iter().filter(|m| m.npcs.iter().any(|n| n.pushable())).any(|m| route(&without_boulders(world, &m.id), from, map, Some(c)).is_some())
    }

    /// Class (c): the frames of a beat's walks are the steps of its routes times the frames a step takes; over the limit is named, under it is not.
    #[test]
    fn a_beat_whose_walks_take_too_many_frames_is_named() {
        let world = world();
        let leg = |acts| vec![Leg { id: "WALK".into(), place: Some("route1".into()), from: Some("pallet".into()), acts, script_end: false }];
        let long = leg(vec![("b", Act::Go("route1", None)), ("b", Act::Go("viridian", None))]);
        let steps = route(&world, &standing(&world, "pallet", world.map("pallet").spawn), "viridian", None).expect("Pallet to Viridian").len();
        assert!(steps > 10, "{steps}");
        assert!(long_walks(&world, &long, STEP_FRAMES * steps / 2).iter().any(|f| f.starts_with("WALK b:")), "{:?}", long_walks(&world, &long, STEP_FRAMES * steps / 2));
        assert!(long_walks(&world, &long, STEP_FRAMES * steps * 4).is_empty());
        let running = leg(vec![("b", Act::Sprint("viridian", None))]);
        assert!(long_walks(&world, &running, STEP_FRAMES * steps).is_empty(), "a running walk takes half the frames a step on foot does");
        assert!(half_circle() > 10_000 && half_circle() <= 36_000, "the watch's circle clock is read from story_watch.rs: {}", half_circle());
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
        let world_for_shut = world.clone();
        let mut world = world;
        faults.extend(onload_faults(&mut world, &legs, &scripts, &people, &start));
        let (shut, unexplained) = shut_faults(&world_for_shut, &legs);
        println!("every fault is listed by leg and beat below (one pass lists all)");
        faults.extend(shut);
        // A walk with no way at all, not by land, SURF, a boulder, a rock or a ledge, is a fault: a script that opens one is an act of the chain (Unlock, Clear, ...).
        faults.extend(unexplained);
        faults.extend(long_walks(&world_for_shut, &legs, half_circle()));
        let (totals, over) = leg_totals(&world_for_shut, &legs);
        println!("walking frames per leg:\n{}", totals.join("\n"));
        faults.extend(over);
        println!("not read (cleared only by a map's own scripts):\n{}", unread.join("\n"));
        // Faults of legs already played: the leg reached the end in the real game (S02 was played in 0.18.x and is not replayed), so they are known, printed and not asserted.
        const PLAYED: &[&str] = &["S02 "];
        let (known, faults): (Vec<String>, Vec<String>) = faults.into_iter().partition(|f| PLAYED.iter().any(|p| f.starts_with(p)));
        println!("known (leg already played):\n{}", known.join("\n"));
        assert!(faults.is_empty(), "faults:\n{}", faults.join("\n"));
    }
}
