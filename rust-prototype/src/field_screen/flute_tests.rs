//! The POKe FLUTE and the sleeping SNORLAX (0.15.0 R-7) through the field's own path: the script, the battle it starts with
//! `setwildbattle` and `dowildbattle`, and what the end of that battle leaves (data/maps/Route12/scripts.inc 13-46).
use super::tower_tests::{battle_on, end_battle, flag, frame, raw_npcs, rig, settle, start, var};
use super::*;
use firered_native_prototype::Cell;

const FLAG_HIDE_ROUTE_12_SNORLAX: u16 = 0x54;
const FLAG_GOT_POKE_FLUTE: u16 = 0x23D;
const FLAG_SYS_SPECIAL_WILD_BATTLE: u16 = 0x807;

/// The two sleepers (data/maps/Route12 and Route16 scripts.inc): the map, the script, the flag that hides it.
const ROUTE12: (&str, &str, u16) = ("route12", "Route12_EventScript_Snorlax", FLAG_HIDE_ROUTE_12_SNORLAX);
const ROUTE16: (&str, &str, u16) = ("route16", "Route16_EventScript_Snorlax", 0x80);

/// The game on the SNORLAX's map with the player below it, facing it; the FLUTE is in the hand when `flute`.
fn sleeper(which: (&str, &str, u16), flute: bool) -> (App, firered_native_prototype::TestPath, Cell) {
    let (map, script, _) = which;
    let at = raw_npcs(map).into_iter().find(|(s, _)| s == script).expect("the SNORLAX sleeps on its route").1;
    let (mut app, dir) = rig(map, Cell(at.0, at.1 + 1), false, &[]);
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

fn route12(flute: bool) -> (App, firered_native_prototype::TestPath, Cell) {
    sleeper(ROUTE12, flute)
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

fn present(app: &App, script: &str) -> bool {
    app.world().resource::<Field>().actors.actors.iter().any(|a| a.object.script == script && a.present)
}

/// field_fadetransition.c FieldCB_ContinueScript: after a battle the script goes on only when the field has faded in from black, so no box
/// and no letter of its next words stands while the screen is still dark (BUG-5e1a7c65: BLUE's "I heard" was typed in the dark).
#[test]
fn a_script_says_nothing_after_a_battle_until_the_field_has_faded_in() {
    let (mut app, dir, _) = sleeper(ROUTE12, true);
    app.init_resource::<super::super::battle_director::Director>();
    start(&mut app, ROUTE12.1);
    let mut said = Vec::new();
    answer_yes(&mut app, &mut said);
    assert!(battle_on(&app), "the battle begins: {said:?}");
    end_battle(&mut app, 0);
    app.world_mut().resource_mut::<super::super::battle_director::Director>().set_returning(true);
    for n in 0..90 {
        frame(&mut app, n % 4 == 0);
        let words = &app.world().resource::<Simulation>().game.dialogue;
        assert!(words.is_none(), "picture {n} of the fade: {words:?}");
    }
    app.world_mut().resource_mut::<super::super::battle_director::Director>().set_returning(false);
    let mut after = Vec::new();
    settle(&mut app, &mut after);
    assert!(after.iter().any(|l| l.contains("calmed down")), "the fade over, the script goes on: {after:?}");
    let _ = std::fs::remove_dir_all(dir);
}

/// Rule 1 (Route12_EventScript_SnorlaxNoPokeFlute): without the FLUTE the SNORLAX only gives its line and stays.
#[test]
fn without_the_flute_the_snorlax_gives_its_line_and_stays() {
    for which in [ROUTE12, ROUTE16] {
        let (mut app, dir, _) = sleeper(which, false);
        assert!(present(&app, which.1), "{}: the SNORLAX sleeps there", which.0);
        start(&mut app, which.1);
        let mut said = Vec::new();
        settle(&mut app, &mut said);
        assert!(!battle_on(&app), "{said:?}");
        assert!(said.iter().any(|l| l.contains("sprawled out")), "{}: {said:?}", which.0);
        assert!(present(&app, which.1) && !flag(&app, which.2), "{}", which.0);
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// Rules 2 and 3 (dowildbattle, GetBattleOutcome, Route12_OnResume and Route16_OnResume): with the FLUTE and YES the battle starts, a
/// SNORLAX at level 30; after a win, a run or a catch it is gone and its flag set; a win or a run says "calmed down", a catch does
/// not. Both sleepers, the same way through the script.
#[test]
fn with_the_flute_the_snorlax_battle_starts_and_the_snorlax_is_gone_whatever_the_result() {
    for which in [ROUTE12, ROUTE16] {
        for (how, outcome, calmed) in [("win", 1u16, true), ("run", 4, true), ("catch", 7, false)] {
            let (mut app, dir, _) = sleeper(which, true);
            start(&mut app, which.1);
            let mut said = Vec::new();
            answer_yes(&mut app, &mut said);
            assert!(battle_on(&app), "{} {how}: the battle begins: {said:?} / {:?}", which.0, app.world().resource::<Session>().error);
            {
                let screen = app.world().resource::<super::super::battle_screen::Screen>();
                assert_eq!((screen.battle.mons[1].species.as_str(), screen.battle.mons[1].level), ("Snorlax", 30), "{} {how}", which.0);
            }
            assert!(said.iter().any(|l| l.contains("POKé FLUTE")), "{} {how}: {said:?}", which.0);
            assert!(flag(&app, FLAG_SYS_SPECIAL_WILD_BATTLE), "{} {how}", which.0);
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
            assert_eq!(var(&app, 0x800d), outcome, "{} {how}: GetBattleOutcome", which.0);
            assert!(!flag(&app, FLAG_SYS_SPECIAL_WILD_BATTLE), "{} {how}: the script cleared the flag", which.0);
            assert!(!present(&app, which.1), "{} {how}: the SNORLAX is gone", which.0);
            assert!(flag(&app, which.2), "{} {how}: its flag is set", which.0);
            assert_eq!(after.iter().any(|l| l.contains("calmed down")), calmed, "{} {how}: {after:?}", which.0);
            let _ = std::fs::remove_dir_all(dir);
        }
    }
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
    app.edit_schedule(Update, |s| {
        s.set_executor_kind(bevy::ecs::schedule::ExecutorKind::SingleThreaded);
    });
    super::super::sound_device::take_asked_here();
    app.world_mut().resource_mut::<Session>().state.events.flag_set(FLAG_WORLD_MAP_PALLET_TOWN);
    let world = app.world().resource::<Simulation>().world.clone();
    assert!(town_map::allows_fly(&world, "route12"), "a route allows FLY");
    let flag = |id: u16| app.world().resource::<Session>().state.events.flag_get(id);
    assert_eq!(town_map::fly_destination(&world, "MAPSEC_PALLET_TOWN", "MAPSEC_VIRIDIAN_CITY", flag), Err(Refusal::NotVisited), "VIRIDIAN CITY is not visited");
    let dest = town_map::fly_destination(&world, "MAPSEC_PALLET_TOWN", "MAPSEC_PALLET_TOWN", flag).expect("PALLET TOWN is visited");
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
        field.fx = Some(FieldMoveFx::flying(0, species, move_id, target));
        field.dig = Some(dest.clone());
        app.world_mut().resource_mut::<Simulation>().game.script_locked = true;
    }
    // The scene: the Pokemon comes out and stays, takes RED up and away (the lift passes the top of the screen), the warp, and down again.
    let (mut high, mut bird_seen) = (0f32, false);
    for _ in 0..3000 {
        frame(&mut app, false);
        high = high.max(app.world().resource::<EscapeScene>().lift);
        bird_seen |= app.world().resource::<Field>().fx.as_ref().is_some_and(|fx| fx.flying && fx.bird.is_some_and(|h| h > 5.));
        if app.world().resource::<Simulation>().game.map == "pallet" {
            break;
        }
    }
    for _ in 0..400 {
        frame(&mut app, false);
        high = high.max(app.world().resource::<EscapeScene>().lift);
    }
    assert!(high > 10. && bird_seen, "RED was carried up and away: highest lift {high}, bird seen {bird_seen}");
    let asked = super::super::sound_device::take_asked_here();
    assert_eq!(asked.iter().filter(|h| **h == "fly.out").count(), 1, "the take-off is heard once: {asked:?}");
    assert!(app.world().resource::<Field>().fx.is_none(), "the Pokemon is gone when the scene is over");
    assert!(!app.world().resource::<Simulation>().game.script_locked, "RED is free once he has landed");
    let sim = app.world().resource::<Simulation>();
    assert_eq!((sim.game.map.as_str(), sim.game.position), ("pallet", Cell(6, 8)), "{:?}", app.world().resource::<Session>().error);
    let _ = std::fs::remove_dir_all(dir);
}
