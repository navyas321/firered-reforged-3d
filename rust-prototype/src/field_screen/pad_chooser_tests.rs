//! Every chooser a script opens on the POKéMON screen, played with the controller alone (found fixing #1107). With the script waiting
//! under it the screen read the controller as a line of words: B was A and chose the highlighted Pokemon, and Y could not open a trade's
//! BOXES. For each chooser kind here: the pad's B cancels with nothing chosen and the script gets FireRed's answer for its special, A
//! chooses the highlighted one, and every button is read in the screen's own context (`gamepad::Ctx::Chooser`). The real path: the script
//! by A on its person (or by its label, as an attendant's), the field's update, the boxes' and the POKéMON screen's own systems in main.rs's
//! order, and each button turned into the keys the game's own context gives it (gamepad.rs).
use super::chooser_tests::app_in;
use super::super::boxes_screen::BoxesScreen;
use super::super::gamepad::{self, Ctx};
use super::super::team_screen::{Team, CHOOSE_CANCEL};
use super::*;
use bevy::input::gamepad::GamepadButton as Gb;
use firered_native_prototype::Cell;

/// FLAG_SYS_GAME_CLEAR (SYS_FLAGS 0x800 + 0x2C): Daisy grooms once the game is cleared.
const FLAG_SYS_GAME_CLEAR: u16 = 0x82c;
/// FLAG_TUTOR_SOFT_BOILED (include/constants/flags.h): Celadon's tutor has taught his move.
const FLAG_TUTOR_SOFT_BOILED: u16 = 0x2c7;
/// VAR_RESULT.
const RESULT: u16 = 0x800d;
/// MAX_MON_MOVES: the Move Deleter's "no move" (pokemon_summary_screen.c: B puts sMoveSwapCursorPos 4 in VAR_0x8005).
const NO_MOVE: u16 = 4;

/// `app_in`'s game with the screens a script's chooser opens running ahead of the field, in main.rs's order: the boxes, then the POKéMON
/// screen.
fn app(source: &str, team: &[(&str, u8)], flags: &[u16], vars: &[(u16, u16)]) -> App {
    let mut app = app_in(source, team, flags, vars);
    app.init_resource::<super::super::launcher::Launcher>()
        .init_resource::<super::super::battle_director::Director>()
        .init_resource::<super::super::bag_screen::BagScreen>()
        .init_resource::<super::super::hand_back::HandBack>()
        .init_resource::<super::super::ride_field::RideAsk>()
        .add_message::<bevy::input::keyboard::KeyboardInput>()
        .add_systems(Update, (super::super::boxes_screen::controls, super::super::team_screen::controls).chain().before(update));
    app
}

/// The context the game reads the controller in now: gamepad::translate's own call.
fn ctx(app: &App) -> Ctx {
    let w = app.world();
    gamepad::context(
        w.resource::<Preferences>(),
        w.resource::<Simulation>(),
        w.resource::<super::super::battle_screen::Screen>(),
        w.resource::<Field>(),
        w.resource::<Session>(),
        w.resource::<super::super::start_menu::StartMenu>(),
        w.resource::<super::super::launcher::Launcher>(),
        w.resource::<BoxesScreen>(),
        w.resource::<Team>(),
        false,
    )
}

fn var(app: &App, v: u16) -> u16 {
    app.world().resource::<Session>().state.events.var_get(v).unwrap()
}

/// What one script played with the controller did.
struct Played {
    /// Every line the box said, in order.
    said: Vec<String>,
    /// Each button pressed on the POKéMON screen (or the boxes over it), with the context the game read it in.
    read: Vec<(Gb, Ctx)>,
}

impl Played {
    fn said(&self, words: &str) -> bool {
        self.said.iter().any(|l| l.contains(words))
    }
}

/// Starts `script`: A on its person where the map has one (as `chooser_tests::talk` does), else by its label, as an attendant's is.
fn start(app: &mut App, script: &str) {
    let mut sim = app.world_mut().resource_mut::<Simulation>();
    let map = sim.world.map(&sim.game.map);
    let Some(at) = map.npcs.iter().find(|n| n.script == script).map(|n| n.at) else {
        sim.game.pending_script = Some((script.to_string(), String::new()));
        return;
    };
    let towards = [Cell(0, 1), Cell(0, -1), Cell(1, 0), Cell(-1, 0)]
        .into_iter()
        .find(|d| map.terrain_walkable(at.offset(*d)) && !map.npcs.iter().any(|n| n.at == at.offset(*d)))
        .expect("a cell to stand on");
    sim.game.position = at.offset(towards);
    sim.game.facing = Cell(-towards.0, -towards.1);
    let world = sim.world.clone();
    sim.game.interact(&world);
    assert_eq!(sim.game.pending_script.as_ref().map(|s| s.0.as_str()), Some(script), "A on the person starts their script");
}

