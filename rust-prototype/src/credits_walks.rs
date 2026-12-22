//! After the credits: the ways to the places the story games end on are walked through the program's own step (`Game::tick`: collisions, elevation, warps) on FireRed's
//! own data, as Icefall's ice is (puzzle_tests.rs): Seafoam Islands B4F to ARTICUNO, Navel Rock from the harbour to Ho-Oh and Lugia and back, Birth Island's harbour to
//! the triangle's end. The Trainer Tower from its door to the roof is walked, trainer by trainer, in field_screen/tower_floor_tests.rs. A way that does not go
//! through is a fault of the program or of the data, not of the test.

use super::*;
use std::collections::{HashMap, VecDeque};

fn world() -> World {
    World::load(&game_data("world.json")).unwrap()
}

fn at(world: &World, map: &str, cell: Cell) -> Game {
    let mut g = Game::new(world, map);
    g.position = cell;
    g.elevation = world.map(map).elevation(cell);
    g.previous = (map.into(), cell);
    // After the credits he has the bicycle: on the Cycling Road he rides it (the slope's pull, MB_CYCLING_ROAD_PULL_DOWN, takes a rider south and a walker is not taken).
    if matches!(map, "route16" | "route17" | "route18") {
        g.mount = Some(crate::riding::Mount::bicycle());
    }
    g
}

/// How he stands on a cell: on foot (0), surfing (1), riding (2). A cell reached on foot is not the same state as the cell reached on the water (a master on Route 18 is fought from
/// the water in front of him, which a walker on the shore never reaches), so the walks key what they have seen by the cell AND this.
fn stance(g: &Game) -> u8 {
    if g.surf.is_some() {
        1
    } else if g.mount.is_some() {
        2
    } else {
        0
    }
}

/// The state a walk has seen: the map, the cell and how he stands there.
fn state_key(g: &Game) -> (String, i32, i32, u8) {
    (g.map.clone(), g.position.0, g.position.1, stance(g))
}

#[test]
fn a_cell_on_foot_surfing_and_riding_is_three_states_and_the_same_stance_is_one() {
    let world = world();
    let on_foot = at(&world, "route18", Cell(40, 9));
    let mut surfing = on_foot.clone();
    surfing.surf = Some(crate::surf::Surfer { species: 131, slot: crate::field_move::LENT_SLOT as u8, pid: 0 });
    let mut riding = on_foot.clone();
    riding.mount = Some(crate::riding::Mount::bicycle());
    let keys = [state_key(&on_foot), state_key(&surfing), state_key(&riding)];
    assert!(keys[0] != keys[1] && keys[0] != keys[2] && keys[1] != keys[2], "one cell, three ways to stand on it: {keys:?}");
    assert_eq!(state_key(&surfing), state_key(&surfing.clone()));
}

/// One key press, settled: the step the game takes, and until his motion is over.
fn press(world: &World, game: &Game, d: Cell) -> Game {
    let mut g = game.clone();
    g.facing = d;
    g.continuous = true;
    g.tick(world, Input { direction: Some(d), run: false, interact: false });
    let mut ticks = 0;
    while g.motion.is_some() || g.spin.is_some() || g.slip {
        g.tick(world, Input { direction: Some(d), run: false, interact: false });
        ticks += 1;
        assert!(ticks < 4000, "he never settles at {:?} {:?}", game.map, game.position);
    }
    g
}

/// `press`, and where it moves nothing and water lies ahead, the jump onto it on the Pokemon that carries him (the walks' lent SURF carrier, as the story walks do).
fn press_or_surf(world: &World, game: &Game, d: Cell) -> Game {
    let next = press(world, game, d);
    if next.position == game.position && next.map == game.map && game.surf.is_none() {
        let mut g = game.clone();
        g.facing = d;
        if g.start_surf(world, crate::surf::Surfer { species: 131, slot: crate::field_move::LENT_SLOT as u8, pid: 0 }) {
            let mut ticks = 0;
            while g.motion.is_some() || g.spin.is_some() || g.slip {
                g.tick(world, Input { direction: None, run: false, interact: false });
                ticks += 1;
                assert!(ticks < 4000, "he never settles at {:?} {:?}", game.map, game.position);
            }
            return g;
        }
    }
    next
}

