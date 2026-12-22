//! The Route 5 Day Care and the Move Deleter (0.17.0) through the field's own path: the man's A press, FireRed's scripts, the team
//! screen as their chooser, and the steps the player walks. One test for each service.
use super::chooser_tests::{app_in, run_script, talk, Pick};
use super::*;
use crate::evolution_screen::Evolution;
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

/// BUG-49dc8ade (C04 at Four Island): the egg came due and EventScript_EggHatch's "Huh?" waited for A while the play test's walk pressed only its arrows, for
/// 40000 frames. With the walk's own key choice, from its own counter, the script goes past the message to the hatch scene.
#[test]
fn the_play_tests_walk_to_the_hatching_answers_the_message_that_holds_the_player() {
    use crate::ride_smoke::{hatch_walk_key, EGG_COUNTER_AT_START, EGG_STEPS_LEFT};
    let mut app = app_in("Route5_PokemonDayCare", &[("PIDGEY", 5)], &[], &[]);
    let pidgey = session(&app).data.ids["SPECIES_PIDGEY"];
    {
        let Session { data, state, .. } = &mut *app.world_mut().resource_mut::<Session>();
        let mut egg = firered_native_prototype::core::Pokemon::create_form(data, &mut state.rng, pidgey, 0, 5, 32, Some(0x1234_0777), firered_native_prototype::core::OtId::Player, state.trainer_id).unwrap();
        egg.is_egg = true;
        egg.hp = 0;
        egg.friendship = 0;
        state.party.push(egg);
        state.day_care.step_counter = EGG_COUNTER_AT_START;
    }
    walk(&mut app, u32::from(EGG_STEPS_LEFT));
    app.update();      // the script asked for on the last step is started on the next frame
    assert_eq!(app.world().resource::<Field>().script_label, "EventScript_EggHatch", "the walk started the hatch script");
    for t in 1..1200 {
        app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(17));
        let game = &app.world().resource::<Simulation>().game;
        let held = game.dialogue.is_some() || game.script_locked || game.pending_script.is_some();
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.reset_all();
        if let Some(key) = hatch_walk_key(t, held) {
            keys.press(key);
        }
        app.update();
        if app.world().resource::<Evolution>().hatch.is_some() {
            break;
        }
    }
    assert!(app.world().resource::<Evolution>().hatch.is_some(), "the hatch scene was started");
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

// ---- Taking the Pokemon back (owner's question 12-21: "does the day care not work?"): the paths the first test does not walk. ----

/// The whole of what the game keeps about a party, the Day Care slot and the purse, as the save would write it: two states with the same value are
/// the same game for these tests.
fn kept_state(app: &App) -> (serde_json::Value, serde_json::Value, u32) {
    let s = &session(app).state;
    (serde_json::to_value(&s.party).unwrap(), serde_json::to_value(&s.route5_day_care).unwrap(), s.money)
}

/// Leaves slot 0 with the man (the ordinary talk), then gives the Pokemon the steps that take it past level 7 (cost 100 + 2 x 100 = 300).
/// Returns that cost.
fn leave_charmander_for_two_levels(app: &mut App) -> u32 {
    talk(app, DAY_CARE_MAN, &[], Pick::Slot(0));
    let s = &mut app.world_mut().resource_mut::<Session>();
    let growth = s.data.kind_row(s.state.route5_day_care.as_ref().unwrap().mon.species, 0).unwrap().growth;
    let (need, start) = (s.data.experience[growth][7], s.state.route5_day_care.as_ref().unwrap().mon.experience);
    s.state.route5_day_care.as_mut().unwrap().steps = need - start + 1;
    300
}

