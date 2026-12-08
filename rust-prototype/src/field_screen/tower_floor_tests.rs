//! The Trainer Tower's floors (0.19.0, BUG-c6e8dc85) through the way a player takes: from the lobby's warp onto the floor (its entry script
//! places the trainers) and east along the row of trigger cells, on the grid and in free movement, in each of the 4 modes.
use super::tower_tests::{battle_on, rig};
use super::*;
use firered_native_prototype::{
    core::{OtId, Pokemon},
    trainer_tower as tower, Cell, Input,
};

/// The challenge type of floor `floor` in the run (0 single, 1 double, 2 knockout: CHALLENGE_TYPE_*).
fn kind_of(app: &mut App, floor: u16) -> u16 {
    let mut session = app.world_mut().resource_mut::<Session>();
    let Session { data, state, .. } = &mut *session;
    let env = tower::Env { data, sets: tower::sets(), ec: tower::easy_chat() };
    tower::call(&env, state, tower::Call { func: tower::func::GET_CHALLENGE_TYPE, layout_offset: floor, ..tower::Call::default() }).unwrap().result.unwrap()
}

/// The player's cell, and the cells of the Tower's trainers on this floor (singles, knockout and doubles trainers).
fn trainers(app: &App) -> (Cell, Vec<(String, Cell)>) {
    let player = app.world().resource::<Simulation>().game.position;
    let field = app.world().resource::<Field>();
    let found = field
        .actors
        .actors
        .iter()
        .filter(|a| a.present && a.object.script.starts_with("TrainerTower_EventScript_") && a.object.script.contains("Trainer"))
        .map(|a| (a.object.script.clone(), a.at))
        .collect();
    (player, found)
}

/// Every picture the Tower can set a trainer's variable to has a number in people-models.json (FireRed's own number: include/constants/
/// event_objects.h), so no floor's entry script stops on "has no number": the classes' single and double pictures, and the class fallback.
#[test]
fn every_picture_the_tower_sets_has_a_number() {
    let table = firered_native_prototype::people_models::table();
    let sets = tower::sets();
    let mut pictures: Vec<&str> = vec![firered_native_prototype::tower_sets::FALLBACK_OBJ_GFX];
    for look in sets.looks.values() {
        pictures.extend(look.single.iter().map(|l| l.obj_gfx.as_str()));
        pictures.extend(look.double.iter().flat_map(|d| d.obj_gfx.iter().map(String::as_str)));
    }
    pictures.sort_unstable();
    pictures.dedup();
    let none: Vec<&&str> = pictures.iter().filter(|p| table.number(p).is_none()).collect();
    assert!(none.is_empty(), "pictures the Tower sets with no number in people-models.json: {none:?}");
}

/// What the test is waiting for, or why it must stop: the game's own signals, never a count of frames. The loop runs frames (A on every
/// fourth) until `done`; it stops with the reason when a script ends early (`Field::ended_because`) or when everything has gone quiet
/// after a script ran and `done` is still false.
fn run_until(app: &mut App, said: &mut Vec<String>, what: &str, done: &dyn Fn(&App) -> bool) -> Result<(), String> {
    use super::tower_tests::{frame, idle};
    let mut seen_active = false;
    let mut n = 0u64;
    loop {
        if done(app) {
            return Ok(());
        }
        frame(app, n % 4 == 0);
        n += 1;
        let field = app.world().resource::<Field>();
        if !field.ended_because.is_empty() {
            return Err(format!("waiting for {what}: the script {} ended early: {}", field.script_label, field.ended_because));
        }
        if field.active() || field.sighting() {
            seen_active = true;
        }
        if let Some((_, pages, at)) = &app.world().resource::<Simulation>().game.dialogue {
            if let Some(line) = pages.get(*at) {
                if said.last() != Some(line) {
                    said.push(line.clone());
                }
            }
        }
        if seen_active && idle(app) && !done(app) {
            return Err(format!("waiting for {what}: everything went quiet and it did not come; said {said:?}"));
        }
    }
}

/// One step of the player toward `key` in the way the mode plays: the grid's tick, or the free controller's.
fn step(app: &mut App, key: Cell, free: bool) {
    let mut sim = app.world_mut().resource_mut::<Simulation>();
    let sim = &mut *sim;
    if free {
        let Simulation { game, world, free, .. } = sim;
        free.tick(game, world, [key.0 as f32, key.1 as f32], false, false);
    } else if !sim.game.script_locked && sim.game.pending_script.is_none() && sim.game.dialogue.is_none() {
        sim.game.tick(&sim.world, Input { direction: Some(key), ..Default::default() });
    }
}

