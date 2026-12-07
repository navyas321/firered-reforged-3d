//! The Route 5 Day Care and the Move Deleter (0.17.0) through the field's own path: the man's A press, FireRed's scripts, the team
//! screen as their chooser, and the steps the player walks. One test for each service.
use super::chooser_tests::{app_in, talk, Pick};
use super::*;
use firered_native_prototype::Cell;

const DAY_CARE_MAN: &str = "Route5_PokemonDayCare_EventScript_DaycareMan";
const MOVE_DELETER: &str = "FuchsiaCity_House3_EventScript_MoveDeleter";

fn session(app: &App) -> &Session {
    app.world().resource::<Session>()
}

/// Two cells next to the player the man's talk left standing: walking between them is the player's steps.
fn cells(app: &App) -> (Cell, Cell) {
    let sim = app.world().resource::<Simulation>();
    let map = sim.world.map(&sim.game.map);
    let here = sim.game.position;
    let beside = [Cell(1, 0), Cell(-1, 0), Cell(0, 1), Cell(0, -1)]
        .into_iter()
        .map(|d| here.offset(d))
        .find(|c| map.terrain_walkable(*c) && !map.npcs.iter().any(|n| n.at == *c))
        .expect("a cell to walk to");
    (here, beside)
}

/// The player walks `n` steps (a cell on, one frame each) from where he stands and, for an even `n`, ends there.
fn walk(app: &mut App, n: u32) {
    let (here, beside) = cells(app);
    for i in 0..n {
        app.world_mut().resource_mut::<Simulation>().game.position = if i % 2 == 0 { beside } else { here };
        app.update();
    }
}

/// Route 5's Day Care (daycare.c, data/scripts/day_care.inc): the player leaves one of two POKéMON by the man's script and the
/// chooser, walks, and takes it back. FireRed's rules: one point of experience for every step (ShouldEggHatch's first line), the
/// cost 100 and 100 for every level gained (GetDaycareCostForSelectedMon), the moves of the levels passed learned (ApplyDaycare-
/// Experience), full HP; the money comes off and the man's lines are FireRed's. Never an egg. A save without the field has none.
#[test]
fn the_day_care_raises_one_pokemon_for_the_steps_walked_and_the_fee() {
    let mut app = app_in("Route5_PokemonDayCare", &[("CHARMANDER", 5), ("PIDGEY", 5)], &[], &[]);
    let money = session(&app).state.money;
    let (charmander, growth) = (session(&app).state.party[0].species, session(&app).data.kind_row(session(&app).state.party[0].species, 0).unwrap().growth);
    let (table, start) = (session(&app).data.experience[growth].clone(), session(&app).state.party[0].experience);
    app.world_mut().resource_mut::<Session>().state.party[0].hp = 1;
    // The man asks, YES; the chooser opens, the first POKéMON; he looks after it.
    let handed = talk(&mut app, DAY_CARE_MAN, &[], Pick::Slot(0));
    // FireRed's field comes back from the party menu with FadeInFromBlack: no line of the man's is said under the black the script faded to.
    assert!(handed.dark.is_empty(), "lines said with the screen still black: {:?}", handed.dark);
    let said = handed.said;
    assert!(said.iter().any(|l| l.contains("I run the DAY-CARE service.")), "{said:?}");
    assert!(said.iter().any(|l| l.contains("Fine, I'll look after your\nCHARMANDER for a while.")), "{said:?}");
    assert!(said.iter().any(|l| l.contains("Come see me in a while.")), "{said:?}");
    let s = session(&app);
    assert_eq!(s.state.party.len(), 1, "it left the team");
    let kept = s.state.route5_day_care.as_ref().expect("the man keeps it");
    assert_eq!((kept.mon.species, kept.steps, kept.mon.experience), (charmander, 0, start));
    // The steps: enough to pass level 7 (FireRed's `>`: more than level 7's experience), an even number so the player ends where he began.
    let enough = table[7] - start + 1;
    let n = enough + enough % 2;
    walk(&mut app, n);
    assert_eq!(session(&app).state.route5_day_care.as_ref().unwrap().steps, n, "one for every step");
    // The saved game keeps it; a save made before the Day Care has no such field and loads with nothing left.
    let saved = serde_json::to_value(&session(&app).state).unwrap();
    assert!(saved.get("route5_day_care").is_some());
    let mut old = saved.clone();
    old.as_object_mut().unwrap().remove("route5_day_care");
    let old: firered_native_prototype::core::State = serde_json::from_value(old).unwrap();
    assert!(old.route5_day_care.is_none());
    // Back to the man: "grown by 2" (5 to 7), 100 + 2 x 100 owed, YES.
    let said = talk(&mut app, DAY_CARE_MAN, &[], Pick::Cancel).said;
    assert!(said.iter().any(|l| l.contains("Your CHARMANDER has grown a lot.")) && said.iter().any(|l| l.contains("it's grown by 2.")), "{said:?}");
    assert!(said.iter().any(|l| l.contains(&format!("You owe me {}300 for the return", firered_native_prototype::POKE_DOLLAR))), "{said:?}");
    assert!(said.iter().any(|l| l.contains("Thank you!")) && said.iter().any(|l| l.contains("got CHARMANDER back")), "{said:?}");
    let s = session(&app);
    assert!(s.state.route5_day_care.is_none() && s.state.party.len() == 2);
    assert_eq!(s.state.money, money - 300);
    let back = &s.state.party[1];
    assert_eq!((back.species, back.level, back.experience), (charmander, 7, start + n));
    assert_eq!(back.hp, back.stats[0], "BoxMonToMon: full HP");
    // The moves of levels 6 and 7 (the kind's own list) were learned.
    let due: Vec<u16> = s.data.level_up_moves_of(charmander, 0).iter().filter(|[l, _]| (6..=7).contains(l)).map(|[_, m]| *m).collect();
    assert!(!due.is_empty() && due.iter().all(|m| back.moves.contains(m)), "{due:?} in {:?}", back.moves);
}