/// FireRed's Route5_PokemonDayCare_EventScript_TryRetrieveMon: a full team is refused FIRST ("no room"), before the money is asked, and
/// nothing changes (the Pokemon stays with the man, with its steps; the money stays). With a place made, the same talk gives it back.
#[test]
fn taking_it_back_with_a_full_team_is_refused_and_changes_nothing() {
    let mut app = app_in("Route5_PokemonDayCare", &[("CHARMANDER", 5), ("PIDGEY", 5)], &[], &[]);
    leave_charmander_for_two_levels(&mut app);
    {
        let state = &mut app.world_mut().resource_mut::<Session>().state;
        let filler = state.party[0].clone();
        while state.party.len() < 6 {
            state.party.push(filler.clone());
        }
        state.money = 100_000; // plenty: the refusal is about the room, not the purse
    }
    let before = kept_state(&app);
    let said = talk(&mut app, DAY_CARE_MAN, &[], Pick::Cancel).said;
    assert!(said.iter().any(|l| l.contains("You can't take this POKéMON back\nif you've got no room for it.")), "{said:?}");
    assert!(!said.iter().any(|l| l.contains("Thank you!")), "{said:?}");
    assert_eq!(kept_state(&app), before, "party, the man's Pokemon and its steps, and the money are as they were");
    assert_eq!(session(&app).state.party.len(), 6);
    // A place made: the same talk gives it back.
    app.world_mut().resource_mut::<Session>().state.party.pop();
    let said = talk(&mut app, DAY_CARE_MAN, &[], Pick::Cancel).said;
    assert!(said.iter().any(|l| l.contains("Thank you!")), "{said:?}");
    let s = session(&app);
    assert!(s.state.route5_day_care.is_none() && s.state.party.len() == 6, "back in the sixth place");
    assert_eq!(s.state.party[5].species, s.data.ids["SPECIES_CHARMANDER"]);
    assert_eq!(s.state.money, 100_000 - 300);
}

/// Route5_PokemonDayCare_EventScript_TryRetrieveMon, the money: one short of the fee ("You don't have enough money.") changes nothing;
/// exactly the fee takes it back and leaves nothing in the purse. The fee is 100 + 100 for every level gained.
#[test]
fn taking_it_back_needs_the_whole_fee_and_a_refusal_changes_nothing() {
    let mut app = app_in("Route5_PokemonDayCare", &[("CHARMANDER", 5), ("PIDGEY", 5)], &[], &[]);
    let fee = leave_charmander_for_two_levels(&mut app);
    app.world_mut().resource_mut::<Session>().state.money = fee - 1;
    let before = kept_state(&app);
    let said = talk(&mut app, DAY_CARE_MAN, &[], Pick::Cancel).said;
    assert!(said.iter().any(|l| l.contains(&format!("You owe me {}{fee} for the return", firered_native_prototype::POKE_DOLLAR))), "{said:?}");
    assert!(said.iter().any(|l| l.contains("You don't have enough money.")), "{said:?}");
    assert!(!said.iter().any(|l| l.contains("Thank you!")), "{said:?}");
    assert_eq!(kept_state(&app), before, "one short: nothing moved, nothing charged");
    app.world_mut().resource_mut::<Session>().state.money = fee;
    let said = talk(&mut app, DAY_CARE_MAN, &[], Pick::Cancel).said;
    assert!(said.iter().any(|l| l.contains("Thank you!")), "{said:?}");
    let s = session(&app);
    assert!(s.state.route5_day_care.is_none());
    assert_eq!((s.state.money, s.state.party.len()), (0, 2), "exactly the fee, taken whole");
    assert_eq!(s.state.party[1].level, 7);
}

