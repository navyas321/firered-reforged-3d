//! The Trainer Tower's floors (0.19.0, BUG-c6e8dc85) through the field's own path: the player steps on the floor's trigger cell, FireRed's
//! trigger script runs (the "!", the trainer's walk-up, the speech) and the floor's battle begins. One test over the 8 floors and 4 modes.
use super::tower_tests::{at, battle_on, end_battle, rig, settle, start};
use super::*;
use firered_native_prototype::{
    core::{OtId, Pokemon},
    trainer_tower as tower, Cell,
};

/// FireRed's trigger scripts and cells of every floor (TrainerTower_N map.json): the single and knockout trigger, the two double triggers.
const SINGLE: (&str, Cell) = ("TrainerTower_EventScript_SingleBattleTrigger", Cell(10, 13));
const DOUBLE_TOP: (&str, Cell) = ("TrainerTower_EventScript_DoubleBattleTriggerTop", Cell(9, 12));
const DOUBLE_BOTTOM: (&str, Cell) = ("TrainerTower_EventScript_DoubleBattleTriggerBottom", Cell(9, 13));

/// A floor with the lobby's start of a run in `mode` made, the player on `cell`, two Pokemon in the team (the double floors need them).
fn fresh(map: &str, cell: Cell, mode: u16) -> App {
    let (mut app, _dir) = rig(map, cell, false, &[]);
    let mut session = app.world_mut().resource_mut::<Session>();
    let Session { data, state, .. } = &mut *session;
    let id = state.trainer_id;
    let mon = Pokemon::create(data, &mut state.rng, 4, 60, 31, Some(0), OtId::Player, id).unwrap();
    state.party.push(mon);
    let env = tower::Env { data, sets: tower::sets(), ec: tower::easy_chat() };
    tower::call(&env, state, tower::Call { func: tower::func::START_CHALLENGE, arg5: mode, ..tower::Call::default() }).unwrap();
    drop(session);
    app
}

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
        .filter(|a| a.present && a.object.script.starts_with("TrainerTower_EventScript_") && a.object.script.ends_with("Trainer"))
        .map(|a| (a.object.script.clone(), a.at))
        .collect();
    (player, found)
}

/// On each of the 8 floors, in each of the 4 modes, the trigger the floor's challenge type uses (single and knockout: the single trigger; double:
/// the top and the bottom one) starts the battle; for a single or a knockout floor the trainer that walked up stands beside the player (FireRed's
/// walk is four cells left of its own cell for the singles trainer, two up for the knockout one) and the battle began only then.
#[test]
fn every_floor_of_every_mode_walks_its_trainer_up_and_starts_the_battle() {
    let mut failures: Vec<String> = Vec::new();
    // The grid walk and free movement (the game's default): the player steps on the trigger either way.
    for (floor, free) in (1..=8u16).flat_map(|f| [(f, false), (f, true)]) {
        let map = format!("trainer_tower_{floor}f");
        for mode in 0..4u16 {
            let kind = kind_of(&mut fresh(&map, SINGLE.1, mode), floor);
            let triggers: Vec<(&str, Cell)> = if kind == 1 { vec![DOUBLE_TOP, DOUBLE_BOTTOM] } else { vec![SINGLE] };
            for (label, cell) in triggers {
                let mut app = fresh(&map, cell, mode);
                at(&mut app, cell);
                if free {
                    let mut sim = app.world_mut().resource_mut::<Simulation>();
                    let sim = &mut *sim;
                    sim.free_active = true;
                    sim.free = firered_native_prototype::free::Controller::new(&sim.game);
                }
                start(&mut app, label);
                let mut said = Vec::new();
                settle(&mut app, &mut said);
                let (player, found) = trainers(&app);
                let what = format!("floor {floor} free {free} mode {mode} type {kind} {label}");
                if !battle_on(&app) {
                    failures.push(format!("{what}: no battle began; the trainers stand at {found:?}, the player at {player:?}; said {said:?}"));
                    continue;
                }
                // FireRed's own cells (TrainerTower_N map.json and trainer_tower.inc): the singles trainer walks left four (TrainerTower_Movement_
                // SingleTrainerApproach runs on into the two labels after it), the knockout ones walk up two (the trainer at the bottom), down two (the
                // first doubles trainer: floor 1 has it at (11,10), the others at (10,10)) and left three (the singles trainer).
                let expect: Vec<(&str, Cell)> = match kind {
                    0 => vec![("SinglesTrainer", Cell(11, 13))],
                    2 => vec![("KnockoutTrainer", Cell(10, 14)), ("DoublesTrainer1", if floor == 1 { Cell(11, 12) } else { Cell(10, 12) }), ("SinglesTrainer", Cell(12, 13))],
                    _ => vec![],
                };
                for (i, (who, cell)) in expect.iter().enumerate() {
                    let (_, found) = trainers(&app);
                    if !found.iter().any(|(script, c)| script.ends_with(who) && c == cell) {
                        failures.push(format!("{what}: battle {}: FireRed's {who} stands on {cell:?}; here {found:?}", i + 1));
                    }
                    if i + 1 < expect.len() {
                        end_battle(&mut app, 0);
                        settle(&mut app, &mut said);
                        if !battle_on(&app) {
                            failures.push(format!("{what}: no battle {} followed; said {said:?}", i + 2));
                            break;
                        }
                    }
                }
            }
        }
    }
    assert!(failures.is_empty(), "{} failures:\n{}", failures.len(), failures.join("\n"));
}