/// The Move Deleter of Fuchsia (FuchsiaCity_House3's script, party_menu_specials.c): the Pokemon chosen, its HM move chosen on its
/// moves, FireRed's question YES, and the move is gone (the later ones up, their PP with them); "forgotten completely" in FireRed's
/// words. A Pokemon that knows one move is refused.
#[test]
fn the_move_deleter_takes_any_move_away_an_hm_move_too() {
    let mut app = app_in("FuchsiaCity_House3", &[("CHARMANDER", 20)], &[], &[]);
    let (cut, scratch, growl, ember) = {
        let ids = &session(&app).data.ids;
        (ids["MOVE_CUT"], ids["MOVE_SCRATCH"], ids["MOVE_GROWL"], ids["MOVE_EMBER"])
    };
    {
        let state = &mut app.world_mut().resource_mut::<Session>().state;
        state.party[0].moves = [cut, scratch, growl, ember];
        state.party[0].pp = [30, 35, 40, 25];
        state.party[0].pp_bonuses = 0b11_10_01_00;
    }
    let said = talk(&mut app, MOVE_DELETER, &[], Pick::Forget { slot: 0, move_at: Some(0) }).said;
    assert!(said.iter().any(|l| l.contains("I'm the MOVE DELETER.")), "{said:?}");
    assert!(said.iter().any(|l| l.contains("Hm! CHARMANDER's CUT?\nThat move should be forgotten?")), "{said:?}");
    assert!(said.iter().any(|l| l.contains("CHARMANDER has forgotten\nCUT completely.")) && said.iter().any(|l| l.contains("It worked to perfection!")), "{said:?}");
    let m = &session(&app).state.party[0];
    assert_eq!((m.moves, m.pp, m.pp_bonuses), ([scratch, growl, ember, 0], [35, 40, 25, 0], 0b00_11_10_01), "the rest moved up with their PP and PP Ups");
    // One move only: his refusal, nothing taken.
    app.world_mut().resource_mut::<Session>().state.party[0].moves = [ember, 0, 0, 0];
    let said = talk(&mut app, MOVE_DELETER, &[], Pick::Forget { slot: 0, move_at: Some(0) }).said;
    assert!(said.iter().any(|l| l.contains("CHARMANDER seems to know only one\nmove")), "{said:?}");
    assert_eq!(session(&app).state.party[0].moves, [ember, 0, 0, 0]);
}

const FOUR_ISLAND_WOMAN: &str = "FourIsland_PokemonDayCare_EventScript_DaycareWoman";
const FOUR_ISLAND_MAN: &str = "FourIsland_EventScript_DaycareMan";

/// SV-10: Four Island's Day Care through its two maps' own people. The woman inside (FourIsland_PokemonDayCare) takes one of two POKeMON
/// by FireRed's script and the chooser (breeding.rs's specials, unchanged), offers to raise one more and finds the player has only one
/// left; the man outside (FourIsland), on the save the woman made, says the one left is doing fine, by name. Both stand where the maps'
/// objects put them (the talk walks up to the one whose script it is).
#[test]
fn four_islands_day_care_people_keep_a_pokemon_and_report_on_it() {
    let mut inside = app_in("FourIsland_PokemonDayCare", &[("CHARMANDER", 5), ("PIDGEY", 5)], &[], &[]);
    let said = talk(&mut inside, FOUR_ISLAND_WOMAN, &[], Pick::Slot(0)).said;
    assert!(said.iter().any(|l| l.contains("Fine, we'll raise your CHARMANDER\nfor a while.")), "{said:?}");
    assert!(said.iter().any(|l| l.contains("We can raise two of your POKéMON.")), "{said:?}");
    assert!(said.iter().any(|l| l.contains("Oh? But you have just one\nPOKéMON.")), "{said:?}");
    let s = session(&inside);
    assert_eq!(s.state.party.len(), 1, "it left the team");
    let kept = s.state.day_care.mons[0].as_ref().expect("the woman keeps it");
    assert_eq!(kept.mon.species, s.data.ids["SPECIES_CHARMANDER"]);
    assert_eq!(s.state.day_care.mons.iter().flatten().count(), 1, "one in the Day Care");
    let day_care = s.state.day_care.clone();
    // The man outside, on that save.
    let mut outside = app_in("FourIsland", &[("PIDGEY", 5)], &[], &[]);
    outside.world_mut().resource_mut::<Session>().state.day_care = day_care;
    let said = talk(&mut outside, FOUR_ISLAND_MAN, &[], Pick::Cancel).said;
    assert!(said.iter().any(|l| l.contains("Your CHARMANDER's doing fine.")), "{said:?}");
    // Nobody left with him: he is the DAY-CARE MAN and sends the player to his wife.
    let mut empty = app_in("FourIsland", &[("PIDGEY", 5)], &[], &[]);
    let said = talk(&mut empty, FOUR_ISLAND_MAN, &[], Pick::Cancel).said;
    assert!(said.iter().any(|l| l.contains("I'm the DAY-CARE MAN.")), "{said:?}");
}