/// The player walks to `target`: the shortest way over the cells he can stand on (the map's walkable cells; no warp but the target, and no
/// cell a person stands on), a key held toward the next cell until he is on it, the way a player walks. It stops, `Ok(true)`, the moment the
/// floor's own trigger takes over (a script runs, a trainer sights him, a battle begins) and `Ok(false)` when he stands on the target.
fn walk_to(app: &mut App, target: Cell, free: bool) -> Result<bool, String> {
    use super::tower_tests::frame;
    let start_map = app.world().resource::<Simulation>().game.map.clone();
    loop {
        // A warp stepped on brought him to another map: he is there (the way is walked).
        if app.world().resource::<Simulation>().game.map != start_map {
            return Ok(false);
        }
        let taken = {
            let field = app.world().resource::<Field>();
            field.active() || field.sighting() || battle_on(app)
        };
        if taken {
            return Ok(true);
        }
        let (map, from) = {
            let sim = app.world().resource::<Simulation>();
            (sim.game.map.clone(), sim.game.position)
        };
        if from == target && app.world().resource::<Simulation>().game.motion.is_none() {
            return Ok(false);
        }
        let blocked: Vec<Cell> = app.world().resource::<Field>().actors.actors.iter().filter(|a| a.present).map(|a| a.at).collect();
        let next = {
            let sim = app.world().resource::<Simulation>();
            let m = sim.world.map(&map);
            let ok = |c: Cell| c == target || (m.terrain_walkable(c) && !blocked.contains(&c) && !m.warps.iter().any(|w| w.at == c));
            let mut came: std::collections::HashMap<Cell, Cell> = std::collections::HashMap::new();
            let mut queue = std::collections::VecDeque::from([from]);
            came.insert(from, from);
            while let Some(c) = queue.pop_front() {
                if c == target {
                    break;
                }
                for d in [Cell(1, 0), Cell(-1, 0), Cell(0, 1), Cell(0, -1)] {
                    let n = Cell(c.0 + d.0, c.1 + d.1);
                    if m.in_bounds(n) && ok(n) && !came.contains_key(&n) {
                        came.insert(n, c);
                        queue.push_back(n);
                    }
                }
            }
            if !came.contains_key(&target) {
                return Err(format!("{map}: no way over walkable cells from {from:?} to {target:?}"));
            }
            let mut at = target;
            while came[&at] != from {
                at = came[&at];
            }
            at
        };
        let key = Cell(next.0 - from.0, next.1 - from.1);
        while app.world().resource::<Simulation>().game.position == from && app.world().resource::<Simulation>().game.map == start_map {
            let field = app.world().resource::<Field>();
            if field.active() || field.sighting() || battle_on(app) {
                return Ok(true);
            }
            step(app, key, free);
            frame(app, false);
        }
    }
}

