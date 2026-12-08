//! The field-move census (piece field-hm-water-and-smash-tests): CUT, ROCK SMASH, STRENGTH, SURF and WATERFALL checked at every place the
//! game needs them, headless, on the real world data. Each test walks every map of the world (or every object of the kind) and collects
//! the places that fail, so one run names them all; a place where a needed field move cannot be done is a failure, not a skip.
//!
//! What each one stands on (all at the pinned decomp):
//! - CUT and ROCK SMASH: data/scripts/field_moves.inc EventScript_CutTree and EventScript_RockSmash, run by `Game::interact_at` from the
//!   object's own script, and under Modern the effect script of field_move.rs (`tree_visit`, `rock_visit`) in their place; RockSmashWildEncounter
//!   (wild_encounter.c 446-462) then tries the map's rock smash table.
//! - STRENGTH: field_player_avatar.c TryPushBoulder (strength.rs) and EventScript_StrengthBoulder.
//! - SURF: field_control_avatar.c GetInteractedWaterScript and field_player_avatar.c CanStopSurfing: boarding from a shore cell and landing
//!   back on the same cell are one rule seen from the two sides.
//! - WATERFALL: GetInteractedWaterScript's waterfall case and Task_UseWaterfall (waterfall.rs); a surfer on a waterfall otherwise is pushed
//!   south (ForcedMovement_PushedSouthByCurrent).
use crate::actors::{Actors, Data, Hold};
use crate::core::{Data as Core, Pokemon, State};
use crate::field::{Data as Scripts, Host, Step, Vm};
use crate::{Cell, Game, Input, World, EAST, MB_WATERFALL, NORTH, SOUTH, WEST};

const BADGE_CUT: u16 = 0x821;
const BADGE_ROCK_SMASH: u16 = 0x825;
const DIRECTIONS: [Cell; 4] = [NORTH, SOUTH, WEST, EAST];

fn world() -> World {
    World::load(&crate::game_data("world.json")).unwrap()
}

