//! The POKe FLUTE and the sleeping SNORLAX (0.15.0 R-7) through the field's own path: the script, the battle it starts with
//! `setwildbattle` and `dowildbattle`, and what the end of that battle leaves (data/maps/Route12/scripts.inc 13-46).
use super::tower_tests::{battle_on, end_battle, flag, frame, raw_npcs, rig, settle, start, var};
use super::*;
use firered_native_prototype::Cell;

const FLAG_HIDE_ROUTE_12_SNORLAX: u16 = 0x54;
const FLAG_GOT_POKE_FLUTE: u16 = 0x23D;
const FLAG_WOKE_UP_ROUTE_12_SNORLAX: u16 = 0x253;
const FLAG_SYS_SPECIAL_WILD_BATTLE: u16 = 0x807;

const SCRIPT: &str = "Route12_EventScript_Snorlax";

/// The game on Route 12 with the player below the SNORLAX, facing it; the FLUTE is in the hand when `flute`.
fn route12(flute: bool) -> (App, std::path::PathBuf, Cell) {
    let at = raw_npcs("route12").into_iter().find(|(s, _)| s == SCRIPT).expect("the SNORLAX sleeps on Route 12").1;
    let (mut app, dir) = rig("route12", Cell(at.0, at.1 + 1), false, &[]);
    // The fanfare the script waits for runs on the sound player's clock.
    app.add_systems(Update, super::super::sound_device::advance.before(update));
    if flute {
        app.world_mut().resource_mut::<Session>().state.events.flag_set(FLAG_GOT_POKE_FLUTE);
    }
    {
        let mut sim = app.world_mut().resource_mut::<Simulation>();
        sim.game.facing = Cell(0, -1);
    }
    (app, dir, at)
}

/// The player answers the YES/NO box with YES (VAR_RESULT 1) and the script goes on to its end or a battle.
fn answer_yes(app: &mut App, said: &mut Vec<String>) {
    for n in 0..600u32 {
        if app.world().resource::<Field>().waiting_on().contains("YesNo") {
            break;
        }
        frame(app, n % 4 == 0);
        if let Some((_, pages, at)) = &app.world().resource::<Simulation>().game.dialogue {
            if let Some(line) = pages.get(*at) {
                if said.last() != Some(line) {
                    said.push(line.clone());
                }
            }
        }
    }
    assert!(app.world().resource::<Field>().waiting_on().contains("YesNo"), "{said:?}");
    app.world_mut().resource_mut::<Field>().answer_choice(1, true);
    settle(app, said);
}

fn present(app: &App) -> bool {
    app.world().resource::<Field>().actors.actors.iter().any(|a| a.object.script == SCRIPT && a.present)
}

/// Rule 1 (Route12_EventScript_SnorlaxNoPokeFlute): without the FLUTE the SNORLAX only gives its line and stays.
#[test]
fn without_the_flute_the_snorlax_gives_its_line_and_stays() {
    let (mut app, dir, _) = route12(false);
    assert!(present(&app), "the SNORLAX sleeps there");
    start(&mut app, SCRIPT);
    let mut said = Vec::new();
    settle(&mut app, &mut said);
    assert!(!battle_on(&app), "{said:?}");
    assert!(said.iter().any(|l| l.contains("sprawled out")), "{said:?}");
    assert!(present(&app) && !flag(&app, FLAG_HIDE_ROUTE_12_SNORLAX));
    let _ = std::fs::remove_dir_all(dir);
}