/// BUG-c6e8dc85 through the way a player takes, on every floor and every kind: a run is started in the lobby, the player walks through the
/// lobby's warp, and on each of the 8 floors he walks from where the floor puts him to the floor's trigger cell (its entry script, with its
/// `setobjectxyperm`s, ran for THIS run), the battle begins from his steps alone, and each trainer who walks up ends on the cell FireRed's
/// movement gives (trainer_tower.inc: the singles trainer from (15,13) left four to (11,13); the doubles trainers stand on (10,12) and
/// (10,13); the knockout trainers: from (10,16) up two to (10,14), from (10,10) down two to (10,12), from (14,13) left three to (11,13)).
/// He wins, walks to the floor's exit warp (15,6) and goes up to the next floor. Grid and free movement, in each of the 4 modes (which
/// give every kind: single, double, knockout, mixed). Every wait is a signal of the game (map changed, script ended, battle on).
#[test]
fn walking_the_tower_floor_by_floor_starts_every_floors_battle_and_ends_each_trainer_on_firereds_cell() {
    use super::tower_tests::{end_battle, frame, idle};
    let mut failures: Vec<String> = Vec::new();
    'runs: for (free, mode) in [false, true].into_iter().flat_map(|f| (0..4u16).map(move |m| (f, m))) {
        let (mut app, _dir) = rig("trainer_tower_lobby", Cell(9, 8), false, &[]);
        {
            let mut session = app.world_mut().resource_mut::<Session>();
            let Session { data, state, .. } = &mut *session;
            let id = state.trainer_id;
            let mon = Pokemon::create(data, &mut state.rng, 4, 60, 31, Some(0), OtId::Player, id).unwrap();
            state.party.push(mon);
            let env = tower::Env { data, sets: tower::sets(), ec: tower::easy_chat() };
            tower::call(&env, state, tower::Call { func: tower::func::START_CHALLENGE, arg5: mode, ..tower::Call::default() }).unwrap();
        }
        {
            let mut sim = app.world_mut().resource_mut::<Simulation>();
            let sim = &mut *sim;
            sim.game.motion = None;
            sim.free = firered_native_prototype::free::Controller::new(&sim.game);
            sim.free_active = free;
        }
        let mut said: Vec<String> = Vec::new();
        // The lobby's warp to the first floor: walked onto, from the cell the player is on.
        let warp = app.world().resource::<Simulation>().world.map("trainer_tower_lobby").warps.iter().find(|w| w.map == "trainer_tower_1f").map(|w| w.at).expect("the lobby's warp to 1F");
        match walk_to(&mut app, warp, free) {
            Ok(_) => {}
            Err(e) => {
                failures.push(format!("free {free} mode {mode}: the lobby: {e}"));
                continue 'runs;
            }
        }
        for floor in 1..=8u16 {
            let map = format!("trainer_tower_{floor}f");
            let kind = kind_of(&mut app, floor);
            let what = format!("free {free} mode {mode} floor {floor} type {kind}");
            // The floor arrived on, and its entry script done: the map changed, then everything quiet.
            let map_there = map.clone();
            if let Err(e) = run_until(&mut app, &mut said, &format!("arrival on {map}"), &|a| a.world().resource::<Simulation>().game.map == map_there) {
                failures.push(format!("{what}: {e}"));
                continue 'runs;
            }
            let settled = |a: &App| idle(a);
            let mut n = 0;
            while !settled(&app) {
                frame(&mut app, n % 4 == 0);
                n += 1;
                let field = app.world().resource::<Field>();
                if !field.ended_because.is_empty() {
                    failures.push(format!("{what}: the entry script {} ended early: {}", field.script_label, field.ended_because));
                    continue 'runs;
                }
            }
            // The trigger the floor's kind uses: the single (singles and knockout) or the bottom double trigger.
            let trigger = if kind == 1 { Cell(9, 13) } else { Cell(10, 13) };
            if let Err(e) = walk_to(&mut app, trigger, free) {
                failures.push(format!("{what}: {e}"));
                continue 'runs;
            }
            // The battles of the floor: 1 for singles and doubles, 3 for knockout; each trainer who walked up stands on FireRed's cell.
            let expect: Vec<Vec<(&str, Cell)>> = match kind {
                0 => vec![vec![("SinglesTrainer", Cell(11, 13))]],
                1 => vec![vec![("DoublesTrainer1", Cell(10, 12)), ("DoublesTrainer2", Cell(10, 13))]],
                _ => vec![vec![("KnockoutTrainer", Cell(10, 14))], vec![("DoublesTrainer1", Cell(10, 12))], vec![("SinglesTrainer", Cell(11, 13))]],
            };
            for (i, who) in expect.iter().enumerate() {
                if let Err(e) = run_until(&mut app, &mut said, &format!("battle {} of {what}", i + 1), &|a| battle_on(a)) {
                    failures.push(format!("{what}: {e}"));
                    continue 'runs;
                }
                let (player, found) = trainers(&app);
                for (script, cell) in who {
                    if !found.iter().any(|(s, c)| s.ends_with(script) && c == cell) {
                        failures.push(format!("{what}: battle {}: FireRed's {script} stands on {cell:?}; here the player {player:?}, the trainers {found:?}", i + 1));
                    }
                }
                end_battle(&mut app, 0);
            }
            // The floor's last battle won: the script goes on to its end.
            let mut n = 0;
            loop {
                if idle(&app) && !battle_on(&app) {
                    break;
                }
                frame(&mut app, n % 4 == 0);
                n += 1;
                let field = app.world().resource::<Field>();
                if !field.ended_because.is_empty() {
                    failures.push(format!("{what}: the script {} ended early after the battle: {}", field.script_label, field.ended_because));
                    continue 'runs;
                }
            }
            // The exit warp up to the next floor (the roof after the 8th is not walked).
            if floor < 8 {
                let exit = app.world().resource::<Simulation>().world.map(&map).warps.iter().find(|w| w.map == format!("trainer_tower_{}f", floor + 1)).map(|w| w.at).expect("the floor's exit warp");
                if let Err(e) = walk_to(&mut app, exit, free) {
                    failures.push(format!("{what}: {e}"));
                    continue 'runs;
                }
            }
        }
    }
    assert!(failures.is_empty(), "{} failures:\n{}", failures.len(), failures.join("\n"));
}