/// It is the SAME Pokemon that comes back: its name, who it is (personality, trainer, IVs, EVs), what it holds, how it likes the player and its
/// ball are what went in; only the level, experience, stats, moves and HP are the stay's. With no steps walked the man says it must stay longer
/// and asks the base 100; the level and experience are the same, and the Pokemon comes out with full HP.
#[test]
fn the_pokemon_that_comes_back_is_the_one_that_went_in() {
    let mut app = app_in("Route5_PokemonDayCare", &[("CHARMANDER", 5), ("PIDGEY", 5)], &[], &[]);
    let potion = session(&app).data.ids["ITEM_POTION"];
    {
        let m = &mut app.world_mut().resource_mut::<Session>().state.party[0];
        m.nickname = Some("EMBER".into());
        m.held_item = potion;
        m.friendship = 123;
        m.evs = [1, 2, 3, 4, 5, 6];
        m.hp = 1;
    }
    let ident = |m: &firered_native_prototype::core::Pokemon| {
        let v = serde_json::to_value(m).unwrap();
        ["species", "personality", "ot_id", "ivs", "evs", "held_item", "friendship", "ability_num", "poke_ball", "nickname", "ot_name"].map(|k| v.get(k).cloned())
    };
    let went_in = ident(&session(&app).state.party[0]);
    let (level, exp) = (session(&app).state.party[0].level, session(&app).state.party[0].experience);
    let money = session(&app).state.money;
    talk(&mut app, DAY_CARE_MAN, &[], Pick::Slot(0));
    let said = talk(&mut app, DAY_CARE_MAN, &[], Pick::Cancel).said;
    assert!(said.iter().any(|l| l.contains("needs to spend\nsome more time with me.")), "{said:?}");
    let s = session(&app);
    assert_eq!(s.state.money, money - 100, "the base fee only");
    let back = &s.state.party[1];
    assert_eq!(ident(back), went_in, "the same Pokemon");
    assert_eq!((back.level, back.experience), (level, exp), "no steps, no growth");
    assert_eq!(back.hp, back.stats[0], "full HP");
}

/// The talk starts only from where FireRed's A press reaches the man: on the cell in front of him, facing him. One cell off, on a corner of
/// his cell, nothing is said, whichever way the player faces; the same holds for every person in the game (Game::interact asks the cell in
/// FRONT of the player). This is why the 12-18 check's talk did not start: the player was one cell west of that cell.
#[test]
fn the_mans_talk_starts_from_the_cell_in_front_of_him_and_not_from_one_cell_off() {
    let app = app_in("Route5_PokemonDayCare", &[("CHARMANDER", 5), ("PIDGEY", 5)], &[], &[]);
    let mut sim_game_world = {
        let sim = app.world().resource::<Simulation>();
        (sim.game.clone(), sim.world.clone())
    };
    let (game, world) = (&mut sim_game_world.0, &sim_game_world.1);
    let man = world.map(&game.map).npcs.iter().find(|n| n.script == DAY_CARE_MAN).unwrap().at;
    let front = man.offset(Cell(0, 1));
    assert!(world.map(&game.map).terrain_walkable(front), "the cell in front of the man is open floor");
    let mut starts = |at: Cell, facing: Cell| {
        game.position = at;
        game.facing = facing;
        game.pending_script = None;
        game.script_locked = false;
        game.interact(world);
        game.pending_script.as_ref().map(|s| s.0.clone())
    };
    assert_eq!(starts(front, Cell(0, -1)).as_deref(), Some(DAY_CARE_MAN), "in front of him, facing him");
    assert_eq!(starts(front, Cell(0, 1)), None, "in front of him, facing away");
    for (off, facing) in [(Cell(-1, 1), Cell(0, -1)), (Cell(1, 1), Cell(0, -1)), (Cell(-1, 1), Cell(1, 0)), (Cell(1, 1), Cell(-1, 0)), (Cell(-1, 0), Cell(0, -1))] {
        assert_eq!(starts(man.offset(off), facing), None, "one cell off ({off:?}) facing {facing:?}: no talk");
    }
}