/// Rules 2 and 3 (dowildbattle, GetBattleOutcome, Route12_OnResume): with the FLUTE and YES the battle starts, a SNORLAX at
/// level 30; after a win, a run or a catch it is gone and its flag set; a win or a run says "calmed down", a catch does not.
#[test]
fn with_the_flute_the_snorlax_battle_starts_and_the_snorlax_is_gone_whatever_the_result() {
    for (how, outcome, calmed) in [("win", 1u16, true), ("run", 4, true), ("catch", 7, false)] {
        let (mut app, dir, _) = route12(true);
        start(&mut app, SCRIPT);
        let mut said = Vec::new();
        answer_yes(&mut app, &mut said);
        assert!(battle_on(&app), "{how}: the battle begins: {said:?} / {:?}", app.world().resource::<Session>().error);
        {
            let screen = app.world().resource::<super::super::battle_screen::Screen>();
            assert_eq!((screen.battle.mons[1].species.as_str(), screen.battle.mons[1].level), ("Snorlax", 30), "{how}");
        }
        assert!(said.iter().any(|l| l.contains("POKé FLUTE")), "{how}: {said:?}");
        assert!(flag(&app, FLAG_SYS_SPECIAL_WILD_BATTLE) && flag(&app, FLAG_WOKE_UP_ROUTE_12_SNORLAX));
        match how {
            "win" => end_battle(&mut app, 0),
            "run" => end_battle(&mut app, 2),
            _ => {
                let mut screen = app.world_mut().resource_mut::<super::super::battle_screen::Screen>();
                screen.battle.caught = true;
                screen.battle.winner = Some(0);
                screen.active = false;
            }
        }
        let mut after = Vec::new();
        settle(&mut app, &mut after);
        assert_eq!(var(&app, 0x800d), outcome, "{how}: GetBattleOutcome");
        assert!(!flag(&app, FLAG_SYS_SPECIAL_WILD_BATTLE), "{how}: the script cleared the flag");
        assert!(!present(&app), "{how}: the SNORLAX is gone");
        assert!(flag(&app, FLAG_HIDE_ROUTE_12_SNORLAX), "{how}: its flag is set");
        assert_eq!(after.iter().any(|l| l.contains("calmed down")), calmed, "{how}: {after:?}");
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// The run of frames also leaves the game idle: a few more frames change nothing.
#[test]
fn the_game_is_idle_after_the_snorlax() {
    let (mut app, dir, _) = route12(true);
    start(&mut app, SCRIPT);
    let mut said = Vec::new();
    answer_yes(&mut app, &mut said);
    end_battle(&mut app, 0);
    settle(&mut app, &mut said);
    for _ in 0..30 {
        frame(&mut app, false);
    }
    assert!(app.world().resource::<Session>().error.is_empty(), "{:?}", app.world().resource::<Session>().error);
    let _ = std::fs::remove_dir_all(dir);
}

const FLAG_WORLD_MAP_PALLET_TOWN: u16 = 0x890;

/// R-8 (Task_FlyMap case 4, SetFlyWarpDestination, Task_UseFly): FLY to a visited town takes the player to the town's heal
/// location cell (Pallet Town's is (6, 8), heal_locations.json) through the same scene as DIG; a town not visited is refused
/// and nothing starts.
#[test]
fn fly_lands_on_the_heal_location_of_a_visited_town_and_refuses_an_unvisited_one() {
    use super::super::escape_scene::{EscapeScene, PlayerLift, drive};
    use firered_native_prototype::town_map::{self, Refusal};
    let (mut app, dir, _) = route12(false);
    app.init_resource::<EscapeScene>().init_resource::<PlayerLift>().add_systems(Update, drive);
    app.world_mut().resource_mut::<Session>().state.events.flag_set(FLAG_WORLD_MAP_PALLET_TOWN);
    let world = app.world().resource::<Simulation>().world.clone();
    assert!(town_map::allows_fly(&world, "route12"), "a route allows FLY");
    let flag = |id: u16| app.world().resource::<Session>().state.events.flag_get(id);
    assert_eq!(town_map::fly_destination(&world, "MAPSEC_VIRIDIAN_CITY", flag), Err(Refusal::NotVisited), "VIRIDIAN CITY is not visited");
    let dest = town_map::fly_destination(&world, "MAPSEC_PALLET_TOWN", flag).expect("PALLET TOWN is visited");
    assert_eq!((dest.map.as_str(), dest.cell), ("pallet", Cell(6, 8)));
    // What the town map screen does on A: the Pokemon's scene, then the escape effect to the destination.
    {
        let move_id = app.world().resource::<Session>().data.ids["MOVE_FLY"];
        let species = app.world().resource::<Session>().state.party[0].species;
        let target = {
            let g = &app.world().resource::<Simulation>().game;
            g.position.offset(g.facing)
        };
        let mut field = app.world_mut().resource_mut::<Field>();
        field.fx = Some(FieldMoveFx::new(0, species, move_id, target));
        field.dig = Some(dest.clone());
        app.world_mut().resource_mut::<Simulation>().game.script_locked = true;
    }
    for _ in 0..3000 {
        frame(&mut app, false);
        if app.world().resource::<Simulation>().game.map == "pallet" {
            break;
        }
    }
    for _ in 0..200 {
        frame(&mut app, false);
    }
    let sim = app.world().resource::<Simulation>();
    assert_eq!((sim.game.map.as_str(), sim.game.position), ("pallet", Cell(6, 8)), "{:?}", app.world().resource::<Session>().error);
    let _ = std::fs::remove_dir_all(dir);
}
