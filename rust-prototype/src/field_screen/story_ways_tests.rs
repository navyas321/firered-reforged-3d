//! Story ways: the stretches of the story past the README's table, each walked from its start with the flags the story has there to the event that opens the next
//! stretch, through the program's own step: keys held on the grid (`Game::tick`: collision, elevation, warps), the field's scripts, the guards' trigger cells, the doors
//! read from beside them, a wild battle run from. Every trainer of the world is already beaten (their flags set), as `tower_tests::rig` does for one map: the trainers'
//! sights are not the question here; a trainer who bars the only way is walked to by the stretch's own test.
use super::tower_tests::{battle_on, end_battle, frame, idle, quiet, rig_unentered};
use super::*;
use firered_native_prototype::{Cell, Input};
use std::collections::{HashMap, HashSet, VecDeque};

/// A flag, variable or item by its name in FireRed's own headers (include/constants/flags.h, vars.h) or the game's item table.
pub(super) fn named(app: &App, name: &str) -> u16 {
    if let Some(id) = app.world().resource::<Session>().data.ids.get(name) {
        return *id;
    }
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = [root.join("reference/pokefirered/include/constants"), root.join("../reference/pokefirered/include/constants")].into_iter().find(|d| d.exists()).expect("the pinned decomp");
    for file in ["flags.h", "vars.h"] {
        let text = std::fs::read_to_string(dir.join(file)).unwrap_or_default();
        for line in text.lines() {
            let mut it = line.split_whitespace();
            if it.next() != Some("#define") || it.next() != Some(name) {
                continue;
            }
            let rest: String = it.take_while(|t| !t.starts_with("//")).collect::<Vec<_>>().join(" ");
            let rest = rest.trim_matches(|c| c == '(' || c == ')').to_string();
            let num = |t: &str| -> u16 {
                match t.trim() {
                    "SYS_FLAGS" => 0x800,
                    "VARS_START" | "TEMP_VARS_START" => 0x4000,
                    t if t.starts_with("0x") => u16::from_str_radix(&t[2..], 16).unwrap(),
                    t => t.parse().unwrap_or_else(|_| panic!("{name}: cannot read {t}")),
                }
            };
            return rest.split('+').map(num).sum();
        }
    }
    panic!("no flag, variable or item {name}")
}

pub(super) fn set(app: &mut App, name: &str) {
    let id = named(app, name);
    app.world_mut().resource_mut::<Session>().state.events.flag_set(id);
}

pub(super) fn var_of(app: &App, name: &str) -> u16 {
    let id = named(app, name);
    app.world().resource::<Session>().state.events.var_get(id).unwrap()
}

pub(super) fn set_var(app: &mut App, name: &str, value: u16) {
    let id = named(app, name);
    app.world_mut().resource_mut::<Session>().state.events.var_set(id, value).unwrap();
}

pub(super) fn has(app: &App, name: &str) -> bool {
    let id = named(app, name);
    app.world().resource::<Session>().state.events.flag_get(id)
}

pub(super) fn here(app: &App) -> (String, Cell) {
    let g = &app.world().resource::<Simulation>().game;
    (g.map.clone(), g.position)
}

/// The game on `map` at `at`, entry over; every trainer of every map is beaten, and `flags` (by name) are set before the map is entered.
pub(super) fn story(map: &str, at: Cell, flags: &[&str]) -> (App, firered_native_prototype::TestPath) {
    let (mut app, dir) = rig_unentered(map, at, false, &[]);
    let probe = Field::new(0);
    let world = app.world().resource::<Simulation>().world.clone();
    for m in &world.maps {
        for npc in &m.npcs {
            if let Some(id) = Vm::start(&probe.data, &npc.script).ok().and_then(|vm| vm.peek_trainer(&probe.data)) {
                app.world_mut().resource_mut::<Session>().state.events.flag_set(0x500 + id);
            }
        }
    }
    for f in flags {
        match f.split_once('=') {
            Some((var, value)) => set_var(&mut app, var, value.parse().unwrap()),
            None => set(&mut app, f),
        }
    }
    // The lead knows the field moves the story asks for on foot (CUT, STRENGTH, FLASH, ROCK SMASH: `checkpartymove`); the badges come with each walk's flags.
    if let Some(lead) = app.world_mut().resource_mut::<Session>().state.party.first_mut() {
        lead.moves = [15, 70, 148, 249];
    }
    for hm in ["ITEM_HM01", "ITEM_HM03", "ITEM_HM04", "ITEM_HM06"] {
        give(&mut app, hm);
    }
    app.init_resource::<super::super::menu_repeat::MenuRepeat>()
        .init_resource::<super::super::choice_screen::ChoiceDraw>()
        .init_resource::<ButtonInput<MouseButton>>()
        .add_message::<bevy::window::CursorMoved>()
        .init_resource::<super::super::team_screen::Team>()
        .init_resource::<super::super::launcher::Launcher>()
        .init_resource::<super::super::battle_director::Director>()
        .init_resource::<super::super::boxes_screen::BoxesScreen>()
        .init_resource::<super::super::bag_screen::BagScreen>()
        .init_resource::<super::super::evolution_screen::Evolution>()
        .init_resource::<super::super::hand_back::HandBack>()
        .init_resource::<super::super::ride_field::RideAsk>()
        .add_message::<bevy::input::keyboard::KeyboardInput>()
        // The screens a script's chooser opens, as pad_chooser_tests runs them: the move tutor's lesson is the POKeMON screen's.
        .add_systems(Update, (super::super::boxes_screen::controls, super::super::team_screen::controls).chain().before(update))
        .add_systems(Update, super::super::choice_screen::controls.before(update));
    // As the program runs them (main.rs): a technique's line waits for its press (field_move_use.rs), and a pushed boulder is moved by the field
    // (surf_field.rs). Without them "used STRENGTH!" stayed up for ever and no boulder moved.
    app.add_plugins((bevy::app::TaskPoolPlugin::default(), bevy::asset::AssetPlugin::default()));
    let server = app.world().resource::<AssetServer>().clone();
    app.insert_resource(super::super::models::Catalog::empty(server))
        .add_systems(Update, (super::super::field_move_use::drive, super::super::surf_field::drive).chain().after(update));
    let window = app.world_mut().query_filtered::<Entity, With<bevy::window::PrimaryWindow>>().single(app.world()).unwrap();
    app.world_mut().entity_mut(window).insert(bevy::window::CursorOptions::default());
    for _ in 0..6000u32 {
        let on_message = matches!(app.world().resource::<Field>().waiting, Some(Host::WaitMessage | Host::WaitButton));
        key(&mut app, if on_message { Some(KeyCode::Space) } else { None });
        if quiet(&app) {
            return (app, dir);
        }
    }
    panic!("{map}: the entry never ended, waiting on {}", app.world().resource::<Field>().waiting_on());
}

thread_local! {
    static NEAREST: std::cell::RefCell<Option<Cell>> = const { std::cell::RefCell::new(None) };
}

/// The Pokemon that carries him over water in these walks (the census's lent SURF carrier).
fn surfer() -> firered_native_prototype::surf::Surfer {
    firered_native_prototype::surf::Surfer { species: 131, slot: firered_native_prototype::field_move::LENT_SLOT as u8, pid: 0 }
}