/// What one visit to a tree or a rock did.
#[derive(Default)]
struct Visit {
    effect_slot: Option<i16>,
    removed: bool,
    encounter_asked: bool,
    lines: Vec<String>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Who {
    /// A team Pokemon that knows the move.
    Team,
    /// Nobody knows it: the technique's own default is lent.
    Lent,
    /// The badge is missing.
    NoBadge,
    /// Modern, the badge but not the HM in the bag.
    NoHm,
}

/// A cell beside an object that the player stands on to press A at it.
#[derive(Clone, Copy, Debug)]
struct Stand {
    cell: Cell,
    /// On the water he stands on his Pokemon (a surfer).
    surfing: bool,
    /// Another tree or rock stands on the cell: the player has cut or smashed it first (its removeobject set this flag).
    cleared: Option<u16>,
}

/// Every cell beside the object at `at` of `map` from which FireRed's A reaches it, by FireRed's own rule:
/// - the player can stand there: the cell's collision bits are clear (MapGridGetCollisionAt), on the land or, surfing, on the water; a person
///   standing there keeps him off it, and another tree or rock there is one he has cut or smashed before (`Stand::cleared`);
/// - the object answers him: A asks the object in front at the player's elevation (field_control_avatar.c 351-361 GetInFrontOfPlayerPosition:
///   0 where the player's own cell is elevation 0, else PlayerGetElevation, field_player_avatar.c 1092-1095, the last elevation that was
///   neither 0 nor 15, event_object_movement.c 8400-8412), and GetObjectEventIdByPosition (event_object_movement.c 2324-2347) finds the object
///   only where ObjectEventDoesElevationMatch holds: either elevation 0, or the two equal.
/// An elevation-15 cell keeps the elevation the player came with, which no single cell names: such a cell is an Err, not a guess.
fn stand_cells(state: &State, data: &Data, world: &World, map: &str, at: Cell, elevation: u8) -> Result<Vec<Stand>, String> {
    let m = world.map(map);
    let objects = data.maps.get(map).map(|o| o.objects.as_slice()).unwrap_or(&[]);
    let mut out = Vec::new();
    for d in DIRECTIONS {
        let cell = at.offset(d);
        if !m.terrain_walkable(cell) {
            continue;
        }
        let own = m.elevation(cell);
        if own == 15 {
            return Err(format!("the cell {cell:?} beside it is elevation 15: the player's elevation there is the one he came with"));
        }
        if own != 0 && elevation != 0 && own != elevation {
            continue;
        }
        let surfing = m.water(cell);
        if surfing && m.behavior(cell) == crate::surf::MB_FAST_WATER {
            continue;
        }
        let mut cleared = None;
        let mut blocked = false;
        for o in objects.iter().filter(|o| o.at == cell && o.here(state)) {
            if (o.script == "EventScript_CutTree" || o.script == "EventScript_RockSmash") && o.flag != 0 {
                cleared = Some(o.flag);
            } else {
                blocked = true;
            }
        }
        if !blocked {
            out.push(Stand { cell, surfing, cleared });
        }
    }
    Ok(out)
}

/// A on the object at `at` of `map` from `stand`, as the field does it under Modern, and the script run to its end.
fn visit(core: &Core, scripts: &Scripts, data: &Data, world: &mut World, fixed: &World, map: &str, at: Cell, label: &str, who: Who, stand: Stand) -> Result<Visit, String> {
    let (badge, hm, effect_number, move_name, effect_label, lent_for): (u16, &str, u16, &str, &str, fn(&Core, &State) -> Option<(&'static str, crate::field_move::Doer)>) =
        if label == "EventScript_CutTree" {
            (BADGE_CUT, "ITEM_HM01", 2, "MOVE_CUT", "EventScript_FldEffCut", crate::field_move::tree_visit)
        } else {
            (BADGE_ROCK_SMASH, "ITEM_HM06", 37, "MOVE_ROCK_SMASH", "EventScript_FldEffRockSmash", crate::field_move::rock_visit)
        };
    let mut state = State::new(core, 1, 2);
    // A kind that cannot learn CUT or ROCK SMASH (machines 50 and 55: HM01 and HM06), so that nobody is a better doer than the lent default;
    // a team doer knows the move (D-583: who knows it does it).
    let kind = *core.tmhm_learnsets.keys().filter(|s| !core.can_learn_tmhm(**s, 50) && !core.can_learn_tmhm(**s, 55)).min().ok_or("a kind that can learn neither CUT nor ROCK SMASH")?;
    let mut mon = Pokemon::create(core, &mut state.rng, kind, 20, 31, Some(0), crate::core::OtId::Player, state.trainer_id)?;
    mon.nickname = Some("SKY".into());
    state.party = vec![mon];
    if who != Who::NoBadge {
        state.events.flag_set(badge);
    }
    if !matches!(who, Who::NoBadge | Who::NoHm) {
        state.bag.add(core, &mut state.events, core.ids[hm], 1);
    }
    if who == Who::Team {
        state.party[0].moves[1] = core.ids[move_name];
    }
    if let Some(flag) = stand.cleared {
        state.events.flag_set(flag);
    }
    let mut game = Game::new(fixed, map);
    game.position = stand.cell;
    game.elevation = world.map(map).elevation(stand.cell);
    if stand.surfing {
        game.surf = Some(crate::surf::Surfer { species: 131, slot: crate::field_move::LENT_SLOT as u8, pid: 0 });
    }
    game.facing = Cell(at.0 - game.position.0, at.1 - game.position.1);
    game.field_scripts = true;
    let mut actors = Actors::default();
    actors.load(data, map, &state, &[])?;
    actors.sync(world, &state);
    game.interact_at(world, at);
    let Some((started, _)) = game.pending_script.take() else { return Err("A on it starts no script".into()) };
    if started != label {
        return Err(format!("A starts {started}, not {label}"));
    }
    let Some(object) = actors.actors.iter().find(|a| a.object.script == label && a.at == at && a.present).map(|a| a.object.local_id) else {
        return Err("no such object stands there".into());
    };
    let lent = lent_for(core, &state);
    let run = lent.map_or(label.to_string(), |(effect, _)| effect.to_string());
    debug_assert!(run == label || run == effect_label);
    state.events.var_set(0x800f, object).map_err(|e| e.to_string())?;
    let mut vm = Vm::start(scripts, &run)?;
    if let Some((_, doer)) = lent {
        vm.field_effect_arguments[0] = doer.slot() as i16;
        vm.lent = match doer {
            crate::field_move::Doer::Lent(species) => Some(species),
            crate::field_move::Doer::Team(_) => None,
        };
    }
    let mut out = Visit::default();
    // Until the script's own end (`Step::End`); `Step::Budget` is only the VM handing back between commands, and the script runs on.
    loop {
        match vm.run(scripts, core, &mut state, 10_000)? {
            Step::End => break,
            Step::Budget => {}
            Step::Host(Host::Message(address)) => out.lines.push(scripts.text(address).unwrap().to_string()),
            Step::Host(Host::Choice(_)) => {
                state.events.var_set(0x800d, 1).map_err(|e| e.to_string())?;
            }
            Step::Host(Host::DoFieldEffect(n)) if n == effect_number => out.effect_slot = Some(vm.field_effect_arguments[0]),
            Step::Host(Host::ApplyMovement { id, address, .. }) => actors.apply(id, address, &game),
            Step::Host(Host::WaitMovement { .. }) => {
                // waitmovement: until the object's own movement is done (`actors.moving`).
                let hold = Hold { all: true, released: false };
                while actors.moving(object) {
                    actors.tick(scripts, &mut game, &hold.around(&*world, true, object))?;
                }
            }
            Step::Host(Host::Object { command, id, .. }) if command == "removeobject" => actors.remove(id, &mut state),
            Step::Host(Host::Special { name, .. }) if name == "RockSmashWildEncounter" => {
                out.encounter_asked = true;
                state.events.var_set(0x800d, 0).map_err(|e| e.to_string())?;
            }
            Step::Host(_) => {}
        }
    }
    out.removed = !actors.actors.iter().any(|a| a.object.local_id == object && a.present);
    Ok(out)
}

/// Every cuttable tree and every breakable rock of the game reacts as FireRed's script and the preset say: the doer's effect and the object
/// gone when the badge and the HM are held (a team Pokemon that knows the move, else the lent default); the one refusal and the object
/// standing without the badge, or without the HM under Modern; a rock then asks for the map's rock smash encounter.
#[test]
fn every_tree_and_every_rock_of_the_game_is_cut_or_smashed_and_the_gates_hold() {
    let (core, scripts, data, mut world) = (Core::source(), Scripts::source(), Data::source(), world());
    let fixed = world.clone();
    let (mut seen, mut failures) = ([0usize; 2], Vec::new());
    // The objects reached only past another tree or rock cleared first, and only from the water.
    let (mut from_cleared, mut from_water) = (0usize, 0usize);
    for (map, objects) in &data.maps {
        for o in &objects.objects {
            let label = match o.script.as_str() {
                s @ ("EventScript_CutTree" | "EventScript_RockSmash") if o.graphics != "OBJ_EVENT_GFX_PUSHABLE_BOULDER" => s,
                _ => continue,
            };
            seen[usize::from(label == "EventScript_RockSmash")] += 1;
            let rock = label == "EventScript_RockSmash";
            let tag = format!("{map} {:?} {label}", o.at);
            let stands = match stand_cells(&State::new(&core, 1, 2), &data, &world, map, o.at, o.elevation) {
                Ok(s) if s.is_empty() => {
                    failures.push(format!("{tag}: no cell beside it from which A reaches it (stand_cells)"));
                    continue;
                }
                Ok(s) => s,
                Err(e) => {
                    failures.push(format!("{tag}: {e}"));
                    continue;
                }
            };
            from_cleared += usize::from(stands.iter().all(|s| s.cleared.is_some()));
            from_water += usize::from(stands.iter().all(|s| s.surfing));
            // From every cell that reaches it, so no side of it goes untried.
            for stand in stands {
                let tag = format!("{tag} from {:?}{}", stand.cell, if stand.surfing { " surfing" } else { "" });
                for who in [Who::Team, Who::Lent] {
                    match visit(&core, &scripts, &data, &mut world, &fixed, map, o.at, label, who, stand) {
                        Ok(v) => {
                            let slot_ok = match who {
                                Who::Team => v.effect_slot == Some(0),
                                _ => v.effect_slot == Some(crate::field_move::LENT_SLOT as i16),
                            };
                            if !slot_ok || !v.removed || v.encounter_asked != rock {
                                failures.push(format!("{tag} {who:?}: effect {:?}, removed {}, encounter asked {}", v.effect_slot, v.removed, v.encounter_asked));
                            }
                        }
                        Err(e) => failures.push(format!("{tag} {who:?}: {e}")),
                    }
                }
                for who in [Who::NoBadge, Who::NoHm] {
                    match visit(&core, &scripts, &data, &mut world, &fixed, map, o.at, label, who, stand) {
                        Ok(v) => {
                            if v.effect_slot.is_some() || v.removed || v.encounter_asked || v.lines.is_empty() {
                                failures.push(format!("{tag} {who:?}: the gate let it through ({:?})", v.lines));
                            }
                        }
                        Err(e) => failures.push(format!("{tag} {who:?}: {e}")),
                    }
                }
            }
        }
    }
    eprintln!("trees {}, rocks {}; reached only past another one cleared first {from_cleared}, only from the water {from_water}", seen[0], seen[1]);
    // The count the census must visit, taken another way: the objects whose picture is a tree or a rock, whatever script they carry.
    let by_picture = |graphics: &str| data.maps.values().flat_map(|m| &m.objects).filter(|o| o.graphics == graphics).count();
    let (trees, rocks) = (by_picture("OBJ_EVENT_GFX_CUT_TREE"), by_picture("OBJ_EVENT_GFX_ROCK_SMASH_ROCK"));
    assert_eq!((seen[0], seen[1]), (trees, rocks), "the census visited every tree and every rock of the actors data, no more and no fewer");
    // Kindle Road's two rocks at (18,111) and (18,112) are not in the sea: they stand at elevation 4 on the mountain path (MB_MOUNTAIN_TOP)
    // between two walls (data/maps/OneIsland_KindleRoad/map.json), and the player reaches them from that path at his own elevation 4, never
    // from the water at elevation 1 (ObjectEventDoesElevationMatch); the upper one also from below once the lower one is smashed, and back.
    let fresh = State::new(&core, 1, 2);
    let cells = |at: Cell| -> Vec<(Cell, bool, bool)> {
        let elevation = data.maps["kindle_road"].objects.iter().find(|o| o.at == at && o.script == "EventScript_RockSmash").map(|o| o.elevation).unwrap();
        assert_eq!(elevation, 4, "Kindle Road's rock at {at:?} stands at elevation 4");
        let mut v: Vec<_> = stand_cells(&fresh, &data, &world, "kindle_road", at, elevation).unwrap().iter().map(|s| (s.cell, s.surfing, s.cleared.is_some())).collect();
        v.sort_by_key(|(c, _, _)| (c.1, c.0));
        v
    };
    assert_eq!(cells(Cell(18, 111)), vec![(Cell(18, 110), false, false), (Cell(17, 111), false, false), (Cell(18, 112), false, true)]);
    assert_eq!(cells(Cell(18, 112)), vec![(Cell(18, 111), false, true), (Cell(18, 113), false, false)]);
    assert!(failures.is_empty(), "{} places fail:\n{}", failures.len(), failures.join("\n"));
}

/// RockSmashWildEncounter on every map that has a rock (wild_encounter.c 446-462), against the table's own rate and slots: the rate test is
/// `Random() % 1600 < rate * 16` on the encounter generator (ISO_RANDOMIZE2: x * 1103515245 + 12345, the high half), so for every seed of that
/// generator (all 65536) an encounter happens exactly when that holds; then ChooseWildMonIndex_WaterRock picks the slot (a roll under 60, 90,
/// 95, 99, else the fifth) and ChooseWildMonLevel a level of the slot's range; a map with no table meets nothing for any seed.
#[test]
fn every_map_with_a_rock_meets_what_its_own_table_says() {
    let (data, world, core) = (Data::source(), world(), crate::encounter::Data::source());
    let mut failures = Vec::new();
    let mut maps = 0;
    for (map, objects) in &data.maps {
        if !objects.objects.iter().any(|o| o.script == "EventScript_RockSmash") {
            continue;
        }
        maps += 1;
        let key = crate::fishing::table_key(&world, map);
        let table = core.encounters.get(&key).and_then(|e| e.rock_smash.as_ref());
        let ask = |seed: u16, draws: Vec<u32>| {
            let mut state = crate::encounter::EncounterState::seeded(seed);
            let mut draws = draws.into_iter();
            core.rock_smash_step(&key, &mut state, crate::encounter::LandStep::default(), move || draws.next().unwrap_or(0))
        };
        let Some(t) = table else {
            if let Some(seed) = (0..=u16::MAX).find(|seed| ask(*seed, vec![0, 0]).is_some()) {
                failures.push(format!("{map} ({key}): an encounter at seed {seed} with no table"));
            }
            continue;
        };
        if t.slots.len() != 5 {
            failures.push(format!("{map} ({key}): a rock smash table of {} slots, FireRed's has 5", t.slots.len()));
            continue;
        }
        // The rate: every seed meets the decompilation's inequality.
        let mut passing = None;
        for seed in 0..=u16::MAX {
            let passes = (u32::from(seed).wrapping_mul(1103515245).wrapping_add(12345) >> 16) % 1600 < u32::from(t.rate) * 16;
            if ask(seed, vec![0, 0]).is_some() != passes {
                failures.push(format!("{map} ({key}): at seed {seed} the rate {} says {passes}, the encounter says otherwise", t.rate));
                break;
            }
            if passes && passing.is_none() {
                passing = Some(seed);
            }
        }
        let Some(seed) = passing else {
            failures.push(format!("{map} ({key}): a rock smash table of rate {} that no seed meets", t.rate));
            continue;
        };
        // The slots: every roll of 0 to 99 picks the slot its range names, at the level range's two ends.
        for roll in 0..100u32 {
            let want = [60, 90, 95, 99, 100].iter().position(|end| roll < *end).unwrap();
            let slot = &t.slots[want];
            let (lo, hi) = (slot.min_level.min(slot.max_level), slot.min_level.max(slot.max_level));
            for draw in [0u32, u32::from(hi - lo)] {
                let got = ask(seed, vec![roll, draw]);
                if got != Some((slot.species.clone(), lo + (draw % (u32::from(hi - lo) + 1)) as u8)) {
                    failures.push(format!("{map} ({key}): roll {roll} draw {draw} gives {got:?}, the table says slot {want} {} at {lo}..{hi}", slot.species));
                }
            }
        }
    }
    assert!(maps > 0, "the census saw no map with a rock");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A on every STRENGTH boulder says FireRed's own line (the boulder is too big until STRENGTH is in use, then "made it possible"), and every
/// boulder can be pushed from some side with STRENGTH on (TryPushBoulder).
#[test]
fn every_strength_boulder_answers_a_and_can_be_pushed_from_some_side() {
    let (core, scripts, world) = (Core::source(), Scripts::source(), world());
    let mut failures = Vec::new();
    let mut count = 0;
    for m in &world.maps {
        for n in m.npcs.iter().filter(|n| n.pushable()) {
            count += 1;
            let tag = format!("{} {:?} {}", m.id, n.at, n.script);
            if n.script == "EventScript_StrengthBoulder" {
                for (in_use, want) in [(false, "boulder"), (true, "STRENGTH")] {
                    let mut state = State::new(&core, 1, 2);
                    if in_use {
                        // FireRed's script asks the RAINBOW BADGE first (BADGE04), then the flag.
                        state.events.flag_set(0x823);
                        state.events.flag_set(crate::field_move::FLAG_SYS_USE_STRENGTH);
                    }
                    let mut vm = Vm::start(&scripts, "EventScript_StrengthBoulder").unwrap();
                    let mut lines = Vec::new();
                    loop {
                        match vm.run(&scripts, &core, &mut state, 10_000) {
                            Ok(Step::End) => break,
                            Err(e) => {
                                failures.push(format!("{tag}: STRENGTH in use {in_use}: the script failed: {e}"));
                                break;
                            }
                            // Only the VM handing back between commands: the script runs on to its own end.
                            Ok(Step::Budget) => {}
                            Ok(Step::Host(Host::Message(address))) => lines.push(scripts.text(address).unwrap().to_string()),
                            Ok(_) => {}
                        }
                    }
                    if !lines.iter().any(|l| l.contains(want)) {
                        failures.push(format!("{tag}: STRENGTH in use {in_use}: {lines:?}"));
                    }
                }
            }
            let pushed = DIRECTIONS.iter().any(|d| {
                let mut game = Game::new(&world, &m.id);
                game.strength = true;
                game.position = Cell(n.at.0 - d.0, n.at.1 - d.1);
                game.elevation = m.elevation(game.position);
                game.facing = *d;
                m.in_bounds(game.position) && m.elevation(game.position) == n.elevation && game.push_boulder(&world, *d)
            });
            if !pushed {
                failures.push(format!("{tag}: pushed from no side"));
            }
        }
    }
    eprintln!("boulders {count}");
    // The count the census must visit, taken another way: every object of the world with a boulder's picture.
    let boulders: usize = world.maps.iter().map(|m| m.npcs.iter().filter(|n| n.graphics == "OBJ_EVENT_GFX_PUSHABLE_BOULDER").count()).sum();
    assert_eq!(count, boulders, "the census visited every boulder of the world, no more and no fewer");
    // Every boulder the actors file shows always (no hiding flag) on a map of the world is a boulder of that world (a pushable one the world lacks cannot be pushed).
    let data = Data::source();
    for (map, objects) in &data.maps {
        if !world.maps.iter().any(|m| &m.id == map) {
            continue;
        }
        for o in objects.objects.iter().filter(|o| o.script == "EventScript_StrengthBoulder" && o.flag == 0) {
            if !world.map(map).npcs.iter().any(|n| n.pushable() && n.at == o.at) {
                failures.push(format!("{map} {:?}: a boulder of the actors file that the world does not have", o.at));
            }
        }
    }
    assert!(failures.is_empty(), "{} boulders fail:\n{}", failures.len(), failures.join("\n"));
}

/// SURF boards and lands on the same cells: every water cell a walking player could jump from the land onto (water, the land cell facing
/// it, nobody standing on the water) is boarded by `start_surf` and lands on that cell; and every land cell a surfer can climb out onto
/// from the water is one that the land boards back (CanStopSurfing and GetInteractedWaterScript are one rule from the two sides).
#[test]
fn surf_boards_from_every_shore_and_lands_back_on_it() {
    let world = world();
    let (mut failures, mut shores, mut pairs, mut walk_in) = (Vec::new(), 0, 0, 0);
    // The pairs (map, land cell, water cell) the land side boarded, and the ones it names as no landing (a person on the shore, a warp, no cell
    // to stand on it from, water walked into): the water side below looks for every cell a surfer climbs out onto and finds it in one of them.
    let (mut boarded, mut named) = (std::collections::HashSet::new(), std::collections::HashSet::new());
    let usable = |m: &crate::Map, water: Cell| m.water(water) && m.behavior(water) != crate::surf::MB_FAST_WATER && crate::surf::current_direction(m.behavior(water)).is_none() && !m.npcs.iter().any(|n| n.claims(water));
    for m in &world.maps {
        for y in 0..m.height() {
            for x in 0..m.width() {
                let water = Cell(x as i32, y as i32);
                if !usable(m, water) {
                    continue;
                }
                for d in DIRECTIONS {
                    let shore = Cell(water.0 - d.0, water.1 - d.1);
                    // A shore is any cell at the land's height, a bridge over the water too (CanStopSurfing asks the height and the people only).
                    if !m.in_bounds(shore) || m.elevation(shore) != crate::surf::LAND {
                        continue;
                    }
                    let key = (m.id.clone(), shore, water);
                    // A person standing on the shore keeps the surfer on the water (CanStopSurfing), and a door or stairs on it is a warp, not a landing.
                    if m.npcs.iter().any(|n| n.claims(shore)) || m.warps.iter().any(|w| w.at == shore) {
                        named.insert(key);
                        continue;
                    }
                    // A shore is a cell a walking player can stand on: some neighbour on the land steps onto it with no collision (a wall, a roof or
                    // a dock's edge at the land's height is none).
                    let standable = DIRECTIONS.iter().any(|d2| {
                        let from = Cell(shore.0 - d2.0, shore.1 - d2.1);
                        m.in_bounds(from) && from != water && m.elevation(from) == crate::surf::LAND && crate::collision(&world, &m.id, from, crate::surf::LAND, *d2) == crate::Collision::None
                    });
                    if !standable {
                        named.insert(key);
                        continue;
                    }
                    pairs += 1;
                    let mut g = Game::new(&world, &m.id);
                    g.position = shore;
                    g.elevation = crate::surf::LAND;
                    g.facing = d;
                    // IsPlayerFacingSurfableFishableWater asks for SURF only where the step onto the water is an elevation mismatch; water the
                    // land's own level (or elevation 0, which passes any) is walked into, and the land must not ask for SURF there.
                    if crate::collision(&world, &m.id, shore, crate::surf::LAND, d) != crate::Collision::Elevation {
                        named.insert(key);
                        walk_in += 1;
                        if crate::surf::facing(&world, &g) == Some(crate::surf::Ask::Surf) {
                            failures.push(format!("{} {:?} onto {:?}: SURF is asked where the step onto the water is no elevation mismatch", m.id, shore, water));
                        }
                        continue;
                    }
                    if crate::surf::facing(&world, &g) != Some(crate::surf::Ask::Surf) {
                        failures.push(format!("{} {:?} onto {:?}: the land does not ask for SURF at water it could land from", m.id, shore, water));
                        continue;
                    }
                    shores += 1;
                    boarded.insert(key);
                    let tag = format!("{} {:?} onto {:?}", m.id, shore, water);
                    let who = crate::surf::Surfer { species: 131, slot: crate::field_move::LENT_SLOT as u8, pid: 0 };
                    if !g.start_surf(&world, who) {
                        failures.push(format!("{tag}: start_surf refused"));
                        continue;
                    }
                    // Until the jump has ended (`busy` is the avatar's own motion).
                    while g.busy() {
                        g.tick(&world, Input::default());
                    }
                    if g.position != water || g.surf.is_none() {
                        failures.push(format!("{tag}: landed at {:?}, surfing {}", g.position, g.surf.is_some()));
                        continue;
                    }
                    // Back: walk the way he came; he lands on the shore cell and is on foot.
                    g.elevation = m.elevation(water);
                    if !g.stop_surfing(&world, Cell(-d.0, -d.1)) {
                        failures.push(format!("{tag}: no way back to land"));
                        continue;
                    }
                    while g.busy() {
                        g.tick(&world, Input::default());
                    }
                    if g.position != shore || g.surf.is_some() {
                        failures.push(format!("{tag}: came back to {:?}, still surfing {}", g.position, g.surf.is_some()));
                    }
                }
            }
        }
    }
    // From the water: every cell a surfer climbs out onto (CanStopSurfing, `stop_surfing`) is a shore the land boarded back or one it named above.
    let mut climbs = 0;
    for m in &world.maps {
        for y in 0..m.height() {
            for x in 0..m.width() {
                let water = Cell(x as i32, y as i32);
                if !usable(m, water) {
                    continue;
                }
                for d in DIRECTIONS {
                    let land = water.offset(d);
                    if !m.in_bounds(land) {
                        continue;
                    }
                    let mut g = Game::new(&world, &m.id);
                    g.position = water;
                    g.elevation = m.elevation(water);
                    g.facing = d;
                    g.surf = Some(crate::surf::Surfer { species: 131, slot: crate::field_move::LENT_SLOT as u8, pid: 0 });
                    if !g.stop_surfing(&world, d) {
                        continue;
                    }
                    climbs += 1;
                    let key = (m.id.clone(), land, water);
                    if !boarded.contains(&key) && !named.contains(&key) {
                        failures.push(format!("{} {:?} from {:?}: a surfer climbs out onto it, and the land side neither boards back nor names it", m.id, land, water));
                    }
                }
            }
        }
    }
    eprintln!("shores {shores}, walked into {walk_in}, climbs out {climbs}");
    // Every pair of a land cell and the water beside it that the rules above allow was a pair the census took up.
    assert_eq!(shores + walk_in + failures.iter().filter(|f| f.contains("does not ask for SURF")).count(), pairs, "every shore pair was visited");
    assert!(failures.is_empty(), "{} shores fail:\n{}", failures.len(), failures.join("\n"));
}

/// WATERFALL on every waterfall of the game: a surfer at the water below a column climbs it to the first cell that is no waterfall, still
/// on his Pokemon, with the controls free; and a surfer who is on a waterfall cell otherwise is pushed one tile south.
#[test]
fn every_waterfall_is_climbed_and_the_current_pushes_back_down() {
    let world = world();
    let (mut failures, mut columns, mut dry) = (Vec::new(), 0, Vec::new());
    // The count the census must visit, taken another way: the tops and the bottoms of the columns, counted cell by cell before any climb.
    let cells = |m: &crate::Map| (0..m.height()).flat_map(move |y| (0..m.width()).map(move |x| Cell(x as i32, y as i32))).filter(|c| m.behavior(*c) == MB_WATERFALL).collect::<Vec<_>>();
    let tops: usize = world.maps.iter().map(|m| cells(m).iter().filter(|c| m.behavior(c.offset(NORTH)) != MB_WATERFALL).count()).sum();
    let bottoms: usize = world.maps.iter().map(|m| cells(m).iter().filter(|c| m.behavior(c.offset(SOUTH)) != MB_WATERFALL).count()).sum();
    assert_eq!(tops, bottoms, "every waterfall column has one top and one foot");
    for m in &world.maps {
        for y in 0..m.height() {
            for x in 0..m.width() {
                let top = Cell(x as i32, y as i32);
                if m.behavior(top) != MB_WATERFALL || m.behavior(top.offset(NORTH)) == MB_WATERFALL {
                    continue;
                }
                let mut foot = top;
                while m.behavior(foot) == MB_WATERFALL {
                    foot = foot.offset(SOUTH);
                }
                let tag = format!("{} column {:?} to {:?}", m.id, top, foot);
                if !m.water(foot) {
                    dry.push(tag);
                    continue;
                }
                columns += 1;
                // Pushed south from every cell of the column.
                let mut cell = top;
                while cell != foot {
                    let mut g = Game::new(&world, &m.id);
                    g.position = cell;
                    g.elevation = m.elevation(cell);
                    g.facing = NORTH;
                    g.surf = Some(crate::surf::Surfer { species: 131, slot: crate::field_move::LENT_SLOT as u8, pid: 0 });
                    g.tick(&world, Input::default());
                    if g.motion.as_ref().map(|mo| mo.to) != Some(cell.offset(SOUTH)) {
                        failures.push(format!("{tag}: not pushed south from {cell:?}"));
                    }
                    cell = cell.offset(SOUTH);
                }
                let mut g = Game::new(&world, &m.id);
                g.position = foot;
                g.elevation = m.elevation(foot);
                g.facing = NORTH;
                g.surf = Some(crate::surf::Surfer { species: 131, slot: crate::field_move::LENT_SLOT as u8, pid: 0 });
                if !g.start_waterfall(&world) {
                    failures.push(format!("{tag}: the climb does not start"));
                    continue;
                }
                // Until the climb's own end (Task_UseWaterfall: `climbing`, and the avatar's motion).
                while g.busy() || g.climbing {
                    g.tick(&world, Input::default());
                }
                let above = top.offset(NORTH);
                if g.position != above || g.surf.is_none() {
                    failures.push(format!("{tag}: ended at {:?} (surfing {}), wanted {above:?}", g.position, g.surf.is_some()));
                }
            }
        }
    }
    eprintln!("waterfall columns climbed {columns}; with no water at the foot: {dry:?}");
    assert_eq!(columns + dry.len(), tops, "the census took up every waterfall column of the world");
    assert!(failures.is_empty(), "{} waterfalls fail:\n{}", failures.len(), failures.join("\n"));
}