/// Plays the script `start` began with the controller: its A passes each line; each YES / NO is answered from `answers` (1 YES, 0 NO; YES
/// once they run out); on the POKéMON screen the script opened, and on the boxes over it, `buttons` are pressed one at a time, each turned
/// into the keys the game's own context gives it there. Returns when the script has ended, or (`stop`) as soon as every button is pressed
/// and the screens are shut (a script that goes on to something this test does not play).
fn play(app: &mut App, answers: &[u16], buttons: &[Gb], stop: bool) -> Played {
    let (mut said, mut read, mut answered, mut next, mut started) = (Vec::<String>::new(), Vec::new(), 0, 0, false);
    for frame in 0..6000u32 {
        app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(17));
        let up = app.world().resource::<Team>().open || app.world().resource::<BoxesScreen>().open;
        let reading = app.world().resource::<Simulation>().game.dialogue.is_some();
        let mut keys = Vec::new();
        if frame % 4 == 0 && up {
            let Some(&button) = buttons.get(next) else {
                panic!("the screen is still up after {buttons:?}: read {read:?}, said {said:?}");
            };
            let now = ctx(app);
            keys = gamepad::button_keys(now, button);
            read.push((button, now));
            next += 1;
        } else if frame % 4 == 0 && reading {
            keys = gamepad::button_keys(ctx(app), Gb::South);
        }
        {
            let mut input = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            input.reset_all();
            for k in keys {
                input.press(k);
            }
        }
        app.world_mut().resource_mut::<super::super::sound_device::SoundPlayer>().sounds.advance(0.05);
        app.update();
        if let Some(line) = app.world().resource::<Simulation>().game.dialogue.as_ref().and_then(|(_, pages, at)| pages.get(*at)) {
            if said.last() != Some(line) {
                said.push(line.clone());
            }
        }
        if app.world().resource::<Field>().wants_choice() {
            app.world_mut().resource_mut::<Field>().answer_choice(answers.get(answered).copied().unwrap_or(1), true);
            answered += 1;
        }
        let w = app.world();
        started |= w.resource::<Field>().active();
        let shut = !w.resource::<Team>().open && !w.resource::<BoxesScreen>().open;
        if stop && shut && next == buttons.len() {
            return Played { said, read };
        }
        if started && shut && !w.resource::<Field>().active() && w.resource::<Simulation>().game.dialogue.is_none() {
            assert_eq!(next, buttons.len(), "the script ended before {:?} were pressed: {said:?}", &buttons[next..]);
            return Played { said, read };
        }
    }
    panic!("the script did not end: said {said:?}, read {read:?}, waiting on {}", app.world().resource::<Field>().waiting_on());
}

/// Every button was read on the script's chooser in its own context, never as a line of words (where B was A).
fn all_on_the_chooser(played: &Played) {
    assert!(!played.read.is_empty() && played.read.iter().all(|(_, c)| *c == Ctx::Chooser), "{:?}", played.read);
}

/// `special ChoosePartyMon` (party_menu_specials.c 14, PARTY_ACTION_CHOOSE_AND_CLOSE), Daisy's grooming: Y opens nothing on a chooser
/// that is not a trade's; the pad's B is FireRed's cancel (HandleChooseMonCancel, party_menu.c 1229: SLOT_CANCEL in VAR_0x8004), her line
/// for it, nobody groomed. A chooses the highlighted one (the first, as InitPartyMenu leaves the cursor) and she grooms it. The POKéMON
/// screen opened from the field keeps the field's buttons.
#[test]
fn the_pads_b_cancels_choose_party_mon_and_a_chooses_the_highlighted_one() {
    const DAISY: &str = "PalletTown_RivalsHouse_EventScript_Daisy";
    let daisy = || app("PalletTown_RivalsHouse", &[("CHARMANDER", 8), ("CHARMANDER", 8)], &[FLAG_SYS_GAME_CLEAR], &[(0x4025, 500)]);
    let friendship = |app: &App| app.world().resource::<Session>().state.party.iter().map(|m| m.friendship).collect::<Vec<u8>>();
    let mut a = daisy();
    let before = friendship(&a);
    start(&mut a, DAISY);
    let played = play(&mut a, &[], &[Gb::North, Gb::East], false);
    all_on_the_chooser(&played);
    assert_eq!(var(&a, 0x8004), CHOOSE_CANCEL, "B: nothing chosen");
    assert!(played.said("You don't need any grooming done?") && !played.said("All done."), "{:?}", played.said);
    assert_eq!(friendship(&a), before, "nobody groomed");
    a.world_mut().resource_mut::<Team>().open_at(false);
    assert_eq!(ctx(&a), Ctx::Field, "the POKéMON screen opened from the field keeps the field's buttons");

    let mut a = daisy();
    start(&mut a, DAISY);
    let played = play(&mut a, &[], &[Gb::South], false);
    all_on_the_chooser(&played);
    assert_eq!(var(&a, 0x8004), 0, "A: the highlighted one");
    assert!(played.said("There you go! All done."), "{:?}", played.said);
    let after = friendship(&a);
    assert!(after[0] > before[0] && after[1] == before[1], "{before:?} {after:?}");
}