/// The same in the owner's free movement: A reaches a person within 1.3 cells and in front (Controller::interact). In front of the man it talks;
/// on the corner cell one west of there (distance 1.41) it does not, even facing him.
#[test]
fn in_free_movement_the_talk_starts_in_front_of_the_man_and_not_a_cell_off() {
    let app = app_in("Route5_PokemonDayCare", &[("CHARMANDER", 5), ("PIDGEY", 5)], &[], &[]);
    let (mut game, world) = {
        let sim = app.world().resource::<Simulation>();
        (sim.game.clone(), sim.world.clone())
    };
    let man = world.map(&game.map).npcs.iter().find(|n| n.script == DAY_CARE_MAN).unwrap().at;
    let mut pressed = |at: [f32; 2], toward: [f32; 2]| {
        game.pending_script = None;
        game.script_locked = false;
        game.dialogue = None;
        let mut c = firered_native_prototype::free::Controller::new(&game);
        c.position = at;
        c.yaw = toward[0].atan2(toward[1]);
        game.position = Cell(at[0].round() as i32, at[1].round() as i32);
        c.tick(&mut game, &world, [0., 0.], false, true);
        game.pending_script.as_ref().map(|s| s.0.clone())
    };
    let (mx, my) = (man.0 as f32, man.1 as f32);
    assert_eq!(pressed([mx, my + 1.], [0., -1.]).as_deref(), Some(DAY_CARE_MAN), "in front of him, facing him");
    assert_eq!(pressed([mx - 1., my + 1.], [1., -1.]), None, "one cell west of there, facing him: too far");
    assert_eq!(pressed([mx - 1., my + 1.], [0., -1.]), None, "one cell west of there, facing north");
}

/// Four Island's Day Care, the woman's script (FourIsland_PokemonDayCare_EventScript_DaycareWoman, TryRetrieveMon): taking one back through her
/// talk (NO to "raise one more", YES to "take your POKéMON back", YES to the cost) returns it grown, charges 100 + 100 per level and empties
/// the slot; a full team ("Your POKéMON party is full") and a short purse ("You don't have enough money") change nothing.
#[test]
fn four_islands_woman_gives_the_pokemon_back_and_refuses_a_full_team_and_a_short_purse() {
    let mut app = app_in("FourIsland_PokemonDayCare", &[("CHARMANDER", 5), ("PIDGEY", 5)], &[], &[]);
    // The game as played (main.rs play_the_story): the map's scenes are on, as her walk to fetch the Pokemon needs.
    app.world_mut().resource_mut::<Preferences>().actor_scenes = true;
    talk(&mut app, FOUR_ISLAND_WOMAN, &[], Pick::Slot(0));
    let fee = {
        let s = &mut app.world_mut().resource_mut::<Session>();
        let kept = s.state.day_care.mons[0].as_mut().expect("the woman keeps it");
        kept.steps = 2000;
        let kept = s.state.day_care.mons[0].as_ref().unwrap();
        firered_native_prototype::day_care::cost(firered_native_prototype::day_care::levels_gained(&s.data, kept).unwrap())
    };
    assert!(fee > 100, "the steps made levels: {fee}");
    let answers = [0, 1, 1];
    // A full team.
    {
        let state = &mut app.world_mut().resource_mut::<Session>().state;
        state.party.push(state.party[0].clone());
        while state.party.len() < 6 {
            state.party.push(state.party[0].clone());
        }
        state.money = 1_000_000;
    }
    let snapshot = |app: &App| {
        let s = &session(app).state;
        (serde_json::to_value(&s.party).unwrap(), serde_json::to_value(&s.day_care).unwrap(), s.money)
    };
    let before = snapshot(&app);
    let said = talk(&mut app, FOUR_ISLAND_WOMAN, &answers, Pick::Cancel).said;
    assert!(said.iter().any(|l| l.contains("Your POKéMON party is full.")), "{said:?}");
    assert_eq!(snapshot(&app), before, "full team: nothing changed");
    // A place made, one yen short.
    {
        let state = &mut app.world_mut().resource_mut::<Session>().state;
        state.party.pop();
        state.money = fee - 1;
    }
    let before = snapshot(&app);
    let said = talk(&mut app, FOUR_ISLAND_WOMAN, &answers, Pick::Cancel).said;
    assert!(said.iter().any(|l| l.contains("You don't have enough money")), "{said:?}");
    assert_eq!(snapshot(&app), before, "short purse: nothing changed");
    // The fee in hand.
    app.world_mut().resource_mut::<Session>().state.money = fee;
    let said = talk(&mut app, FOUR_ISLAND_WOMAN, &answers, Pick::Cancel).said;
    assert!(said.iter().any(|l| l.contains("Here's your POKéMON.")), "{said:?}");
    let s = session(&app);
    assert!(s.state.day_care.mons.iter().all(Option::is_none), "the slot is empty");
    assert_eq!((s.state.money, s.state.party.len()), (0, 6));
    let back = s.state.party.last().unwrap();
    assert_eq!(back.species, s.data.ids["SPECIES_CHARMANDER"]);
    assert!(back.level > 5, "it grew with the steps: {}", back.level);
}