/// Breadth first over (map, cell) by key presses through the game's own step, warps included; `None` when no way reaches `goal`.
fn walk(world: &World, from: Game, goal: &dyn Fn(&Game) -> bool) -> Option<(Game, Vec<String>)> {
    let mut seen: HashMap<(String, i32, i32), (Option<(String, i32, i32)>, &'static str)> = HashMap::new();
    let key = |g: &Game| (g.map.clone(), g.position.0, g.position.1);
    let mut queue = VecDeque::new();
    seen.insert(key(&from), (None, ""));
    queue.push_back(from);
    while let Some(g) = queue.pop_front() {
        if goal(&g) {
            let mut maps = vec![g.map.clone()];
            let mut k = key(&g);
            while let Some((Some(prev), _)) = seen.get(&k) {
                if maps.last() != Some(&prev.0) {
                    maps.push(prev.0.clone());
                }
                k = prev.clone();
            }
            maps.reverse();
            return Some((g, maps));
        }
        assert!(seen.len() < 300_000, "the search is out of hand");
        for (d, name) in [(NORTH, "north"), (SOUTH, "south"), (EAST, "east"), (WEST, "west")] {
            let next = press(world, &g, d);
            let k = key(&next);
            if !seen.contains_key(&k) {
                seen.insert(k.clone(), (Some(key(&g)), name));
                queue.push_back(next);
            }
        }
    }
    let mut by: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
    for k in seen.keys() {
        *by.entry(k.0.as_str()).or_default() += 1;
    }
    eprintln!("the search ended with {} states: {by:?}", seen.len());
    for m in ["navel_rock_summit", "birth_island_exterior"] {
        let mut cells: Vec<(i32, i32)> = seen.keys().filter(|k| k.0 == m).map(|k| (k.1, k.2)).collect();
        cells.sort();
        eprintln!("cells on {m}: {cells:?}");
    }
    None
}

/// Every (map, cell) the game's step reaches from `from` on foot, warps included, up to `cap` states (a flood that does not end is cut there).
fn explore(world: &World, from: Game, cap: usize) -> std::collections::HashSet<(String, i32, i32, u8)> {
    let mut seen = std::collections::HashSet::new();
    seen.insert(state_key(&from));
    let mut queue = VecDeque::from([from]);
    while let Some(g) = queue.pop_front() {
        if seen.len() >= cap {
            break;
        }
        for d in [NORTH, SOUTH, EAST, WEST] {
            let next = press_or_surf(world, &g, d);
            if seen.insert(state_key(&next)) {
                queue.push_back(next);
            }
        }
    }
    seen
}

fn beside(g: &Game, map: &str, target: Cell) -> bool {
    g.map == map && (g.position.0 - target.0).abs() + (g.position.1 - target.1).abs() == 1
}

/// Seafoam Islands B4F (data/maps/SeafoamIslands_B4F): with the current stopped (both boulders of B3F down: the floor loads with LAYOUT_SEAFOAM_ISLANDS_B4F_CURRENT_STOPPED)
/// RED stands on the water where B3F's southern holes let him fall in, (8, 17) and (9, 17), and surfs from there to a cell beside ARTICUNO at (9, 2): the water
/// (elevation 1) runs up to the gap at (10, 4) and (11, 4), land of height 3 that a surfer climbs on to (CanStopSurfing, field_player_avatar.c 569-582), and from
/// it the way goes over the 0 cells (10, 3) and (11, 3) to the height 4 of ARTICUNO's room.
#[test]
fn seafoam_b4f_leads_to_articuno_when_the_current_is_stopped() {
    let mut world = world();
    let floor = world.maps.iter_mut().find(|m| m.id == "seafoam_islands_b4f").unwrap();
    assert!(floor.set_layout_named(Some("current_stopped")));
    let articuno = Cell(9, 2);
    for start in [Cell(8, 17), Cell(9, 17)] {
        let mut from = at(&world, "seafoam_islands_b4f", start);
        assert_eq!(from.elevation, 1, "the fall lands on the water");
        from.surf = Some(crate::surf::Surfer { species: 131, slot: crate::field_move::LENT_SLOT as u8, pid: 0 });
        let (_, maps) = walk(&world, from, &|g| beside(g, "seafoam_islands_b4f", articuno)).unwrap_or_else(|| panic!("no way surfing from {start:?} to a cell beside ARTICUNO"));
        eprintln!("articuno from {start:?}: {maps:?}");
    }
}

/// Navel Rock (data/maps/NavelRock_*): from the harbour the island's climb goes to the summit, where HO-OH is not talked to: it comes at the trigger (9, 12) of the
/// summit's map (NavelRock_Summit coord event, VAR_TEMP_1); and back; the fork's other way down goes to LUGIA at the base, who is talked to from beside him, and back.
#[test]
fn navel_rock_leads_from_the_harbour_to_both_birds_and_back() {
    let world = world();
    let start = at(&world, "navel_rock_harbor", world.map("navel_rock_harbor").spawn);
    let (trigger, lugia) = (Cell(9, 12), Cell(10, 15));
    let (at_ho_oh, maps) = walk(&world, start.clone(), &|g| g.map == "navel_rock_summit" && g.position == trigger).unwrap_or_else(|| panic!("no way from the harbour to HO-OH's trigger on the summit"));
    eprintln!("ho-oh: {maps:?}");
    let (_, back) = walk(&world, at_ho_oh, &|g| g.map == "navel_rock_harbor").unwrap_or_else(|| panic!("no way from HO-OH back to the harbour"));
    eprintln!("ho-oh back: {back:?}");
    let (at_lugia, maps) = walk(&world, start, &|g| beside(g, "navel_rock_base", lugia)).unwrap_or_else(|| panic!("no way from the harbour to a cell beside LUGIA"));
    eprintln!("lugia: {maps:?}");
    let (_, back) = walk(&world, at_lugia, &|g| g.map == "navel_rock_harbor").unwrap_or_else(|| panic!("no way from LUGIA back to the harbour"));
    eprintln!("lugia back: {back:?}");
}

/// The steps between cells of Birth Island's outside through the game's own step (collision, elevation), with `blocked` a cell a thing stands on: the number of
/// presses that moved him, by cell. A press into a wall only turns him and is no step.
fn birth_island_steps(world: &World, from: Cell, blocked: Cell) -> HashMap<(i32, i32), u32> {
    let mut dist = HashMap::new();
    let mut queue = VecDeque::new();
    dist.insert(from.into_pair(), 0);
    queue.push_back(at(world, "birth_island_exterior", from));
    while let Some(g) = queue.pop_front() {
        let d = dist[&g.position.into_pair()];
        for dir in [NORTH, SOUTH, EAST, WEST] {
            let next = press(world, &g, dir);
            if next.map != "birth_island_exterior" || next.position == blocked || dist.contains_key(&next.position.into_pair()) {
                continue;
            }
            dist.insert(next.position.into_pair(), d + 1);
            queue.push_back(next);
        }
    }
    dist
}

trait IntoPair {
    fn into_pair(self) -> (i32, i32);
}
impl IntoPair for Cell {
    fn into_pair(self) -> (i32, i32) {
        (self.0, self.1)
    }
}

/// Birth Island (data/maps/BirthIsland_*): DEOXYS is not walked to, it comes down to the player when the triangle of stones has been touched eleven times
/// (field_specials.c DoDeoxysTriangleInteraction): the triangle stands at the eleven places of sDeoxysCoords in turn, and the touch that follows must come within
/// sDeoxysStepCaps steps of the one before (steps counted on this map, IncrementBirthIslandRockStepCount). From the harbour a cell beside each place is reached, and
/// from a cell beside one place a cell beside the next is within its cap, the triangle itself standing where it stands.
#[test]
fn birth_island_leads_from_the_harbour_through_the_triangles_eleven_touches() {
    use crate::legend::{COORDS, STEP_CAPS};
    let world = world();
    let beside_cell = |a: (i32, i32), t: (u16, u16)| (a.0 - i32::from(t.0)).abs() + (a.1 - i32::from(t.1)).abs() == 1;
    // The harbour's way: the exterior is entered at its door, and the first place of the triangle is reached on foot from there.
    let harbour = at(&world, "birth_island_harbor", world.map("birth_island_harbor").spawn);
    let (arrived, _) = walk(&world, harbour, &|g| g.map == "birth_island_exterior").expect("no way from the harbour to the island's outside");
    let spawn = arrived.position;
    let first = COORDS[0];
    let steps = birth_island_steps(&world, spawn, Cell(i32::from(first.0), i32::from(first.1)));
    let mut stands: Vec<(i32, i32)> = steps.keys().copied().filter(|c| beside_cell(*c, first)).collect();
    stands.sort();
    assert!(!stands.is_empty(), "no cell beside the triangle's first place is reached from the door");
    for stage in 1..COORDS.len() {
        let (next, cap) = (COORDS[stage], u32::from(STEP_CAPS[stage - 1]));
        let blocked = Cell(i32::from(next.0), i32::from(next.1));
        let mut reached: Vec<(i32, i32)> = vec![];
        for from in &stands {
            let steps = birth_island_steps(&world, Cell(from.0, from.1), blocked);
            reached.extend(steps.iter().filter(|(c, n)| **n <= cap && beside_cell(**c, next)).map(|(c, _)| *c));
        }
        reached.sort();
        reached.dedup();
        assert!(!reached.is_empty(), "touch {}: from the cells beside {:?} no cell beside {:?} is within {cap} steps (stands: {stands:?})", stage + 1, COORDS[stage - 1], next);
        stands = reached;
    }
}

// ---- The second League run (data/maps/PokemonLeague_*, IndigoPlateau_PokemonCenter_1F) ----

use crate::core::{Data as CoreData, Rules, State};
use crate::field::{Data as Scripts, Host, Step, Vm};

/// include/constants/flags.h: SYS_FLAGS (0x800) + 0x2C, + 0x44.
const FLAG_SYS_GAME_CLEAR: u16 = 0x82C;
const FLAG_SYS_CAN_LINK_WITH_RS: u16 = 0x844;

/// What a script does until its first trainer battle or its end: the trainer fought, the lines shown (by address), and the places it puts a person on for good
/// (`setobjectxyperm`: local id, x, y).
struct Run {
    trainer: Option<u16>,
    said: Vec<u32>,
    placed: Vec<(u16, Vec<u16>)>,
}

fn run(field: &Scripts, core: &CoreData, state: &mut State, label: &str) -> Run {
    let mut vm = Vm::start(field, label).unwrap_or_else(|e| panic!("{label}: {e}"));
    let mut out = Run { trainer: None, said: vec![], placed: vec![] };
    for _ in 0..4096 {
        match vm.run(field, core, state, 64) {
            Err(e) => panic!("{label}: {e}"),
            Ok(Step::End) => break,
            Ok(Step::Host(Host::TrainerBattle { trainer, .. })) => {
                out.trainer = Some(trainer);
                break;
            }
            Ok(Step::Host(Host::Message(a))) => out.said.push(a),
            Ok(Step::Host(Host::Object { command, id, values, .. })) if command == "setobjectxyperm" => out.placed.push((id, values)),
            Ok(Step::Host(Host::Special { name, destination })) => {
                if let Some(d) = destination {
                    // The one special these scripts read besides the zero of the rest (field.rs: IsNationalPokedexEnabled).
                    let value = if name == "IsNationalPokedexEnabled" { u16::from(state.national_pokedex_enabled()) } else { 0 };
                    state.events.var_set(d, value).unwrap();
                }
            }
            Ok(_) => {}
        }
    }
    out
}

fn league_state(core: &CoreData, starter: u16, flags: &[u16]) -> State {
    let mut state = State::new(core, 42, 1234);
    state.rules = Some(Rules::firered());
    state.events.var_set(crate::starter::VAR_STARTER_MON, starter).unwrap();
    for f in flags {
        state.events.flag_set(*f);
    }
    state
}

/// The second League run (opponents.h 735 to 741, the scripts of the five rooms): a player who has the credits behind him (FLAG_SYS_GAME_CLEAR) meets the first
/// teams again, with the rematch intro, until Hoenn is linked (FLAG_SYS_CAN_LINK_WITH_RS, set on One Island at the Sapphire's delivery); with the link each
/// room fights the second team. LORELEI's intro is the one FireRed gives by the link, not by the credits. The Champion's pair is by the first partner.
#[test]
fn the_leagues_rooms_fight_the_second_teams_when_hoenn_is_linked_and_not_before() {
    let (field, core) = (Scripts::source(), CoreData::source());
    // (the room's person, first team, second team, whether the rematch intro comes with the credits or with the link)
    let rooms: [(&str, u16, u16, u16); 4] = [
        ("PokemonLeague_LoreleisRoom_EventScript_Lorelei", 410, 735, FLAG_SYS_CAN_LINK_WITH_RS),
        ("PokemonLeague_BrunosRoom_EventScript_Bruno", 411, 736, FLAG_SYS_GAME_CLEAR),
        ("PokemonLeague_AgathasRoom_EventScript_Agatha", 412, 737, FLAG_SYS_GAME_CLEAR),
        ("PokemonLeague_LancesRoom_EventScript_Lance", 413, 738, FLAG_SYS_GAME_CLEAR),
    ];
    for (label, first, second, intro_flag) in rooms {
        let plain = run(&field, &core, &mut league_state(&core, 0, &[]), label);
        assert_eq!(plain.trainer, Some(first), "{label}: a first run fights the first team");
        let credits = run(&field, &core, &mut league_state(&core, 0, &[FLAG_SYS_GAME_CLEAR]), label);
        assert_eq!(credits.trainer, Some(first), "{label}: the credits alone leave the first team");
        assert_eq!(credits.said != plain.said, intro_flag == FLAG_SYS_GAME_CLEAR, "{label}: the intro after the credits");
        let linked = run(&field, &core, &mut league_state(&core, 0, &[FLAG_SYS_GAME_CLEAR, FLAG_SYS_CAN_LINK_WITH_RS]), label);
        assert_eq!(linked.trainer, Some(second), "{label}: with Hoenn linked the second team");
        assert_ne!(linked.said, plain.said, "{label}: the rematch intro with the link");
    }
    // The Champion: the first partner picks the team (VAR_STARTER_MON 2 SQUIRTLE, 1 BULBASAUR, 0 CHARMANDER: 438 to 440, then 739 to 741).
    let room = "PokemonLeague_ChampionsRoom_EventScript_EnterRoom";
    for (starter, first, second) in [(2u16, 438u16, 739u16), (1, 439, 740), (0, 440, 741)] {
        assert_eq!(run(&field, &core, &mut league_state(&core, starter, &[]), room).trainer, Some(first), "starter {starter}: the first run");
        assert_eq!(run(&field, &core, &mut league_state(&core, starter, &[FLAG_SYS_GAME_CLEAR]), room).trainer, Some(first), "starter {starter}: the credits alone");
        assert_eq!(run(&field, &core, &mut league_state(&core, starter, &[FLAG_SYS_GAME_CLEAR, FLAG_SYS_CAN_LINK_WITH_RS]), room).trainer, Some(second), "starter {starter}: Hoenn linked");
    }
}

/// Indigo Plateau's Pokemon Center (IndigoPlateau_PokemonCenter_1F/scripts.inc): once the National Pokedex is on, the League's door guard is moved to (4, 2), in front
/// of the door, until Hoenn is linked, and says the League is closed for the time being; with the link he stands aside and wishes luck. The same flag that the rooms read.
#[test]
fn the_indigo_gate_closes_after_the_credits_and_opens_with_the_same_link_the_rooms_ask() {
    let (field, core) = (Scripts::source(), CoreData::source());
    let transition = "IndigoPlateau_PokemonCenter_1F_OnTransition";
    let guard = "IndigoPlateau_PokemonCenter_1F_EventScript_DoorGuard";
    let with = |national: bool, link: bool| {
        let mut state = league_state(&core, 0, &[]);
        if national {
            state.enable_national_pokedex().unwrap();
        }
        if link {
            state.events.flag_set(FLAG_SYS_CAN_LINK_WITH_RS);
        }
        state
    };
    let blocked = |national: bool, link: bool| -> (bool, Vec<u32>) {
        let mut state = with(national, link);
        let on_entry = run(&field, &core, &mut state, transition);
        (on_entry.placed.iter().any(|(_, v)| v == &[4, 2]), run(&field, &core, &mut state, guard).said)
    };
    let (before, before_words) = blocked(false, false);
    let (closed, closed_words) = blocked(true, false);
    let (open, open_words) = blocked(true, true);
    assert!(!before && closed && !open, "the guard is put in front of the door by the National Pokedex without the link only: {before} {closed} {open}");
    assert_eq!(before_words, open_words, "before the Pokedex and with the link he wishes luck, the same words");
    assert_ne!(closed_words, open_words, "closed for the time being is another line");
}

/// MELTAN's ball (own-scenes.json POWER_PLANT_MELTAN, at (1, 31) in the Power Plant's entrance hall) is reached on foot from the Power Plant's door.
#[test]
fn the_power_plants_meltan_ball_is_reached_on_foot() {
    let world = world();
    let start = at(&world, "power_plant", world.map("power_plant").spawn);
    let (_, maps) = walk(&world, start, &|g| beside(g, "power_plant", Cell(1, 31))).unwrap_or_else(|| panic!("no way from the Power Plant's door to a cell beside the ball at (1, 31)"));
    eprintln!("meltan: {maps:?}");
}

// ---- Story ways, the Fuchsia stretch ----

/// The Safari Zone, on foot (past the gate's script, which is the paying): from the entrance hall through the centre and the east and north areas to the west
/// area and the Secret House with its HM03 (SURF); and from Fuchsia City to the Warden's house, to whom the GOLD TEETH are given for HM04 (STRENGTH).
#[test]
fn the_safari_zone_leads_on_foot_to_the_secret_house_and_fuchsia_to_the_wardens() {
    let world = world();
    let start = at(&world, "safari_zone_entrance", world.map("safari_zone_entrance").spawn);
    let (_, maps) = walk(&world, start, &|g| g.map == "safari_secret_house").unwrap_or_else(|| panic!("no way from the Safari Zone's entrance to the Secret House"));
    eprintln!("secret house: {maps:?}");
    let city = at(&world, "fuchsia", world.map("fuchsia").spawn);
    let (_, maps) = walk(&world, city, &|g| g.map == "safari_wardens_house").unwrap_or_else(|| panic!("no way from Fuchsia City to the Warden's house"));
    eprintln!("warden: {maps:?}");
}

/// Viridian Gym: from the door through the spinner floor's arrows to a cell beside GIOVANNI at (2, 2), on the program's own step (the arrows spin and stop as
/// FireRed's do; the gym's trainers stand where they do and are not fought here).
#[test]
fn the_viridian_gym_leads_from_its_door_to_giovanni() {
    let world = world();
    let start = at(&world, "viridian_gym", world.map("viridian_gym").spawn);
    let (_, maps) = walk(&world, start, &|g| beside(g, "viridian_gym", Cell(2, 2))).unwrap_or_else(|| panic!("no way from the Viridian Gym's door to a cell beside GIOVANNI"));
    eprintln!("giovanni: {maps:?}");
}

/// The maps whose masters stand where this walk, on foot and with no item, cannot go, and what stops it. Each is walked by its own story walk (story_ways_tests.rs)
/// or is a move away from it; the walk here is only the ground and the warps.
const GATED: [(&str, &str); 0] = [];

/// The Master Trainers (master-trainers.json, own-scenes.json MASTER_*, SHOWME_*): on the map each stands on, the cell in front of each is reached on foot from the map's
/// own start by the game's step, so no title is out of reach by the ground (the eight of Route 23 and Victory Road had no cell at all).
#[test]
fn every_master_trainer_can_be_walked_up_to() {
    let world = world();
    let m = crate::master_trainers::master();
    let mut rows: Vec<(String, u16, [i32; 2], String)> = vec![];
    for b in &m.battlers {
        rows.push((b.map.clone(), b.kind, b.at.expect("a cell"), b.facing.clone()));
    }
    for s in &m.show_me {
        rows.push((s.map.clone(), s.kind, s.at.expect("a cell"), s.facing.clone()));
    }
    let mut by_map: std::collections::BTreeMap<String, Vec<(u16, [i32; 2], String)>> = Default::default();
    for (map, kind, at, facing) in rows {
        by_map.entry(map).or_default().push((kind, at, facing));
    }
    let mut stuck = vec![];
    for (map, people) in by_map {
        let spawn = world.map(&map).spawn;
        let mut dist: HashMap<(i32, i32), ()> = HashMap::new();   // the cells reached, in any stance
        let mut states: std::collections::HashSet<(String, i32, i32, u8)> = Default::default();   // what has been seen: cell AND how he stands there
        let mut queue = VecDeque::new();
        dist.insert((spawn.0, spawn.1), ());
        let start = at(&world, &map, spawn);
        states.insert(state_key(&start));
        queue.push_back(start);
        let blocked: Vec<(i32, i32)> = people.iter().map(|(_, a, _)| (a[0], a[1])).collect();
        let mut flooded: Option<std::collections::HashSet<(String, i32, i32, u8)>> = None;
        while let Some(g) = queue.pop_front() {
            for d in [NORTH, SOUTH, EAST, WEST] {
                let next = press_or_surf(&world, &g, d);
                let k = (next.position.0, next.position.1);
                if next.map != map || blocked.contains(&k) || !states.insert(state_key(&next)) {
                    continue;
                }
                dist.insert(k, ());
                queue.push_back(next);
            }
        }
        for (kind, a, facing) in people {
            let f = match facing.as_str() {
                "north" => (0, -1),
                "south" => (0, 1),
                "west" => (-1, 0),
                _ => (1, 0),
            };
            let front = (a[0] + f.0, a[1] + f.1);
            if !dist.contains_key(&front) {
                // Not on this map's own ground: the way may go through other maps (a house, a cave, a gate) and come back: the flood over every map's step from the start.
                let flood = flooded.get_or_insert_with(|| explore(&world, at(&world, &map, spawn), 400_000));
                if [0u8, 1, 2].iter().any(|st| flood.contains(&(map.clone(), front.0, front.1, *st))) {
                    continue;
                }
                if GATED.iter().any(|(m, _)| *m == map) {
                    continue;
                }
                let m = world.map(&map);
                let fc = Cell(front.0, front.1);
                let near = flood.iter().filter(|k| k.0 == map).min_by_key(|k| (k.1 - front.0).abs() + (k.2 - front.1).abs()).map(|k| (k.1, k.2));
                stuck.push(format!("{map} kind {kind} at {a:?}: the cell in front {front:?} (walkable {}, height {}) is not reached from the start {spawn:?}; the nearest cell reached on this map {near:?}", m.terrain_walkable(fc), m.elevation(fc)));
            }
        }
    }
    assert!(stuck.is_empty(), "{} masters cannot be walked up to:\n{}", stuck.len(), stuck.join("\n"));
}