thread_local! {
    static VISITED: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

// A scene that warps him away the moment he arrives (the Lost Cave's Room 10) has ended the walk: `go` is done when this var holds this value.
thread_local! {
    static SCENE_ENDS: std::cell::Cell<Option<(&'static str, u16)>> = const { std::cell::Cell::new(None) };
}

fn key(app: &mut App, k: Option<KeyCode>) {
    app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_micros(16_667));
    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    keys.reset_all();
    if let Some(k) = k {
        keys.press(k);
    }
    drop(keys);
    app.world_mut().resource_mut::<super::super::sound_device::SoundPlayer>().sounds.advance(1. / 60.);
    // The program's frame runs the game's tick as well as the field's step (main.rs `run_ticks`): without it a step begun by a door or a script stood still
    // for ever and `settle` gave up ("the game never settled").
    {
        let mut sim = app.world_mut().resource_mut::<Simulation>();
        let sim = &mut *sim;
        sim.game.tick(&sim.world, firered_native_prototype::Input::default());
    }
    app.update();
    let (map, at, slid) = {
        let g = &app.world().resource::<Simulation>().game;
        (g.map.clone(), g.position, g.slipping())
    };
    TRAIL.with(|t| {
        let mut t = t.borrow_mut();
        if t.last().is_none_or(|(m, c, _)| *m != map || *c != at) {
            t.push((map.clone(), at, slid));
        }
    });
    VISITED.with(|v| {
        let mut v = v.borrow_mut();
        if v.last() != Some(&map) {
            v.push(map);
        }
    });
}

thread_local! {
    /// Each cell he stood on, in order (map, cell, sliding): what a puzzle's walk leaves in the log, so that it is read as walked for real.
    static TRAIL: std::cell::RefCell<Vec<(String, Cell, bool)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Written when the walk ends, passed or not, to the file FR3D_WALK_TRAIL names: the walk's cells map by map (a slide marked `~`) and the boulders where it ended.
struct Walked(&'static str);

impl Walked {
    fn write(&self) {
        let Ok(path) = std::env::var("FR3D_WALK_TRAIL") else { return };
        let mut out = format!("== {}\n", self.0);
        TRAIL.with(|t| {
            let mut last = String::new();
            for (map, c, slid) in t.borrow().iter() {
                if *map != last {
                    out.push_str(&format!("\n{map}:"));
                    last = map.clone();
                }
                out.push_str(&format!(" {},{}{}", c.0, c.1, if *slid { "~" } else { "" }));
            }
        });
        out.push('\n');
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
            let _ = f.write_all(out.as_bytes());
        }
    }
}

impl Drop for Walked {
    fn drop(&mut self) {
        self.write();
    }
}

/// The field waits on a screen of its own (the Hall of Fame's record, the credits): the scene's script is over what these tests follow.
fn parked(app: &App) -> bool {
    app.world().resource::<Field>().waiting_on().to_string().contains("WaitState")
}

/// Runs frames as a player plays them: A on every fourth for the messages, YES on every question, until the field has been quiet for a good while or a battle has begun.
pub(super) fn settle(app: &mut App, said: &mut Vec<String>) {
    let mut quiet = 0u32;
    for n in 0..9000u32 {
        let want = {
            let field = app.world().resource::<Field>();
            if field.wants_choice() {
                let list = field.choice().unwrap();
                let answer = if said.last().is_some_and(|l| l.contains("nickname")) { "no" } else { "yes" };
                let picked = DESTINATION.with(|d| d.borrow().clone()).and_then(|name| picked_row(&list.rows.iter().map(|r| r.left.as_str()).collect::<Vec<_>>(), &name));
                let row = picked.or_else(|| list.rows.iter().position(|r| r.left.eq_ignore_ascii_case(answer))).unwrap_or(0);
                // The list asked and the row taken go in `said`, once per list, so a ferry that sails to the wrong place names the rows it was offered.
                let note = format!("[list {:?}: row {row}]", list.rows.iter().map(|r| r.left.clone()).collect::<Vec<_>>());
                if answer == "yes" && said.last() != Some(&note) {
                    said.push(note);
                }
                Some(if list.cursor() < row { KeyCode::ArrowDown } else if list.cursor() > row { KeyCode::ArrowUp } else { KeyCode::Space })
            } else {
                None
            }
        };
        // A is pressed for a script that is running, a message or a wait: once the script has ended, A beside the person it was about would talk to him again
        // and the game would never go quiet (the fossil scientist, the move tutor, the Safari attendant).
        let a_wanted = {
            let field = app.world().resource::<Field>();
            field.active() || field.waiting.is_some() || field.sighting() || field.entering() || app.world().resource::<Simulation>().game.dialogue.is_some()
        };
        if want.is_some() && n % 4 != 0 {
            key(app, None);
        } else {
            key(app, want.or(if n % 4 == 0 && a_wanted { Some(KeyCode::Space) } else { None }));
        }
        if let Some((_, pages, at)) = &app.world().resource::<Simulation>().game.dialogue {
            if let Some(line) = pages.get(*at) {
                if said.last() != Some(line) {
                    said.push(line.clone());
                }
            }
        }
        quiet = if n > 4 && idle(app) { quiet + 1 } else { 0 };
        if battle_on(app) || quiet > 60 || (n > 300 && parked(app)) {
            return;
        }
    }
    let (field, game) = (app.world().resource::<Field>(), &app.world().resource::<Simulation>().game);
    panic!("the game never settled: {said:?} waiting on {}; at {:?}; active {} sighting {} entering {} dialogue {} locked {} pending {:?} motion {:?} door_exit {} door_warp {} screen_held {} fade_done {} label {}", field.waiting_on(), here(app), field.active(), field.sighting(), field.entering(), game.dialogue.is_some(), game.script_locked, game.pending_script, game.motion, game.door_exit.is_some(), game.door_warp.is_some(), game.screen_held, game.fade_done, field.script_label);
}

/// Where a walk ends: on a cell (or the warp on it), or past one edge of the map where a connection leads on.
#[derive(Debug, Clone)]
pub(super) enum Goal {
    At(Cell),
    Edge(String),
}

impl Goal {
    fn reached(&self, m: &firered_native_prototype::Map, at: Cell, warped: bool, now: Cell) -> bool {
        match self {
            Goal::At(t) => warped && at == *t || (!warped && now == *t && now == at),
            Goal::Edge(d) => warped && !m.in_bounds(at) && match d.as_str() {
                "left" => m.in_bounds(Cell(at.0 + 1, at.1)),
                "right" => m.in_bounds(Cell(at.0 - 1, at.1)),
                "up" => m.in_bounds(Cell(at.0, at.1 + 1)),
                _ => m.in_bounds(Cell(at.0, at.1 - 1)),
            },
        }
    }
}

/// The cells he walks through to `target` on this map by the game's own step (collision, elevation, ledges), found over copies of the game: breadth first, a press that
/// moves him is an edge. A step onto `target` that takes him to another map (a warp) reaches it.
fn plan(app: &App, goal: &Goal) -> Result<Vec<(Cell, Cell)>, String> {
    plan_over(app, goal, false)
}

/// The most cells a way through other maps looks at: two or three maps' worth.
const THROUGH_BOUND: usize = 30_000;

/// Whether a water current has hold of him: surfing on a current tile with the way it points open, so the next tick moves him whatever key is held.
fn carried(world: &firered_native_prototype::World, g: &firered_native_prototype::Game) -> bool {
    if g.surf.is_none() || g.motion.is_some() || firered_native_prototype::surf::current_direction(world.map(&g.map).behavior(g.position)).is_none() {
        return false;
    }
    let mut next = g.clone();
    next.tick(world, Input::default());
    next.motion.is_some()
}

/// Where one press of `d` puts a copy of the game once everything it starts is over: the step, a spinner floor's or ice's slide, a water current's ride.
fn settle_one_step(world: &firered_native_prototype::World, from_map: &str, g: &firered_native_prototype::Game, d: Cell) -> firered_native_prototype::Game {
    let mut g = g.clone();
    let mut moved = false;
    for n in 0..4000 {
        let before = g.position;
        g.tick(world, Input { direction: Some(d), run: false, interact: false });
        moved |= g.position != before || g.map != from_map;
        // (A door's way out waits on the screen, which only the field lifts: a copy of the game has none.)
        if g.map != from_map {
            (g.screen_held, g.fade_done) = (false, true);
        }
        if (moved || n > 12) && !g.busy() && !g.spinning() && !g.slipping() && !carried(world, &g) {
            break;
        }
    }
    // Water ahead and nothing moved him: he jumps onto it on the Pokemon that carries him (the HM is the Safari Zone's own stretch).
    if !moved && g.surf.is_none() && g.start_surf(world, surfer()) {
        for _ in 0..200 {
            g.tick(world, Input::default());
            if !g.busy() && !g.spinning() && !g.slipping() && !carried(world, &g) {
                break;
            }
        }
    }
    g
}

/// A current in Pallet's pond (no made-up world has one): one press onto it rides to where the land ends it, so the walker's plan lands him there and not on the first current cell.
#[test]
fn a_plans_step_onto_a_current_ends_where_the_current_leaves_him() {
    let (app, dir) = story("pallet", Cell(8, 16), &BADGES);
    let mut world = app.world().resource::<Simulation>().world.clone();
    let m = world.maps.iter_mut().find(|m| m.id == "pallet").unwrap();
    let width = m.width();
    for x in 7..=10 {
        m.behaviors[18 * width + x] = 0x50;
    }
    let mut g = firered_native_prototype::Game::new(&world, "pallet");
    g.position = Cell(8, 16);
    g.facing = firered_native_prototype::SOUTH;
    assert!(g.start_surf(&world, surfer()), "onto the pond");
    for _ in 0..firered_native_prototype::surf::JUMP_FRAMES {
        g.tick(&world, Input::default());
    }
    assert_eq!(g.position, Cell(8, 17));
    let after = settle_one_step(&world, "pallet", &g, firered_native_prototype::SOUTH);
    assert_eq!((after.position, after.surf.is_some()), (Cell(10, 18), true), "carried east to the land ahead");
    drop(dir);
}

/// `plan`, or with `through` the way to a cell of this map that leaves it and comes in again: through a building (Route 12's gatehouse) or a neighbour map (Route 24's water
/// to Cerulean Cave's side of Cerulean). The path returned is only its steps on this map, the last being the key that takes him off it: the walk goes on from where he lands.
fn plan_over(app: &App, goal: &Goal, through: bool) -> Result<Vec<(Cell, Cell)>, String> {
    let sim = app.world().resource::<Simulation>();
    let (world, start) = (&sim.world, sim.game.clone());
    let map = start.map.clone();
    let settle_step = |g: &firered_native_prototype::Game, d: Cell| settle_one_step(world, &start.map, g, d);
    let mut came: HashMap<(String, i32, i32, u8), ((String, i32, i32, u8), Cell, Cell)> = HashMap::new();
    let key = |g: &firered_native_prototype::Game| (g.map.clone(), g.position.0, g.position.1, g.elevation);
    let here_map = world.map(&map);
    let near: HashSet<String> = here_map.warps.iter().map(|w| w.map.clone()).chain(here_map.connections.iter().map(|c| c.map.clone())).chain([map.clone()]).collect();
    let mut queue = VecDeque::from([start.clone()]);
    let mut seen: HashSet<(String, i32, i32, u8)> = HashSet::from([key(&start)]);
    while let Some(g) = queue.pop_front() {
        for d in [Cell(0, -1), Cell(0, 1), Cell(1, 0), Cell(-1, 0)] {
            let at = Cell(g.position.0 + d.0, g.position.1 + d.1);
            let next = settle_step(&g, d);
            let warped = next.map != g.map;
            let reached = if through { matches!(goal, Goal::At(c) if (next.map == map && next.position == *c) || (warped && g.map == map && at == *c)) } else { goal.reached(&sim.world.map(&map), at, warped, next.position) };
            if reached {
                // Each cell of the way with the key that was pressed to arrive on it: one press onto an arrow tile slides him over a whole chain of them, and the cell he stops on is
                // not the one beside him (the Rocket warehouse's arrows), so the key is the plan's own, not a guess from where the cell lies.
                let mut path = vec![];
                let mut k = key(&g);
                while let Some((prev, via, stepped)) = came.get(&k) {
                    path.push((prev.0.clone(), *stepped, *via));
                    k = prev.clone();
                }
                path.reverse();
                path.push((g.map.clone(), at, d));
                // The steps on this map, up to and with the one that takes him off it.
                let mut out = vec![];
                for (on, cell, via) in path {
                    if on != map {
                        break;
                    }
                    out.push((cell, via));
                }
                return Ok(out);
            }
            if (warped && !(through && near.contains(&next.map))) || (!warped && next.position == g.position) {
                continue;
            }
            // A cell whose trigger turns him back (a locked door's: "The door is locked") is no way on.
            let locked = {
                let session = app.world().resource::<Session>();
                app.world().resource::<Field>().actor_data.maps.get(&next.map).and_then(|m| m.coord_at(next.position, next.elevation, &session.state).ok().flatten()).is_some_and(|c| c.script.contains("Locked"))
            };
            if locked {
                continue;
            }
            let k = key(&next);
            if seen.len() < THROUGH_BOUND && seen.insert(k.clone()) {
                // The cell the step was made to: across a warp or an edge, the one he pressed toward on the map he left.
                came.insert(k, (key(&g), d, if warped { at } else { next.position }));
                queue.push_back(next);
            }
        }
    }
    let aim = if let Goal::At(c) = goal { *c } else { Cell(0, 0) };
    let nearest = seen.iter().filter(|k| k.0 == map).min_by_key(|k| (k.1 - aim.0).abs() + (k.2 - aim.1).abs()).map(|k| (k.1, k.2, k.3));
    if !through {
        NEAREST.with(|n| *n.borrow_mut() = if matches!(goal, Goal::At(_)) { nearest.map(|k| Cell(k.0, k.1)) } else { None });
    }
    // What the start state is, so a walk that reaches one cell names why no key moved him (a script, a held screen, a spin, a step under way, the way he faces).
    let state = format!("busy {} spinning {} motion {} pending script {} facing {:?} elevation {} surf {}", start.busy(), start.spinning(), start.motion.is_some(), start.pending_script.is_some(), start.facing, start.elevation, start.surf.is_some());
    Err(format!("{map}: no way over walkable cells from {:?} to {goal:?} ({} cells reached, nearest {nearest:?}; start: {state})", start.position, seen.len()))
}

/// He walks to `target`: the path of `plan`, a key held toward each next cell until he stands on it; it stops, `Ok(true)`, the moment a script or battle takes over, and
/// `Ok(false)` when he stands on the target or a warp has taken him to another map.
pub(super) fn walk_to(app: &mut App, target: Cell) -> Result<bool, String> {
    walk_goal(app, &Goal::At(target))
}

/// `walk_to` as a player walks it: a trainer who stops him, or a wild Pokemon, is fought, and the walk goes on to where he was going (until the map changes).
pub(super) fn walk_through(app: &mut App, target: Cell, said: &mut Vec<String>) -> Result<(), String> {
    let map = here(app).0;
    for _ in 0..20 {
        if !walk_to(app, target)? {
            return Ok(());
        }
        settle_all(app, said);
        if here(app).0 != map || here(app).1 == target {
            return Ok(());
        }
    }
    Err(format!("{map}: the walk to {target:?} is cut short again and again, he is at {:?}", here(app)))
}

fn walk_goal(app: &mut App, goal: &Goal) -> Result<bool, String> {
    let start_map = here(app).0;
    let taken = |app: &App| {
        let field = app.world().resource::<Field>();
        let game = &app.world().resource::<Simulation>().game;
        field.active() || field.sighting() || battle_on(app) || game.pending_script.is_some()
    };
    if matches!(goal, Goal::At(t) if here(app).1 == *t) {
        return Ok(false);
    }
    // A scene, a trainer's "!" or a switch's script that holds him is played out first: a way planned from a held player finds one cell, his own (Victory Road 1F).
    if taken(app) || app.world().resource::<Simulation>().game.script_locked {
        return Ok(true);
    }
    let path = plan(app, goal)?;
    follow(app, path)
}

/// The keys of a planned path, held step by step, until it ends, the map changes (`Ok(false)`) or a script or battle takes over (`Ok(true)`).
fn follow(app: &mut App, path: Vec<(Cell, Cell)>) -> Result<bool, String> {
    let start_map = here(app).0;
    let taken = |app: &App| {
        let field = app.world().resource::<Field>();
        let game = &app.world().resource::<Simulation>().game;
        field.active() || field.sighting() || battle_on(app) || game.pending_script.is_some()
    };
    for (step, via) in path {
        let mut ticks = 0;
        loop {
            if here(app).0 != start_map {
                return Ok(false);
            }
            if taken(app) {
                return Ok(true);
            }
            let (from, moving) = {
                let g = &app.world().resource::<Simulation>().game;
                (g.position, g.motion.is_some())
            };
            if from == step && !moving {
                break;
            }
            ticks += 1;
            if ticks > 600 {
                return Err(format!("{start_map}: he does not reach {step:?} from {from:?}"));
            }
            {
                let mut sim = app.world_mut().resource_mut::<Simulation>();
                let sim = &mut *sim;
                let mut d = Cell((step.0 - from.0).signum(), (step.1 - from.1).signum());
                // A step of the plan that is not a cell beside him is a warp pad of this map (the Saffron Gym's, Silph Co.'s): the plan's cell is where the pad puts him, so the key is
                // the one toward the neighbour whose warp lands on `step` (FireRed sets him on the tile; `plan` records the cell he lands on, not the pad).
                if (step.0 - from.0).abs() + (step.1 - from.1).abs() != 1 {
                    d = via;
                    let m = sim.world.map(&start_map);
                    if let Some(pad) = [Cell(0, -1), Cell(0, 1), Cell(1, 0), Cell(-1, 0)].into_iter().find(|n| m.warps.iter().any(|w| w.at == Cell(from.0 + n.0, from.1 + n.1) && w.map == start_map && w.to == step)) {
                        d = pad;
                    }
                }
                sim.game.tick(&sim.world, Input { direction: Some(d), ..Default::default() });
                if sim.game.surf.is_none() && sim.game.motion.is_none() && sim.game.position == from && sim.game.facing == d {
                    sim.game.start_surf(&sim.world, surfer());
                }
            }
            key(app, None);
        }
    }
    Ok(false)
}

thread_local! {
    static WINNING: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
}

thread_local! {
    static DESTINATION: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// The row of a list that names `name`: the one that reads exactly so (any case), else the first that holds it. A lift's list has both "1F" and "11F".
fn picked_row(rows: &[&str], name: &str) -> Option<usize> {
    let name = name.to_lowercase();
    rows.iter().position(|r| r.to_lowercase() == name).or_else(|| rows.iter().position(|r| r.to_lowercase().contains(&name)))
}

#[test]
fn a_lifts_list_is_answered_by_the_floors_own_row() {
    assert_eq!(picked_row(&["11F", "10F", "1F", "Exit"], "1F"), Some(2));
    assert_eq!(picked_row(&["B1F", "B2F", "B4F", "Exit"], "B4F"), Some(2));
    assert_eq!(picked_row(&["Vermilion City", "One Island"], "one"), Some(1));
    assert_eq!(picked_row(&["B1F"], "5F"), None);
}

/// A lift ridden as a player rides it: in by the floor's door at `door`, the panel at (0, 2) read, `floor` picked from its list, the ride waited out, and out by the doors.
fn take_lift(app: &mut App, door: Cell, floor: &str, to: &str, said: &mut Vec<String>) {
    let none = |_: &str| false;
    walk_through(app, door, said).unwrap_or_else(|e| panic!("into the lift by {door:?}: {e}"));
    settle_all(app, said);
    let lift = here(app).0;
    assert!(lift.ends_with("_elevator"), "in the lift: {lift} {said:?}");
    destination(Some(floor));
    go_beside(app, &lift, Cell(0, 2), &none, false, said).unwrap_or_else(|e| panic!("to the lift's panel: {e}"));
    talk(app, Cell(0, 2), false, said);
    settle_all(app, said);
    destination(None);
    walk_to(app, Cell(2, 4)).unwrap_or_else(|e| panic!("to the lift's doors: {e}"));
    hold_key(app, Cell(0, 1), 40);
    settle_all(app, said);
    assert_eq!(here(app).0, to, "out of the lift on {floor}: {said:?}");
}

/// The row a list of places (the ferry's counter) is answered with from here on: the first whose text holds `name`, any case; `None` goes back to YES / the first row.
pub(super) fn destination(name: Option<&str>) {
    DESTINATION.with(|d| *d.borrow_mut() = name.map(str::to_string));
}

/// Every battle the way meets is won (a trainer who bars a room, the League's rooms) unless `losing` has been called, which runs from them.
pub(super) fn losing() {
    WINNING.with(|w| w.set(false));
}

pub(super) fn winning() {
    WINNING.with(|w| w.set(true));
}

/// What the game does at the end of a walk that a script or a battle cut short: the script runs to its end (A on the messages), a battle is run from, or won when
/// `winning` was called.
/// Ticks a key is held in a push: a turn in place takes 7 ticks (`Game::control`: `turn_ticks`) and the key must still be down after it for the step (or an arrow
/// warp's TryArrowWarp) to begin. Held 4, as it was, a key that is not the way he already faces only turned him and was let go: the three warp cells that
/// "did not fire after a script" (Pokemon Tower 2F (4,10), Route 8's west gate (1,4), S.S. Anne 2F (30,2)) were never pushed at all.
const PUSH_TICKS: usize = 12;

/// The keys tried on a warp's own cell: the one way it is taken (`Map::warp_way`) first, then the rest.
fn push_order(way: Option<Cell>) -> Vec<Cell> {
    let all = [Cell(0, 1), Cell(-1, 0), Cell(1, 0), Cell(0, -1)];
    way.into_iter().chain(all.into_iter().filter(|d| Some(*d) != way)).collect()
}

#[test]
fn a_warps_own_way_is_pressed_before_the_keys_that_walk_him_off_it() {
    assert_eq!(push_order(Some(Cell(-1, 0))), [Cell(-1, 0), Cell(0, 1), Cell(1, 0), Cell(0, -1)]);
    assert_eq!(push_order(None), [Cell(0, 1), Cell(-1, 0), Cell(1, 0), Cell(0, -1)]);
}

/// The grid's key `d` held for `ticks` ticks.
fn hold_key(app: &mut App, d: Cell, ticks: usize) {
    for _ in 0..ticks {
        let mut sim = app.world_mut().resource_mut::<Simulation>();
        let sim = &mut *sim;
        sim.game.tick(&sim.world, firered_native_prototype::Input { direction: Some(d), ..Default::default() });
    }
}

fn settle_all(app: &mut App, said: &mut Vec<String>) {
    for _ in 0..40 {
        if battle_on(app) {
            end_battle(app, if WINNING.with(|w| w.get()) { 0 } else { 2 });
            for _ in 0..30 {
                frame(app, false);
            }
        }
        settle(app, said);
        if !battle_on(app) && (idle(app) || parked(app)) {
            return;
        }
    }
    panic!("the game never came to rest: {said:?}");
}

/// The cells beside `c` that he can stand on.
fn beside_cells(app: &App, c: Cell) -> Vec<Cell> {
    let sim = app.world().resource::<Simulation>();
    let m = sim.world.map(&sim.game.map);
    [Cell(0, 1), Cell(-1, 0), Cell(1, 0), Cell(0, -1)].iter().map(|d| Cell(c.0 + d.0, c.1 + d.1)).filter(|n| m.in_bounds(*n) && m.terrain_walkable(*n)).collect()
}

/// A key held toward `target` for one tick (it turns him, or moves him), then A: the way a player reads what is in front of him. With `fight`, a battle that
/// begins is left on the screen; otherwise the script runs to its end.
fn read_facing(app: &mut App, target: Cell, fight: bool, said: &mut Vec<String>) {
    {
        let mut sim = app.world_mut().resource_mut::<Simulation>();
        let sim = &mut *sim;
        let d = Cell((target.0 - sim.game.position.0).signum(), (target.1 - sim.game.position.1).signum());
        // Only to turn him: already facing it, the key is a step into the person, a bump of BUMP_FRAMES in which A is not heard (the ferry's sailor).
        if sim.game.facing != d {
            sim.game.tick(&sim.world, firered_native_prototype::Input { direction: Some(d), ..Default::default() });
        }
    }
    for _ in 0..8 {
        key(app, None);
    }
    {
        // A on what he faces, as the field's own tests press it (`Input::interact`): the game starts the person's or the sign's script.
        let mut sim = app.world_mut().resource_mut::<Simulation>();
        let sim = &mut *sim;
        sim.game.tick(&sim.world, Input { interact: true, ..Default::default() });
    }
    for _ in 0..6 {
        key(app, None);
    }
    settle(app, said);
    if !(fight && battle_on(app)) {
        settle_all(app, said);
    }
}

fn cells_hash(cells: &[u16]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    cells.hash(&mut h);
    h.finish()
}

/// The thin ice at `cell` broken under him (on, off, on again): he stands on the floor below.
fn drop_through(app: &mut App, cell: Cell, said: &mut Vec<String>) {
    let steps = ice_drop_steps(&[cell], &|c| plan(app, &Goal::At(c)).is_ok()).unwrap_or_else(|| panic!("no way onto the thin ice at {cell:?} from {:?}", here(app)));
    for c in steps {
        walk_through(app, c, said).unwrap_or_else(|e| panic!("onto the ice at {c:?}: {e}"));
        settle_all(app, said);
    }
    assert_eq!(here(app).0, "icefall_cave_b1f", "through the ice at {cell:?}: {:?} {said:?}", here(app));
}

/// From the B1F part under 1F's (8, 3): the ladder (15, 16) up into the pocket of the 1F that holds the HM07 ball.
fn up_to_the_balls_pocket(app: &mut App, said: &mut Vec<String>) {
    walk_through(app, Cell(15, 16), said).unwrap_or_else(|e| panic!("to the ladder (15, 16): {e}"));
    settle_all(app, said);
    assert_eq!(here(app).0, "icefall_cave_1f", "up the ladder into the ball's pocket: {said:?}");
}

/// The thin-ice drop on Icefall Cave's 1F: its steps (`ice_drop_steps`) walked, the fall settled. True when he stands on another map after it.
fn try_ice_drop(app: &mut App, said: &mut Vec<String>) -> bool {
    let (map, _) = here(app);
    let thin = thin_ice_cells(app, &map);
    if thin.is_empty() {
        return false;
    }
    let reach = |c: Cell| plan(app, &Goal::At(c)).is_ok();
    let Some(steps) = ice_drop_steps(&thin, &reach) else { return false };
    for c in steps {
        if walk_to(app, c).is_err() {
            return false;
        }
        settle_all(app, said);
    }
    here(app).0 != map
}

/// A way that leaves a map and comes back to it by another door: the first warp of `cur` (not given up, not used before) to a map that has a warp back to `cur`. The landing
/// on the way back is another cell of `cur` (Icefall Cave's 1F to its B1F and up again), from which the way is planned anew.
pub(super) fn detour_warp(warps_of: &dyn Fn(&str) -> Vec<(Cell, String)>, cur: &str, dead: &HashSet<(String, String)>, used: &HashSet<(String, Cell)>) -> Option<(Cell, String)> {
    warps_of(cur).into_iter().find(|(at, x)| x != cur && !dead.contains(&(cur.to_string(), x.clone())) && !used.contains(&(cur.to_string(), *at)) && warps_of(x).iter().any(|(_, back)| back == cur))
}

/// The warp of a map to `next` that a way back from a detour takes: the first not given up, and not the one beside the cell he landed on (`avoid`), which leads back to where he
/// came from; the landing's own warp only when it is the one door there is. (Icefall Cave's Entrance has two doors to 1F: the south one lands in a room that has no way to the back room,
/// the north one in the part that has.)
pub(super) fn back_warp(warps: &[(Cell, String)], next: &str, failed: &dyn Fn(Cell) -> bool, avoid: Option<Cell>) -> Option<Cell> {
    let close = |at: Cell| avoid.is_some_and(|a| (a.0 - at.0).abs() <= 1 && (a.1 - at.1).abs() <= 1); // the mend: off, the landing's own door is taken again
    let all: Vec<Cell> = warps.iter().filter(|(at, m)| m == next && !failed(*at)).map(|(at, _)| *at).collect();
    all.iter().copied().find(|at| !close(*at)).or_else(|| all.first().copied())
}

/// The steps that break a thin-ice cell and drop him through it (IcefallCaveIcePerStepCallback: the first step onto it cracks it, the second, after he has stepped off,
/// breaks it): onto the cell, onto a cell beside it, onto the cell again. The first thin cell he can reach, with a cell beside it he can reach (one that is not thin
/// first, so no second cell is cracked on the way).
pub(super) fn ice_drop_steps(thin: &[Cell], reach: &dyn Fn(Cell) -> bool) -> Option<Vec<Cell>> {
    for t in thin {
        if !reach(*t) {
            continue;
        }
        let mut beside: Vec<Cell> = [Cell(0, 1), Cell(-1, 0), Cell(1, 0), Cell(0, -1)].iter().map(|d| Cell(t.0 + d.0, t.1 + d.1)).filter(|n| reach(*n)).collect();
        beside.sort_by_key(|n| thin.contains(n));
        if let Some(n) = beside.first() {
            return Some(vec![*t, *n, *t]);
        }
    }
    None
}

/// Whether a warp's cell takes him when he steps on it. FireRed warps on its warp behaviours only (field_control_avatar.c IsWarpMetatileBehavior: 0x60..0x71 here);
/// a warp event on any other cell is a landing place (the Mansion 2F's (27, 17), where the 3F's hole lets him down), and no way on.
pub(super) fn takes_him(m: &firered_native_prototype::Map, at: Cell) -> bool {
    !m.in_bounds(at) || (0x60..=0x71).contains(&m.behavior(at))
}

/// The way over the maps: the maps from `from` to `to`, the shortest in warps, over the world's own warp events.
fn map_path(world: &firered_native_prototype::World, from: &str, to: &str, dead: &HashSet<(String, String)>) -> Option<Vec<String>> {
    let mut came: HashMap<String, String> = HashMap::new();
    let mut queue = VecDeque::from([from.to_string()]);
    came.insert(from.to_string(), String::new());
    while let Some(m) = queue.pop_front() {
        if m == to {
            let mut path = vec![m.clone()];
            let mut at = m;
            while let Some(p) = came.get(&at).filter(|p| !p.is_empty()) {
                path.push(p.clone());
                at = p.clone();
            }
            path.reverse();
            return Some(path);
        }
        let here_map = world.map(&m);
        for next in here_map.warps.iter().filter(|w| takes_him(here_map, w.at)).map(|w| &w.map).chain(here_map.connections.iter().map(|c| &c.map)) {
            if world.maps.iter().any(|x| &x.id == next) && !came.contains_key(next) && !dead.contains(&(m.clone(), next.clone())) {
                came.insert(next.clone(), m.clone());
                queue.push_back(next.clone());
            }
        }
    }
    None
}

/// A part of a map (the cells joined on foot): (map, the part's number; `ANY_PART` where he may be anywhere on it).
type Part = (String, usize);
const ANY_PART: usize = usize::MAX;

/// Two cells beside each other are joined on foot: the same height, or one of them a stair between heights (0, 15) or water (1, surfed from the bank).
fn heights_join(m: &firered_native_prototype::Map, a: Cell, b: Cell) -> bool {
    let (a, b) = (m.elevation(a), m.elevation(b));
    a == b || matches!(a, 0 | 1 | 15) || matches!(b, 0 | 1 | 15)
}

/// The part of `map` that `at` belongs to: the cells joined to it over walkable terrain (a warp's cell that is not walkable takes its neighbour's), numbered by
/// the part's first cell. `ANY_PART` when neither it nor a neighbour is walkable.
fn part_of(m: &firered_native_prototype::Map, at: Cell) -> usize {
    let beside = [at, Cell(at.0, at.1 + 1), Cell(at.0, at.1 - 1), Cell(at.0 + 1, at.1), Cell(at.0 - 1, at.1)];
    let Some(start) = beside.into_iter().find(|c| m.in_bounds(*c) && m.terrain_walkable(*c)) else { return ANY_PART };
    let mut seen: HashSet<Cell> = HashSet::from([start]);
    let mut queue = VecDeque::from([start]);
    let mut first = (start.1, start.0);
    while let Some(c) = queue.pop_front() {
        first = first.min((c.1, c.0));
        for n in [Cell(c.0, c.1 - 1), Cell(c.0, c.1 + 1), Cell(c.0 + 1, c.1), Cell(c.0 - 1, c.1)] {
            if m.in_bounds(n) && m.terrain_walkable(n) && heights_join(m, c, n) && seen.insert(n) {
                queue.push_back(n);
            }
        }
    }
    (first.0 as usize) << 16 | first.1 as usize
}

/// The shortest way in warps from the part `from` to any part of `to`, as the maps on it: `exits` names the parts a part's own warps lead to. A floor whose one
/// part cannot reach the warp down is left through the part that can (Seafoam's B2F). A link given up is given up for the part it was tried from only.
fn part_path(from: Part, to: &str, exits: &dyn Fn(&Part) -> Vec<Part>, dead: &HashSet<(Part, String)>) -> Option<Vec<String>> {
    part_path_to(from, &|p| p.0 == to, exits, dead)
}

/// `part_path` to the first part `there` accepts.
fn part_path_to(from: Part, there: &dyn Fn(&Part) -> bool, exits: &dyn Fn(&Part) -> Vec<Part>, dead: &HashSet<(Part, String)>) -> Option<Vec<String>> {
    let mut came: HashMap<Part, Option<Part>> = HashMap::from([(from.clone(), None)]);
    let mut queue = VecDeque::from([from]);
    while let Some(part) = queue.pop_front() {
        if there(&part) {
            let mut path = vec![part.0.clone()];
            let mut at = part;
            while let Some(Some(p)) = came.get(&at) {
                if path.last() != Some(&p.0) {
                    path.push(p.0.clone());
                }
                at = p.clone();
            }
            path.reverse();
            return Some(path);
        }
        for next in exits(&part) {
            if !came.contains_key(&next) && !dead.contains(&(part.clone(), next.0.clone())) {
                came.insert(next.clone(), Some(part.clone()));
                queue.push_back(next);
            }
        }
    }
    None
}

/// `part_path`'s `exits` over the world: each warp that takes him and lies in the part, to the part it lands in; a connection to any part of its map.
fn part_exits(world: &firered_native_prototype::World, part: &Part) -> Vec<Part> {
    let m = world.map(&part.0);
    let known = |id: &str| world.maps.iter().any(|x| x.id == id);
    let mut out: Vec<Part> = m
        .warps
        .iter()
        .filter(|w| takes_him(m, w.at) && known(&w.map) && (part.1 == ANY_PART || part_of(m, w.at) == part.1))
        .map(|w| (w.map.clone(), part_of(world.map(&w.map), w.to)))
        .collect();
    out.extend(m.connections.iter().filter(|c| known(&c.map)).map(|c| (c.map.clone(), ANY_PART)));
    out
}

#[test]
fn a_floor_link_is_kept_for_each_part_of_the_floor() {
    // Floor "two" has two parts: from one (where the stairs from "one" land) the way down is not reached, from the other it is; a hole in "one" lands in it.
    let part = |m: &str, n: usize| (m.to_string(), n);
    let exits = |p: &Part| match (p.0.as_str(), p.1) {
        ("one", 0) => vec![part("two", 0), part("two", 1)],
        ("two", 1) => vec![part("three", 0)],
        _ => vec![],
    };
    let mut dead: HashSet<(Part, String)> = HashSet::new();
    assert_eq!(part_path(part("one", 0), "three", &exits, &dead), Some(vec!["one".to_string(), "two".to_string(), "three".to_string()]));
    assert_eq!(part_path(part("two", 0), "three", &exits, &dead), None, "that part has no way down");
    dead.insert((part("two", 0), "three".to_string()));
    assert!(part_path(part("one", 0), "three", &exits, &dead).is_some(), "given up for that part only, not for the floor");
}

/// What a way over the maps came to: the maps he was on, in order.
pub(super) struct Way {
    pub maps: Vec<String>,
}

/// The pushes that open the way to `target` on the map he stands on (`story_boulders`): the boulders of the field (the pushable people, present), the other people as walls, a warp's
/// cell no place to stand unless it is the target. First a way to the target with the boulders moved; failing that, a boulder pushed onto a floor switch (MB_STRENGTH_BUTTON), whose
/// coord event may take the barrier away. `Ok(true)`: pushes were made and the way is to be planned again; `Ok(false)`: no push within the bound helps.
fn push_the_way(app: &mut App, target: Cell) -> Result<bool, String> {
    push_with(app, Some(target), &[])
}

/// `push_the_way`, or (no target) one boulder let fall through a hole (`Want::Fall`); the boulders on the cells of `keep` stand as walls and are not pushed.
fn push_with(app: &mut App, target: Option<Cell>, keep: &[Cell]) -> Result<bool, String> {
    push_goal(app, target, keep, None, None)
}

/// `push_with` for one floor switch: a boulder pushed onto `switch` (MB_STRENGTH_BUTTON), the boulders on `keep` standing as walls.
fn push_onto(app: &mut App, switch: Cell, keep: &[Cell]) -> Result<bool, String> {
    push_goal(app, None, keep, Some(switch), None)
}

/// The thin ice of the map he stands on: the Icefall Cave's 1F cells that crack when stepped on (field_tasks.c 51), less those already cracked (a second step breaks them).
fn thin_ice_cells(app: &App, map: &str) -> Vec<Cell> {
    if map != "icefall_cave_1f" {
        return Vec::new();
    }
    let cracked = firered_native_prototype::specials_rest::cracked_ice(&app.world().resource::<Session>().state);
    firered_native_prototype::specials_rest::ICE_COORDS.iter().map(|(x, z)| Cell(*x, *z)).filter(|c| !cracked.contains(c)).collect()
}

fn push_goal(app: &mut App, target: Option<Cell>, keep: &[Cell], switch: Option<Cell>, fall: Option<Cell>) -> Result<bool, String> {
    use super::story_boulders::{replay, room_bound, solve, solve_one_first, Floor, Want};
    let (map, pos) = here(app);
    let world = app.world().resource::<Simulation>().world.clone();
    let m = world.map(&map);
    let thin_cells = thin_ice_cells(app, &map);
    let thin = |c: Cell| thin_cells.contains(&c);
    let (boulders, others): (Vec<Cell>, Vec<Cell>) = {
        let field = app.world().resource::<Field>();
        let present = field.actors.actors.iter().filter(|a| a.present);
        let (b, o): (Vec<_>, Vec<_>) = present.partition(|a| firered_native_prototype::mew_truck::is_pushable_script(&a.object.script) && !keep.contains(&a.at));
        (b.iter().map(|a| a.at).collect(), o.iter().map(|a| a.at).collect())
    };
    if boulders.is_empty() {
        return Ok(false);
    }
    // An arrow warp takes him only when a key is held its way (FireRed): he and a boulder cross its cell like any floor (Victory Road 1F: the one way behind
    // the first boulder runs over the exit mat).
    let warps: HashSet<Cell> = m.warps.iter().map(|w| w.at).filter(|at| !(m.in_bounds(*at) && (0x62..=0x65).contains(&m.behavior(*at)))).collect();
    let (others_r, warps_r) = (&others, &warps);
    let open_to = |goal: Option<Cell>| move |c: Cell| m.terrain_walkable(c) && !others_r.contains(&c) && (!warps_r.contains(&c) || Some(c) == goal);
    let hole = |c: Cell| m.behavior(c) == firered_native_prototype::MB_FALL_WARP;
    let door = |c: Cell| m.behavior(c) == 0x60;
    // IsElevationMismatchAt: elevation 0 and 15 pass, another elevation does not.
    let step = |a: Cell, b: Cell| {
        let (a, b) = (m.elevation(a), m.elevation(b));
        a == 0 || a == 15 || b == 0 || b == 15 || a == b
    };
    let cells = (0..m.height() as i32).flat_map(|y| (0..m.width() as i32).map(move |x| Cell(x, y))).filter(|c| m.terrain_walkable(*c)).count();
    let bound = room_bound(cells, boulders.len());
    let mut plans: Vec<(Vec<Cell>, Cell)> = Vec::new();
    {
        let open = open_to(target);
        let floor = Floor { open: &open, hole: &hole, door: &door, thin: &thin, step: &step };
        if let Some(sw) = switch {
            if let Some(keys) = solve_one_first(&floor, pos, &boulders, Want::Press(sw), bound) {
                plans.push((keys, sw));
            }
        } else if let Some(t) = target {
            if let Some(keys) = solve_one_first(&floor, pos, &boulders, Want::Stand(t), bound) {
                plans.push((keys, t));
            } else {
                'switches: for y in 0..m.height() as i32 {
                    for x in 0..m.width() as i32 {
                        let c = Cell(x, y);
                        if m.behavior(c) == firered_native_prototype::MB_STRENGTH_BUTTON {
                            if let Some(keys) = solve_one_first(&floor, pos, &boulders, Want::Press(c), bound) {
                                plans.push((keys, c));
                                break 'switches;
                            }
                        }
                    }
                }
            }
        } else if let Some(keys) = solve(&floor, pos, &boulders, fall.map_or(Want::Fall, Want::FallOf), bound) {
            plans.push((keys, pos));
        }
    }
    let Some((keys, _)) = plans.into_iter().next() else { return Ok(false) };
    if keys.is_empty() {
        return Ok(false);
    }
    let open = open_to(target);
    let floor = Floor { open: &open, hole: &hole, door: &door, thin: &thin, step: &step };
    let expect = replay(&floor, pos, &boulders, &keys);
    app.world_mut().resource_mut::<Simulation>().game.strength = true;
    let movable = |app: &App| -> Vec<Cell> { boulder_cells(app).into_iter().filter(|c| !keep.contains(c)).collect() };
    // He may still be settling from the walk that brought him here: the first key goes in only once the game is idle.
    for _ in 0..80 {
        if !app.world().resource::<Simulation>().game.busy() {
            break;
        }
        frame(app, false);
    }
    for (n, (d, (want_pos, want_boulders))) in keys.iter().zip(expect.iter()).enumerate() {
        let before = (here(app).1, movable(app));
        // A wild battle on the step swallows the key: the key goes in again, three times at most.
        for _ in 0..3 {
            // The key is HELD through the turn in place and the step, a tick at a time, and let go on the tick he moved or a boulder did: held on, he would begin a second step.
            for _ in 0..4 * PUSH_TICKS {
                hold_key(app, *d, 1);
                if (here(app).1, movable(app)) != before {
                    break;
                }
            }
            frame(app, false);
            // The step or the push is finished before the next key: the game is ticked with no key (a held key is only `hold_key`'s; a frame alone does not tick).
            let mut quiet = 0;
            for _ in 0..80 {
                {
                    let mut sim = app.world_mut().resource_mut::<Simulation>();
                    let sim = &mut *sim;
                    sim.game.tick(&sim.world, firered_native_prototype::Input::default());
                }
                frame(app, false);
                // The pushed boulder's own step is longer than his key: until it stands it still shuts the cell it leaves.
                // Four quiet frames: what a boulder's landing starts (the fall down a hole) begins a frame after it stands.
                quiet = if !app.world().resource::<Simulation>().game.busy() && !app.world().resource::<Field>().actors.boulders_moving() { quiet + 1 } else { 0 };
                if quiet == 4 {
                    break;
                }
            }
            // A wild battle may begin on the step: it is fought out (`settle_all`) before what moved is judged.
            if battle_on(app) {
                settle_all(app, &mut Vec::new());
            }
            if (here(app).1, movable(app)) != before {
                break;
            }
        }
        let now = (here(app).1, movable(app));
        if now.0 != *want_pos || now.1 != *want_boulders {
            let why = { let sim = app.world().resource::<Simulation>(); let g = &sim.game; let m = sim.world.map(&map); let to = Cell(g.position.0 + 2 * d.0, g.position.1 + 2 * d.1); format!("strength {} busy {} pushing {} dialogue {} locked {} pending {:?} npcs ahead {:?} beyond walkable {} elevation {}", g.strength, g.busy(), g.pushing, g.dialogue.is_some(), g.script_locked, g.pending_script, m.npcs.iter().filter(|x| x.at == Cell(g.position.0 + d.0, g.position.1 + d.1) || x.at == to).map(|x| (x.at, x.script.clone(), x.elevation, x.invisible)).collect::<Vec<_>>(), m.terrain_walkable(to), m.elevation(to)) };
            eprintln!("PUSHWHY {why} pending push {:?} boulders in the field {:?}", app.world().resource::<Simulation>().game.pending_push, app.world().resource::<Field>().actors.actors.iter().filter(|a| a.object.script == "EventScript_StrengthBoulder").map(|a| (a.at, a.present)).collect::<Vec<_>>());
            return Err(format!("[{}] {map}: boulder push {n} of {} ({d:?}) from {:?}: he is at {:?} with boulders {:?}; the search expected {want_pos:?} and {want_boulders:?}", { let g = &app.world().resource::<Simulation>().game; format!("elev {} coll {:?} surf {} facing {:?}", g.elevation, g.last_collision, g.surf.is_some(), g.facing) }, keys.len(), before.0, now.0, now.1));
        }
    }
    Ok(true)
}

/// Every boulder of the floor he stands on, but those standing on `keep`, pushed down a hole it can reach (the Seafoam Islands' floors fill one another: a boulder let fall shows the
/// one of the floor below; on B3F the two that stand at (23, 8) and (24, 8) stay, they are what stops the current). The number that fell.
fn drop_boulders(app: &mut App, keep: &[Cell], said: &mut Vec<String>) -> Result<usize, String> {
    {
        let sim = app.world().resource::<Simulation>();
        let m = sim.world.map(&here(app).0);
        let holes: Vec<Cell> = (0..m.height() as i32).flat_map(|y| (0..m.width() as i32).map(move |x| Cell(x, y))).filter(|c| m.behavior(*c) == firered_native_prototype::MB_FALL_WARP).collect();
        eprintln!("BOULDERS {} stand {:?} holes {holes:?} kept {keep:?}", here(app).0, boulder_cells(app));
    }
    let mut fell = 0;
    for _ in 0..16 {
        // Which one goes down is the walker's choice: each standing boulder that is not kept is asked for in turn, the first that can fall does.
        let mut down = false;
        for boulder in boulder_cells(app).into_iter().filter(|c| !keep.contains(c)) {
            if push_goal(app, None, keep, None, Some(boulder))? {
                eprintln!("BOULDERS the one that stood at {boulder:?} fell");
                down = true;
                break;
            }
        }
        if !down {
            break;
        }
        fell += 1;
        settle_all(app, said);
    }
    Ok(fell)
}

/// STRENGTH turned on the way a player does it: he walks beside a boulder of the floor he stands on and presses A on it (EventScript_StrengthBoulder sets the flag).
fn use_strength(app: &mut App, said: &mut Vec<String>) {
    // Under Modern STRENGTH is on by itself with the badge and HM04 (FH-6): there is nothing to turn on, and walking at a boulder pushes it.
    {
        let session = app.world().resource::<Session>();
        if firered_native_prototype::field_move::is_on(&session.data, &session.state, firered_native_prototype::field_move::STRENGTH) {
            return;
        }
    }
    let map = here(app).0;
    let none = |_: &str| false;
    for boulder in boulder_cells(app) {
        if go_beside(app, &map, boulder, &none, false, said).is_ok() {
            talk(app, boulder, false, said);
            let (at, facing) = { let g = &app.world().resource::<Simulation>().game; (g.position, g.facing) };
            assert!(has(app, "FLAG_SYS_USE_STRENGTH"), "A on the boulder at {boulder:?} of {map} turns STRENGTH on (he stands at {at:?} facing {facing:?}): {said:?}");
            return;
        }
    }
    panic!("no boulder of {map} can be walked to");
}

/// The cells the field's boulders stand on, in order.
fn boulder_cells(app: &App) -> Vec<Cell> {
    let mut v: Vec<Cell> = app.world().resource::<Field>().actors.actors.iter().filter(|a| a.present && firered_native_prototype::mew_truck::is_pushable_script(&a.object.script)).map(|a| a.at).collect();
    v.sort_by_key(|c| (c.0, c.1));
    v
}

/// He walks from where he stands to `cell` on `map`: over the walkable cells to the warp that leads on, through each map by the warps, with the signs whose script
/// `opens` names read from beside them when nothing else leaves a way (a card key door, a switch, a quiz), and every script the way starts run to its end. With
/// `fight`, the way ends where a battle begins. `Err` names where the way stops.
/// The most times `go` leaves one part of a map for the same other before it gives that link up.
const GOES_ROUND: u32 = 6;

pub(super) fn go(app: &mut App, map: &str, cell: Cell, opens: &dyn Fn(&str) -> bool, fight: bool, said: &mut Vec<String>) -> Result<Way, String> {
    let mut maps = vec![here(app).0];
    VISITED.with(|v| *v.borrow_mut() = maps.clone());
    let mut read: HashSet<(String, Cell, u64)> = HashSet::new();
    // The ways between maps that were no way on foot (the shortest in warps is not always the one a player can walk): given up, the next is tried.
    let mut dead: HashSet<(String, String)> = HashSet::new();
    let mut dead_parts: HashSet<(Part, String)> = HashSet::new();
    let mut failed_warps: HashSet<(String, Cell)> = HashSet::new();
    let mut detours: HashSet<(String, Cell)> = HashSet::new();
    let mut detoured_from: HashSet<String> = HashSet::new();
    let mut avoid: Option<(String, Cell)> = None;
    let mut stepped_off: HashSet<(String, Cell)> = HashSet::new();
    let mut last_err = String::new();
    let mut pushed: HashSet<(String, Cell)> = HashSet::new();
    let mut shoved: HashSet<(String, Cell, Cell)> = HashSet::new();
    let mut pushes: Vec<String> = Vec::new();
    let mut throughs: HashSet<(String, Cell, Cell)> = HashSet::new();
    // How often one part of a map was left for one other: a way planned that way again and again goes round between two maps (route22 and viridian, Seafoam's
    // two floors), since a link is only given up when a walk fails and these walks do not.
    let mut crossed: HashMap<(Part, String), u32> = HashMap::new();
    let mut left = here(app).1;
    for _ in 0..600 {
        let (cur, pos) = here(app);
        if maps.last() != Some(&cur) {
            if let Some(prev) = maps.last().cloned() {
                let part = part_of(app.world().resource::<Simulation>().world.map(&prev), left);
                let times = crossed.entry(((prev.clone(), part), cur.clone())).or_insert(0);
                *times += 1;
                if *times > GOES_ROUND {
                    dead_parts.insert(((prev.clone(), part), cur.clone()));
                    dead.insert((prev, cur.clone()));
                }
            }
            if maps.last().is_some_and(|prev| detoured_from.contains(prev)) {
                avoid = Some((cur.clone(), pos)); // landed from a detour: the door beside this cell leads back where he came from
            }
            maps.push(cur.clone());
            // A map entered again (the Lost Cave's rooms send him back to Room 1 again and again, landing on the same arrow-warp cell): the step aside and the held keys that were
            // spent the first time are his again, or the second landing finds the warp's cell "does not take him on".
            pushed.retain(|(m, _)| m != &cur);
            stepped_off.retain(|(m, _)| m != &cur);
        }
        left = pos;
        if detoured_from.contains(&cur) && maps.len() > 1 && maps[maps.len() - 2] != cur {
            // Back in a map left by a detour, at another landing: what was given up from here is tried again.
            dead.retain(|(m, _)| m != &cur);
            failed_warps.retain(|(m, _)| m != &cur);
            shoved.retain(|(m, _, _)| m != &cur);
            detoured_from.remove(&cur);
        }
        if (cur == map && (cell == ANY || pos == cell)) || (fight && battle_on(app)) || SCENE_ENDS.with(std::cell::Cell::get).is_some_and(|(v, n)| var_of(app, v) == n) {
            return Ok(Way { maps: VISITED.with(|v| v.borrow().clone()) });
        }
        let world = app.world().resource::<Simulation>().world.clone();
        let mut next_map: Option<String> = None;
        // On the goal's map but in a part of it that does not hold the goal's cell (Icefall Cave 1F): out by the parts and in again to that part.
        let other_part = (cur == map && cell != ANY && part_of(world.map(&cur), pos) != part_of(world.map(&cur), cell))
            .then(|| {
                let goal = (cur.clone(), part_of(world.map(&cur), cell));
                part_path_to((cur.clone(), part_of(world.map(&cur), pos)), &|p| *p == goal, &|p| part_exits(&world, p), &dead_parts)
            })
            .flatten()
            .filter(|p| p.len() > 1);
        let (target, goal) = if cur == map && other_part.is_none() {
            (cell, Goal::At(cell))
        } else {
            // By the parts of the maps first; where water or a ledge parts a map that is walked all the same, by the maps alone.
            let by_part = other_part.or_else(|| part_path((cur.clone(), part_of(world.map(&cur), pos)), map, &|p| part_exits(&world, p), &dead_parts));
                    let path = match by_part.or_else(|| map_path(&world, &cur, map, &dead)) {
                Some(p) => p,
                None => {
                    // No way on from here by the maps: out through a door that has one back, and in again by another, then the way is planned anew.
                    let warps_of = |m: &str| world.map(m).warps.iter().filter(|w| takes_him(world.map(m), w.at)).map(|w| (w.at, w.map.clone())).collect::<Vec<_>>();
                    let Some((at, x)) = detour_warp(&warps_of, &cur, &dead, &detours) else {
                        return Err(format!("no warp leads from {cur} to {map} (given up on {dead:?}; the last: {last_err}; maps walked {maps:?}; detours taken {detours:?}; failed warps {failed_warps:?})"));
                    };
                    detours.insert((cur.clone(), at));
                    detoured_from.insert(cur.clone());
                    vec![cur.clone(), x]
                }
            };
            let next = &path[1];
            next_map = Some(next.clone());
            let here_map = world.map(&cur);
            // A map may have several warps to the next one (the Route 16 gate's four): the first none of which has failed is walked to.
            let door = back_warp(&here_map.warps.iter().filter(|w| takes_him(here_map, w.at)).map(|w| (w.at, w.map.clone())).collect::<Vec<_>>(), next, &|at| failed_warps.contains(&(cur.clone(), at)), avoid.as_ref().filter(|(m, _)| m == &cur).map(|(_, c)| *c));
            match (door, here_map.connections.iter().find(|c| &c.map == next)) {
                (Some(at), _) => (at, Goal::At(at)),
                (None, Some(c)) => (Cell(-1, -1), Goal::Edge(c.direction.clone())),
                _ => return Err(format!(
                    "{cur}: no warp or connection to {next} from part {} at {pos:?}; its warps to it (cell, takes him, part): {:?}; failed warps {failed_warps:?}; maps walked {maps:?}",
                    part_of(here_map, pos),
                    here_map.warps.iter().filter(|w| &w.map == next).map(|w| (w.at, takes_him(here_map, w.at), part_of(here_map, w.at))).collect::<Vec<_>>()
                )),
            }
        };
        match walk_goal(app, &goal) {
            Ok(true) => {
                if fight {
                    settle(app, said);
                    if battle_on(app) {
                        continue;
                    }
                }
                settle_all(app, said)
            }
            Ok(false) if here(app).0 == cur && next_map.is_some() && matches!(goal, Goal::At(_)) && stepped_off.insert((cur.clone(), pos)) => {
                // He stands on the warp's own cell (where a door put him down): one step aside, and the next walk steps onto it.
                if let Some(n) = beside_cells(app, pos).first().copied() {
                    let _ = walk_to(app, n);
                }
            }
            Ok(false) if here(app).0 == cur && next_map.is_some() && matches!(goal, Goal::At(_)) && pushed.insert((cur.clone(), pos)) => {
                // A door's cell (the way out of a house) takes him on when he walks off it, as a player holds a key toward the wall or the mat: each way, a few frames.
                // The warp's own way first: another key walks him off a directional stairs or an arrow warp, and its own is then pressed beside it (Pokemon Tower's
                // and the Lost Cave's stairs "do not take him on").
                let way = { let sim = app.world().resource::<Simulation>(); let m = sim.world.map(&cur); m.warps.iter().find(|w| w.at == sim.game.position).and_then(|w| m.warp_way(w)) };
                for d in push_order(way) {
                    pushes.push(format!("{d:?} from {:?}", here(app).1));
                    // The key is HELD a few ticks: the first only turns him toward it (FireRed turns in place before it steps), and an exit mat's arrow warp (MB_WEST_ARROW_WARP, or
                    // the other half of a wide mat) is taken by TryArrowWarp only while he stands on it facing that way with the key held.
                    {
                        let g = &app.world().resource::<Simulation>().game;
                        let m = app.world().resource::<Simulation>().world.map(&cur);
                        eprintln!("PUSHWARP {d:?} from {:?}: the game's stair warp there {:?} screen held {} elevation {}", g.position, m.stair_warp(g.position, d).map(|w| (w.at, w.map.clone())), g.screen_held, g.elevation);
                    }
                    hold_key(app, d, PUSH_TICKS);
                    for _ in 0..40 {
                        key(app, None);
                    }
                    {
                        let g = &app.world().resource::<Simulation>().game;
                        eprintln!("PUSHPROBE {d:?} at {:?} {:?} facing {:?} locked {} dialogue {} busy {} warps {} pushing {} pending {:?} active {}", g.map, g.position, g.facing, g.script_locked, g.dialogue.is_some(), g.busy(), g.warps, g.pushing, g.pending_script, app.world().resource::<Field>().active());
                    }
                    if here(app).0 != cur {
                        break;
                    }
                }
                settle_all(app, said);
            }
            Ok(false) if here(app).0 == cur && next_map.is_some() && matches!(goal, Goal::At(_)) => {
                let around = {
                    let sim = app.world().resource::<Simulation>();
                    let mm = sim.world.map(&cur);
                    let me = sim.game.position;
                    let actors: Vec<_> = app.world().resource::<Field>().actors.actors.iter().filter(|a| a.present && (a.at.0 - me.0).abs() < 3 && (a.at.1 - me.1).abs() < 3).map(|a| (a.at, a.object.script.clone())).collect();
                    let cells: Vec<_> = [Cell(0, 1), Cell(-1, 0), Cell(1, 0), Cell(0, -1)].iter().map(|d| { let n = Cell(me.0 + d.0, me.1 + d.1); (n, mm.terrain_walkable(n)) }).collect();
                    let f = app.world().resource::<Field>();
                    format!("cells {cells:?}; actors {actors:?}; active {} sighting {} waiting {} label {}; warps {:?}; locked {} entering {} motion {:?} facing {:?} elevation {:?}; rival scene vars tower2f {} ssanne2f {}", f.active(), f.sighting(), f.waiting_on(), f.script_label, mm.warps.iter().map(|w| (w.at, w.map.clone())).collect::<Vec<_>>(), sim.game.script_locked, f.entering(), sim.game.motion, sim.game.facing, sim.game.elevation, var_of(app, "VAR_MAP_SCENE_POKEMON_TOWER_2F"), var_of(app, "VAR_MAP_SCENE_S_S_ANNE_2F_CORRIDOR"))
                };
                return Err(format!("{around}; {cur}: he stands at {:?} and the warp's cell {target:?} does not take him on (said {said:?}; pushed {pushes:?}; map now {:?}; pending {:?}; flags tea {} fuji {})", here(app).1, here(app).0, app.world().resource::<Simulation>().game.pending_script, has(app, "FLAG_GOT_TEA"), has(app, "FLAG_RESCUED_MR_FUJI")));
            }
            // A walk that ends short of the goal (a scene moved him or held him on the way: the S.S. Anne's rival) is planned again from where he stands; one that
            // leaves him where he started, with nothing said to settle, is no way (it used to count as arrived).
            Ok(false) => {
                settle_all(app, said);
                if here(app) == (cur.clone(), pos) {
                    return Err(format!("{cur}: the walk to {goal:?} ends at {pos:?} and goes no further (said {said:?})"));
                }
            }
            Err(e) if e.contains("no way over walkable cells") => {
                // Boulders in the way: the pushes that open it (once for each cell he stands on), then the way is planned again.
                if let Goal::At(t) = &goal {
                    if shoved.insert((cur.clone(), pos, *t)) {
                        match push_the_way(app, *t) {
                            Ok(true) => {
                                settle_all(app, said);
                                continue;
                            }
                            Ok(false) => {}
                            Err(why) => last_err = format!("{why}; {e}"),
                        }
                    }
                }
                let state = cells_hash(&app.world().resource::<Simulation>().world.map(&cur).cells) ^ if has(app, "FLAG_POKEMON_MANSION_SWITCH_STATE") { 0x9e37_79b9 } else { 0 };
                let m = world.map(&cur);
                let live: Vec<Cell> = app.world().resource::<Field>().actors.actors.iter().filter(|a| a.present && (opens(&a.object.script) || matches!(a.object.script.as_str(), "EventScript_CutTree" | "EventScript_RockSmash"))).map(|a| a.at).collect();
                let signs: Vec<Cell> = m.signs.iter().filter(|s| opens(&s.script)).map(|s| s.at).chain(live).collect();
                let mut did = false;
                let mut diag = format!("signs {signs:?}");
                'signs: for at in signs {
                    if read.contains(&(cur.clone(), at, state)) {
                        continue;
                    }
                    for n in beside_cells(app, at) {
                        let r = walk_to(app, n);
                        diag += &format!(" [{at:?} from {n:?}: {:?}]", r.as_ref().map_err(|e| e.clone()));
                        if r == Ok(true) {
                            // a script or a battle took over on the way: it runs to its end, and the way is planned again
                            settle_all(app, said);
                            did = true;
                            break 'signs;
                        }
                        if r.is_ok() && here(app) == (cur.clone(), n) {
                            read.insert((cur.clone(), at, state));
                            read_facing(app, at, fight, said);
                            did = true;
                            break 'signs;
                        }
                    }
                }
                if !did && cur != map {
                    if let Goal::At(t) = &goal {
                        if throughs.insert((cur.clone(), pos, *t)) {
                            if let Ok(path) = plan_over(app, &goal, true) {
                                if follow(app, path)? || here(app).0 != cur {
                                    settle_all(app, said);
                                }
                                continue;
                            }
                        }
                    }
                    if let Some(n) = next_map {
                        last_err = format!("{e}; signs {diag}; read {} switch flag {}", read.len(), has(app, "FLAG_POKEMON_MANSION_SWITCH_STATE"));
                        // Icefall Cave's 1F: the way down may be through the thin ice (on, off, on again breaks it and he falls to the B1F): taken as a door.
                        if cur == "icefall_cave_1f" && n == "icefall_cave_b1f" && try_ice_drop(app, said) {
                            continue;
                        }
                        // This warp is no way on foot: another warp to the same map is tried before the map is given up.
                        let more = if let Goal::At(t) = &goal {
                            {
                                let g = &app.world().resource::<Simulation>().game;
                                let m = world.map(&cur);
                                eprintln!("WARPDROP {cur} {pos:?} -> {n} warp {t:?} behaviour {:#x} surf {} on water {}: {e}", m.behavior(*t), g.surf.is_some(), m.water(g.position));
                            }
                            failed_warps.insert((cur.clone(), *t));
                            world.map(&cur).warps.iter().any(|w| w.map == n && !failed_warps.contains(&(cur.clone(), w.at)))
                        } else {
                            false
                        };
                        if !more {
                            let here_map = world.map(&cur);
                            let part = part_of(here_map, pos);
                            dead_parts.insert(((cur.clone(), part), n.clone()));
                            // The whole floor gives the link up only when no way over the other parts is left.
                            if part_path((cur.clone(), part), map, &|p| part_exits(&world, p), &dead_parts).is_some() {
                                continue;
                            }
                            dead.insert((cur.clone(), n));
                        }
                        continue;
                    }
                }
                if !did && cur == map {
                    // Nothing opens the way: he goes as near as the cells let him, and what the way meets there (a trigger, a person) runs.
                    let near = NEAREST.with(|n| *n.borrow());
                    if let Some(n) = near.filter(|n| *n != pos && stepped_off.insert((cur.clone(), *n))) {
                        if walk_to(app, n) == Ok(true) {
                            settle_all(app, said);
                        }
                        continue;
                    }
                }
                if !did && cur == map && cell != ANY && throughs.insert((cur.clone(), pos, cell)) {
                    if let Ok(path) = plan_over(app, &Goal::At(cell), true) {
                        if follow(app, path)? || here(app).0 != cur {
                            settle_all(app, said);
                        }
                        continue;
                    }
                }
                // Two parts of Icefall Cave's 1F are joined by its thin ice and the floor below (the HM07's pocket): the drop is a way there too.
                if !did && cur == map && cur == "icefall_cave_1f" && detours.insert((cur.clone(), Cell(-1, -1))) && try_ice_drop(app, said) {
                    continue;
                }
                // Two parts of one map that only another map joins (Route 12 through its gate, the Mansion's floors, Silph's teleports): out through a door of
                // this part that has a way back, and the way is planned again from where he comes back.
                if !did && cur == map {
                    let here_map = world.map(&cur);
                    let doors: Vec<(Cell, String)> = here_map.warps.iter().filter(|w| takes_him(here_map, w.at)).map(|w| (w.at, w.map.clone())).collect();
                    let back = |x: &str| world.map(x).warps.iter().any(|w| w.map == cur);
                    let mut left = false;
                    for (at, _) in doors.iter().filter(|(_, x)| *x == cur || back(x)) {
                        // Gone through: a door ends the walk on another map (Ok(false)), a warp pad sets him down elsewhere on this one.
                        if detours.insert((cur.clone(), *at)) && walk_goal(app, &Goal::At(*at)).is_ok_and(|taken| taken || here(app).0 != cur || (here(app).1 != *at && here(app).1 != pos)) {
                            detoured_from.insert(cur.clone());
                            settle_all(app, said);
                            left = true;
                            break;
                        }
                    }
                    if left {
                        continue;
                    }
                }
                if !did {
                    return Err(format!("{cur}: no way from {pos:?} to {target:?}, and no door left to read ({e}); said {said:?}; {diag}; around the target {:?}", {
                        let sim = app.world().resource::<Simulation>();
                        let mm = sim.world.map(&cur);
                        let actors: Vec<_> = app.world().resource::<Field>().actors.actors.iter().filter(|a| a.present && (a.at.0 - target.0).abs() < 4 && (a.at.1 - target.1).abs() < 4).map(|a| (a.at, a.object.script.clone())).collect();
                        let cells: Vec<_> = (-2..=2).flat_map(|dy| (-2..=2).map(move |dx| (dx, dy))).map(|(dx, dy)| (Cell(target.0 + dx, target.1 + dy), mm.terrain_walkable(Cell(target.0 + dx, target.1 + dy)))).collect();
                        (actors, cells)
                    }));
                }
            }
            Err(e) => return Err(e),
        }
    }
    let field = app.world().resource::<Field>();
    let game = &app.world().resource::<Simulation>().game;
    Err(format!("the way to {map} {cell:?} never ends; he is at {:?}; active {} sighting {} battle {} pending {:?} waiting {} label {} said {said:?}; maps walked {maps:?}; failed warps {failed_warps:?}; given up on {dead:?}", here(app), field.active(), field.sighting(), battle_on(app), game.pending_script, field.waiting_on(), field.script_label))
}

/// To a cell beside `target` on `map`, the first of them he reaches.
pub(super) fn go_beside(app: &mut App, map: &str, target: Cell, opens: &dyn Fn(&str) -> bool, fight: bool, said: &mut Vec<String>) -> Result<Way, String> {
    let world = app.world().resource::<Simulation>().world.clone();
    let m = world.map(map);
    let mut errors: Vec<String> = Vec::new();
    for d in [Cell(0, 1), Cell(-1, 0), Cell(1, 0), Cell(0, -1)] {
        let n = Cell(target.0 + d.0, target.1 + d.1);
        if m.in_bounds(n) && m.terrain_walkable(n) {
            match go(app, map, n, opens, fight, said) {
                Ok(w) => return Ok(w),
                Err(e) => errors.push(format!("[beside {target:?} from {n:?}: {e}]")),
            }
        }
    }
    if errors.is_empty() {
        return Err(format!("{map}: no cell beside {target:?} he can stand on"));
    }
    // every neighbour's own error, not only the last one tried
    Err(errors.join(" "))
}

/// He reads the person or thing at `target` from where he stands (the cell beside it).
pub(super) fn talk(app: &mut App, target: Cell, fight: bool, said: &mut Vec<String>) {
    read_facing(app, target, fight, said);
}

pub(super) fn win(app: &mut App, said: &mut Vec<String>) {
    assert!(battle_on(app), "no battle to win");
    end_battle(app, 0);
    settle_all(app, said);
}

/// Any cell of the map: the way ends where he arrives on it.
pub(super) const ANY: Cell = Cell(-1, -1);

pub(super) fn any_door(label: &str) -> bool {
    label.contains("_Door")
}

pub(super) fn give(app: &mut App, item: &str) {
    let mut session = app.world_mut().resource_mut::<Session>();
    let Session { data, state, .. } = &mut *session;
    let id = data.ids[item];
    let firered_native_prototype::core::State { bag, events, .. } = &mut *state;
    assert!(bag.add(data, events, id, 1), "{item} goes in the bag");
}

pub(super) fn holds(app: &App, item: &str) -> bool {
    let session = app.world().resource::<Session>();
    session.state.bag.has(&session.data, session.data.ids[item], 1)
}

fn spawn_of(map: &str) -> Cell {
    firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap().map(map).spawn
}

/// Saffron's four gates, with the TEA in the bag: from inside each, over the guard's trigger cells to the city, and from the city to Silph Co.'s door (the 1F).
#[test]
fn saffrons_gates_open_with_the_tea_and_a_way_leads_on_to_silph_cos_door() {
    for gate in ["route5_gate_south", "route6_gate_north", "route7_gate_east", "route8_gate_west"] {
        let (mut app, dir) = story(gate, spawn_of(gate), &["FLAG_GOT_TEA", "FLAG_RESCUED_MR_FUJI"]);
        let mut said = vec![];
        let way = go(&mut app, "silph_co_1f", Cell(7, 20), &any_door, false, &mut said).unwrap_or_else(|e| panic!("{gate}: {e}"));
        eprintln!("{gate}: {:?}", way.maps);
        assert!(way.maps.contains(&"saffron".to_string()), "{gate}: through the city: {:?}", way.maps);
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// Silph Co. from the 1F door: the CARD KEY fetched on 5F, then up through the floors and their doors to the 11F, where the trigger cell beside the president's room starts
/// GIOVANNI's battle; won, the president gives the MASTER BALL.
#[test]
fn silph_co_leads_from_its_door_to_giovanni_and_the_president() {
    let (mut app, dir) = story("silph_co_1f", spawn_of("silph_co_1f"), &[]);
    let mut said = vec![];
    assert!(!holds(&app, "ITEM_CARD_KEY"), "the bag starts without it");
    // The CARD KEY's end of 5F is shut off on foot (two grunts stand in its one-wide ways): the pad on 9F (22, 18) lands him at (10, 20), west of it.
    go_beside(&mut app, "silph_co_9f", Cell(22, 18), &any_door, false, &mut said).unwrap_or_else(|e| panic!("to 9F's pad: {e}"));
    walk_to(&mut app, Cell(22, 18)).unwrap_or_else(|e| panic!("onto 9F's pad: {e}"));
    settle_all(&mut app, &mut said);
    assert_eq!(here(&app).0, "silph_co_5f", "the pad takes him to 5F: {said:?}");
    go_beside(&mut app, "silph_co_5f", Cell(22, 21), &any_door, false, &mut said).unwrap_or_else(|e| panic!("to the CARD KEY: {e}"));
    talk(&mut app, Cell(22, 21), false, &mut said);
    assert!(holds(&app, "ITEM_CARD_KEY"), "the CARD KEY is picked up on 5F: {said:?}");
    // The president's side of 11F is come to by the pad on 7F (5, 8), in a part of 7F no stairs lead to: the pad on 3F (13, 14) sets him down in it, at (5, 4).
    winning();
    go_beside(&mut app, "silph_co_3f", Cell(13, 14), &any_door, false, &mut said).unwrap_or_else(|e| panic!("to 3F's pad: {e}"));
    walk_through(&mut app, Cell(13, 14), &mut said).unwrap_or_else(|e| panic!("onto 3F's pad: {e}"));
    settle_all(&mut app, &mut said);
    assert_eq!(here(&app).0, "silph_co_7f", "3F's pad takes him to 7F: {said:?}");
    walk_through(&mut app, Cell(5, 8), &mut said).unwrap_or_else(|e| panic!("onto 7F's pad: {e}"));
    settle_all(&mut app, &mut said);
    assert_eq!(here(&app).0, "silph_co_11f", "the pad takes him to 11F: {said:?}");
    // The trigger cell beside the president's room starts GIOVANNI's battle; the way is won (every battle of it is) and goes on.
    let way = go(&mut app, "silph_co_11f", Cell(5, 15), &any_door, false, &mut said).unwrap_or_else(|e| panic!("{e}"));
    eprintln!("silph: {:?}", way.maps);
    assert!(said.iter().any(|l| l.contains("So we meet again")), "GIOVANNI speaks at the trigger: said {said:?}");
    assert!(has(&app, "FLAG_HIDE_SILPH_ROCKETS"), "the Rockets leave when he is beaten");
    go_beside(&mut app, "silph_co_11f", Cell(9, 9), &any_door, false, &mut said).unwrap_or_else(|e| panic!("to the president: {e}"));
    talk(&mut app, Cell(9, 9), false, &mut said);
    assert!(has(&app, "FLAG_GOT_MASTER_BALL_FROM_SILPH"), "the president's MASTER BALL: {said:?}");
    let _ = std::fs::remove_dir_all(dir);
}

/// Fuchsia's Gym, from its door, to a cell beside KOGA: talked to, the battle begins; the way is the layout's (the gym's walls are invisible).
#[test]
fn fuchsias_gym_leads_from_its_door_to_koga() {
    let (mut app, dir) = story("fuchsia_gym", spawn_of("fuchsia_gym"), &[]);
    // KOGA is not beaten yet.
    let koga = "FuchsiaCity_Gym_EventScript_Koga";
    let _ = Vm::start(&Field::new(0).data, koga).ok().and_then(|vm| vm.peek_trainer(&Field::new(0).data)).map(|t| app.world_mut().resource_mut::<Session>().state.events.flag_clear(0x500 + t));
    let mut said = vec![];
    go_beside(&mut app, "fuchsia_gym", Cell(7, 13), &any_door, true, &mut said).unwrap_or_else(|e| panic!("{e}"));
    if !battle_on(&app) {
        talk(&mut app, Cell(7, 13), true, &mut said);
    }
    assert!(battle_on(&app), "KOGA battles: {said:?}");
    let _ = std::fs::remove_dir_all(dir);
}

const BADGES: [&str; 8] = ["FLAG_BADGE01_GET", "FLAG_BADGE02_GET", "FLAG_BADGE03_GET", "FLAG_BADGE04_GET", "FLAG_BADGE05_GET", "FLAG_BADGE06_GET", "FLAG_BADGE07_GET", "FLAG_BADGE08_GET"];

/// The Safari Zone from Fuchsia: the gate's counter takes the fee and lets him in; through the areas to the west, GOLD TEETH from the ball and HM03 (SURF) from the Secret
/// House's attendant; out again, and the Warden of Fuchsia, given the teeth, gives HM04 (STRENGTH).
#[test]
fn the_safari_zone_gives_the_gold_teeth_and_surf_and_the_warden_gives_strength() {
    let (mut app, dir) = story("fuchsia", spawn_of("fuchsia"), &[]);
    losing();      // a wild battle of the zone is run from
    let mut said = vec![];
    let none = |_: &str| false;
    go(&mut app, "safari_zone_center", Cell(26, 30), &none, false, &mut said).unwrap_or_else(|e| panic!("the gate: {e}"));
    let paid = 3000 - app.world().resource::<Session>().state.money;
    assert_eq!(paid, 500, "the counter takes the fee: said {said:?}");
    go_beside(&mut app, "safari_zone_west", Cell(28, 14), &none, false, &mut said).unwrap_or_else(|e| panic!("to the teeth: {e}"));
    talk(&mut app, Cell(28, 14), false, &mut said);
    assert!(holds(&app, "ITEM_GOLD_TEETH"), "the GOLD TEETH: {said:?}");
    go_beside(&mut app, "safari_secret_house", Cell(6, 5), &none, false, &mut said).unwrap_or_else(|e| panic!("to the Secret House: {e}"));
    talk(&mut app, Cell(6, 5), false, &mut said);
    assert!(holds(&app, "ITEM_HM03") && has(&app, "FLAG_GOT_HM03"), "HM03: {said:?}");
    go_beside(&mut app, "safari_wardens_house", Cell(3, 5), &none, false, &mut said).unwrap_or_else(|e| panic!("to the Warden: {e}"));
    talk(&mut app, Cell(3, 5), false, &mut said);
    assert!(holds(&app, "ITEM_HM04") && has(&app, "FLAG_GOT_HM04"), "HM04: at {:?}, said {:?}", here(&app), said.iter().rev().take(6).collect::<Vec<_>>());
    let _ = std::fs::remove_dir_all(dir);
}

/// The Mansion from Cinnabar's door: up and down its floors, the statues' switch pressed where a door shuts the way, to the SECRET KEY on B1F; out, and the Gym's door
/// (opened by the key), the quiz doors, to a cell beside BLAINE, who battles.
#[test]
fn the_mansion_gives_the_secret_key_and_cinnabars_gym_leads_to_blaine() {
    let (mut app, dir) = story("cinnabar_island", spawn_of("cinnabar_island"), &BADGES[..6]);
    let mut said = vec![];
    let opens = |l: &str| l.ends_with("_EventScript_Statue") || l.contains("_Quiz");
    // FireRed's Mansion (data/scripts/pokemon_mansion.inc, found by a search over the four floors with one shared switch flag): the 1F stairs (25,27) lie in a
    // part of 1F that the 1F statue does not open from the entrance. The way: 1F stairs (10,13) up, the 2F statue (2,16) read ON (it opens the 2F barrier at
    // (24-26,14-15)), the 2F stairs (27,17) to 3F (arriving at (23,18)), the 3F hole (20,18) down to 1F (20,22) inside that part, then the stairs (25,27).
    winning();
    let none = |_: &str| false;
    go(&mut app, "pokemon_mansion_1f", Cell(8, 31), &none, false, &mut said).unwrap_or_else(|e| panic!("into the Mansion: {e}"));
    let step = |app: &mut App, map: &str, to: Cell, said: &mut Vec<String>| {
        // A walk that is taken (a scientist who sees him, a scene) returns at once: the scene is played to its end and the walk goes on from where he stands, as a player's would.
        for _ in 0..8 {
            let r = walk_to(app, to);
            assert!(r.is_ok(), "the Mansion: {map} to {to:?}: {r:?}");
            settle_all(app, said);
            if here(app).0 == map || here(app).1 == to {
                break;
            }
        }
        // (A stairs warp takes him only going its own way: the 1F's (25, 27) goes down to the west.)
        if here(app).0 != map && here(app).1 == to {
            hold_key(app, Cell(-1, 0), 40);
            settle_all(app, said);
        }
        assert_eq!(here(app).0, map, "the Mansion: after {to:?} he is at {:?}, said {:?}", here(app), said.iter().rev().take(5).collect::<Vec<_>>());
    };
    step(&mut app, "pokemon_mansion_2f", Cell(10, 13), &mut said);
    // (A scientist who sees him on the way takes the walk over: it goes on from where he stands once the scene is played.)
    let mut r = Ok(false);
    for _ in 0..8 {
        r = walk_to(&mut app, Cell(2, 17));
        settle_all(&mut app, &mut said);
        if here(&app).1 == Cell(2, 17) {
            break;
        }
    }
    assert!(here(&app).1 == Cell(2, 17), "to the 2F statue: {r:?} {:?}", here(&app));
    talk(&mut app, Cell(2, 16), false, &mut said);
    assert!(has(&app, "FLAG_POKEMON_MANSION_SWITCH_STATE"), "the 2F statue turns the switch on: {said:?}");
    // (The 2F's (27, 17) is where the 3F's hole lets him down, no stairs up: the way up is found, to beside the 3F's hole.)
    go_beside(&mut app, "pokemon_mansion_3f", Cell(20, 18), &opens, false, &mut said).unwrap_or_else(|e| panic!("up the Mansion to the 3F's hole: {e}"));
    step(&mut app, "pokemon_mansion_1f", Cell(20, 18), &mut said);
    step(&mut app, "pokemon_mansion_b1f", Cell(25, 27), &mut said);
    go_beside(&mut app, "pokemon_mansion_b1f", Cell(5, 7), &opens, false, &mut said).unwrap_or_else(|e| panic!("to the key: {e}"));
    talk(&mut app, Cell(5, 7), false, &mut said);
    assert!(holds(&app, "ITEM_SECRET_KEY"), "the SECRET KEY: {said:?}");
    let blaine = "CinnabarIsland_Gym_EventScript_Blaine";
    let _ = Vm::start(&Field::new(0).data, blaine).ok().and_then(|vm| vm.peek_trainer(&Field::new(0).data)).map(|t| app.world_mut().resource_mut::<Session>().state.events.flag_clear(0x500 + t));
    go_beside(&mut app, "cinnabar_gym", Cell(5, 4), &opens, true, &mut said).unwrap_or_else(|e| panic!("to BLAINE: {e}"));
    if !battle_on(&app) {
        talk(&mut app, Cell(5, 4), true, &mut said);
    }
    assert!(battle_on(&app), "BLAINE battles: {said:?}");
    let _ = std::fs::remove_dir_all(dir);
}

/// The Viridian Gym with seven badges: the city's door opens (VAR_MAP_SCENE_VIRIDIAN_CITY_GYM_DOOR is set as the city is entered), the spinner floor leads on, and
/// GIOVANNI battles.
#[test]
fn the_viridian_gym_opens_with_seven_badges_and_leads_to_giovanni() {
    let (mut app, dir) = story("viridian", spawn_of("viridian"), &[BADGES[0], BADGES[1], BADGES[2], BADGES[3], BADGES[4], BADGES[5], BADGES[6], "VAR_MAP_SCENE_VIRIDIAN_CITY_OLD_MAN=2"]);
    let boss = "ViridianCity_Gym_EventScript_Giovanni";
    let _ = Vm::start(&Field::new(0).data, boss).ok().and_then(|vm| vm.peek_trainer(&Field::new(0).data)).map(|t| app.world_mut().resource_mut::<Session>().state.events.flag_clear(0x500 + t));
    let mut said = vec![];
    let none = |_: &str| false;
    go_beside(&mut app, "viridian_gym", Cell(2, 2), &none, true, &mut said).unwrap_or_else(|e| panic!("to GIOVANNI: {e}"));
    if !battle_on(&app) {
        talk(&mut app, Cell(2, 2), true, &mut said);
    }
    assert!(battle_on(&app), "GIOVANNI battles: {said:?}");
    let _ = std::fs::remove_dir_all(dir);
}

/// The League's first run: from the Pokemon Center's door guard, through the five rooms (each trainer beaten where he stands: the room's door opens by his script), and
/// the Champion's, to the Hall of Fame, where the scene ends the game (the credits' flag).
#[test]
fn the_league_leads_from_its_center_through_five_rooms_to_the_hall_of_fame() {
    let (mut app, dir) = story("indigo_center", spawn_of("indigo_center"), &BADGES);
    winning();
    let mut said = vec![];
    let opens = |l: &str| l.starts_with("PokemonLeague_") || l.contains("Champion");
    // Each room's way on is shut until its own is beaten (the script's setmetatile opens it), so there is no way to plan past it: room by room.
    for (room, leader) in [("league_lorelei", Some(Cell(6, 5))), ("league_bruno", Some(Cell(6, 5))), ("league_agatha", Some(Cell(6, 5))), ("league_lance", Some(Cell(6, 8))), ("league_champion", None)] {
        let into = go(&mut app, room, ANY, &opens, false, &mut said);
        // The champion's own scene runs on arrival and carries him to the Hall of Fame.
        if room == "league_champion" && here(&app).0 == "hall_of_fame" {
            break;
        }
        into.unwrap_or_else(|e| panic!("into {room}: {e}"));
        settle_all(&mut app, &mut said);
        if let Some(at) = leader {
            go_beside(&mut app, room, at, &opens, true, &mut said).unwrap_or_else(|e| panic!("to {room}'s own: {e}"));
            if !battle_on(&app) {
                talk(&mut app, at, true, &mut said);
            }
            win(&mut app, &mut said);
        }
    }
    go(&mut app, "hall_of_fame", ANY, &opens, false, &mut said).unwrap_or_else(|e| panic!("to the Hall of Fame: {e}"));
    // The Hall of Fame's scene runs to its end.
    settle_all(&mut app, &mut said);
    assert!(has(&app, "FLAG_SYS_GAME_CLEAR"), "the credits' flag is set at the end: {said:?}");
    let _ = std::fs::remove_dir_all(dir);
}

/// Route 23 from the gate on Route 22 with all eight badges: each guard's trigger recognises its badge, and the way goes on over Victory Road's floors to the Plateau.
#[test]
fn route_23_and_victory_road_lead_from_the_gate_to_the_plateau() {
    let (mut app, dir) = story("route22_gate_north", spawn_of("route22_gate_north"), &BADGES);
    let mut said = vec![];
    let opens = |l: &str| l.contains("BadgeGuard") || l.contains("Switch");
    // The guards' way ends at Victory Road's mouth: the road is walked in, and the upper end of Route 23 (the Plateau's side) is reached from the road's far exit, not on foot from the south.
    let mouth = go(&mut app, "victory_road_1f", ANY, &opens, false, &mut said).unwrap_or_else(|e| panic!("to the road's mouth: {e}"));
    // The road's east exit (to Route 23's upper end) is behind all four switches.
    victory_road_switches(&mut app, &mut said);
    let way = go(&mut app, "indigo_plateau", ANY, &opens, false, &mut said).unwrap_or_else(|e| panic!("through the road to the Plateau: {e}"));
    let seen: Vec<String> = mouth.maps.iter().chain(way.maps.iter()).cloned().collect();
    eprintln!("victory road: {seen:?}");
    for m in ["route23", "victory_road_2f", "indigo_plateau"] {
        assert!(seen.contains(&m.to_string()), "{m}: {seen:?}");
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// From Victory Road's mouth: the three floor switches, the boulder let fall from 3F and 2F's second switch, after which the road's east exit is open to him.
fn victory_road_switches(app: &mut App, said: &mut Vec<String>) {
    let opens = |l: &str| l.contains("BadgeGuard") || l.contains("Switch");
    let none = |_: &str| false;
    for (floor, switch, var) in [
        ("victory_road_1f", Cell(20, 16), "VAR_MAP_SCENE_VICTORY_ROAD_1F"),
        ("victory_road_2f", Cell(2, 19), "VAR_MAP_SCENE_VICTORY_ROAD_2F_BOULDER1"),
        ("victory_road_3f", Cell(7, 7), "VAR_MAP_SCENE_VICTORY_ROAD_3F"),
    ] {
        if here(app).0 != floor {
            go(app, floor, ANY, &opens, false, said).unwrap_or_else(|e| panic!("to {floor}: {e}"));
        }
        // 3F's switch is reached with the boulder of the west side: from the stairs at (5, 2).
        if floor == "victory_road_3f" {
            go(app, floor, Cell(5, 3), &opens, false, said).unwrap_or_else(|e| panic!("to 3F's west stairs: {e}"));
        }
        use_strength(app, said);
        assert!(push_onto(app, switch, &[]).unwrap_or_else(|e| panic!("{floor}: {e}")), "{floor}: a boulder reaches the switch at {switch:?}");
        settle_all(app, said);
        assert_eq!(var_of(app, var), 100, "{floor}: the switch is pressed: {said:?}");
    }
    let fell = drop_boulders(app, &[Cell(7, 7)], said).unwrap_or_else(|e| panic!("3F: the boulder for 2F: {e}"));
    assert!(fell >= 1, "a boulder is let fall from 3F");
    go(app, "victory_road_2f", ANY, &none, false, said).unwrap_or_else(|e| panic!("down to 2F: {e}"));
    use_strength(app, said);
    assert!(push_onto(app, Cell(14, 19), &[]).unwrap_or_else(|e| panic!("2F: {e}")), "the fallen boulder reaches 2F's second switch");
    settle_all(app, said);
    assert_eq!(var_of(app, "VAR_MAP_SCENE_VICTORY_ROAD_2F_BOULDER2"), 100, "2F's second switch: {said:?}");
}

/// Victory Road's four floor switches, each pressed by a boulder pushed onto it, none handed past (owner D-1161, D-1162): 1F, the first of 2F, 3F, then the boulder let fall from 3F
/// presses 2F's second; after it the road leads out to the Plateau.
#[test]
fn victory_roads_four_switches_are_each_pressed_by_a_boulder() {
    let _walked = Walked("victory_roads_four_switches_are_each_pressed_by_a_boulder");
    let (mut app, dir) = story("route22_gate_north", spawn_of("route22_gate_north"), &BADGES);
    let mut said = vec![];
    let opens = |l: &str| l.contains("BadgeGuard") || l.contains("Switch");
    let none = |_: &str| false;
    go(&mut app, "victory_road_1f", ANY, &opens, false, &mut said).unwrap_or_else(|e| panic!("to the road's mouth: {e}"));
    victory_road_switches(&mut app, &mut said);
    go(&mut app, "indigo_plateau", ANY, &opens, false, &mut said).unwrap_or_else(|e| panic!("out to the Plateau: {e}"));
    let _ = std::fs::remove_dir_all(dir);
}

/// One Island's Pokemon Center (the end of the RUBY and the SAPPHIRE errands): the RUBY from Mt. Ember given to CELIO, with the TRI-PASS, is exchanged for the RAINBOW PASS;
/// later the SAPPHIRE of the Dotted Hole is handed over and goes from the bag. Each by the walk from the door to a cell beside him.
#[test]
fn celio_takes_the_ruby_and_the_sapphire_on_one_island() {
    let (mut app, dir) = story("one_island_center", spawn_of("one_island_center"), &["FLAG_GOT_RUBY", "VAR_MAP_SCENE_ONE_ISLAND_POKEMON_CENTER_1F=4"]);
    give(&mut app, "ITEM_RUBY");
    give(&mut app, "ITEM_TRI_PASS");
    let mut said = vec![];
    let none = |_: &str| false;
    go_beside(&mut app, "one_island_center", Cell(15, 6), &none, false, &mut said).unwrap_or_else(|e| panic!("to CELIO: {e}"));
    talk(&mut app, Cell(15, 6), false, &mut said);
    assert!(!holds(&app, "ITEM_RUBY") && holds(&app, "ITEM_RAINBOW_PASS"), "the RUBY for the RAINBOW PASS: {said:?}");
    set(&mut app, "FLAG_RECOVERED_SAPPHIRE");
    give(&mut app, "ITEM_SAPPHIRE");
    go_beside(&mut app, "one_island_center", Cell(15, 6), &none, false, &mut said).unwrap_or_else(|e| panic!("back to CELIO: {e}"));
    talk(&mut app, Cell(15, 6), false, &mut said);
    assert!(!holds(&app, "ITEM_SAPPHIRE"), "the SAPPHIRE is handed over: {said:?}");
    let _ = std::fs::remove_dir_all(dir);
}


/// Two Island's Joyful Game Corner, first visit: the entry scene (the owner's daughter is missing, a biker leaves) sets the Three Island scene to 2 and shows the lone biker.
#[test]
fn two_islands_game_corner_starts_the_search_for_lostelle() {
    let (mut app, dir) = story("two_island_game_corner", spawn_of("two_island_game_corner"), &["FLAG_HIDE_THREE_ISLAND_LONE_BIKER"]);
    let mut said = vec![];
    settle_all(&mut app, &mut said);
    assert_eq!(var_of(&app, "VAR_MAP_SCENE_THREE_ISLAND"), 2, "the biker's word: {said:?}");
    assert_eq!(var_of(&app, "VAR_MAP_SCENE_TWO_ISLAND_JOYFUL_GAME_CORNER"), 1);
    assert!(!has(&app, "FLAG_HIDE_THREE_ISLAND_LONE_BIKER"), "the lone biker is on Three Island");
    let _ = std::fs::remove_dir_all(dir);
}

/// Three Island with the Bikers about (scene 2): walking north from the door over the intro trigger and the battle triggers, every biker beaten, the scene is 4.
#[test]
fn three_islands_bikers_are_met_on_the_way_north_and_beaten() {
    let (mut app, dir) = story("three_island", spawn_of("three_island"), &["VAR_MAP_SCENE_THREE_ISLAND=2"]);
    winning();
    let mut said = vec![];
    // The Bikers stand in the only way: read from beside them, as a player talks to a person who bars the road (the scene then runs).
    let opens = |l: &str| l.contains("EventScript_Biker") || l.contains("EventScript_AntiBiker");
    go(&mut app, "three_island", Cell(9, 22), &opens, false, &mut said).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(var_of(&app, "VAR_MAP_SCENE_THREE_ISLAND"), 4, "the bikers are beaten: {said:?}");
    let _ = std::fs::remove_dir_all(dir);
}

/// Lostelle: from Three Island over Bond Bridge into the Berry Forest to the child; the wild HYPNO beaten, she goes home: the Game Corner's scene gives the MOON STONE.
#[test]
fn the_berry_forest_leads_to_lostelle_and_the_game_corner_gives_the_moon_stone() {
    let (mut app, dir) = story("three_island", spawn_of("three_island"), &["FLAG_BADGE02_GET", "VAR_MAP_SCENE_THREE_ISLAND=4", "VAR_MAP_SCENE_TWO_ISLAND_JOYFUL_GAME_CORNER=1", "FLAG_HIDE_THREE_ISLAND_BIKERS", "FLAG_HIDE_THREE_ISLAND_LONE_BIKER"]);
    winning();
    let mut said = vec![];
    let opens = |l: &str| l.contains("CutTree");
    go_beside(&mut app, "berry_forest", Cell(4, 8), &opens, false, &mut said).unwrap_or_else(|e| panic!("to Lostelle: {e}"));
    talk(&mut app, Cell(4, 8), false, &mut said);
    assert!(has(&app, "FLAG_RESCUED_LOSTELLE"), "rescued: {said:?}");
    settle_all(&mut app, &mut said);
    assert_eq!(here(&app).0, "two_island_game_corner");
    go_beside(&mut app, "two_island_game_corner", Cell(5, 5), &opens, false, &mut said).unwrap_or_else(|e| panic!("to the owner: {e}"));
    talk(&mut app, Cell(5, 5), false, &mut said);
    assert!(has(&app, "FLAG_GOT_MOON_STONE_FROM_JOYFUL_GAME_CORNER"), "the MOON STONE: {said:?}");
    let _ = std::fs::remove_dir_all(dir);
}

/// A gym leader's battle from the gym's door: the leader is not beaten yet, the way is the gym's own (its switches and its trees read on the way as `opens` says), and
/// a cell beside him, talked to, begins the battle.
fn gym_leads_to_its_leader(map: &str, leader_script: &str, beside: Cell, badges: usize, opens: &dyn Fn(&str) -> bool) {
    let (mut app, dir) = story(map, spawn_of(map), &BADGES[..badges]);
    let _ = Vm::start(&Field::new(0).data, leader_script).ok().and_then(|vm| vm.peek_trainer(&Field::new(0).data)).map(|t| app.world_mut().resource_mut::<Session>().state.events.flag_clear(0x500 + t));
    let mut said = vec![];
    // `beside` is the cell he stands on; the leader stands on the cell his own script names.
    let leader = npc_at(&app, map, leader_script.rsplit("_EventScript_").next().unwrap());
    go(&mut app, map, beside, opens, true, &mut said).unwrap_or_else(|e| panic!("{map}: to the leader: {e}"));
    if !battle_on(&app) {
        talk(&mut app, leader, true, &mut said);
    }
    assert!(battle_on(&app), "{map}: the leader battles: {said:?}");
    let _ = std::fs::remove_dir_all(dir);
}

/// Vermilion's Gym with two badges: from the door, the trash cans are read (the switch under one of them, then the next, FireRed's VAR_0x8004 and the two gates), the
/// electric gates open, and LT. SURGE at (5,2) battles.
#[test]
fn vermilions_gym_opens_by_its_trash_cans_and_leads_to_lt_surge() {
    // FireRed's lock (field_specials.c SetVermilionTrashCans, the gym's scripts): the first can is any of the 15 (5 to a row, 3 rows, numbered across); the second is one next to it
    // (right, below, left or above, where there is one); any other can read once the first is found puts the locks back and draws again. So a player reads the cans until the
    // first lock opens, then only that can's neighbours, and starts over when the locks are reset.
    let (mut app, dir) = story("vermilion_gym", spawn_of("vermilion_gym"), &BADGES[..2]);
    let leader_script = "VermilionCity_Gym_EventScript_LtSurge";
    let _ = Vm::start(&Field::new(0).data, leader_script).ok().and_then(|vm| vm.peek_trainer(&Field::new(0).data)).map(|t| app.world_mut().resource_mut::<Session>().state.events.flag_clear(0x500 + t));
    winning();
    let mut said = vec![];
    let none = |_: &str| false;
    let can = |id: i32| Cell(1 + 2 * ((id - 1) % 5), 10 + 2 * ((id - 1) / 5));
    let mut read = |app: &mut App, id: i32, said: &mut Vec<String>| -> Vec<String> {
        let before = said.len();
        go_beside(app, "vermilion_gym", can(id), &none, false, said).unwrap_or_else(|e| panic!("to can {id}: {e}"));
        talk(app, can(id), false, said);
        settle_all(app, said);
        said[before..].to_vec()
    };
    let mut rounds = 0;
    while !has(&app, "FLAG_FOUND_BOTH_VERMILION_GYM_SWITCHES") {
        rounds += 1;
        assert!(rounds <= 40, "the locks open within a few rounds: {said:?}");
        let mut first = None;
        for id in 1..=15 {
            if read(&mut app, id, &mut said).iter().any(|l| l.contains("first electric lock")) {
                first = Some(id);
                break;
            }
        }
        let first = first.unwrap_or_else(|| panic!("one can holds the first switch: {said:?}"));
        let (row, col) = ((first - 1) / 5, (first - 1) % 5);
        let mut next = vec![];
        if col < 4 { next.push(first + 1); }
        if row < 2 { next.push(first + 5); }
        if col > 0 { next.push(first - 1); }
        if row > 0 { next.push(first - 5); }
        for id in next {
            read(&mut app, id, &mut said);
            if has(&app, "FLAG_FOUND_BOTH_VERMILION_GYM_SWITCHES") || said.last().is_some_and(|l| l.contains("reset")) {
                break;
            }
        }
    }
    let leader = npc_at(&app, "vermilion_gym", "LtSurge");
    go(&mut app, "vermilion_gym", Cell(5, 3), &none, true, &mut said).unwrap_or_else(|e| panic!("vermilion_gym: to the leader: {e}"));
    if !battle_on(&app) {
        talk(&mut app, leader, true, &mut said);
    }
    assert!(battle_on(&app), "vermilion_gym: the leader battles: {said:?}");
    let _ = std::fs::remove_dir_all(dir);
}

/// Celadon's Gym with three badges: from the door, the CUT trees inside the gym are cut where they stand in the way, and ERIKA at (6,4) battles.
#[test]
fn celadons_gym_leads_by_its_cut_trees_to_erika() {
    gym_leads_to_its_leader("celadon_gym", "CeladonCity_Gym_EventScript_Erika", Cell(6, 5), 3, &|l: &str| l.contains("CutTree"));
}

/// Saffron's Gym with six badges: from the door, the warp pads from room to room (each lands in the next room, by FireRed's own warp events) lead to the room of
/// SABRINA at (14,11), and she battles.
#[test]
fn saffrons_gym_leads_by_its_warp_pads_to_sabrina() {
    gym_leads_to_its_leader("saffron_gym", "SaffronCity_Gym_EventScript_Sabrina", Cell(14, 12), 6, &|_: &str| false);
}

/// A trainer's battle is not yet won: the flag the game sets at his defeat is cleared (the walks beat every trainer on the way; the ones a scene waits on are put back).
fn unbeat(app: &mut App, script: &str) {
    let _ = Vm::start(&Field::new(0).data, script).ok().and_then(|vm| vm.peek_trainer(&Field::new(0).data)).map(|t| app.world_mut().resource_mut::<Session>().state.events.flag_clear(0x500 + t));
}

/// The Pokemon Tower with the SILPH SCOPE: up the floors (the rival on 2F, the ghost on 6F: a wild MAROWAK, won) to the 7F, where MR. FUJI, freed of the Rockets,
/// thanks him and goes home: FLAG_RESCUED_MR_FUJI, and the way ends in the Lavender volunteer house.
#[test]
fn the_pokemon_tower_leads_past_the_ghost_to_mr_fuji() {
    let (mut app, dir) = story("pokemon_tower_1f", spawn_of("pokemon_tower_1f"), &[]);
    give(&mut app, "ITEM_SILPH_SCOPE");
    winning();
    let mut said = vec![];
    // BLUE stops him beside 2F's stairs: the walk ends off their cell first, so the stairs take him when he steps onto them again.
    go(&mut app, "pokemon_tower_2f", Cell(4, 11), &any_door, false, &mut said).unwrap_or_else(|e| panic!("to 2F: {e}"));
    settle_all(&mut app, &mut said);
    go_beside(&mut app, "pokemon_tower_7f", Cell(11, 5), &any_door, false, &mut said).unwrap_or_else(|e| panic!("to MR. FUJI: {e}"));
    talk(&mut app, Cell(11, 5), false, &mut said);
    assert!(has(&app, "FLAG_RESCUED_MR_FUJI"), "MR. FUJI is rescued: {said:?}");
    settle_all(&mut app, &mut said);
    assert_eq!(here(&app).0, "lavender_volunteer_house", "he takes him home: {said:?}");
    let _ = std::fs::remove_dir_all(dir);
}

/// The Celadon Game Corner: the poster in the wall hides a switch (read, YES), the stairs behind it lead down the Rocket Hideout's floors to the 4F, where the Grunt by
/// the stairs, beaten, lets the LIFT KEY be seen (the key is picked up), and GIOVANNI at (19,4) battles.
#[test]
fn the_rocket_hideout_leads_from_the_game_corner_to_the_lift_key_and_giovanni() {
    let (mut app, dir) = story("celadon_game_corner", spawn_of("celadon_game_corner"), &[]);
    winning();
    let mut said = vec![];
    let opens = |l: &str| l.ends_with("_EventScript_Poster");
    // The poster at (11,1) is read as a player reads it (CeladonCity_GameCorner_EventScript_Poster: the switch behind it opens the stairs at (15,2), FLAG_OPENED_ROCKET_HIDEOUT):
    // the stairs' warp is a wall until then, so the way finds no road to it and left for Celadon, where there is none.
    // The Rocket in front of the poster stands on the one cell it is read from: beaten, he runs off.
    unbeat(&mut app, "CeladonCity_GameCorner_EventScript_RocketGrunt");
    go_beside(&mut app, "celadon_game_corner", Cell(11, 2), &|_: &str| false, false, &mut said).unwrap_or_else(|e| panic!("to the Rocket by the poster: {e}"));
    talk(&mut app, Cell(11, 2), false, &mut said);
    settle_all(&mut app, &mut said);
    go_beside(&mut app, "celadon_game_corner", Cell(11, 1), &|_: &str| false, false, &mut said).unwrap_or_else(|e| panic!("to the poster: {e}"));
    talk(&mut app, Cell(11, 1), false, &mut said);
    settle_all(&mut app, &mut said);
    assert!(has(&app, "FLAG_OPENED_ROCKET_HIDEOUT"), "the poster's switch opens the stairs: {said:?}");
    go_beside(&mut app, "rocket_hideout_b4f", Cell(4, 3), &opens, false, &mut said).unwrap_or_else(|e| panic!("to the Grunt by the key: {e}"));
    unbeat(&mut app, "RocketHideout_B4F_EventScript_Grunt1");
    talk(&mut app, Cell(4, 2), false, &mut said);
    assert!(!has(&app, "FLAG_HIDE_LIFT_KEY"), "the Grunt beaten, the key is there: {said:?}");
    go_beside(&mut app, "rocket_hideout_b4f", Cell(3, 3), &opens, false, &mut said).unwrap_or_else(|e| panic!("to the LIFT KEY: {e}"));
    talk(&mut app, Cell(3, 2), false, &mut said);
    assert!(holds(&app, "ITEM_LIFT_KEY"), "the LIFT KEY: {said:?}");
    unbeat(&mut app, "RocketHideout_B4F_EventScript_Giovanni");
    // GIOVANNI's part of B4F is reached only by the lift: up to B2F, in by its door at (28, 16), the LIFT KEY's floor B4F picked.
    go(&mut app, "rocket_hideout_b2f", ANY, &opens, false, &mut said).unwrap_or_else(|e| panic!("back up to B2F: {e}"));
    take_lift(&mut app, Cell(28, 16), "B4F", "rocket_hideout_b4f", &mut said);
    go_beside(&mut app, "rocket_hideout_b4f", Cell(19, 5), &opens, true, &mut said).unwrap_or_else(|e| panic!("to GIOVANNI: {e}"));
    if !battle_on(&app) {
        talk(&mut app, Cell(19, 5), true, &mut said);
    }
    assert!(battle_on(&app), "GIOVANNI battles: {said:?}");
    let _ = std::fs::remove_dir_all(dir);
}

/// The S.S. ANNE with the ticket: from the 1F corridor over the ship (the rival's trigger on the 2F corridor is met and won) to the Captain's office, where rubbing his
/// back gives HM01 (CUT): FLAG_GOT_HM01 and the item.
#[test]
fn the_ss_anne_leads_to_the_captain_and_hm01_cut() {
    let (mut app, dir) = story("ssanne_1f_corridor", spawn_of("ssanne_1f_corridor"), &["FLAG_GOT_SS_TICKET"]);
    winning();
    let mut said = vec![];
    go_beside(&mut app, "ssanne_captains_office", Cell(5, 4), &any_door, false, &mut said).unwrap_or_else(|e| panic!("to the Captain: {e}"));
    talk(&mut app, Cell(5, 4), false, &mut said);
    assert!(has(&app, "FLAG_GOT_HM01"), "the Captain's HM01: {said:?}");
    assert!(holds(&app, "ITEM_HM01"), "HM01 (CUT) in the bag: {said:?}");
    let _ = std::fs::remove_dir_all(dir);
}

/// HM05 (FLASH), asked before Rock Tunnel: from Vermilion City over Route 11 into DIGLETT's Cave, out on Route 2 and into its east building, where OAK's aide gives it to a trainer
/// who has caught ten kinds. The ten caught are the walk's entry state (they are caught on the routes before); the HM05 in the bag is the one he hands over.
#[test]
fn digletts_cave_leads_from_vermilion_to_the_aide_who_gives_flash() {
    let (mut app, dir) = story("vermilion", spawn_of("vermilion"), &BADGES[..3]);
    {
        let mut session = app.world_mut().resource_mut::<Session>();
        for species in 1..=10 {
            session.state.pokedex.set_caught(species, 0).unwrap();
        }
    }
    winning();
    let mut said = vec![];
    let none = |_: &str| false;
    assert!(!holds(&app, "ITEM_HM05"), "the bag starts without it");
    let way = go_beside(&mut app, "route2_gate_east", Cell(4, 6), &none, false, &mut said).unwrap_or_else(|e| panic!("to the aide: {e}"));
    assert!(way.maps.iter().any(|m| m == "digletts_cave_b1f"), "the way goes through DIGLETT's Cave: {:?}", way.maps);
    talk(&mut app, Cell(4, 6), false, &mut said);
    assert!(holds(&app, "ITEM_HM05") && has(&app, "FLAG_GOT_HM05"), "FLASH is handed over: {said:?}");
    let _ = std::fs::remove_dir_all(dir);
}

/// Past the SNORLAX to Fuchsia: from Lavender Town down Route 12, the sleeper woken with the POKe FLUTE (the entry state) and beaten, on over Routes 13, 14 and 15 and
/// through Route 15's gate into Fuchsia City.
#[test]
fn route_12_past_the_snorlax_leads_over_13_14_and_15_to_fuchsia() {
    let (mut app, dir) = story("lavender", spawn_of("lavender"), &[&BADGES[..4][..], &["FLAG_GOT_POKE_FLUTE"][..]].concat());
    give(&mut app, "ITEM_POKE_FLUTE");
    winning();
    let mut said = vec![];
    let none = |_: &str| false;
    // Route 12's gate has a way out on each side: through it, and out by its south door, or he is back where he went in.
    go(&mut app, "route12_gate_1f", Cell(6, 9), &none, false, &mut said).unwrap_or_else(|e| panic!("into the gate: {e}"));
    walk_to(&mut app, Cell(6, 10)).unwrap_or_else(|e| panic!("to the gate's south door: {e}"));
    hold_key(&mut app, Cell(0, 1), 60);
    settle_all(&mut app, &mut said);
    let (map, at) = here(&app);
    assert!(map == "route12" && at.0 == 14 && at.1 >= 21, "out on the gate's south side (the held key walks on from the door): {map} {at:?} {said:?}");
    go_beside(&mut app, "route12", Cell(14, 70), &none, false, &mut said).unwrap_or_else(|e| panic!("to the SNORLAX: {e}"));
    talk(&mut app, Cell(14, 70), true, &mut said);
    assert!(battle_on(&app), "the SNORLAX wakes: {said:?}");
    win(&mut app, &mut said);
    assert!(has(&app, "FLAG_HIDE_ROUTE_12_SNORLAX"), "it is gone: {said:?}");
    let way = go(&mut app, "fuchsia", ANY, &none, false, &mut said).unwrap_or_else(|e| panic!("on to Fuchsia: {e}"));
    for m in ["route13", "route14", "route15", "fuchsia"] {
        assert!(way.maps.iter().any(|x| x == m), "{m}: {:?}", way.maps);
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// Cerulean Cave, after the credits: from Cerulean City (the guard gone, FireRed's own flag), over the water to the cave's mouth, through its floors to MEWTWO on B1F, who battles.
#[test]
fn cerulean_cave_leads_from_the_city_to_mewtwo() {
    let (mut app, dir) = story("cerulean", spawn_of("cerulean"), &[&BADGES[..], &["FLAG_SYS_GAME_CLEAR", "FLAG_HIDE_CERULEAN_CAVE_GUARD"][..]].concat());
    winning();
    let mut said = vec![];
    let none = |_: &str| false;
    let way = go_beside(&mut app, "cerulean_cave_b1f", Cell(7, 12), &none, false, &mut said).unwrap_or_else(|e| panic!("to MEWTWO: {e}"));
    assert!(way.maps.iter().any(|m| m == "cerulean_cave_1f"), "through the cave's mouth: {:?}", way.maps);
    talk(&mut app, Cell(7, 12), true, &mut said);
    assert!(battle_on(&app), "MEWTWO battles: {said:?}");
    let _ = std::fs::remove_dir_all(dir);
}

/// Rock Tunnel in the dark (no FLASH is used): from Route 10's north door through the 1F and the B1F, down one ladder and up the other, out of the south door onto
/// Route 10's south end. The way must go through the tunnel's B1F (the ladders), not round it.
#[test]
fn rock_tunnel_leads_in_the_dark_through_both_ladders_to_route_10s_south_end() {
    let (mut app, dir) = story("rock_tunnel_1f", spawn_of("rock_tunnel_1f"), &[]);
    winning();
    let mut said = vec![];
    let none = |_: &str| false;
    // FireRed's tunnel (RockTunnel_1F and _B1F map.bin, collision 0 cells joined): the 1F is three separate parts and the B1F two, so the way down to the south door is four ladders in this
    // order: 1F north part (door (17,2)) -> (45,2) -> B1F -> (33,3) -> 1F middle part -> (20,13) -> B1F -> (2,3) -> 1F south part (door (18,37)). `go` takes the first warp of the next map
    // that can be walked to, which from the north part is the north door again, so each ladder is walked to by name.
    for (floor, ladder) in [("rock_tunnel_1f", Cell(45, 2)), ("rock_tunnel_b1f", Cell(33, 3)), ("rock_tunnel_1f", Cell(20, 13)), ("rock_tunnel_b1f", Cell(2, 3))] {
        assert_eq!(here(&app).0, floor, "the next ladder is on {floor}");
        walk_through(&mut app, ladder, &mut said).unwrap_or_else(|e| panic!("to the ladder at {ladder:?} on {floor}: {e}"));
    }
    assert_eq!(here(&app).0, "rock_tunnel_1f", "up the last ladder, in the 1F's south part");
    // Route 10 has two parts too (the pond and the walls between them): the south door (18,37) leads to (8,57), the door cell of Route 10's south end, whose land is rows 56 to 61.
    // (18, 37) is FireRed's south arrow warp: he stands on it and holds south.
    walk_to(&mut app, Cell(18, 37)).unwrap_or_else(|e| panic!("to the south door: {e}"));
    hold_key(&mut app, Cell(0, 1), 40);
    settle_all(&mut app, &mut said);
    assert_eq!(here(&app).0, "route10", "out of the south door");
    assert!(here(&app).1.1 >= 56, "Route 10's south end, not its north door: {:?}", here(&app).1);
    let _ = std::fs::remove_dir_all(dir);
}

/// The Power Plant: from its door over the floor to a cell beside ZAPDOS at (5,11): talked to, the wild battle begins.
#[test]
fn the_power_plant_leads_from_its_door_to_zapdos() {
    let (mut app, dir) = story("power_plant", spawn_of("power_plant"), &[]);
    winning();
    let mut said = vec![];
    let none = |_: &str| false;
    go_beside(&mut app, "power_plant", Cell(5, 12), &none, true, &mut said).unwrap_or_else(|e| panic!("to ZAPDOS: {e}"));
    if !battle_on(&app) {
        talk(&mut app, Cell(5, 12), true, &mut said);
    }
    assert!(battle_on(&app), "ZAPDOS battles: {said:?}");
    let _ = std::fs::remove_dir_all(dir);
}

/// The Cinnabar lab's fossil with the HELIX FOSSIL: shown to the scientist in the experiment room (the first of the list), it is left to be revived (state 1); out of the
/// lab's entrance and in again the state is 2, and the scientist gives OMANYTE (FLAG_REVIVED_HELIX).
#[test]
fn the_cinnabar_labs_scientist_revives_the_helix_fossil_when_he_comes_back() {
    let (mut app, dir) = story("cinnabar_lab_entrance", spawn_of("cinnabar_lab_entrance"), &["FLAG_GOT_HELIX_FOSSIL"]);
    let mut said = vec![];
    let none = |_: &str| false;
    go_beside(&mut app, "cinnabar_lab_experiment_room", Cell(12, 4), &none, false, &mut said).unwrap_or_else(|e| panic!("to the scientist: {e}"));
    talk(&mut app, Cell(12, 4), false, &mut said);
    assert_eq!(var_of(&app, "VAR_MAP_SCENE_CINNABAR_ISLAND_POKEMON_LAB_EXPERIMENT_ROOM_REVIVE_STATE"), 1, "the fossil is left to be revived: {said:?}");
    go(&mut app, "cinnabar_lab_entrance", spawn_of("cinnabar_lab_entrance"), &none, false, &mut said).unwrap_or_else(|e| panic!("out to the entrance: {e}"));
    assert_eq!(var_of(&app, "VAR_MAP_SCENE_CINNABAR_ISLAND_POKEMON_LAB_EXPERIMENT_ROOM_REVIVE_STATE"), 2, "the entrance makes it ready: {said:?}");
    go_beside(&mut app, "cinnabar_lab_experiment_room", Cell(12, 4), &none, false, &mut said).unwrap_or_else(|e| panic!("back to the scientist: {e}"));
    talk(&mut app, Cell(12, 4), false, &mut said);
    assert!(has(&app, "FLAG_REVIVED_HELIX"), "OMANYTE is given: {said:?}");
    let _ = std::fs::remove_dir_all(dir);
}

/// Mt. Ember with the HMs' badges: from the Exterior up the summit's paths (the boulders on the way pushed as the summit's own test does) to a cell beside MOLTRES at
/// (9,6): talked to, the wild battle begins.
#[test]
fn mt_ember_leads_up_to_moltres() {
    let (mut app, dir) = story("mt_ember_exterior", spawn_of("mt_ember_exterior"), &BADGES[..6]);
    // The boulders ask FLAG_SYS_USE_STRENGTH (field_player_avatar.c TryPushBoulder) and HM04's badge (BADGE04, in BADGES[..6]): the way talks to a boulder that bars it (`opens`).
    give(&mut app, "ITEM_HM04");
    winning();
    let mut said = vec![];
    let opens = |l: &str| l.contains("RockSmash") || l.contains("StrengthBoulder");
    go_beside(&mut app, "mt_ember_summit", Cell(9, 7), &opens, true, &mut said).unwrap_or_else(|e| panic!("to MOLTRES: {e}"));
    if !battle_on(&app) {
        talk(&mut app, Cell(9, 7), true, &mut said);
    }
    assert!(battle_on(&app), "MOLTRES battles: {said:?}");
    let _ = std::fs::remove_dir_all(dir);
}

/// Mt. Ember's Ruby Path: from the Exterior down the cave's floors (the braille's way, the boulders and rocks as on the way to MOLTRES) to the 5F, where the RUBY at (7,7)
/// is taken: FLAG_GOT_RUBY and the item.
#[test]
fn the_ruby_path_leads_down_to_the_ruby() {
    // The Ruby Path's mouth (42,39) is a wall until MtEmber_Exterior's OnLoad runs OpenCave, which needs VAR_MAP_SCENE_ONE_ISLAND_POKEMON_CENTER_1F >= 4 (the scene after CELIO's
    // errand); at 4 the two Rocket grunts that stand in front of it (41,40) and (42,40) battle when talked to, and both beaten they leave (DefeatedBothGrunts).
    let mut flags: Vec<&str> = BADGES[..6].to_vec();
    flags.push("VAR_MAP_SCENE_ONE_ISLAND_POKEMON_CENTER_1F=4");
    let (mut app, dir) = story("mt_ember_exterior", spawn_of("mt_ember_exterior"), &flags);
    give(&mut app, "ITEM_HM04");
    winning();
    let mut said = vec![];
    let opens = |l: &str| l.contains("RockSmash") || l.contains("StrengthBoulder") || l.contains("Braille") || l.contains("MtEmber_Exterior_EventScript_Grunt");
    go_beside(&mut app, "mt_ember_ruby_path_b5f", Cell(7, 7), &opens, false, &mut said).unwrap_or_else(|e| panic!("to the RUBY: {e}"));
    talk(&mut app, Cell(7, 7), false, &mut said);
    assert!(has(&app, "FLAG_GOT_RUBY") && holds(&app, "ITEM_RUBY"), "the RUBY: {said:?}");
    let _ = std::fs::remove_dir_all(dir);
}

/// The Cycling Road with the BICYCLE: from the gate on Route 16 the road puts him on the bike (OnWarp scene), the slope of Route 17 takes him south, and Route 18's gate is
/// the end of the ride.
#[test]
fn the_cycling_road_is_ridden_from_route_16_to_route_18s_gate() {
    let (mut app, dir) = story("route16_gate_1f", Cell(7, 14), &["FLAG_GOT_BICYCLE"]);
    winning();
    let mut said = vec![];
    let none = |_: &str| false;
    let way = go(&mut app, "route18_gate_1f", spawn_of("route18_gate_1f"), &none, false, &mut said).unwrap_or_else(|e| panic!("down the Cycling Road: {e}"));
    eprintln!("cycling road: {:?}", way.maps);
    assert!(way.maps.contains(&"route17".to_string()), "down Route 17: {:?}", way.maps);
    assert_eq!(here(&app).0, "route18_gate_1f");
    let _ = std::fs::remove_dir_all(dir);
}

/// The ferry, both ways, with the TRI-PASS (VAR_MAP_SCENE_ONE_ISLAND_POKEMON_CENTER_1F 1) and the harbour's scene set (VAR_MAP_SCENE_VERMILION_CITY 3: the S.S. ANNE has sailed, the
/// Seagallop is at the pier): the sailor on Vermilion's pier, A, the counter's list answered with ONE ISLAND, the ferry scene to the end and he is in One Island's harbour; there the
/// harbour's sailor, answered with VERMILION CITY, takes him back to the pier.
#[test]
fn the_ferry_runs_from_vermilion_to_one_island_and_back() {
    let (mut app, dir) = story("vermilion", spawn_of("vermilion"), &["VAR_MAP_SCENE_VERMILION_CITY=3", "VAR_MAP_SCENE_ONE_ISLAND_POKEMON_CENTER_1F=1", "VAR_MAP_SCENE_CINNABAR_ISLAND=4"]);
    winning();
    let mut said = vec![];
    let none = |_: &str| false;
    go(&mut app, "vermilion", Cell(24, 32), &none, false, &mut said).unwrap_or_else(|e| panic!("to the ferry's sailor: {e}"));
    destination(Some("One Island"));
    talk(&mut app, Cell(24, 33), false, &mut said);
    settle_all(&mut app, &mut said);
    assert!(here(&app).0.starts_with("one_island"), "the ferry arrives at One Island: {:?} said {said:?}", here(&app));
    destination(None);
    go_beside(&mut app, "one_island_harbor", Cell(8, 6), &none, false, &mut said).unwrap_or_else(|e| panic!("to the harbour's sailor: {e}"));
    destination(Some("Vermilion"));
    talk(&mut app, Cell(8, 6), false, &mut said);
    settle_all(&mut app, &mut said);
    destination(None);
    assert_eq!(here(&app).0, "vermilion", "the ferry brings him back to the pier: said {said:?}");
    let _ = std::fs::remove_dir_all(dir);
}

/// The Seafoam Islands through their boulders to the current on B4F, with STRENGTH and a SURF carrier, as FireRed's scripts set it up: coming onto Route 20 with a current
/// still running puts the boulders back (Route20_OnTransition: only 1F's two and B3F's four others stand). On each floor the boulders that stand there are let fall down the
/// holes (`drop_boulders`, found by the boulder search; each fall shows one of the floor below), but on B3F the two that came down from B2F to (23, 8) and (24, 8): that
/// floor's current stops when he enters with both there (SeafoamIslands_B3F_OnTransition), B4F's when both of B3F's that fell are down there (B4F_OnTransition); then
/// ARTICUNO at (9, 2) is reached from the cell below it: a battle.
#[test]
fn the_seafoam_islands_lead_through_the_boulders_to_the_stopped_current_and_articuno() {
    let _walked = Walked("the_seafoam_islands_lead_through_the_boulders_to_the_stopped_current_and_articuno");
    let (mut app, dir) = story("seafoam_islands_1f", spawn_of("seafoam_islands_1f"), &BADGES[..6]);
    // HM04, as a player who has STRENGTH holds it: under Modern the boulders move for the badge and the HM (surf::keep), not for the move alone.
    give(&mut app, "ITEM_HM04");
    winning();
    let mut said = vec![];
    let none = |_: &str| false;
    // In from Route 20, as a player comes: its OnTransition puts the boulders back.
    go(&mut app, "route20", ANY, &none, false, &mut said).unwrap_or_else(|e| panic!("out to Route 20 first: {e}"));
    go(&mut app, "seafoam_islands_1f", ANY, &none, false, &mut said).unwrap_or_else(|e| panic!("in from Route 20: {e}"));
    let hidden = |app: &App, floor: &str| [1, 2].map(|n| has(app, &format!("FLAG_HIDE_SEAFOAM_{floor}_BOULDER_{n}")));
    for (floor, stands) in [("1F", true), ("B1F", false), ("B2F", false), ("B3F", false), ("B4F", false)] {
        assert_eq!(hidden(&app, floor), [!stands; 2], "Route20_OnTransition: {floor}'s boulders");
    }
    for (floor, keep) in [("seafoam_islands_1f", vec![]), ("seafoam_islands_b1f", vec![]), ("seafoam_islands_b2f", vec![]), ("seafoam_islands_b3f", vec![Cell(23, 8), Cell(24, 8)])] {
        if here(&app).0 != floor {
            go(&mut app, floor, ANY, &none, false, &mut said).unwrap_or_else(|e| panic!("down to {floor}: {e}"));
        }
        // No A on a boulder first: under Modern the badge and HM04 move them and FireRed's script is not run (surf::keep, field_move::is_on).
        let fell = drop_boulders(&mut app, &keep, &mut said).unwrap_or_else(|e| panic!("{floor}: the boulders: {e}"));
        eprintln!("{floor}: {fell} boulders fell");
        assert!(fell >= 1, "{floor}: boulders are let fall (the floor below shows theirs)");
    }
    go(&mut app, "seafoam_islands_b3f", ANY, &none, false, &mut said).unwrap_or_else(|e| panic!("to B3F: {e}"));
    assert_eq!(hidden(&app, "B3F"), [false; 2], "B2F's two came down to B3F");
    assert_eq!(hidden(&app, "B4F"), [false; 2], "B3F's two came down to B4F");
    assert!(has(&app, "FLAG_STOPPED_SEAFOAM_B3F_CURRENT"), "B3F's current is stopped: both its boulders stood when he came in");
    go_beside(&mut app, "seafoam_islands_b4f", Cell(9, 3), &none, true, &mut said).unwrap_or_else(|e| panic!("to ARTICUNO: {e}"));
    assert!(has(&app, "FLAG_STOPPED_SEAFOAM_B4F_CURRENT"), "B4F's current is stopped");
    if !battle_on(&app) {
        talk(&mut app, Cell(9, 2), true, &mut said);
    }
    assert!(battle_on(&app), "ARTICUNO battles: {said:?}");
    go(&mut app, "route20", ANY, &none, false, &mut said).unwrap_or_else(|e| panic!("out to Route 20: {e}"));
    let _ = std::fs::remove_dir_all(dir);
}

/// Icefall Cave's back room, from Four Island: the way in from the entrance over the 1F and B1F to the Back; the trigger cells on row 18 start the scene (LORELEI and the
/// Rockets, the Grunts beaten): VAR_MAP_SCENE_ICEFALL_CAVE_BACK is 1 and she is gone.
#[test]
fn icefall_caves_back_room_starts_loreleis_scene_and_the_rockets_are_beaten() {
    // The back room's way starts above the Entrance's waterfall (WATERFALL's climb is the cave smoke's): the ladder at (9, 7), the 1F's room at (2, 8) and its door (3, 6).
    let (mut app, dir) = story("icefall_cave_entrance", Cell(9, 8), &BADGES[..7]);
    give(&mut app, "ITEM_HM04");
    winning();
    let mut said = vec![];
    let opens = |l: &str| l.contains("StrengthBoulder") || l.contains("RockSmash");
    walk_through(&mut app, Cell(9, 7), &mut said).unwrap_or_else(|e| panic!("up the ladder: {e}"));
    settle_all(&mut app, &mut said);
    assert_eq!(here(&app).0, "icefall_cave_1f", "{said:?}");
    go(&mut app, "icefall_cave_back", Cell(12, 17), &opens, false, &mut said).unwrap_or_else(|e| panic!("to the back room: {e}"));
    settle_all(&mut app, &mut said);
    assert_eq!(var_of(&app, "VAR_MAP_SCENE_ICEFALL_CAVE_BACK"), 1, "the scene is over: {said:?}");
    assert!(has(&app, "FLAG_HIDE_ICEFALL_CAVE_LORELEI"), "LORELEI has gone");
    let _ = std::fs::remove_dir_all(dir);
}

/// Icefall Cave's thin ice and sliding floor (leg P03's HM07, which the leg was given): from the entrance, the thin ice of 1F is stepped on until it breaks, B1F's ice is slid across to
/// the ladder, and the ball at 1F (12,16), which no floor walk on 1F reaches, is taken. No grant: the HM07 in the bag is the one picked up.
#[test]
fn icefall_caves_thin_ice_and_sliding_floor_lead_to_the_hm07_ball() {
    let _walked = Walked("icefall_caves_thin_ice_and_sliding_floor_lead_to_the_hm07_ball");
    let (mut app, dir) = story("icefall_cave_entrance", spawn_of("icefall_cave_entrance"), &BADGES[..7]);
    winning();
    let mut said = vec![];
    let none = |_: &str| false;
    assert!(!holds(&app, "ITEM_HM07"), "the bag starts without it");
    // FireRed's way (walked in the game 12-22): the thin ice at 1F (8, 3) drops him to B1F, the ladder (12, 3) takes him up again, and the thin ice at (16, 9) drops him on the
    // B1F's part that holds the ladder to the ball's pocket, (15, 16).
    go(&mut app, "icefall_cave_1f", ANY, &none, false, &mut said).unwrap_or_else(|e| panic!("into the 1F: {e}"));
    drop_through(&mut app, Cell(8, 3), &mut said);
    walk_through(&mut app, Cell(12, 3), &mut said).unwrap_or_else(|e| panic!("up the ladder (12, 3): {e}"));
    settle_all(&mut app, &mut said);
    assert_eq!(here(&app).0, "icefall_cave_1f", "up to the second thin ice: {said:?}");
    drop_through(&mut app, Cell(16, 9), &mut said);
    up_to_the_balls_pocket(&mut app, &mut said);
    go_beside(&mut app, "icefall_cave_1f", Cell(12, 16), &none, false, &mut said).unwrap_or_else(|e| panic!("to the HM07 ball: {e}"));
    talk(&mut app, Cell(12, 16), false, &mut said);
    assert!(holds(&app, "ITEM_HM07"), "HM07 is picked up: {said:?}");
    go(&mut app, "four_island", ANY, &none, false, &mut said).unwrap_or_else(|e| panic!("out to Four Island: {e}"));
    let _ = std::fs::remove_dir_all(dir);
}

/// Icefall Cave's puzzle alone (BUG-c622cc18): from B1F, under the thin ice of 1F, the ice is slid across, the ladder climbed, and the HM07 ball at 1F (12,16) is picked up.
#[test]
fn icefalls_sliding_floor_from_below_the_thin_ice_leads_to_the_hm07_ball() {
    let _walked = Walked("icefalls_sliding_floor_from_below_the_thin_ice_leads_to_the_hm07_ball");
    // (16, 9) is where the drop through 1F's thin ice (16, 9) lands: the B1F part that holds the ladder to the ball.
    let (mut app, dir) = story("icefall_cave_b1f", Cell(16, 9), &BADGES[..7]);
    winning();
    let mut said = vec![];
    let none = |_: &str| false;
    assert!(!holds(&app, "ITEM_HM07"), "the bag starts without it");
    up_to_the_balls_pocket(&mut app, &mut said);
    go_beside(&mut app, "icefall_cave_1f", Cell(12, 16), &none, false, &mut said).unwrap_or_else(|e| panic!("to the HM07 ball: {e}"));
    talk(&mut app, Cell(12, 16), false, &mut said);
    assert!(holds(&app, "ITEM_HM07"), "HM07 is picked up: {said:?}");
    let _ = std::fs::remove_dir_all(dir);
}

/// Route 23 and Victory Road's puzzle alone (BUG-c622cc18): from 1F's door, STRENGTH on, one boulder pushed onto the floor switch at (20,16) takes the rock barrier away.
#[test]
fn victory_roads_first_switch_is_pressed_from_the_floors_door() {
    let (mut app, dir) = story("victory_road_1f", spawn_of("victory_road_1f"), &BADGES);
    let mut said = vec![];
    use_strength(&mut app, &mut said);
    assert!(push_onto(&mut app, Cell(20, 16), &[]).unwrap_or_else(|e| panic!("1F: {e}")), "a boulder reaches the switch");
    settle_all(&mut app, &mut said);
    assert_eq!(var_of(&app, "VAR_MAP_SCENE_VICTORY_ROAD_1F"), 100, "the switch is pressed: {said:?}");
    let _ = std::fs::remove_dir_all(dir);
}

/// The Rocket Warehouse of Five Island: from its door over the floor (the Admin's trigger cells on row 11 start his battle, won) to a cell beside GIDEON at (27,4): beaten, he
/// lets the SAPPHIRE go: FLAG_RECOVERED_SAPPHIRE and the item.
#[test]
fn the_rocket_warehouse_leads_to_gideon_and_the_sapphire() {
    let (mut app, dir) = story("rocket_warehouse", spawn_of("rocket_warehouse"), &BADGES[..7]);
    winning();
    let mut said = vec![];
    let none = |_: &str| false;
    unbeat(&mut app, "FiveIsland_RocketWarehouse_EventScript_Gideon");
    go_beside(&mut app, "rocket_warehouse", Cell(27, 4), &none, false, &mut said).unwrap_or_else(|e| panic!("to GIDEON: {e}"));
    talk(&mut app, Cell(27, 4), false, &mut said);
    assert!(has(&app, "FLAG_RECOVERED_SAPPHIRE") && holds(&app, "ITEM_SAPPHIRE"), "the SAPPHIRE: {said:?}");
    let _ = std::fs::remove_dir_all(dir);
}

/// The Lost Cave: from the entrance through the maze of rooms (the warps of each room by FireRed's own table, the way the walker finds over the rooms' graph) to Room 10, where the
/// scene of LADY SELPHY runs on arrival (she wanders, comes up, the battle is won, she asks to be taken home) and she is sent to the Resort: Room 10's scene is 1, her place in the
/// cave is hidden, and he stands in Resort Gorgeous.
#[test]
fn the_lost_cave_leads_through_its_rooms_to_selphy_who_is_taken_home() {
    let (mut app, dir) = story("lost_cave_entrance", spawn_of("lost_cave_entrance"), &BADGES[..7]);
    winning();
    let mut said = vec![];
    let none = |_: &str| false;
    unbeat(&mut app, "FiveIsland_LostCave_Room10_EventScript_FindSelphyScene");
    SCENE_ENDS.with(|s| s.set(Some(("VAR_MAP_SCENE_FIVE_ISLAND_LOST_CAVE_ROOM10", 1))));
    go(&mut app, "lost_cave_room10", ANY, &none, false, &mut said).unwrap_or_else(|e| panic!("to Room 10: {e}"));
    SCENE_ENDS.with(|s| s.set(None));
    settle_all(&mut app, &mut said);
    assert_eq!(var_of(&app, "VAR_MAP_SCENE_FIVE_ISLAND_LOST_CAVE_ROOM10"), 1, "Selphy is found: {said:?}");
    assert!(has(&app, "FLAG_HIDE_LOST_CAVE_SELPHY"), "she has left the cave");
    assert_eq!(here(&app).0, "resort_gorgeous", "he is at the Resort with her: {said:?}");
    let _ = std::fs::remove_dir_all(dir);
}

/// The Dotted Hole from Ruin Valley's door: down the hole on 1F and through the braille's exits (B1F's top, B2F's left, B3F's right, B4F's bottom: every other exit leads back to 1F)
/// to the Sapphire Room; the SAPPHIRE at (7,7) taken, the thief drops in, takes it and goes (the password's hint: FLAG_LEARNED_YES_NAH_CHANSEY).
#[test]
fn the_dotted_hole_leads_down_the_brailles_exits_to_the_sapphire_and_the_thief() {
    let (mut app, dir) = story("dotted_hole_1f", spawn_of("dotted_hole_1f"), &[&BADGES[..7][..], &["FLAG_USED_CUT_ON_RUIN_VALLEY_BRAILLE"][..]].concat());
    winning();
    let mut said = vec![];
    let none = |_: &str| false;
    let way = go_beside(&mut app, "dotted_hole_sapphire_room", Cell(7, 7), &none, false, &mut said).unwrap_or_else(|e| panic!("to the SAPPHIRE: {e}"));
    eprintln!("dotted hole: {:?}", way.maps);
    for m in ["dotted_hole_b1f", "dotted_hole_b2f", "dotted_hole_b3f", "dotted_hole_b4f", "dotted_hole_sapphire_room"] {
        assert!(way.maps.contains(&m.to_string()), "{m}: {:?}", way.maps);
    }
    talk(&mut app, Cell(7, 7), false, &mut said);
    assert!(has(&app, "FLAG_LEARNED_YES_NAH_CHANSEY"), "the thief's word is heard: {said:?}");
    go(&mut app, "ruin_valley", ANY, &none, false, &mut said).unwrap_or_else(|e| panic!("out to Ruin Valley: {e}"));
    let _ = std::fs::remove_dir_all(dir);
}

/// Ruin Valley with CUT (the scientist who stood before the door has gone, Icefall Cave's Rockets beaten): from (24, 25) facing north, CUT on the dotted door opens it
/// (CUT from the party card, the door opening by the field's frames, which sets FLAG_USED_CUT_ON_RUIN_VALLEY_BRAILLE), and the way goes on
/// through the door into the Dotted Hole's 1F.
#[test]
fn ruin_valleys_door_opens_by_cut_and_leads_into_the_dotted_hole() {
    use firered_native_prototype::field_move as fm;
    let (mut app, dir) = story("ruin_valley", spawn_of("ruin_valley"), &[&BADGES[..6][..], &["FLAG_HIDE_RUIN_VALLEY_SCIENTIST"][..]].concat());
    winning();
    let mut said = vec![];
    let none = |_: &str| false;
    go(&mut app, "ruin_valley", Cell(24, 25), &none, false, &mut said).unwrap_or_else(|e| panic!("to the door: {e}"));
    {
        let mut sim = app.world_mut().resource_mut::<Simulation>();
        let sim = &mut *sim;
        sim.game.tick(&sim.world, Input { direction: Some(firered_native_prototype::NORTH), ..Default::default() });
    }
    for _ in 0..8 {
        frame(&mut app, false);
    }
    assert!(!has(&app, "FLAG_USED_CUT_ON_RUIN_VALLEY_BRAILLE"), "the door starts shut");
    // CUT chosen in the party card, as a player uses it (team_screen::use_field_move, what the card's button runs): the Pokemon's scene, then the door opens by the field's
    // own frames (field_screen `dotted_door`). Nothing opens the door or sets its flag here.
    {
        let w = app.world_mut();
        w.resource_mut::<Session>().state.rules = Some(firered_native_prototype::core::Rules::firered());
        let (mut team, mut field, mut sim) = (
            w.remove_resource::<super::super::team_screen::Team>().unwrap(),
            w.remove_resource::<Field>().unwrap(),
            w.remove_resource::<Simulation>().unwrap(),
        );
        let session = w.remove_resource::<Session>().unwrap();
        super::super::team_screen::use_field_move(&mut team, &mut field, &mut sim, &session, fm::CUT);
        assert_eq!(team.note, None, "CUT is used at the door, no refusal: {:?} facing {:?}", sim.game.position, sim.game.facing);
        w.insert_resource(team);
        w.insert_resource(field);
        w.insert_resource(sim);
        w.insert_resource(session);
    }
    for _ in 0..600 {
        if has(&app, "FLAG_USED_CUT_ON_RUIN_VALLEY_BRAILLE") {
            break;
        }
        key(&mut app, None);
    }
    assert!(has(&app, "FLAG_USED_CUT_ON_RUIN_VALLEY_BRAILLE"));
    go(&mut app, "dotted_hole_1f", ANY, &none, false, &mut said).unwrap_or_else(|e| panic!("through the door: {e}"));
    assert_eq!(here(&app).0, "dotted_hole_1f");
    let _ = std::fs::remove_dir_all(dir);
}

/// A Tanoby chamber (Monean's): from the ruins' door into the chamber, the cells where its Unown live (the cave floor's encounter cells) are reached on foot and walked over
/// back and forth until a wild battle begins.
#[test]
fn a_tanoby_chambers_unown_are_met_on_its_floor() {
    let (mut app, dir) = story("tanoby_ruins_monean_chamber", spawn_of("tanoby_ruins_monean_chamber"), &[&BADGES[..6][..], &["FLAG_SYS_UNLOCKED_TANOBY_RUINS"][..]].concat());
    let mut said = vec![];
    let none = |_: &str| false;
    let (a, b) = {
        let sim = app.world().resource::<Simulation>();
        let m = sim.world.map(&sim.game.map);
        let cells: Vec<Cell> = (0..m.height() as i32).flat_map(|y| (0..m.width() as i32).map(move |x| Cell(x, y))).filter(|c| m.terrain_walkable(*c) && m.encounter_type(*c) != 0).collect();
        let a = *cells.first().expect("the chamber has cells where wild Pokemon live");
        let b = *cells.iter().find(|c| (c.0 - a.0).abs() + (c.1 - a.1).abs() == 1).expect("two cells side by side");
        (a, b)
    };
    go(&mut app, "tanoby_ruins_monean_chamber", a, &none, false, &mut said).unwrap_or_else(|e| panic!("to the Unown's floor: {e}"));
    let mut met = false;
    for _ in 0..800 {
        if walk_to(&mut app, b) == Ok(true) || walk_to(&mut app, a) == Ok(true) || battle_on(&app) {
            met = true;
            break;
        }
    }
    assert!(met && battle_on(&app), "a wild UNOWN battle begins on the chamber's floor: said {said:?}");
    let _ = std::fs::remove_dir_all(dir);
}

/// The Memorial Pillar (Five Island) with a LEMONADE: the memorial at (9, 43) read from beside it, the offering placed (YES), the man gives TM42 (FLAG_GOT_TM42_AT_MEMORIAL_PILLAR).
#[test]
fn the_memorial_pillar_takes_a_lemonade_and_gives_tm42() {
    let (mut app, dir) = story("memorial_pillar", spawn_of("memorial_pillar"), &BADGES[..6]);
    give(&mut app, "ITEM_LEMONADE");
    let mut said = vec![];
    let none = |_: &str| false;
    go_beside(&mut app, "memorial_pillar", Cell(9, 43), &none, false, &mut said).unwrap_or_else(|e| panic!("to the memorial: {e}"));
    talk(&mut app, Cell(9, 43), false, &mut said);
    assert!(has(&app, "FLAG_GOT_TM42_AT_MEMORIAL_PILLAR"), "the offering is placed and the man gives TM42: {said:?}");
    assert!(holds(&app, "ITEM_TM42"));
    let _ = std::fs::remove_dir_all(dir);
}

/// Six Island's Water Path to the Green Path and the Pattern Bush with SURF (the Soul Badge's flag, BADGE05; the island itself is reached by the ferry with the RAINBOW PASS,
/// VAR_MAP_SCENE_ONE_ISLAND_POKEMON_CENTER_1F at 5 or more): over the water and the paths on foot, the maps are met in order.
#[test]
fn six_islands_water_path_leads_over_the_green_path_to_the_pattern_bush() {
    let (mut app, dir) = story("water_path", spawn_of("water_path"), &BADGES[..6]);
    winning();
    let mut said = vec![];
    let none = |_: &str| false;
    let way = go(&mut app, "pattern_bush", ANY, &none, false, &mut said).unwrap_or_else(|e| panic!("to the Pattern Bush: {e}"));
    eprintln!("water path: {:?}", way.maps);
    assert!(way.maps.contains(&"green_path".to_string()), "through the Green Path: {:?}", way.maps);
    let _ = std::fs::remove_dir_all(dir);
}

/// Outcast Island (Six Island's south: its one connection is the Green Path, down): with SURF, from the Green Path's foot over the water and the island's sand to the cave's door at
/// (7, 21), and in: the Altering Cave.
#[test]
fn outcast_island_leads_from_the_green_path_to_the_altering_cave() {
    // The Green Path's east door (63,10) opens on a terrace (45 cells, all at elevation 3) that FireRed's own map shuts from the sea: its north shore is water cells with collision
    // set (GetCollisionAtCoords says IMPASSABLE before ELEVATION_MISMATCH, so SURF cannot start there), and no other side has water. Its west door (45,10) opens on land with shore
    // water cells of collision 0 that join the sea reaching the island's connection at the top (x 0..23). So the walk starts at the west door's landing (46,11).
    let (mut app, dir) = story("green_path", Cell(46, 11), &BADGES[..6]);
    winning();
    let mut said = vec![];
    let none = |_: &str| false;
    let way = go(&mut app, "altering_cave", ANY, &none, false, &mut said).unwrap_or_else(|e| panic!("to the Altering Cave: {e}"));
    eprintln!("outcast island: {:?}", way.maps);
    assert!(way.maps.contains(&"outcast_island".to_string()), "over Outcast Island: {:?}", way.maps);
    assert_eq!(here(&app).0, "altering_cave");
    let _ = std::fs::remove_dir_all(dir);
}

/// A Pokemon of `species` (a species number, or the name of one) at `friendship`, put in the party at `slot`.
fn party_mon(app: &mut App, species: Result<u16, &str>, level: u8, friendship: u8, slot: usize) {
    let mut session = app.world_mut().resource_mut::<Session>();
    let Session { data, state, .. } = &mut *session;
    let id = species.unwrap_or_else(|name| data.ids[name]);
    let mut mon = firered_native_prototype::core::Pokemon::create(data, &mut state.rng, id, level, 31, Some(0), firered_native_prototype::core::OtId::Player, state.trainer_id).unwrap();
    mon.friendship = friendship;
    state.party.insert(slot, mon);
}

/// Where the person or thing whose script ends in `suffix` stands on `map`.
fn npc_at(app: &App, map: &str, suffix: &str) -> Cell {
    let sim = app.world().resource::<Simulation>();
    sim.world.map(map).npcs.iter().find(|n| n.script.ends_with(suffix)).unwrap_or_else(|| panic!("{map} has no {suffix}")).at
}

/// The Berry Forest's three items (FULL HEAL, MAX ELIXIR, MAX ETHER lie in the forest, behind its trees): from where Bond Bridge ends, each is walked up to and picked up with A.
#[test]
fn the_berry_forests_three_items_are_walked_to_and_picked_up() {
    let (mut app, dir) = story("berry_forest", spawn_of("berry_forest"), &["FLAG_BADGE02_GET"]);
    winning();
    let mut said = vec![];
    let opens = |l: &str| l.contains("CutTree");
    for (suffix, item) in [("_ItemFullHeal", "ITEM_FULL_HEAL"), ("_ItemMaxElixir", "ITEM_MAX_ELIXIR"), ("_ItemMaxEther", "ITEM_MAX_ETHER")] {
        let at = npc_at(&app, "berry_forest", suffix);
        go_beside(&mut app, "berry_forest", at, &opens, false, &mut said).unwrap_or_else(|e| panic!("to the {item}: {e}"));
        talk(&mut app, at, false, &mut said);
        settle_all(&mut app, &mut said);
        assert!(holds(&app, item), "the {item} is in the bag: {said:?}");
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// Resort Gorgeous (Five Island): from its arrival cell the way leads in at the house's door to LADY SELPHY, who, found and brought home, makes her wish
/// ("please, hear my wish") of the player.
#[test]
fn resort_gorgeous_leads_to_selphys_house_and_her_wish() {
    let (mut app, dir) = story("resort_gorgeous", spawn_of("resort_gorgeous"), &[&BADGES[..7][..], &["FLAG_HIDE_LOST_CAVE_SELPHY", "VAR_MAP_SCENE_FIVE_ISLAND_RESORT_GORGEOUS=1"][..]].concat());
    winning();
    let mut said = vec![];
    let none = |_: &str| false;
    // The outdoor scene (VAR_MAP_SCENE_FIVE_ISLAND_RESORT_GORGEOUS 1) runs on the first frames: Selphy walks home and the script itself clears
    // FLAG_HIDE_RESORT_GORGEOUS_INSIDE_SELPHY. Nothing is granted.
    settle_all(&mut app, &mut said);
    assert!(!has(&app, "FLAG_HIDE_RESORT_GORGEOUS_INSIDE_SELPHY"), "the scene brought her home: {said:?}");
    let none = |_: &str| false;
    go(&mut app, "resort_gorgeous_house", ANY, &none, false, &mut said).unwrap_or_else(|e| panic!("into Selphy's house: {e}"));
    settle_all(&mut app, &mut said);
    let selphy = npc_at(&app, "resort_gorgeous_house", "_Selphy");
    go_beside(&mut app, "resort_gorgeous_house", selphy, &none, false, &mut said).unwrap_or_else(|e| panic!("to Selphy: {e}"));
    talk(&mut app, selphy, false, &mut said);
    settle_all(&mut app, &mut said);
    // FireRed's script (ResortGorgeous_House scripts.inc): with no wish yet she says "please hear my wish" and SampleResortGorgeousMonAndReward sets the kind she wishes to see
    // (VAR_RESORT_GORGEOUS_REQUESTED_MON) and the reward (VAR_RESORT_GORGEOUS_REWARD).
    assert!(said.iter().any(|l| l.contains("hear my wish")), "her wish is spoken: {said:?}");
    let wished = var_of(&app, "VAR_RESORT_GORGEOUS_REQUESTED_MON");
    let reward = var_of(&app, "VAR_RESORT_GORGEOUS_REWARD");
    assert!(wished != 0 && wished != 0xFFFF && reward != 0, "a wish ({wished}) and its reward ({reward}) are set");
    // The kind she wished for, caught: shown to her, the butler gives the reward, the wish is spent (VAR set to SPECIES_NONE).
    party_mon(&mut app, Ok(wished), 20, 70, 0);
    talk(&mut app, selphy, false, &mut said);
    settle_all(&mut app, &mut said);
    assert!(said.iter().any(|l| l.contains("token of appreciation")), "the butler is called: {said:?}");
    assert_eq!(var_of(&app, "VAR_RESORT_GORGEOUS_REQUESTED_MON"), 0, "the wish is spent");
    {
        let session = app.world().resource::<Session>();
        assert!(session.state.bag.has(&session.data, reward, 1), "the reward (item {reward}) is in the bag: {said:?}");
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// Sevault Canyon to the Tanoby Key: from the canyon's entrance through the canyon to the Key, and there each boulder pushed onto a floor switch (one search at a time; the
/// boulders already on their switches stay walls) until the seventh: FLAG_SYS_UNLOCKED_TANOBY_RUINS, the way to the Ruins.
#[test]
fn sevault_canyon_leads_to_the_tanoby_key_whose_boulders_open_the_ruins() {
    let _walked = Walked("sevault_canyon_leads_to_the_tanoby_key_whose_boulders_open_the_ruins");
    let (mut app, dir) = story("sevault_canyon_entrance", spawn_of("sevault_canyon_entrance"), &BADGES[..7]);
    winning();
    let mut said = vec![];
    let opens = |l: &str| l.contains("CutTree");
    let way = go(&mut app, "tanoby_key", ANY, &opens, false, &mut said).unwrap_or_else(|e| panic!("to the Tanoby Key: {e}"));
    assert!(way.maps.contains(&"sevault_canyon".to_string()), "through the canyon: {:?}", way.maps);
    // STRENGTH is turned on as a player turns it on: the field takes it from the flag each frame, so a boulder does not move without it.
    use_strength(&mut app, &mut said);
    // FireRed counts each switch once (VAR_TEMP_1..7 = 100 on its first press; NUM_SWITCHES_PRESSED = 7 solves it), in any order and whether or not the boulder stays: so one
    // switch at a time, each a reachable target for the search, the nearest first.
    let switches: Vec<Cell> = {
        let sim = app.world().resource::<Simulation>();
        let m = sim.world.map("tanoby_key");
        (0..m.height() as i32).flat_map(|y| (0..m.width() as i32).map(move |x| Cell(x, y))).filter(|c| m.behavior(*c) == firered_native_prototype::MB_STRENGTH_BUTTON).collect()
    };
    assert_eq!(switches.len(), 7, "the Key has seven floor switches: {switches:?}");
    let mut pressed: Vec<Cell> = vec![];
    for round in 0..7 {
        let Some(&next) = switches.iter().filter(|c| !pressed.contains(c)).find(|c| push_onto(&mut app, **c, &pressed).unwrap_or_else(|e| panic!("round {round}: {e}"))) else {
            panic!("round {round}: no remaining switch can be pressed with the boulders on {pressed:?} kept: {said:?}");
        };
        // SwitchPressed (scripts.inc): a shake and a delay each press; only the seventh (NUM_SWITCHES_PRESSED = 7) runs PuzzleSolved: two more shakes, the line "A mysterious rumble
        // echoed somewhere far away." waiting for A, and only then setflag FLAG_SYS_UNLOCKED_TANOBY_RUINS. The counts (VAR_TEMP_1..8) are zeroed on each entry of the map, so all seven
        // are pressed in this one visit (settle presses A on every message, and never leaves the room).
        settle_all(&mut app, &mut said);
        pressed.push(next);
        let rumble = said.iter().any(|l| l.contains("mysterious rumble"));
        if pressed.len() < 7 {
            assert!(!has(&app, "FLAG_SYS_UNLOCKED_TANOBY_RUINS") && !rumble, "{} of 7 switches: nothing is unlocked yet: {said:?}", pressed.len());
        } else {
            assert!(rumble, "the seventh press: the rumble is heard: {said:?}");
        }
    }
    assert_eq!(here(&app).0, "tanoby_key", "all seven in one visit");
    assert!(has(&app, "FLAG_SYS_UNLOCKED_TANOBY_RUINS"), "the line read, the flag is set: {said:?}");
    let _ = std::fs::remove_dir_all(dir);
}

/// Cape Brink (Two Island's north): from Two Island's arrival the way leads to the house and its tutor, who is spoken to (the lesson needs a fully liked starter; the walk is the way to him).
#[test]
fn two_islands_way_leads_to_cape_brinks_house_and_its_tutor() {
    let (mut app, dir) = story("two_island", spawn_of("two_island"), &BADGES[..7]);
    winning();
    // FireRed's tutor teaches the lead VENUSAUR, CHARIZARD or BLASTOISE at friendship 255 its last move (move_tutors.inc): a VENUSAUR leads, FRENZY PLANT is the lesson.
    app.world_mut().resource_mut::<Session>().state.rules = Some(firered_native_prototype::core::Rules::firered());
    party_mon(&mut app, Err("SPECIES_VENUSAUR"), 50, 255, 0);
    let mut said = vec![];
    let none = |_: &str| false;
    let way = go(&mut app, "cape_brink_house", ANY, &none, false, &mut said).unwrap_or_else(|e| panic!("to Cape Brink's house: {e}"));
    assert!(way.maps.contains(&"cape_brink".to_string()), "over Cape Brink: {:?}", way.maps);
    settle_all(&mut app, &mut said);
    let tutor = npc_at(&app, "cape_brink_house", "_StarterTutor");
    go_beside(&mut app, "cape_brink_house", tutor, &none, false, &mut said).unwrap_or_else(|e| panic!("to the tutor: {e}"));
    talk(&mut app, tutor, false, &mut said);
    settle_all(&mut app, &mut said);
    assert!(said.iter().any(|l| l.contains("VENUSAUR")), "he names the lead: {said:?}");
    assert!(has(&app, "FLAG_TUTOR_FRENZY_PLANT"), "the lesson is given (FLAG_TUTOR_FRENZY_PLANT): {said:?}");
    {
        let session = app.world().resource::<Session>();
        assert!(session.state.party[0].moves.contains(&session.data.ids["MOVE_FRENZY_PLANT"]), "FRENZY PLANT is among the lead's moves");
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_key_held_through_the_turn_takes_the_arrow_warp_a_short_press_never_did() {
    // Route 8's west gate (1, 4): the exit mat's arrow warp is taken while he stands on it facing west with the key held; he stands on it facing north.
    let (mut app, _path) = story("route8_gate_west", Cell(1, 4), &[]);
    app.world_mut().resource_mut::<Simulation>().game.facing = Cell(0, -1);
    hold_key(&mut app, Cell(-1, 0), PUSH_TICKS);
    for _ in 0..12 {
        frame(&mut app, false);
    }
    assert_eq!(here(&app).0, "saffron", "a key held through the turn takes the mat's warp");
}

#[test]
fn zz_trace_cells() {
    for (map, at, aim) in [("lost_cave_room1", Some(Cell(8, 6)), Cell(8, 5))] {
        let at = at.unwrap_or_else(|| spawn_of(map));
        let (app, dir) = story(map, at, &BADGES[..7]);
        let sim = app.world().resource::<Simulation>();
        let m = sim.world.map(map);
        let g = &sim.game;
        eprintln!("TRACE {map}: spawn {at:?} at {:?} elevation {} facing {:?} target {aim:?}", g.position, g.elevation, g.facing);
        for y in (aim.1 - 3)..=(aim.1 + 4) {
            let row: Vec<String> = (aim.0 - 3..=aim.0 + 3).map(|x| { let c = Cell(x, y); if !m.in_bounds(c) { "  out ".into() } else { format!("{}{}e{}", if m.walkable(c) { "W" } else if m.terrain_walkable(c) { "t" } else { "#" }, if m.npcs.iter().any(|n| n.at == c) { "N" } else { "." }, m.elevation(c)) } }).collect();
            eprintln!("TRACE y{y}: {}", row.join(" | "));
        }
        for n in &m.npcs {
            if (n.at.0 - aim.0).abs() <= 4 && (n.at.1 - aim.1).abs() <= 4 { eprintln!("TRACE npc {:?} {} {:?}", n.at, n.script, n.invisible); }
        }
        for d in [Cell(0, -1), Cell(0, 1), Cell(-1, 0), Cell(1, 0)] {
            let mut s = g.clone();
            for _ in 0..40 { s.tick(&sim.world, Input { direction: Some(d), ..Default::default() }); }
            eprintln!("TRACE press {d:?}: now {:?} facing {:?} map {} script {:?}", s.position, s.facing, s.map, s.pending_script.is_some());
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// The Icefall Cave's own map reads the thin ice where the game's table puts it: nine cells of the 1F, none cracked at the start, each a cell he can stand on.
#[test]
fn icefall_1f_cells_read_as_thin_ice() {
    let (app, dir) = story("icefall_cave_1f", spawn_of("icefall_cave_1f"), &BADGES[..7]);
    let cells = thin_ice_cells(&app, "icefall_cave_1f");
    assert_eq!(cells.len(), 9, "{cells:?}");
    let m = app.world().resource::<Simulation>().world.map("icefall_cave_1f");
    assert!(cells.iter().all(|c| m.in_bounds(*c) && m.terrain_walkable(*c)), "{cells:?}");
    assert!(thin_ice_cells(&app, "route1").is_empty(), "no other map has any");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn zz_trace_seafoam() {
    let (mut app, dir) = story("seafoam_islands_1f", spawn_of("seafoam_islands_1f"), &BADGES[..6]);
    give(&mut app, "ITEM_HM04");
    set(&mut app, "FLAG_SYS_USE_STRENGTH");
    let (map, pos) = here(&app);
    let world = app.world().resource::<Simulation>().world.clone();
    let m = world.map(&map);
    let mut holes = vec![];
    for y in 0..m.height() as i32 {
        for x in 0..m.width() as i32 {
            if m.behavior(Cell(x, y)) == firered_native_prototype::MB_FALL_WARP {
                holes.push(Cell(x, y));
            }
        }
    }
    eprintln!("TRACE seafoam {map} at {pos:?}: boulders {:?}; holes {} {:?}", boulder_cells(&app), holes.len(), &holes[..holes.len().min(12)]);
    let r = push_with(&mut app, None, &[]);
    eprintln!("TRACE seafoam push_with: {r:?}");
    let _ = std::fs::remove_dir_all(dir);
}

/// Trace: from a start cell, the cells reachable over terrain_walkable, and the closed edge cells of that pocket near the aim with what the game's own map says of them.
#[test]
fn zz_trace_pockets() {
    for (map, start, aim) in [("green_path", Cell(63, 11), Cell(67, 5)), ("route10", Cell(14, 6), Cell(8, 49)), ("three_island", Cell(11, 27), Cell(8, 24)), ("mt_ember_exterior", Cell(22, 46), Cell(29, 7)), ("mt_ember_exterior", Cell(22, 46), Cell(42, 39)), ("berry_forest", Cell(10, 39), Cell(13, 43)), ("icefall_cave_1f", Cell(3, 17), Cell(3, 6))] {
        let (app, dir) = story(map, start, &BADGES[..7]);
        let sim = app.world().resource::<Simulation>();
        let m = sim.world.map(map);
        let mut seen: HashSet<Cell> = HashSet::from([start]);
        let mut queue = VecDeque::from([start]);
        while let Some(c) = queue.pop_front() {
            for d in [Cell(0, -1), Cell(0, 1), Cell(1, 0), Cell(-1, 0)] {
                let n = Cell(c.0 + d.0, c.1 + d.1);
                if m.in_bounds(n) && m.terrain_walkable(n) && m.elevation(n).abs_diff(m.elevation(c)) <= 1 && seen.insert(n) {
                    queue.push_back(n);
                }
            }
        }
        let npcs: Vec<(Cell, String)> = m.npcs.iter().map(|n| (n.at, n.script.clone())).collect();
        eprintln!("TRACE {map}: start {start:?} reached {} cells (terrain only, elevation within 1); aim {aim:?}", seen.len());
        let mut edges: Vec<Cell> = seen.iter().flat_map(|c| [Cell(c.0, c.1 - 1), Cell(c.0, c.1 + 1), Cell(c.0 + 1, c.1), Cell(c.0 - 1, c.1)]).filter(|n| !seen.contains(n)).collect();
        edges.sort_by_key(|c| (c.0, c.1));
        edges.dedup();
        edges.sort_by_key(|c| (c.0 - aim.0).abs() + (c.1 - aim.1).abs());
        for e in edges.iter().take(14) {
            let npc = npcs.iter().find(|(a, _)| a == e).map(|(_, s)| s.as_str()).unwrap_or("");
            eprintln!("TRACE   edge {e:?}: in_bounds {} terrain_walkable {} walkable {} behavior {:#x} elevation {} npc {npc}", m.in_bounds(*e), m.terrain_walkable(*e), m.walkable(*e), m.behavior(*e), m.elevation(*e));
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// Trace: a surfer on the last water cell before the shore of Route 10 (8,49) presses down onto the land at (8,50): does he get off?
#[test]
fn zz_trace_dismount() {
    let (app, dir) = story("route10", Cell(8, 49), &BADGES[..7]);
    let sim = app.world().resource::<Simulation>();
    let m = sim.world.map("route10");
    for c in [Cell(8, 48), Cell(8, 49), Cell(8, 50), Cell(8, 51)] {
        eprintln!("TRACE dismount cell {c:?}: elevation {} behavior {:#x} terrain_walkable {} water {} npc {}", m.elevation(c), m.behavior(c), m.terrain_walkable(c), m.water(c), m.npcs.iter().any(|n| n.claims(c)));
    }
    let mut g = sim.game.clone();
    g.position = Cell(8, 49);
    g.elevation = m.elevation(Cell(8, 49));
    g.surf = Some(surfer());
    for d in [Cell(0, 1), Cell(0, -1)] {
        let mut s = g.clone();
        for _ in 0..120 {
            s.tick(&sim.world, Input { direction: Some(d), run: false, interact: false });
        }
        eprintln!("TRACE dismount press {d:?}: at {:?} surf {} elevation {} facing {:?}", s.position, s.surf.is_some(), s.elevation, s.facing);
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// The walk's way out and in again: a map whose only way on leaves by a door that has one back is left by it, and the way is planned anew from the other landing.
#[test]
fn a_way_that_leaves_a_map_and_comes_back_by_another_door_is_found() {
    let table: HashMap<&str, Vec<(Cell, String)>> = HashMap::from([
        ("a", vec![(Cell(1, 1), "b".to_string()), (Cell(5, 5), "c".to_string())]),
        ("b", vec![(Cell(0, 0), "a".to_string())]),
        ("c", vec![]),
    ]);
    let warps_of = |m: &str| table.get(m).cloned().unwrap_or_default();
    let mut dead: HashSet<(String, String)> = HashSet::new();
    let mut used: HashSet<(String, Cell)> = HashSet::new();
    assert_eq!(detour_warp(&warps_of, "a", &dead, &used), Some((Cell(1, 1), "b".to_string())), "the door to b, which has one back; c has none");
    used.insert(("a".to_string(), Cell(1, 1)));
    assert_eq!(detour_warp(&warps_of, "a", &dead, &used), None, "used once, not again");
    used.clear();
    dead.insert(("a".to_string(), "b".to_string()));
    assert_eq!(detour_warp(&warps_of, "a", &dead, &used), None, "given up");
    assert_eq!(detour_warp(&warps_of, "c", &dead, &used), None, "a map with no door has no detour");
}

/// The way back from a detour does not take the door beside its landing again (the Entrance's two doors to the Icefall Cave's 1F), unless it is the only one.
#[test]
fn a_way_back_from_a_detour_takes_another_door_than_the_one_it_landed_by() {
    let warps = vec![(Cell(10, 21), "one".to_string()), (Cell(9, 7), "one".to_string()), (Cell(17, 30), "outside".to_string())];
    let never = |_: Cell| false;
    assert_eq!(back_warp(&warps, "one", &never, None), Some(Cell(10, 21)), "no landing known: the first");
    assert_eq!(back_warp(&warps, "one", &never, Some(Cell(10, 20))), Some(Cell(9, 7)), "landed beside the first: the other");
    assert_eq!(back_warp(&warps, "one", &|at| at == Cell(9, 7), Some(Cell(10, 20))), Some(Cell(10, 21)), "the other is given up: the only one left");
    assert_eq!(back_warp(&warps, "outside", &never, Some(Cell(17, 29))), Some(Cell(17, 30)), "one door only");
    assert_eq!(back_warp(&warps, "nowhere", &never, None), None);
}

/// The thin-ice drop is planned: onto a thin cell, onto a cell beside it, onto it again; a thin cell he cannot reach is passed over, a cell beside that is not thin comes first.
#[test]
fn the_thin_ice_drop_is_planned_as_on_off_on() {
    let thin = [Cell(2, 2), Cell(5, 5)];
    let reach = |c: Cell| c != Cell(2, 2) && c.0 >= 4 && c.0 <= 6 && c.1 >= 4 && c.1 <= 6;
    let steps = ice_drop_steps(&thin, &reach).unwrap();
    assert_eq!(steps.len(), 3);
    assert_eq!((steps[0], steps[2]), (Cell(5, 5), Cell(5, 5)), "on the reachable thin cell, and on it again");
    assert!(steps[1] != Cell(5, 5) && (steps[1].0 - 5).abs() + (steps[1].1 - 5).abs() == 1, "off it, to a cell beside");
    assert!(ice_drop_steps(&thin, &|_| false).is_none(), "nothing reachable: no drop");
    let two = [Cell(5, 5), Cell(5, 6)];
    let r2 = |c: Cell| c.0 == 5 && (5..=6).contains(&c.1);
    assert_eq!(ice_drop_steps(&two, &r2).unwrap(), vec![Cell(5, 5), Cell(5, 6), Cell(5, 5)], "only the other thin cell is beside it: that one");
}

#[test]
fn a_landing_place_is_no_way_up_and_a_stair_is() {
    let (app, dir) = story("pokemon_mansion_2f", spawn_of("pokemon_mansion_2f"), &[]);
    let m = app.world().resource::<Simulation>().world.map("pokemon_mansion_2f");
    assert!(!takes_him(&m, Cell(27, 17)), "the hole's landing");
    assert!(takes_him(&m, Cell(9, 14)), "a stair up");
    let _ = std::fs::remove_dir_all(dir);
}