// ---- Four Island's eggs and the two Pokemon's talk, through the field's own path (the script runner tests in breeding.rs run the same
// scripts with a stand-in for the field; these run them with the man's A press, the field's specials and the hatch screen). ----

use firered_native_prototype::breeding::{store, FLAG_PENDING_DAYCARE_EGG};

/// Two kept Pokemon in Four Island's Day Care, taken from the team's first two slots.
fn two_kept(app: &mut App) {
    let s = &mut app.world_mut().resource_mut::<Session>();
    let Session { data, state, .. } = &mut **s;
    store(data, state, 0).unwrap();
    store(data, state, 0).unwrap();
}

/// Two RATTATA of one kind that can breed: the first a female (personality byte 0, below the 50 per cent ratio's 127), the second a male
/// (byte 255). PIDGEY and RATTATA share no egg group, so a pair of them can never make an egg. Both go to the Day Care.
fn rattata_pair(app: &mut App) {
    {
        let party = &mut app.world_mut().resource_mut::<Session>().state.party;
        party[0].personality &= !0xFF;
        party[1].personality |= 0xFF;
    }
    two_kept(app);
}

/// FourIsland_EventScript_CheckOnTwoMons: the man outside, with two kept, says both are doing fine by name and then the woman's line on how
/// well they get along (SetDaycareCompatibilityString, ShowFieldMessageStringVar4): the line of the pair's score. The woman inside, with an
/// egg waiting, only says her husband was looking for you (FourIsland_PokemonDayCare_EggWaiting).
#[test]
fn four_islands_man_reports_both_and_how_they_get_along_and_the_woman_sends_you_to_him_for_an_egg() {
    let mut app = app_in("FourIsland", &[("PIDGEY", 5), ("RATTATA", 5), ("CATERPIE", 5)], &[], &[]);
    two_kept(&mut app);
    let line = {
        let s = session(&app);
        firered_native_prototype::breeding::compatibility_line(&s.data, &s.state)
    };
    assert!(!line.is_empty());
    let said = talk(&mut app, FOUR_ISLAND_MAN, &[], Pick::Cancel).said;
    assert!(said.iter().any(|l| l.contains("Your PIDGEY and\nRATTATA are doing fine.")), "{said:?}");
    assert!(said.iter().any(|l| l.contains(&line.replace("\\n", "\n"))), "the pair's own line {line:?} in {said:?}");
    // The woman, an egg waiting.
    let mut inside = app_in("FourIsland_PokemonDayCare", &[("PIDGEY", 5), ("PIDGEY", 5)], &[], &[]);
    {
        let state = &mut inside.world_mut().resource_mut::<Session>().state;
        state.day_care.offspring = 1234;
        state.events.flag_set(FLAG_PENDING_DAYCARE_EGG);
    }
    let said = talk(&mut inside, FOUR_ISLAND_WOMAN, &[], Pick::Cancel).said;
    assert!(said.iter().any(|l| l.contains("My husband was looking for you.")), "{said:?}");
    assert_eq!(session(&inside).state.day_care.offspring, 1234, "she gives nothing");
}

