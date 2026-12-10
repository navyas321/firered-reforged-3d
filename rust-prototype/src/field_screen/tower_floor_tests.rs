//! The Trainer Tower's floors (0.19.0, BUG-c6e8dc85) through the way a player takes: in the lobby he steps onto the receptionist's cell
//! (TrainerTower_Lobby_EventScript_EntryTrigger), answers her two lists with the keys (YES, then the mode), walks through the lobby's warp,
//! and on each floor walks from where the warp puts him to the floor's trigger cell, on the grid and in free movement, in each of the 4 modes.
use super::tower_tests::{battle_on, end_battle, idle, quiet, rig_unentered};
use super::*;
use firered_native_prototype::{
    core::{OtId, Pokemon},
    trainer_tower as tower, Cell, Collision, Input,
};

/// VAR_MAP_SCENE_TRAINER_TOWER (include/constants/vars.h:182): 1 once the receptionist has begun a challenge (TrainerTower_Lobby_EventScript_BeginChallenge).
const VAR_MAP_SCENE_TRAINER_TOWER: u16 = 0x4082;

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
/// event_objects.h), so no floor's entry script stops on "has no number": the classes' single and double pictures (trainer_tower.c 201:
/// SIS_AND_BRO is SWIMMER_F_LAND and TUBER_M_LAND), and the class fallback.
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
    assert!(pictures.contains(&"OBJ_EVENT_GFX_TUBER_M_LAND"),"SIS_AND_BRO's TUBER_M_LAND is among the Tower's pictures: {pictures:?}");
    let none: Vec<&&str> = pictures.iter().filter(|p| table.number(p).is_none()).collect();
    assert!(none.is_empty(), "pictures the Tower sets with no number in people-models.json: {none:?}");
}

/// One frame with `k` held (or no key).
fn key(app: &mut App, k: Option<KeyCode>) {
    app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_micros(16_667));
    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    keys.reset_all();
    if let Some(k) = k {
        keys.press(k);
    }
    drop(keys);
    app.update();
}

/// Runs frames until `done`, as a player answers: A for the lines once the box has printed its page (a press while it prints only speeds it
/// up: `BoxPrinter::printing`), and every list that opens answered at the next row
/// of `answers` (FireRed's row number; `names` holds the row's text, checked) with the arrow keys and A. It stops with the reason when a
/// script ends early (`Field::ended_because`), when a list opens that no answer is left for, or when the game is quiet and `done` is still
/// false: every wait is a signal of the game, never a count of frames.
fn run_until(app: &mut App, said: &mut Vec<String>, answers: &mut Vec<(usize, &str)>, what: &str, done: &dyn Fn(&App) -> bool) -> Result<(), String> {
    // The rows of the list the answer was given on: the answer is used once that list is gone, closed or replaced by another (FireRed's
    // ChooseChallenge opens the mode list as the Yes/No/Info list closes, with no frame between: TrainerTower_Lobby/scripts.inc 158-172).
    let mut answered: Option<Vec<String>> = None;
    loop {
        if done(app) {
            return Ok(());
        }
        let rows = {
            let field = app.world().resource::<Field>();
            field.wants_choice().then(|| field.choice().unwrap().rows.iter().map(|r| r.left.clone()).collect::<Vec<_>>())
        };
        if answered.is_some() && answered != rows {
            answers.remove(0);
            answered = None;
        }
        let list = match &rows {
            // Still open after its answer (the press not taken yet): the same answer again.
            Some(rows) => {
                let Some(&(row, name)) = answers.first() else {
                    return Err(format!("waiting for {what}: a list opened with no answer left: {rows:?}"));
                };
                match rows.get(row) {
                    Some(r) if r.eq_ignore_ascii_case(name) => {}
                    _ => return Err(format!("waiting for {what}: FireRed's row {row} is {name}; the list is {rows:?}")),
                }
                let cursor = app.world().resource::<Field>().choice().unwrap().cursor();
                Some(if cursor < row { KeyCode::ArrowDown } else if cursor > row { KeyCode::ArrowUp } else { KeyCode::Space })
            }
            // A is pressed as the game takes it (the `advance` rule of `update`: the page turns on a press once the box has printed it, and never on
            // the frame its text started). This app does not run the HUD's printer system, so `printing()` is false here and A is pressed each frame;
            // `key` clears every key first, so each press is a fresh edge, and `said` samples after every frame, so no line is missed.
            None => (!app.world().resource::<super::super::field_hud::BoxPrinter>().printing()).then_some(KeyCode::Space),
        };
        if list == Some(KeyCode::Space) && rows.is_some() {
            answered = rows.clone();
        }
        key(app, list);
        let field = app.world().resource::<Field>();
        if !field.ended_because.is_empty() {
            return Err(format!("waiting for {what}: the script {} ended early: {}", field.script_label, field.ended_because));
        }
        if let Some((_, pages, at)) = &app.world().resource::<Simulation>().game.dialogue {
            if let Some(line) = pages.get(*at) {
                if said.last() != Some(line) {
                    said.push(line.clone());
                }
            }
        }
        if quiet(app) && !battle_on(app) && !done(app) {
            return Err(format!("waiting for {what}: the game is quiet and it did not come; said {said:?}"));
        }
    }
}

