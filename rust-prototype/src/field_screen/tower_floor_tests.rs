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

/// How long one wait (`run_until`, `walk_to`) may take on the clock: a wait that is stuck (a key that moves nothing while a box is open, a
/// script that never ends) fails by name instead of holding the run. Frames here take a few thousandths of a second, so a real wait is far
/// inside it. A test sets its own limit for its thread.
const WAIT_LIMIT: std::time::Duration = std::time::Duration::from_secs(20);

thread_local! {
    static WAIT_LIMIT_HERE: std::cell::Cell<std::time::Duration> = const { std::cell::Cell::new(WAIT_LIMIT) };
}

/// The clock of one wait: `tick` is called once a frame in every loop of a wait and says by name when the wait has run out.
struct Wait {
    until: std::time::Instant,
    frames: u32,
}

impl Wait {
    fn new() -> Wait {
        Wait { until: std::time::Instant::now() + WAIT_LIMIT_HERE.with(|l| l.get()), frames: 0 }
    }

    fn tick(&mut self, what: &str) -> Result<(), String> {
        self.frames += 1;
        if std::time::Instant::now() > self.until {
            return Err(format!("{what}: stuck, {} frames and no end in {:?}", self.frames, WAIT_LIMIT_HERE.with(|l| l.get())));
        }
        Ok(())
    }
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

#[cfg(test)]
mod wait_tests {
    use super::*;

    /// A wait that has run out says so by name: the clock itself.
    #[test]
    fn a_wait_runs_out_by_name() {
        WAIT_LIMIT_HERE.with(|l| l.set(std::time::Duration::from_millis(50)));
        let started = std::time::Instant::now();
        let mut wait = Wait::new();
        let e = loop {
            if let Err(e) = wait.tick("waiting for the end") {
                break e;
            }
        };
        assert!(e.contains("waiting for the end: stuck"), "{e}");
        assert!(started.elapsed() < std::time::Duration::from_secs(5), "the wait ended on its limit, not much after");
    }