/// The man's egg (FourIsland_EventScript_DaycareEggWaiting) through the field: YES with a place takes an EGG into the team and clears the
/// waiting number and the flag; YES with six in the team is "You have no room for it" and nothing changes; NO twice is "Well then, I'll keep
/// it" and the egg is gone.
#[test]
fn four_islands_man_gives_the_egg_only_with_a_place_and_keeps_it_when_refused_twice() {
    let waiting = |app: &mut App| {
        let state = &mut app.world_mut().resource_mut::<Session>().state;
        state.day_care.offspring = 1234;
        state.events.flag_set(FLAG_PENDING_DAYCARE_EGG);
    };
    let mut app = app_in("FourIsland", &[("RATTATA", 5), ("RATTATA", 5)], &[], &[]);
    rattata_pair(&mut app);
    waiting(&mut app);
    let said = talk(&mut app, FOUR_ISLAND_MAN, &[1], Pick::Cancel).said;
    assert!(said.iter().any(|l| l.contains("Take good care")), "{said:?}");
    let s = session(&app);
    assert!(s.state.party.len() == 1 && s.state.party[0].is_egg, "an egg joined the team");
    assert_eq!((s.state.day_care.offspring, s.state.events.flag_get(FLAG_PENDING_DAYCARE_EGG)), (0, false));
    // Six in the team.
    let mut full = app_in("FourIsland", &[("RATTATA", 5), ("RATTATA", 5), ("PIDGEY", 5), ("PIDGEY", 5), ("PIDGEY", 5), ("PIDGEY", 5), ("PIDGEY", 5), ("PIDGEY", 5)], &[], &[]);
    rattata_pair(&mut full);
    waiting(&mut full);
    let said = talk(&mut full, FOUR_ISLAND_MAN, &[1], Pick::Cancel).said;
    assert!(said.iter().any(|l| l.contains("You have no room for it")), "{said:?}");
    let s = session(&full);
    assert!(s.state.party.len() == 6 && s.state.party.iter().all(|m| !m.is_egg));
    assert_eq!((s.state.day_care.offspring, s.state.events.flag_get(FLAG_PENDING_DAYCARE_EGG)), (1234, true), "the egg still waits");
    // NO twice.
    let mut refused = app_in("FourIsland", &[("RATTATA", 5), ("RATTATA", 5)], &[], &[]);
    rattata_pair(&mut refused);
    waiting(&mut refused);
    let said = talk(&mut refused, FOUR_ISLAND_MAN, &[0, 0], Pick::Cancel).said;
    assert!(said.iter().any(|l| l.contains("Well then, I'll keep it")), "{said:?}");
    let s = session(&refused);
    assert_eq!((s.state.party.len(), s.state.day_care.offspring, s.state.events.flag_get(FLAG_PENDING_DAYCARE_EGG)), (0, 0, false));
}