/// A trade's chooser (ChoosePartyMon after GetInGameTradeSpeciesInfo, D-566), REYLEY's in Route 2's house: B cancels (SLOT_CANCEL) and he
/// says "Awww! Oh, well..."; A chooses the highlighted one (the CHARMANDER, not the kind he wants: his refusal); Y opens the BOXES under
/// rules that have them (Modern), B there goes back to the chooser, and its B cancels; under FireRed's rules Y opens nothing. Nothing is
/// traded.
#[test]
fn the_pads_b_cancels_a_trades_chooser_a_chooses_and_y_opens_the_boxes_where_the_rules_have_them() {
    const REYLEY: &str = "Route2_House_EventScript_Reyley";
    const FLAG_DID_MIMIEN_TRADE: u16 = 0x248;
    let reyley = || app("Route2_House", &[("CHARMANDER", 12), ("ABRA", 8)], &[], &[]);
    let untraded = |app: &App| {
        let s = app.world().resource::<Session>();
        s.state.party.len() == 2 && s.state.party.iter().all(|m| m.ot_name.is_none()) && !s.state.events.flag_get(FLAG_DID_MIMIEN_TRADE)
    };
    let mut a = reyley();
    start(&mut a, REYLEY);
    let played = play(&mut a, &[1], &[Gb::East], false);
    all_on_the_chooser(&played);
    assert_eq!(var(&a, 0x8004), CHOOSE_CANCEL, "B: nothing chosen");
    assert!(played.said("Awww!"), "{:?}", played.said);
    assert!(untraded(&a));

    let mut a = reyley();
    start(&mut a, REYLEY);
    let played = play(&mut a, &[1], &[Gb::South], false);
    all_on_the_chooser(&played);
    assert_eq!(var(&a, 0x8004), 0, "A: the highlighted one");
    assert!(!played.said("Awww!") && played.said("That's no ABRA!"), "his refusal of the kind chosen: {:?}", played.said);
    assert!(untraded(&a));

    let mut a = reyley();
    assert!(a.world().resource::<Session>().state.rules().boxes_from_menu, "Modern has the boxes");
    start(&mut a, REYLEY);
    let played = play(&mut a, &[1], &[Gb::North, Gb::East, Gb::East], false);
    assert_eq!(played.read, [(Gb::North, Ctx::Chooser), (Gb::East, Ctx::Boxes), (Gb::East, Ctx::Chooser)], "Y opened the boxes, B went back to the chooser, B cancelled");
    assert_eq!(var(&a, 0x8004), CHOOSE_CANCEL);
    assert!(untraded(&a));

    let mut a = reyley();
    a.world_mut().resource_mut::<Session>().state.rules = Some(firered_native_prototype::core::Rules::firered());
    start(&mut a, REYLEY);
    let played = play(&mut a, &[1], &[Gb::North, Gb::East], false);
    assert_eq!(played.read, [(Gb::North, Ctx::Chooser), (Gb::East, Ctx::Chooser)], "FireRed's rules: Y opens no boxes");
    assert_eq!(var(&a, 0x8004), CHOOSE_CANCEL);
    assert!(untraded(&a));
}

