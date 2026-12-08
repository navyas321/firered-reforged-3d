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

/// A on the object at `at` of `map`, as the field does it under Modern, and the script run to its end.
fn visit(core: &Core, scripts: &Scripts, data: &Data, world: &mut World, fixed: &World, map: &str, at: Cell, label: &str, who: Who) -> Result<Visit, String> {
    let (badge, hm, effect_number, move_name, effect_label, lent_for): (u16, &str, u16, &str, &str, fn(&Core, &State) -> Option<(&'static str, crate::field_move::Doer)>) =
        if label == "EventScript_CutTree" {
            (BADGE_CUT, "ITEM_HM01", 2, "MOVE_CUT", "EventScript_FldEffCut", crate::field_move::tree_visit)
        } else {
            (BADGE_ROCK_SMASH, "ITEM_HM06", 37, "MOVE_ROCK_SMASH", "EventScript_FldEffRockSmash", crate::field_move::rock_visit)
        };
    let mut state = State::new(core, 1, 2);
    // A kind that cannot learn the move, so that nobody is a better doer than the lent default; a team doer knows it.
    let mut mon = Pokemon::create(core, &mut state.rng, core.ids["SPECIES_MACHOP"], 20, 31, Some(0), crate::core::OtId::Player, state.trainer_id)?;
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
    let mut game = Game::new(fixed, map);
    game.position = DIRECTIONS.iter().map(|d| at.offset(*d)).find(|c| world.map(map).elevation(*c) == crate::surf::LAND).unwrap_or(at.offset(SOUTH));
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
    for _ in 0..200 {
        match vm.run(scripts, core, &mut state, 10_000)? {
            Step::End => break,
            Step::Budget => return Err("the script never ended".into()),
            Step::Host(Host::Message(address)) => out.lines.push(scripts.text(address).unwrap().to_string()),
            Step::Host(Host::Choice(_)) => {
                state.events.var_set(0x800d, 1).map_err(|e| e.to_string())?;
            }
            Step::Host(Host::DoFieldEffect(n)) if n == effect_number => out.effect_slot = Some(vm.field_effect_arguments[0]),
            Step::Host(Host::ApplyMovement { id, address, .. }) => actors.apply(id, address, &game),
            Step::Host(Host::WaitMovement { .. }) => {
                let hold = Hold { all: true, released: false };
                for _ in 0..400 {
                    if !actors.moving(object) {
                        break;
                    }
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
    for (map, objects) in &data.maps {
        for o in &objects.objects {
            let label = match o.script.as_str() {
                s @ ("EventScript_CutTree" | "EventScript_RockSmash") if o.graphics != "OBJ_EVENT_GFX_PUSHABLE_BOULDER" => s,
                _ => continue,
            };
            seen[usize::from(label == "EventScript_RockSmash")] += 1;
            let rock = label == "EventScript_RockSmash";
            let tag = format!("{map} {:?} {label}", o.at);
            for who in [Who::Team, Who::Lent] {
                match visit(&core, &scripts, &data, &mut world, &fixed, map, o.at, label, who) {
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
                match visit(&core, &scripts, &data, &mut world, &fixed, map, o.at, label, who) {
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
    eprintln!("trees {}, rocks {}", seen[0], seen[1]);
    // The count the census must visit, taken another way: the objects whose picture is a tree or a rock, whatever script they carry.
    let by_picture = |graphics: &str| data.maps.values().flat_map(|m| &m.objects).filter(|o| o.graphics == graphics).count();
    let (trees, rocks) = (by_picture("OBJ_EVENT_GFX_CUT_TREE"), by_picture("OBJ_EVENT_GFX_ROCK_SMASH_ROCK"));
    assert_eq!((seen[0], seen[1]), (trees, rocks), "the census visited every tree and every rock of the actors data, no more and no fewer");
    assert!(failures.is_empty(), "{} places fail:\n{}", failures.len(), failures.join("\n"));
}

/// RockSmashWildEncounter on every map that has a rock: a map whose wild table has rock smash slots can meet one of them (the table's own
/// rate and slots, wild_encounter.c 446-462); a map with none meets nothing.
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
        let mut state = crate::encounter::EncounterState::seeded(7);
        let mut main = 11u32;
        let mut draw = || {
            main = main.wrapping_mul(1664525).wrapping_add(1013904223);
            main >> 8
        };
        let hits = (0..3000).filter(|_| core.rock_smash_step(&key, &mut state, crate::encounter::LandStep::default(), &mut draw).is_some()).count();
        match table {
            Some(t) if hits == 0 => failures.push(format!("{map} ({key}): a rock smash table of rate {} and no encounter in 3000 smashes", t.rate)),
            None if hits != 0 => failures.push(format!("{map} ({key}): {hits} encounters with no table")),
            _ => {}
        }
    }
    assert!(maps > 0, "the census saw no map with a rock");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A on every STRENGTH boulder says FireRed's own line (the boulder is too big until STRENGTH is in use, then "made it possible"), and every
/// boulder can be pushed from some side with STRENGTH on (TryPushBoulder), or the map is named below as one whose boulder FireRed itself
/// has nowhere to push.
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
                    for _ in 0..50 {
                        match vm.run(&scripts, &core, &mut state, 10_000) {
                            Ok(Step::End) | Err(_) => break,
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
    for m in &world.maps {
        for y in 0..m.height() {
            for x in 0..m.width() {
                let water = Cell(x as i32, y as i32);
                if !m.water(water) || m.behavior(water) == crate::surf::MB_FAST_WATER || crate::surf::current_direction(m.behavior(water)).is_some() || m.npcs.iter().any(|n| n.claims(water)) {
                    continue;
                }
                for d in DIRECTIONS {
                    let shore = Cell(water.0 - d.0, water.1 - d.1);
                    // A person standing on the shore keeps the surfer on the water (CanStopSurfing), and a door or stairs on it is a warp, not a landing.
                    if !m.in_bounds(shore) || m.water(shore) || m.elevation(shore) != crate::surf::LAND || m.npcs.iter().any(|n| n.claims(shore)) || m.warps.iter().any(|w| w.at == shore) {
                        continue;
                    }
                    // A shore is a cell a walking player can stand on: some neighbour on the land steps onto it with no collision (a wall, a roof or
                    // a dock's edge at the land's height is none).
                    let standable = DIRECTIONS.iter().any(|d2| {
                        let from = Cell(shore.0 - d2.0, shore.1 - d2.1);
                        m.in_bounds(from) && from != water && !m.water(from) && m.elevation(from) == crate::surf::LAND && crate::collision(&world, &m.id, from, crate::surf::LAND, *d2) == crate::Collision::None
                    });
                    if !standable {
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
                    let tag = format!("{} {:?} onto {:?}", m.id, shore, water);
                    let who = crate::surf::Surfer { species: 131, slot: crate::field_move::LENT_SLOT as u8, pid: 0 };
                    if !g.start_surf(&world, who) {
                        failures.push(format!("{tag}: start_surf refused"));
                        continue;
                    }
                    for _ in 0..crate::surf::JUMP_FRAMES + 8 {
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
                    for _ in 0..crate::surf::JUMP_FRAMES + 8 {
                        g.tick(&world, Input::default());
                    }
                    if g.position != shore || g.surf.is_some() {
                        failures.push(format!("{tag}: came back to {:?}, still surfing {}", g.position, g.surf.is_some()));
                    }
                }
            }
        }
    }
    eprintln!("shores {shores}, walked into {walk_in}");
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
                let mut frames = 0;
                while g.busy() || g.climbing {
                    g.tick(&world, Input::default());
                    frames += 1;
                    if frames > 4000 {
                        break;
                    }
                }
                let above = top.offset(NORTH);
                if frames > 4000 || g.position != above || g.surf.is_none() || g.climbing {
                    failures.push(format!("{tag}: ended at {:?} after {frames} frames (surfing {}), wanted {above:?}", g.position, g.surf.is_some()));
                }
            }
        }
    }
    eprintln!("waterfall columns climbed {columns}; with no water at the foot: {dry:?}");
    assert_eq!(columns + dry.len(), tops, "the census took up every waterfall column of the world");
    assert!(failures.is_empty(), "{} waterfalls fail:\n{}", failures.len(), failures.join("\n"));
}