/// The egg's last cycle walked in the field starts FireRed's hatch script in place of the step's usual end (field_control_avatar.c 664-675),
/// and the script's hatch scene (EventScript_EggHatch, the hatch screen) makes the Pokemon: no egg, level 5, friendship 120, full HP, in the
/// Pokedex.
#[test]
fn an_egg_at_its_last_cycle_hatches_in_the_field_when_the_player_walks_and_the_scene_makes_the_pokemon() {
    let mut app = app_in("Route5_PokemonDayCare", &[("PIDGEY", 5)], &[], &[]);
    let pidgey = session(&app).data.ids["SPECIES_PIDGEY"];
    {
        let Session { data, state, .. } = &mut *app.world_mut().resource_mut::<Session>();
        let mut egg = firered_native_prototype::core::Pokemon::create_form(data, &mut state.rng, pidgey, 0, 5, 32, Some(0x1234_0777), firered_native_prototype::core::OtId::Player, state.trainer_id).unwrap();
        egg.is_egg = true;
        egg.hp = 0;
        egg.friendship = 0; // no cycles left: the next full cycle hatches it
        state.party.push(egg);
        state.day_care.step_counter = 254;
    }
    walk(&mut app, 2);
    assert_eq!(app.world().resource::<Field>().script_label, "EventScript_EggHatch", "the walk started the hatch script");
    // The scene itself, from the slot the step named.
    assert_eq!(session(&app).state.events.var_get(0x8004).unwrap(), 1);
    // The script says its "Huh?" and starts the hatch scene (the scene's own screen is a separate system, not in this test's app).
    let mut said = Vec::new();
    for frame in 0..600 {
        app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(17));
        {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.reset_all();
            if frame % 4 == 0 {
                keys.press(KeyCode::Space);
            }
        }
        app.update();
        if let Some((_, pages, at)) = &app.world().resource::<Simulation>().game.dialogue {
            if let Some(line) = pages.get(*at) {
                if said.last() != Some(line) {
                    said.push(line.clone());
                }
            }
        }
        if app.world().resource::<Evolution>().hatch.is_some() {
            break;
        }
    }
    assert!(app.world().resource::<Evolution>().hatch.is_some(), "the hatch scene was started: {said:?}");
    // The scene's own run is for the slot the step named and the kind the egg hatches into ("Huh?" is the scene's text, shown by its own screen).
    let scene = app.world().resource::<Evolution>().hatch.as_ref().map(|h| (h.slot, h.species)).unwrap();
    assert_eq!(scene, (1, pidgey), "the hatch scene is for the egg in slot 1 and it hatches into PIDGEY");
    let s = session(&app);
    let mon = &s.state.party[1];
    assert!(!mon.is_egg && mon.species == pidgey && mon.level == 5 && mon.friendship == 120 && mon.hp == mon.stats[0] && mon.hp > 0, "{mon:?}");
    assert!(s.state.pokedex.caught(pidgey));
}

/// FourIsland_PokemonDayCare_TryRetrieveMon with two Pokemon kept (ShowDaycareLevelMenu): the woman asks which one, the player picks the
/// SECOND (row 1), and that one comes back for its own fee; the first stays in slot 0 with its steps; nothing is taken from the other.
#[test]
fn with_two_kept_the_woman_takes_back_the_one_the_menu_names() {
    let mut app = app_in("FourIsland_PokemonDayCare", &[("PIDGEY", 5), ("RATTATA", 5), ("CATERPIE", 5)], &[], &[]);
    app.world_mut().resource_mut::<Preferences>().actor_scenes = true;
    two_kept(&mut app);
    let (pidgey, rattata, money) = {
        let s = session(&app);
        (s.data.ids["SPECIES_PIDGEY"], s.data.ids["SPECIES_RATTATA"], s.state.money)
    };
    {
        let state = &mut app.world_mut().resource_mut::<Session>().state;
        state.day_care.mons[0].as_mut().unwrap().steps = 7;
        state.day_care.mons[1].as_mut().unwrap().steps = 9;
    }
    // YES to "take your POKéMON back", row 1 of the menu, YES to the cost, NO to "take the other one back too".
    let said = talk(&mut app, FOUR_ISLAND_WOMAN, &[1, 1, 1, 0], Pick::Cancel).said;
    assert!(said.iter().any(|l| l.contains("Here's your POKéMON.")), "{said:?}");
    let s = session(&app);
    assert_eq!(s.state.party.last().map(|m| m.species), Some(rattata), "the second one came back");
    let left = s.state.day_care.mons[0].as_ref().expect("the first stays, in slot 0");
    assert_eq!((left.mon.species, left.steps, s.state.day_care.mons[1].is_none()), (pidgey, 7, true));
    assert_eq!(s.state.money, money - 100, "the second one's own fee: no levels, 100");
}