/// The Day Care's chooser (`special ChooseSendDaycareMon`, daycare.c 1555: ChooseMonForDaycare, PARTY_ACTION_CHOOSE_MON), Route 5's: B
/// cancels (SLOT_CANCEL) and the man says "Fine. Come anytime you like."; both stay on the team. A leaves the highlighted one, the first,
/// with him.
#[test]
fn the_pads_b_cancels_the_day_cares_chooser_and_a_leaves_the_highlighted_one() {
    const DAY_CARE_MAN: &str = "Route5_PokemonDayCare_EventScript_DaycareMan";
    let day_care = || app("Route5_PokemonDayCare", &[("CHARMANDER", 5), ("PIDGEY", 5)], &[], &[]);
    let mut a = day_care();
    start(&mut a, DAY_CARE_MAN);
    let played = play(&mut a, &[], &[Gb::East], false);
    all_on_the_chooser(&played);
    assert_eq!(var(&a, 0x8004), CHOOSE_CANCEL, "B: nothing chosen");
    assert!(played.said("Come anytime you like."), "{:?}", played.said);
    let s = a.world().resource::<Session>();
    assert!(s.state.party.len() == 2 && s.state.route5_day_care.is_none(), "nobody left");

    let mut a = day_care();
    let first = a.world().resource::<Session>().state.party[0].species;
    start(&mut a, DAY_CARE_MAN);
    let played = play(&mut a, &[], &[Gb::South], false);
    all_on_the_chooser(&played);
    assert_eq!(var(&a, 0x8004), 0, "A: the highlighted one");
    let s = a.world().resource::<Session>();
    assert_eq!(s.state.party.len(), 1);
    assert_eq!(s.state.route5_day_care.as_ref().map(|k| k.mon.species), Some(first), "the first one is with him");
}

/// The Move Reminder on Two Island: his chooser (`special ChooseMonForMoveRelearner`, the ChoosePartyMon chooser that also counts the moves
/// it can remember in VAR_0x8005) and his list (`special TeachMoveRelearnerMove`). B on the chooser cancels (SLOT_CANCEL). A chooses the
/// highlighted one and the list opens; B on the list answers 0 (move_relearner.c's give-up: VAR_0x8004 FALSE), his script asks for a
/// Pokemon again, and B there cancels. A on the list teaches the highlighted move into the free place and, its line read, answers 1.
#[test]
fn the_pads_b_cancels_the_move_reminders_chooser_and_list_and_a_chooses() {
    const CHOOSE: &str = "TwoIsland_House_EventScript_ChooseMonToTutor";
    let reminder = || {
        let mut a = app("TwoIsland_House", &[("CHARMANDER", 20)], &[], &[]);
        {
            let mut s = a.world_mut().resource_mut::<Session>();
            let scratch = s.data.ids["MOVE_SCRATCH"];
            s.state.party[0].moves = [scratch, 0, 0, 0];
        }
        a
    };
    let mut a = reminder();
    start(&mut a, CHOOSE);
    let played = play(&mut a, &[], &[Gb::East], false);
    all_on_the_chooser(&played);
    assert_eq!(var(&a, 0x8004), CHOOSE_CANCEL, "B: nothing chosen");
    assert!(!played.said("Which move should I teach?"), "{:?}", played.said);

    let mut a = reminder();
    let (list, count) = {
        let s = a.world().resource::<Session>();
        let list = firered_native_prototype::learn::relearnable(&s.data, &s.state.party[0]);
        (list.clone(), list.len() as u16)
    };
    assert!(count > 0, "a CHARMANDER of level 20 knowing SCRATCH alone has moves to remember");
    start(&mut a, CHOOSE);
    let played = play(&mut a, &[], &[Gb::South, Gb::East, Gb::East], false);
    all_on_the_chooser(&played);
    assert_eq!((var(&a, 0x8004), var(&a, 0x8005)), (CHOOSE_CANCEL, count), "A chose and counted its moves; B left the list, B cancelled");
    assert_eq!(played.said.iter().filter(|l| l.contains("Which POKéMON needs tutoring?")).count(), 2, "asked again after the list: {:?}", played.said);
    assert!(played.said("Which move should I teach?"), "{:?}", played.said);
    assert!(!a.world().resource::<Session>().state.party[0].moves.contains(&list[0]), "nothing taught");

    let mut a = reminder();
    start(&mut a, CHOOSE);
    let played = play(&mut a, &[], &[Gb::South, Gb::South, Gb::South], false);
    all_on_the_chooser(&played);
    assert_eq!(var(&a, 0x8004), 1, "A taught the highlighted move");
    assert!(a.world().resource::<Session>().state.party[0].moves.contains(&list[0]), "{:?}", played.said);
}