/// The player walks to `target`: the shortest way over the cells he can stand on (the map's walkable cells; no warp but the target, and no
/// cell a person stands on), a key held toward the next cell until he is on it, the way a player walks: the grid's tick, or the free
/// controller's. It stops, `Ok(true)`, the moment the map's own trigger takes over (a script is started or runs, a trainer sights him, a
/// battle begins), `Ok(false)` when he stands on the target or a warp has taken him to another map, and `Err` by name when the key held
/// does not move him (the grid's collision says why; in free movement his body did not move).
fn walk_to(app: &mut App, target: Cell, free: bool) -> Result<bool, String> {
    let start_map = app.world().resource::<Simulation>().game.map.clone();
    let taken = |app: &App| {
        let field = app.world().resource::<Field>();
        let game = &app.world().resource::<Simulation>().game;
        field.active() || field.sighting() || battle_on(app) || game.pending_script.is_some()
    };
    loop {
        if app.world().resource::<Simulation>().game.map != start_map {
            return Ok(false);
        }
        if taken(app) {
            return Ok(true);
        }
        let (map, from) = {
            let sim = app.world().resource::<Simulation>();
            (sim.game.map.clone(), sim.game.position)
        };
        if from == target && app.world().resource::<Simulation>().game.motion.is_none() {
            let warp = app.world().resource::<Simulation>().world.map(&map).warps.iter().any(|w| w.at == target);
            if !(free && warp) {
                return Ok(false);
            }
            // In free movement a warp fires when his body is near the tile's centre (free.rs, the warp check of `tick`), not
            // when his tile is the warp's: he walks on toward the centre until the warp takes him to another map.
            loop {
                if app.world().resource::<Simulation>().game.map != start_map {
                    return Ok(false);
                }
                if taken(app) {
                    return Ok(true);
                }
                {
                    let mut sim = app.world_mut().resource_mut::<Simulation>();
                    let Simulation { game, world, free, .. } = &mut *sim;
                    // A full tilt of the stick toward the centre.
                    let (dx, dz) = (target.0 as f32 - free.position[0], target.1 as f32 - free.position[1]);
                    let length = dx.hypot(dz);
                    if length == 0. {
                        return Err(format!("{map}: free movement onto the warp {target:?}: his body is at the tile's centre and the warp did not take him"));
                    }
                    let toward = [dx / length, dz / length];
                    let held = !game.script_locked && game.dialogue.is_none() && game.motion.is_none();
                    let before = game.map.clone();
                    free.tick(game, world, toward, false, false);
                    if held && !free.moving && game.map == before {
                        return Err(format!("{map}: free movement onto the warp {target:?}: his body did not move"));
                    }
                }
                key(app, None);
            }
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
        let d = Cell(next.0 - from.0, next.1 - from.1);
        while app.world().resource::<Simulation>().game.position == from && app.world().resource::<Simulation>().game.map == start_map {
            if taken(app) {
                return Ok(true);
            }
            {
                let mut sim = app.world_mut().resource_mut::<Simulation>();
                let sim = &mut *sim;
                let held = !sim.game.script_locked && sim.game.dialogue.is_none() && sim.game.motion.is_none();
                if free {
                    let Simulation { game, world, free, .. } = sim;
                    // He steers for the next cell's centre, as a player does: pressed straight along an axis, a body that
                    // came round a corner off its cell's middle line stays against the corner's solid cell (free.rs `clear`).
                    let (dx, dz) = (next.0 as f32 - free.position[0], next.1 as f32 - free.position[1]);
                    let length = dx.hypot(dz);
                    free.tick(game, world, [dx / length, dz / length], false, false);
                    if held && !free.moving && game.position == from {
                        return Err(format!("{map}: free movement toward {next:?} from {from:?}: his body did not move"));
                    }
                } else {
                    sim.game.tick(&sim.world, Input { direction: Some(d), ..Default::default() });
                    if held && sim.game.motion.is_none() && sim.game.position == from && sim.game.last_collision != Collision::None {
                        return Err(format!("{map}: a step toward {next:?} from {from:?}: {:?}", sim.game.last_collision));
                    }
                }
            }
            key(app, None);
        }
    }
}

/// BUG-c6e8dc85 through the way a player takes, on every floor and every kind. In the lobby the player steps onto the receptionist's cell
/// (9,7); her script asks, and he answers YES and the mode with the keys (TrainerTower_Lobby_EventScript_ChooseChallenge: Single, Double,
/// Knockout, Mixed). He walks through the lobby's warp (9,2), and on each of the 8 floors walks from where the warp puts him to the floor's
/// trigger cell (the floor's entry script, with its `setobjectxyperm`s, ran for THIS run); the battle begins from his steps alone, and each
/// trainer who walks up ends on the cell FireRed's movement gives (data/scripts/trainer_tower.inc: the singles trainer from (15,13) left
/// four to (11,13); the doubles trainers stand on (10,12) and (10,13); the knockout trainers: from (10,16) up two to (10,14), from (10,10)
/// down two to (10,12), from (14,13) left three to (11,13)). He wins, walks to the floor's warp up and goes on to the next floor; after the
/// 8th he goes on to the roof, whose ON_FRAME script ends on its own (BUG-1adb5f44). Grid and free movement, in each of the 4 modes (which
/// give every kind: single, double, knockout, mixed).
#[test]
fn walking_the_tower_floor_by_floor_starts_every_floors_battle_and_ends_each_trainer_on_firereds_cell() {
    const MODES: [&str; 4] = ["Single", "Double", "Knockout", "Mixed"];
    let mut failures: Vec<String> = Vec::new();
    'runs: for (free, mode) in [false, true].into_iter().flat_map(|f| (0..4usize).map(move |m| (f, m))) {
        let (mut app, _dir) = rig_unentered("trainer_tower_lobby", Cell(9, 8), false, &[]);
        // A double battle needs two Pokemon that can fight (ttower_checkdoubles): a second one beside the rig's.
        {
            let mut session = app.world_mut().resource_mut::<Session>();
            let Session { data, state, .. } = &mut *session;
            let id = state.trainer_id;
            let mon = Pokemon::create(data, &mut state.rng, 4, 60, 31, Some(0), OtId::Player, id).unwrap();
            state.party.push(mon);
        }
        // The lists' keys are the game's own system (choice_screen::controls), run before the field's update as the game orders them.
        app.init_resource::<super::super::menu_repeat::MenuRepeat>()
            .init_resource::<super::super::choice_screen::ChoiceDraw>()
            .init_resource::<ButtonInput<MouseButton>>()
            .add_message::<bevy::window::CursorMoved>()
            .add_systems(Update, super::super::choice_screen::controls.before(update));
        let window = app.world_mut().query_filtered::<Entity, With<bevy::window::PrimaryWindow>>().single(app.world()).unwrap();
        app.world_mut().entity_mut(window).insert(bevy::window::CursorOptions::default());
        {
            let mut sim = app.world_mut().resource_mut::<Simulation>();
            let sim = &mut *sim;
            sim.free = firered_native_prototype::free::Controller::new(&sim.game);
            sim.free_active = free;
        }
        let run = format!("free {free} mode {}", MODES[mode]);
        let mut said: Vec<String> = Vec::new();
        let mut none: Vec<(usize, &str)> = Vec::new();
        if let Err(e) = run_until(&mut app, &mut said, &mut none, "the lobby taken in", &quiet) {
            failures.push(format!("{run}: {e}"));
            continue 'runs;
        }
        // The receptionist's cell: her script takes over on the step, and he answers YES, then the mode.
        match walk_to(&mut app, Cell(9, 7), free) {
            Ok(true) => {}
            Ok(false) => {
                failures.push(format!("{run}: he stood on the receptionist's cell (9,7) and her script did not run"));
                continue 'runs;
            }
            Err(e) => {
                failures.push(format!("{run}: the lobby: {e}"));
                continue 'runs;
            }
        }
        let mut answers = vec![(0, "Yes"), (mode, MODES[mode])];
        if let Err(e) = run_until(&mut app, &mut said, &mut answers, "the challenge begun", &|a| quiet(a) && super::tower_tests::var(a, VAR_MAP_SCENE_TRAINER_TOWER) == 1) {
            failures.push(format!("{run}: {e}"));
            continue 'runs;
        }
        let warp = app.world().resource::<Simulation>().world.map("trainer_tower_lobby").warps.iter().find(|w| w.map == "trainer_tower_1f").map(|w| w.at).expect("the lobby's warp to 1F");
        if let Err(e) = walk_to(&mut app, warp, free) {
            failures.push(format!("{run}: the lobby: {e}"));
            continue 'runs;
        }
        for floor in 1..=8u16 {
            let map = format!("trainer_tower_{floor}f");
            let kind = kind_of(&mut app, floor);
            let what = format!("{run} floor {floor} type {kind}");
            // The floor arrived on: the warp has brought him, its entry scripts and its ON_FRAME scene are over, and nothing runs.
            let there = map.clone();
            if let Err(e) = run_until(&mut app, &mut said, &mut none, &format!("arrival on {map}"), &|a| a.world().resource::<Simulation>().game.map == there && quiet(a)) {
                failures.push(format!("{what}: {e}"));
                continue 'runs;
            }
            // The trigger the floor's kind uses: the single trigger (10,13) for singles and knockout, the bottom double trigger (9,13).
            let trigger = if kind == 1 { Cell(9, 13) } else { Cell(10, 13) };
            match walk_to(&mut app, trigger, free) {
                Ok(true) => {}
                Ok(false) => {
                    failures.push(format!("{what}: he stood on the trigger {trigger:?} and no script ran"));
                    continue 'runs;
                }
                Err(e) => {
                    failures.push(format!("{what}: {e}"));
                    continue 'runs;
                }
            }
            // The battles of the floor: 1 for singles and doubles, 3 for knockout; each trainer who walked up stands on FireRed's cell.
            let expect: Vec<Vec<(&str, Cell)>> = match kind {
                0 => vec![vec![("SinglesTrainer", Cell(11, 13))]],
                1 => vec![vec![("DoublesTrainer1", Cell(10, 12)), ("DoublesTrainer2", Cell(10, 13))]],
                _ => vec![vec![("KnockoutTrainer", Cell(10, 14))], vec![("DoublesTrainer1", Cell(10, 12))], vec![("SinglesTrainer", Cell(11, 13))]],
            };
            for (i, who) in expect.iter().enumerate() {
                if let Err(e) = run_until(&mut app, &mut said, &mut none, &format!("battle {} of {what}", i + 1), &|a| battle_on(a)) {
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
            // The floor's last battle won: its script goes on to its end (ttower_clearedfloor).
            if let Err(e) = run_until(&mut app, &mut said, &mut none, &format!("the end of {what}"), &quiet) {
                failures.push(format!("{what}: {e}"));
                continue 'runs;
            }
            // The warp up to the next floor, after the 8th to the roof.
            let next = if floor < 8 { format!("trainer_tower_{}f", floor + 1) } else { "trainer_tower_roof".to_string() };
            let up = app.world().resource::<Simulation>().world.map(&map).warps.iter().find(|w| w.map == next).map(|w| w.at).expect("the floor's warp up");
            if let Err(e) = walk_to(&mut app, up, free) {
                failures.push(format!("{what}: {e}"));
                continue 'runs;
            }
        }
        // The roof (BUG-1adb5f44): its ON_FRAME table runs TrainerTower_EventScript_EnterFloor as the floors' does (ttower_isfloorcleared,
        // then ttower_shouldexit) and ends on its own; the roof is taken in with nothing running and nothing ended early.
        if let Err(e) = run_until(&mut app, &mut said, &mut none, "arrival on the roof", &|a| a.world().resource::<Simulation>().game.map == "trainer_tower_roof" && quiet(a)) {
            failures.push(format!("{run} the roof: {e}"));
            continue 'runs;
        }
    }
    assert!(failures.is_empty(), "{} failures:\n{}", failures.len(), failures.join("\n"));
}