    /// A walk whose key moves nothing because a script holds him (`script_locked`, no box to press through) used to spin for ever; it now
    /// fails by name inside its limit.
    #[test]
    fn a_walk_held_by_a_script_that_never_ends_fails_inside_its_limit() {
        WAIT_LIMIT_HERE.with(|l| l.set(std::time::Duration::from_millis(300)));
        let (mut app, _dir) = rig_unentered("trainer_tower_lobby", Cell(9, 8), false, &[]);
        let (mut said, mut none) = (Vec::new(), Vec::new());
        run_until(&mut app, &mut said, &mut none, "the lobby taken in", &quiet).expect("the lobby is taken in");
        app.world_mut().resource_mut::<Simulation>().game.script_locked = true;
        let started = std::time::Instant::now();
        let r = walk_to(&mut app, Cell(9, 7), false);
        assert!(started.elapsed() < std::time::Duration::from_secs(30), "it fails inside a minute");
        let e = r.expect_err("a stuck walk is an error, not a hang");
        assert!(e.contains("stuck"), "{e}");
    }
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
    let mut wait = Wait::new();
    loop {
        wait.tick(&format!("waiting for {what}"))?;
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
    let mut wait = Wait::new();
    loop {
        wait.tick(&format!("walking to {target:?}"))?;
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
                wait.tick(&format!("walking onto the warp {target:?}"))?;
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
            wait.tick(&format!("a step from {from:?} toward {next:?}"))?;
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
        // The Owner (TrainerTower_EventScript_SpeakToOwner): the first talk stops the timer, gives the mode's one prize and writes the run's time as the best of a
        // set with none; a second talk gives nothing and the time stays.
        if let Err(e) = owner_is_spoken_to(&mut app, mode, free, &mut said) {
            failures.push(format!("{run} the Owner: {e}"));
            continue 'runs;
        }
    }
    assert!(failures.is_empty(), "{} failures:\n{}", failures.len(), failures.join("\n"));
}

/// The prize of each mode (SINGLE, DOUBLE, KNOCKOUT, MIXED), the item's name as the bag shows it.
const PRIZES: [&str; 4] = ["UP-GRADE", "DRAGON SCALE", "METAL COAT", "KING'S ROCK"];

fn bag_items(app: &App) -> std::collections::BTreeMap<u16, u16> {
    let mut items = std::collections::BTreeMap::new();
    for slot in app.world().resource::<Session>().state.bag.pockets.iter().flatten() {
        *items.entry(slot.item).or_insert(0u16) += slot.quantity;
    }
    items
}

/// One word with the Owner from the cell south of him, the way a player does it: face him, press A, and read on until the script is over.
fn talk_to_owner(app: &mut App, free: bool, said: &mut Vec<String>) -> Result<(), String> {
    let mut none: Vec<(usize, &str)> = Vec::new();
    // On the cell south of him, north held the way walk_to holds a direction (the game's own tick): the press against the Owner turns him to face him.
    walk_to(app, Cell(9, 8), free)?;
    for _ in 0..10 {
        {
            let mut sim = app.world_mut().resource_mut::<Simulation>();
            let sim = &mut *sim;
            if free {
                let Simulation { game, world, free, .. } = sim;
                free.tick(game, world, [0., -1.], false, false);
            } else {
                sim.game.tick(&sim.world, Input { direction: Some(Cell(0, -1)), ..Default::default() });
            }
        }
        key(app, None);
    }
    // Eight frames at rest after the turn (the story walks' own order: turn, rest, A), then A as the game's own interact; when that starts nothing, A once more as the
    // app's own key (Space) the way a player's thumb does, so one of the two ways to press it is always tried.
    for _ in 0..8 {
        super::tower_tests::frame(app, false);
    }
    {
        let mut sim = app.world_mut().resource_mut::<Simulation>();
        let sim = &mut *sim;
        sim.game.tick(&sim.world, Input { interact: true, ..Default::default() });
    }
    for _ in 0..60 {
        if !quiet(app) {
            break;
        }
        super::tower_tests::frame(app, false);
    }
    if quiet(app) {
        for _ in 0..3 {
            super::tower_tests::frame(app, true);
            super::tower_tests::frame(app, false);
        }
        for _ in 0..60 {
            if !quiet(app) {
                break;
            }
            super::tower_tests::frame(app, false);
        }
    }
    if quiet(app) {
        let sim = app.world().resource::<Simulation>();
        let npcs: Vec<_> = sim.world.map(&sim.game.map).npcs.iter().map(|n| (n.script.clone(), n.at)).collect();
        return Err(format!("A, facing the Owner at (9,7), started no script: on {} at {:?} facing {:?}; npcs {npcs:?}", sim.game.map, sim.game.position, sim.game.facing));
    }
    run_until(app, said, &mut none, "the Owner's words", &quiet)
}

/// The run's end on the roof, in the mode `mode`: see the call.
fn owner_is_spoken_to(app: &mut App, mode: usize, free: bool, said: &mut Vec<String>) -> Result<(), String> {
    let record = |app: &App| app.world().resource::<Session>().state.tower.record().clone();
    // The clock's own tick is a system of the game's schedule (start_menu::controls, `Tower::tick` with the frame's seconds), which this rig does not run: the time
    // of the run is given it here, a minute and a half, as the frames of the eight floors would.
    app.world_mut().resource_mut::<Session>().state.tower.tick(90.);
    let arrived = record(app);
    if arrived.timer == 0 || !arrived.running {
        return Err(format!("eight floors of battles later the timer reads {} and running is {}", arrived.timer, arrived.running));
    }
    let before = bag_items(app);
    talk_to_owner(app, free, said)?;
    let first = record(app);
    if first.running || !first.spoke_to_owner || !first.received_prize || !first.checked_final_time {
        return Err(format!("after the first word the timer runs {}, spoke {}, prize {}, time checked {}", first.running, first.spoke_to_owner, first.received_prize, first.checked_final_time));
    }
    if first.timer < arrived.timer || first.best_time != first.timer {
        return Err(format!("the time of the run {} is not its best {} (it was {} on the roof's floor)", first.timer, first.best_time, arrived.timer));
    }
    let after = bag_items(app);
    let gained: Vec<(u16, u16)> = after.iter().filter(|(id, n)| **n > before.get(id).copied().unwrap_or(0)).map(|(id, n)| (*id, *n - before.get(id).copied().unwrap_or(0))).collect();
    let session = app.world().resource::<Session>();
    let names: Vec<(String, u16)> = gained.iter().map(|(id, n)| (firered_native_prototype::shops::item_name(&session.data, *id), *n)).collect();
    if names != [(PRIZES[mode].to_string(), 1)] || after.values().sum::<u16>() != before.values().sum::<u16>() + 1 {
        return Err(format!("the prize of the mode should be one {}: the bag gained {names:?}", PRIZES[mode]));
    }
    // Another word, and another after it: nothing more is given and the time stands.
    for n in 2..=3 {
        talk_to_owner(app, free, said)?;
        let again = record(app);
        if bag_items(app) != after || again.timer != first.timer || again.best_time != first.best_time || again.running {
            return Err(format!("word {n}: the bag, the time or the timer changed (timer {} then {}, best {} then {}, running {})", first.timer, again.timer, first.best_time, again.best_time, again.running));
        }
    }
    Ok(())
}

// ---- The Tower's heals (FireRed: TrainerTower_Lobby_EventScript_BeginChallenge and TrainerTower_EventScript_WarpToLobbyLost each run
// `special HealPlayerParty`; nothing heals between floors) ----

/// What a Pokemon is when whole: its HP, status and every move's PP.
fn shape(app: &App) -> Vec<(u16, u32, [u8; 4])> {
    app.world().resource::<Session>().state.party.iter().map(|m| (m.hp, m.status, m.pp)).collect()
}

/// The team hurt as a lost fight leaves it: 1 HP, poisoned (status 8), every PP spent.
fn hurt(app: &mut App) {
    for m in &mut app.world_mut().resource_mut::<Session>().state.party {
        m.hp = 1;
        m.status = 8u32;
        m.pp = [0; 4];
    }
}

/// The lobby with a hurt team of two (the second one makes the double floors possible), up to the receptionist's list answered: returns
/// the app, the team's whole shape and the lines said. `begin` is true when the challenge is begun (her BeginChallenge has run).
fn lobby_hurt(mode: usize, begin: bool) -> (App, firered_native_prototype::TestPath, Vec<(u16, u32, [u8; 4])>, Vec<String>) {
    const MODES: [&str; 4] = ["Single", "Double", "Knockout", "Mixed"];
    let (mut app, dir) = rig_unentered("trainer_tower_lobby", Cell(9, 8), false, &[]);
    {
        let mut session = app.world_mut().resource_mut::<Session>();
        let Session { data, state, .. } = &mut *session;
        let id = state.trainer_id;
        let mon = Pokemon::create(data, &mut state.rng, 4, 60, 31, Some(0), OtId::Player, id).unwrap();
        state.party.push(mon);
    }
    app.init_resource::<super::super::menu_repeat::MenuRepeat>()
        .init_resource::<super::super::choice_screen::ChoiceDraw>()
        .init_resource::<ButtonInput<MouseButton>>()
        .add_message::<bevy::window::CursorMoved>()
        .add_systems(Update, super::super::choice_screen::controls.before(update));
    let window = app.world_mut().query_filtered::<Entity, With<bevy::window::PrimaryWindow>>().single(app.world()).unwrap();
    app.world_mut().entity_mut(window).insert(bevy::window::CursorOptions::default());
    let mut said = Vec::new();
    let mut none: Vec<(usize, &str)> = Vec::new();
    run_until(&mut app, &mut said, &mut none, "the lobby taken in", &quiet).unwrap();
    let whole = shape(&app);
    assert!(whole.iter().all(|(hp, _, pp)| *hp > 1 && pp.iter().any(|p| *p > 0)), "the rig's team is whole to begin with: {whole:?}");
    hurt(&mut app);
    assert_ne!(shape(&app), whole);
    if begin {
        assert!(walk_to(&mut app, Cell(9, 7), false).unwrap(), "the receptionist's script runs on her cell");
        let mut answers = vec![(0, "Yes"), (mode, MODES[mode])];
        run_until(&mut app, &mut said, &mut answers, "the challenge begun", &|a| quiet(a) && super::tower_tests::var(a, VAR_MAP_SCENE_TRAINER_TOWER) == 1).unwrap();
    }
    (app, dir, whole, said)
}

/// The receptionist's BeginChallenge: `special HealPlayerParty` before `ttower_startchallenge` (TrainerTower_Lobby/scripts.inc 185-187), so the
/// team that comes to the lobby hurt and spent goes up whole.
#[test]
fn beginning_a_challenge_heals_the_team() {
    let (app, _dir, whole, _) = lobby_hurt(0, true);
    assert_eq!(shape(&app), whole, "BeginChallenge's HealPlayerParty leaves the team whole");
}

/// Walks from the begun challenge to the first floor's battle (single mode: one single trainer), the team hurt again on the floor.
fn first_battle(app: &mut App, said: &mut Vec<String>) {
    let mut none: Vec<(usize, &str)> = Vec::new();
    let warp = app.world().resource::<Simulation>().world.map("trainer_tower_lobby").warps.iter().find(|w| w.map == "trainer_tower_1f").map(|w| w.at).unwrap();
    walk_to(app, warp, false).unwrap();
    run_until(app, said, &mut none, "arrival on 1F", &|a| a.world().resource::<Simulation>().game.map == "trainer_tower_1f" && quiet(a)).unwrap();
    assert_eq!(kind_of(app, 1), 0, "Single mode's first floor is a single battle");
    hurt(app);
    assert!(walk_to(app, Cell(10, 13), false).unwrap(), "the floor's trigger starts its script");
    run_until(app, said, &mut none, "the floor's battle", &|a| battle_on(a)).unwrap();
}

/// A lost (or drawn) battle in the Tower: TrainerTower_EventScript_WarpToLobbyLost runs `special HealPlayerParty`, `ttower_setlost`, and warps
/// to the lobby (9,7) (data/scripts/trainer_tower.inc 211-215), where the receptionist says "That was too bad" (the challenge is lost).
#[test]
fn losing_a_floor_heals_the_team_and_warps_to_the_lobby_with_the_challenge_lost() {
    let (mut app, _dir, whole, mut said) = lobby_hurt(0, true);
    first_battle(&mut app, &mut said);
    hurt(&mut app);
    let before = shape(&app);
    assert_ne!(before, whole);
    end_battle(&mut app, 1);
    let mut none: Vec<(usize, &str)> = Vec::new();
    let mut hits = None;
    run_until(&mut app, &mut said, &mut none, "the warp to the lobby", &|a| {
        let sim = a.world().resource::<Simulation>();
        sim.game.map == "trainer_tower_lobby" && !a.world().resource::<Field>().in_transition()
    })
    .unwrap();
    hits.get_or_insert(app.world().resource::<Simulation>().game.position);
    assert_eq!(hits, Some(Cell(9, 7)), "the warp puts the player on (9,7)");
    assert_eq!(shape(&app), whole, "WarpToLobbyLost's HealPlayerParty leaves the team whole");
    // The lobby's Enter script reads the status once (ttower_getchallengestatus): LOST, the receptionist's line, then the scene is over.
    run_until(&mut app, &mut said, &mut none, "the lobby's lost scene", &|a| quiet(a) && super::tower_tests::var(a, VAR_MAP_SCENE_TRAINER_TOWER) == 0).unwrap();
    assert!(said.iter().any(|l| l.to_lowercase().contains("too bad")), "the receptionist says the challenge was lost: {said:?}");
    assert_eq!(shape(&app), whole);
}

/// A won floor heals nothing: no script of the floors runs HealPlayerParty (FireRed heals only at the lobby's start and on a loss).
#[test]
fn winning_a_floor_heals_nothing() {
    let (mut app, _dir, whole, mut said) = lobby_hurt(0, true);
    first_battle(&mut app, &mut said);
    hurt(&mut app);
    let before = shape(&app);
    end_battle(&mut app, 0);
    let mut none: Vec<(usize, &str)> = Vec::new();
    run_until(&mut app, &mut said, &mut none, "the end of the floor", &quiet).unwrap();
    assert_eq!(app.world().resource::<Simulation>().game.map, "trainer_tower_1f");
    assert_eq!(shape(&app), before, "a won floor leaves the hurt team as it is (whole is {whole:?})");
    let tower_floors = app.world().resource::<Session>().state.tower.record().floors_cleared;
    assert_eq!(tower_floors, 1, "the floor is cleared");
}

/// BUG-6e35eef6 (round 127, 6F): a lead under half its HP in a Tower battle, the bag opened as the walker does (the dearest healing item, then the
/// Pokemon on the field): the item heals it and the battle goes on.
#[test]
fn a_hurt_lead_is_healed_from_the_bag_in_a_tower_battle() {
    use super::super::battle_screen::{Action, Screen};
    let (mut app, _dir, _whole, mut said) = lobby_hurt(0, true);
    first_battle(&mut app, &mut said);
    let (full_restore, max_potion, hyper) = {
        let session = app.world().resource::<Session>();
        (session.data.ids["ITEM_FULL_RESTORE"], session.data.ids["ITEM_MAX_POTION"], session.data.ids["ITEM_HYPER_POTION"])
    };
    {
        let mut session = app.world_mut().resource_mut::<Session>();
        let Session { data, state, .. } = &mut *session;
        let firered_native_prototype::core::State { bag, events, .. } = &mut *state;
        for (item, n) in [(full_restore, 10), (max_potion, 30), (hyper, 30)] {
            assert!(bag.add(data, events, item, n));
        }
    }
    // The lead is hurt under half, in the party and in the battle.
    {
        let max = app.world().resource::<Session>().state.party[0].stats[0];
        app.world_mut().resource_mut::<Session>().state.party[0].hp = max / 3;
        app.world_mut().resource_mut::<Screen>().battle.mons[0].hp = max / 3;
    }
    let mut session = app.world_mut().remove_resource::<Session>().unwrap();
    let mut screen = app.world_mut().remove_resource::<Screen>().unwrap();
    let list = super::super::battle_screen::battle_items(&session, 0);
    let heal = crate::story_heal::best_heal(&crate::story_smoke::bag_heals(&session, &list)).expect("a healing item");
    let cursor = screen.bag_memory.cursor();
    screen.act(Action::Bag, &mut session);
    assert!(screen.bag.is_some(), "the bag opens in a Tower battle");
    let row = crate::story_heal::row_on_page(&list, heal.id, screen.bag.as_ref().unwrap().cursor()).unwrap_or_else(|| panic!("item {} not on the first page of {list:?} (cursor {cursor})", heal.id));
    screen.act(Action::BagItem(row), &mut session);
    assert!(screen.team.as_ref().is_some_and(|t| t.item.is_some()), "the item asks who: bag {:?} note {:?} error {:?}", screen.bag.is_some(), screen.bag.as_ref().and_then(|b| b.note.clone()), screen.error);
    let before = session.state.party[0].hp;
    let slot = screen.party_slot;
    screen.act(Action::Slot(slot), &mut session);
    let after = session.state.party[0].hp;
    let note = screen.bag.as_ref().and_then(|b| b.note.clone());
    app.world_mut().insert_resource(session);
    app.world_mut().insert_resource(screen);
    assert!(after > before, "item {} on slot {slot}: HP {before} -> {after}; the bag note {note:?}", heal.id);
}