/// A move tutor's chooser (`special ChooseMonForMoveTutor`, party_menu.c 5793, PARTY_ACTION_MOVE_TUTOR), Celadon's SOFTBOILED tutor: B
/// cancels: VAR_RESULT stays FALSE and he says "I'll always be keeping an eye out", SLOT_CANCEL is in VAR_0x8004 (HandleChooseMonCancel),
/// nothing taught, his flag unset. A teaches the highlighted CHANSEY (A again reads its line): VAR_RESULT TRUE, his flag set, his last line.
#[test]
fn the_pads_b_cancels_a_move_tutors_chooser_and_a_teaches_the_highlighted_one() {
    const TUTOR: &str = "CeladonCity_EventScript_SoftboiledTutor";
    let tutor = || app("CeladonCity", &[("CHANSEY", 5)], &[], &[]);
    let knows = |app: &App| {
        let s = app.world().resource::<Session>();
        s.state.party[0].moves.contains(&s.data.ids["MOVE_SOFT_BOILED"])
    };
    let mut a = tutor();
    assert!(!knows(&a));
    start(&mut a, TUTOR);
    let played = play(&mut a, &[], &[Gb::East], false);
    all_on_the_chooser(&played);
    assert_eq!((var(&a, RESULT), var(&a, 0x8004)), (0, CHOOSE_CANCEL), "B: FALSE, nothing chosen");
    assert!(played.said("I'll always be keeping an eye out"), "{:?}", played.said);
    assert!(!knows(&a) && !a.world().resource::<Session>().state.events.flag_get(FLAG_TUTOR_SOFT_BOILED));

    let mut a = tutor();
    start(&mut a, TUTOR);
    let played = play(&mut a, &[], &[Gb::South, Gb::South], false);
    all_on_the_chooser(&played);
    assert_eq!(var(&a, RESULT), 1, "A: taught");
    assert!(knows(&a) && a.world().resource::<Session>().state.events.flag_get(FLAG_TUTOR_SOFT_BOILED));
    assert!(played.said("I wish you the best of luck!"), "{:?}", played.said);
}

/// The Move Deleter's two choosers (Fuchsia): his ChoosePartyMon and the moves of the one chosen (`special SelectMoveDeleterMove`,
/// PSS_MODE_FORGET_MOVE). B on the moves answers MAX_MON_MOVES in VAR_0x8005 and his script asks for a Pokemon again; B there cancels
/// (SLOT_CANCEL) and he says "Come again..."; nothing forgotten. A chooses the highlighted Pokemon, A its highlighted move (VAR_0x8005 0),
/// YES, and that move is forgotten.
#[test]
fn the_pads_b_cancels_the_move_deleters_choosers_and_a_chooses() {
    const MOVE_DELETER: &str = "FuchsiaCity_House3_EventScript_MoveDeleter";
    let deleter = || app("FuchsiaCity_House3", &[("CHARMANDER", 20)], &[], &[]);
    let moves = |app: &App| app.world().resource::<Session>().state.party[0].moves;
    let mut a = deleter();
    let before = moves(&a);
    start(&mut a, MOVE_DELETER);
    let played = play(&mut a, &[], &[Gb::South, Gb::East, Gb::East], false);
    all_on_the_chooser(&played);
    assert_eq!((var(&a, 0x8005), var(&a, 0x8004)), (NO_MOVE, CHOOSE_CANCEL), "B on the moves: none; B on the chooser: nothing chosen");
    assert!(played.said("Come again if there are other"), "{:?}", played.said);
    assert_eq!(moves(&a), before, "nothing forgotten");

    let mut a = deleter();
    start(&mut a, MOVE_DELETER);
    let played = play(&mut a, &[], &[Gb::South, Gb::South], false);
    all_on_the_chooser(&played);
    assert_eq!((var(&a, 0x8004), var(&a, 0x8005)), (0, 0), "A: the highlighted Pokemon and its highlighted move");
    assert!(!moves(&a).contains(&before[0]), "the first move is forgotten: {:?} -> {:?}", before, moves(&a));
}

/// ChooseMonForWirelessMinigame (party_menu.c 5818), behind the Wireless Adapter the game never has, from its own script: B cancels
/// (SLOT_CANCEL, which FireRed's "Cancel participation?" YES also gives) and the script gives up; A chooses the highlighted DODRIO.
#[test]
fn the_pads_b_cancels_the_wireless_minigames_chooser_and_a_chooses() {
    const DODRIO: &str = "CableClub_EventScript_PlayDodrioBerryPicking";
    let mut a = app("ViridianCity_PokemonCenter_2F", &[("DODRIO", 30)], &[], &[]);
    start(&mut a, DODRIO);
    let played = play(&mut a, &[], &[Gb::East], false);
    all_on_the_chooser(&played);
    assert_eq!(var(&a, 0x8004), CHOOSE_CANCEL, "B: nothing chosen");

    let mut a = app("ViridianCity_PokemonCenter_2F", &[("DODRIO", 30)], &[], &[]);
    start(&mut a, DODRIO);
    // A goes on to the save question before a link, which this test does not play.
    let played = play(&mut a, &[], &[Gb::South], true);
    all_on_the_chooser(&played);
    assert_eq!(var(&a, 0x8004), 0, "A: the highlighted one");
}
