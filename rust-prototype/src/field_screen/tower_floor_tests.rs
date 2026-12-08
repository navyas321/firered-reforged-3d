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

/// BUG-c6e8dc85 through the way a player takes: a run is started in the lobby (ttower_startchallenge), the player walks through the lobby's own
/// warp onto the floor (so the floor's own entry script, `ttower_initfloor` with its `setobjectxyperm`s, runs for THAT run), then walks east along the
/// floor's row of the trigger cells, on the grid and in free movement, and nothing but his steps starts the floor's battle. FireRed's cells: the
/// singles trigger (10,13) with the trainer set at (15,13), the doubles triggers (9,12) and (9,13) with the trainers at (10,12) and (10,13).
#[test]
fn walking_in_from_the_lobby_and_east_along_the_row_starts_every_floors_battle() {
    use super::tower_tests::{frame, idle};
    let mut failures: Vec<String> = Vec::new();
    for (free, mode) in [false, true].into_iter().flat_map(|f| (0..4u16).map(move |m| (f, m))) {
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
        // The lobby's warp to the first floor, stepped onto from the cell beside it.
        let warp = app.world().resource::<Simulation>().world.map("trainer_tower_lobby").warps.iter().find(|w| w.map == "trainer_tower_1f").map(|w| w.at).expect("the lobby's warp to 1F");
        let what = format!("free {free} mode {mode}");
        // The cell beside the warp the player can stand on, and the key that walks him onto it.
        let (beside, toward) = [Cell(0, 1), Cell(0, -1), Cell(1, 0), Cell(-1, 0)]
            .into_iter()
            .map(|d| (Cell(warp.0 + d.0, warp.1 + d.1), Cell(-d.0, -d.1)))
            .find(|(c, _)| app.world().resource::<Simulation>().world.map("trainer_tower_lobby").terrain_walkable(*c))
            .expect("a cell beside the lobby's warp");
        let walk = |app: &mut App, key: Cell, frames: u32, until: &dyn Fn(&App) -> bool| {
            for _ in 0..frames {
                {
                    let mut sim = app.world_mut().resource_mut::<Simulation>();
                    let sim = &mut *sim;
                    if free {
                        let Simulation { game, world, free, .. } = sim;
                        free.tick(game, world, [key.0 as f32, key.1 as f32], false, false);
                    } else if !sim.game.script_locked && sim.game.pending_script.is_none() && sim.game.dialogue.is_none() {
                        sim.game.tick(&sim.world, Input { direction: Some(key), ..Default::default() });
                    }
                }
                frame(app, false);
                if until(app) {
                    return;
                }
            }
        };
        {
            let mut sim = app.world_mut().resource_mut::<Simulation>();
            let sim = &mut *sim;
            sim.game.position = beside;
            sim.game.facing = toward;
            sim.game.motion = None;
            sim.free = firered_native_prototype::free::Controller::new(&sim.game);
            sim.free_active = free;
        }
        walk(&mut app, toward, 600, &|a| a.world().resource::<Simulation>().game.map == "trainer_tower_1f");
        for _ in 0..400 {
            frame(&mut app, false);
        }
        if app.world().resource::<Simulation>().game.map != "trainer_tower_1f" {
            failures.push(format!("{what}: the lobby's warp did not bring the player to 1F"));
            continue;
        }
        let kind = kind_of(&mut app, 1);
        // The floor's row of trigger cells, from three cells west of the first one, walking east.
        {
            let mut sim = app.world_mut().resource_mut::<Simulation>();
            let sim = &mut *sim;
            sim.game.position = Cell(7, 13);
            sim.game.facing = Cell(1, 0);
            sim.game.motion = None;
            sim.game.elevation = 3;
            sim.free = firered_native_prototype::free::Controller::new(&sim.game);
            sim.free_active = free;
        }
        walk(&mut app, Cell(1, 0), 900, &|a| {
            let field = a.world().resource::<Field>();
            field.active() || field.sighting() || battle_on(a)
        });
        let mut said: Vec<String> = Vec::new();
        // The frames of the script, A on every fourth; a script that ended early is named, with what stopped it (Field::ended_because).
        for n in 0..6000u32 {
            frame(&mut app, n % 4 == 0);
            let field = app.world().resource::<Field>();
            if !field.ended_because.is_empty() {
                failures.push(format!("{what} type {kind}: the script {} ended early: {}", field.script_label, field.ended_because));
                break;
            }
            if let Some((_, pages, at)) = &app.world().resource::<Simulation>().game.dialogue {
                if let Some(line) = pages.get(*at) {
                    if said.last() != Some(line) {
                        said.push(line.clone());
                    }
                }
            }
            if battle_on(&app) || (n > 4 && idle(&app)) {
                break;
            }
        }
        let (player, found) = trainers(&app);
        if !battle_on(&app) {
            failures.push(format!("{what} type {kind}: walking east along row 13 began no battle; the player stands at {player:?}, the trainers at {found:?}; said {said:?}; idle {}", idle(&app)));
            continue;
        }
        // The singles trainer walked up beside the player's cell (FireRed: left four from (15,13), to (11,13)); the doubles trainers stand still.
        if kind != 1 && !found.iter().any(|(s, c)| s.ends_with("SinglesTrainer") && *c == Cell(11, 13)) && kind == 0 {
            failures.push(format!("{what} type {kind}: FireRed's singles trainer stands on (11,13) with the player on (10,13); here the player {player:?}, the trainers {found:?}"));
        }
    }
    assert!(failures.is_empty(), "{} failures:\n{}", failures.len(), failures.join("\n"));
}
