//! `mod twins_battle_tests` of `field_screen.rs`, moved out of it whole (tools/split_hot_files.py): nothing here changed.
use super::*;
use super::super::battle_screen::{Action, Screen};
use firered_native_prototype::{core::{OtId, Pokemon}, Cell, Game, Input};

/// One frame of the game as the field runs it: its step, the double battle's step, with A pressed or not.
fn frame(app: &mut App, press: bool) {
    app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_micros(16_667));
    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    keys.reset_all();
    if press {
        keys.press(KeyCode::Space);
    }
    drop(keys);
    app.update();
}
fn idle(app: &App) -> bool {
    let field = app.world().resource::<Field>();
    let game = &app.world().resource::<Simulation>().game;
    !field.active() && !field.entering() && !field.sighting() && game.dialogue.is_none() && !game.script_locked && game.pending_script.is_none()
}
/// The game runs until nothing is going on, A pressed on every line; the lines read are collected.
fn settle(app: &mut App, said: &mut Vec<String>) {
    for n in 0..6000 {
        frame(app, n % 4 == 0);
        if let Some((_, pages, at)) = &app.world().resource::<Simulation>().game.dialogue {
            if let Some(line) = pages.get(*at) {
                if said.last() != Some(line) {
                    said.push(line.clone());
                }
            }
        }
        if n > 4 && idle(app) {
            return;
        }
    }
    panic!("the game never settled: {said:?} waiting on {}; the script ended because: {:?}; error {:?}", app.world().resource::<Field>().waiting_on(), app.world().resource::<Field>().ended_because, app.world().resource::<Session>().error);
}
/// A button of the battle (what a click or its key does).
fn act(app: &mut App, action: Action) {
    app.world_mut().resource_scope(|world, mut session: Mut<Session>| {
        world.resource_mut::<Screen>().act(action, &mut session);
    });
}
/// A on the target the cursor is on (B-2: the keys of a double battle's choices).
fn confirm(screen: &mut Screen) {
    let mut keys = ButtonInput::<KeyCode>::default();
    keys.press(KeyCode::Space);
    assert!(screen.double_keys(&keys), "the target was being picked");
}
/// Two level-80 CHARMANDER that know TACKLE only (level 80: they strike first and strike hard; not level 100, which gets no experience).
fn pair(session: &mut Session) -> Vec<Pokemon> {
    let tackle = session.data.ids["MOVE_TACKLE"];
    (0..2)
        .map(|_| {
            let mut m = Pokemon::create(&session.data, &mut session.state.rng, 4, 80, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
            m.moves = [tackle, 0, 0, 0];
            m.pp = [35, 0, 0, 0];
            m
        })
        .collect()
}

/// B-1, B-2, B-8, B-10 and the write-back as the player meets them: standing in ELI's sight on Route 8 with two able Pokemon, the
/// twins' script runs to the double battle (trainerbattle mode 4) which starts with both of the player's places and both of the
/// twins'; the player's two choices are made (battler 0 then 2, a target for each); the turns play to the win. Each foe place that
/// falls gives its experience to the Pokemon that were out against it (B-10: both of them, by `engine_items::exp_shares` for two
/// sent in), the trainer's mark is set, the prize is paid (a double's prize is twice a single's, `Trainer::prize`), and then ANNE,
/// talked to, says her after-battle line.
#[test]
fn twins_can_be_fought() {
    let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
    let intro = firered_native_prototype::intro::Intro::load(std::path::Path::new("data/intro.json")).unwrap();
    let mut game = Game::new(&world, "route8");
    game.map = "route8".into();
    let mut session = Session::open(Default::default(), false, &mut game, &world);
    let party = pair(&mut session);
    let before: Vec<u32> = party.iter().map(|p| p.experience).collect();
    session.state.party = party;
    let prize = session.data.trainer(484).expect("the Twins").prize();
    let money = session.state.money;
    // What each of the two gets for the twins' two Pokemon (Cmd_getexp, two sent in against each place, a trainer's x1.5).
    let rules = firered_native_prototype::battle::Data::source();
    let (_, twins) = trainer_foes(&rules, &session.data, 484).unwrap();
    let expected: u32 = twins
        .iter()
        .map(|foe| {
            let yield_exp = rules.species.iter().find(|s| s.name.eq_ignore_ascii_case(&foe.species)).unwrap().exp_yield;
            let (share, _) = firered_native_prototype::engine_items::exp_shares(yield_exp * u32::from(foe.level) / 7, 2, 0);
            firered_native_prototype::engine_items::exp_gained(share, 0, true, None, true, false)
        })
        .sum();
    assert!(expected > 0);
    let mut prefs = Preferences::load(Default::default());
    prefs.field_scripts = true;
    prefs.actor_scenes = true;
    prefs.battle_slice = true;
    prefs.music = false;
    let dir = std::env::temp_dir().join(format!("fr3d-twins-battle-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("music")).unwrap();
    let mut app = App::new();
    app.insert_resource(Simulation {
        went_through: false,
        free: firered_native_prototype::free::Controller::new(&game),
        free_vector: [0.; 2],
        free_active: false,
        free_prev: None,
        world: world.clone(),
        game,
        displayed: Vec3::ZERO,
        blend: true,
        ticks: 0,
        accumulator: 0.,
        controls: Input::default(),
        moving: false,
        dirty: false,
    })
    .insert_resource(session)
    .insert_resource(prefs)
    .insert_resource(Field::new(0))
    .insert_resource(Replay::new(false, Default::default(), false))
    .insert_resource(Screen::new(false))
    .insert_resource(super::super::roaming::Roamers::new(1))
    .insert_resource(super::super::sound_device::SoundPlayer::new(std::path::PathBuf::from("no-such-folder"), true))
    .init_resource::<super::super::team_screen::Team>()
    .init_resource::<super::super::script_music::ScriptMusic>()
    .insert_resource(super::super::shop_screen::ShopScreen::new(firered_native_prototype::shops::Shops::default()))
    .init_resource::<super::super::boxes_screen::BoxesScreen>()
    .insert_resource(ButtonInput::<KeyCode>::default())
    .insert_resource(Time::<()>::default())
    .insert_resource(super::super::music::Music::new(dir.clone(), true))
    .init_resource::<super::super::battle_director::Director>()
    .init_resource::<super::super::evolution_screen::Evolution>()
    .insert_resource(super::super::welcome_screen::WelcomeScreen::new(intro))
    .add_systems(Update, (update, send_in, super::super::music::update).chain());
    app.world_mut().spawn((Window::default(), bevy::window::PrimaryWindow));
    // The map's entry is over, and the twins are on it.
    for _ in 0..200 {
        frame(&mut app, false);
    }
    let twin = |app: &App, script: &str| {
        let field = app.world().resource::<Field>();
        let a = field.actors.actors.iter().find(|a| a.object.script == script).unwrap_or_else(|| panic!("{script} stands on Route 8"));
        (a.at, a.facing)
    };
    let (at, facing) = twin(&app, "Route8_EventScript_Eli");
    // The player steps into the cell she looks at: she sees him, and her own script goes on to the battle.
    {
        let mut sim = app.world_mut().resource_mut::<Simulation>();
        sim.game.position = Cell(at.0 + facing.0, at.1 + facing.1);
        sim.game.facing = Cell(-facing.0, -facing.1);
        sim.game.motion = None;
    }
    let mut said = Vec::new();
    for n in 0..6000u32 {
        frame(&mut app, n % 4 == 0);
        if let Some((_, pages, at)) = &app.world().resource::<Simulation>().game.dialogue {
            if let Some(line) = pages.get(*at) {
                if said.last() != Some(line) {
                    said.push(line.clone());
                }
            }
        }
        if app.world().resource::<Screen>().active {
            break;
        }
    }
    {
        let screen = app.world().resource::<Screen>();
        assert!(screen.active, "the twins' battle never began: {said:?} waiting on {}; error {:?}", app.world().resource::<Field>().waiting_on(), app.world().resource::<Session>().error);
        assert!(screen.battle.double, "a double battle (trainerbattle mode 4)");
        assert_eq!(screen.battle.mons.len(), 4, "four battlers");
        assert!(app.world().resource::<Field>().waiting_on().contains("trainer: 484"), "{}", app.world().resource::<Field>().waiting_on());
    }
    // The turns: each frame the field's step begins the choices; then battler 0's move and target, battler 2's move and target.
    let mut turns = 0;
    for guard in 0..400 {
        frame(&mut app, false);
        let screen = app.world().resource::<Screen>();
        assert!(screen.error.is_empty(), "turn {turns}: {}", screen.error);
        if screen.battle.winner.is_some() {
            break;
        }
        assert!(guard < 399, "the battle never ended: {}", screen.battle.log.join(" | "));
        assert!(screen.team.is_none(), "nobody is left to come in: no chooser");
        let Some(pick) = screen.double_pick.clone() else { continue };
        if pick.aiming.is_some() {
            let mut screen = app.world_mut().resource_mut::<Screen>();
            // R-2 D-8: the marker starts on a foe, goes to the partner and back with the arrows (and so does the question's word).
            if turns == 0 {
                let arrow = |screen: &mut Screen, key: KeyCode| {
                    let mut keys = ButtonInput::<KeyCode>::default();
                    keys.press(key);
                    assert!(screen.double_keys(&keys));
                };
                let first = screen.marked().expect("a marker while a target is picked");
                assert_eq!(first % 2, 1, "the marker starts on a foe, not on the partner");
                arrow(&mut screen, KeyCode::ArrowRight);
                let moved = screen.marked().unwrap();
                assert_eq!((moved % 2, moved), (0, pick.battler ^ 2), "the marker is on the partner");
                assert!(screen.double_question(false, "B", "A").unwrap().contains(&screen.battle.mons[moved].name));
                arrow(&mut screen, KeyCode::ArrowLeft);
                assert_eq!(screen.marked(), Some(first), "the marker is back on the foe");
            }
            confirm(&mut screen);
            turns += 1;
        } else {
            // R-2 D-8: the prompt names the battler choosing (FireRed's "What will X do?"), and that battler's card is the outlined one.
            {
                let screen = app.world().resource::<Screen>();
                let name = &screen.battle.mons[pick.battler].name;
                assert!(screen.double_question(false, "B", "A").is_some_and(|q| q.starts_with(&format!("What will {name} do?"))), "battler {}: {:?}", pick.battler, screen.double_question(false, "B", "A"));
                assert_eq!(screen.acting(), Some(pick.battler));
                assert_eq!(screen.marked(), None);
            }
            act(&mut app, Action::Move(0));
        }
    }
    {
        let screen = app.world().resource::<Screen>();
        assert_eq!(screen.battle.winner, Some(0), "the player wins");
        assert!(turns >= 2, "both of the player's places chose (battler 0, then 2)");
        assert_eq!(screen.battle.mons[1].hp + screen.battle.mons[3].hp, 0, "both of the twins' places are down");
    }
    // The win's lines are said and the director would end the battle after them: it ends here.
    frame(&mut app, false);
    assert!(app.world().resource::<Field>().end_said, "the win's lines are said once");
    app.world_mut().resource_mut::<Screen>().active = false;
    settle(&mut app, &mut said);
    let session = app.world().resource::<Session>();
    assert!(session.state.events.flag_get(0x500 + 484), "the twins' mark is set");
    assert_eq!(session.state.money, money + prize, "the prize of a double battle");
    for (i, p) in session.state.party.iter().enumerate() {
        assert_eq!(p.experience - before[i], expected, "party member {i} was out against both places and gets the experience of both");
        assert!(p.hp > 0);
    }
    assert!(said.iter().any(|l| l.contains("Twin power is fantastic")), "ELI's intro: {said:?}");
    // ANNE, talked to, says her after-battle line (the mark is set: no battle).
    let (at, facing) = twin(&app, "Route8_EventScript_Anne");
    {
        let mut sim = app.world_mut().resource_mut::<Simulation>();
        let sim = &mut *sim;
        sim.game.position = Cell(at.0 + facing.0, at.1 + facing.1);
        sim.game.facing = Cell(-facing.0, -facing.1);
        sim.game.motion = None;
        sim.game.tick(&sim.world, Input { interact: true, ..Default::default() });
        assert!(sim.game.pending_script.as_ref().is_some_and(|s| s.0 == "Route8_EventScript_Anne"), "A on ANNE: {:?}", sim.game.pending_script);
    }
    let mut after = Vec::new();
    settle(&mut app, &mut after);
    assert!(after.iter().any(|l| l.contains("raising")), "ANNE's after-battle line (Route8_Text_AnnePostBattle): {after:?}");
    assert!(!app.world().resource::<Screen>().active, "no second battle");
    let _ = std::fs::remove_dir_all(dir);
}

/// R-2 D-9 (section 4): a double battle draws two foe people: the one talked to, and the other person of the map whose script names the
/// same trainer (ELI and ANNE at Route 8, GIA and JES at Route 12, LEA and JED at Route 16), whichever of the two is talked to. With
/// nobody talked to (a battle no person started) no person is drawn twice: the trainer's picture stands once.
#[test]
fn a_doubles_second_foe_person_is_the_other_person_of_the_same_trainer() {
    let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
    let (girl, beauty, man) = ("OBJ_EVENT_GFX_LITTLE_GIRL", "OBJ_EVENT_GFX_BEAUTY", "OBJ_EVENT_GFX_MAN");
    for (map, local, trainer, first, second) in [
        ("route8", 12u16, 484u16, girl, girl),
        ("route8", 13, 484, girl, girl),
        ("route12", 12, 486, beauty, man),
        ("route12", 13, 486, man, beauty),
        ("route16", 8, 489, beauty, man),
        ("route16", 9, 489, man, beauty),
    ] {
        let mut game = Game::new(&world, map);
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        session.state.party = pair(&mut session);
        let mut field = Field::new(0);
        field.actors.load(&field.actor_data, map, &session.state, &[]).unwrap();
        field.selected = local;
        let mut screen = Screen::new(false);
        start_double_battle(&mut field, &mut screen, &mut session, trainer).unwrap();
        assert_eq!((screen.trainer_graphics.as_deref(), screen.trainer_graphics2.as_deref()), (Some(first), Some(second)), "{map} person {local}");
        assert!(screen.second_person() && screen.foe2_specs() == vec![second]);
        // Nobody talked to: no second person either.
        field.selected = 0;
        start_double_battle(&mut field, &mut screen, &mut session, trainer).unwrap();
        assert_eq!((screen.trainer_graphics.as_deref(), screen.trainer_graphics2.as_deref()), (None, None), "{map}: no person talked to");
        assert!(!screen.second_person());
    }
}

/// The owner's find (0.17.3 on): a trainer's "sent out" line with a blank where its name goes. The rules' lines for a trainer's own acts
/// (withdrew, sent out, used an item) read `Battle::foe_label`; a double battle's start never set it, so they said " sent out X!". Through
/// the real start of a single and of a double battle, then the foe's replacement lines the rules make: the label is the trainer's, and a
/// foe's switch says it.
#[test]
fn a_trainers_own_lines_say_who_sent_the_pokemon_out_in_a_single_and_a_double_battle() {
    use firered_native_prototype::battle::Mon;
    let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
    let mut game = Game::new(&world, "route8");
    let mut session = Session::open(Default::default(), false, &mut game, &world);
    let mut party = pair(&mut session);
    party.push(pair(&mut session).remove(0));
    session.state.party = party;
    for (trainer, double) in [(102u16, false), (484, true)] {
        let mut field = Field::new(0);
        let mut screen = Screen::new(false);
        if double {
            start_double_battle(&mut field, &mut screen, &mut session, trainer).unwrap();
        } else {
            start_trainer_battle(&mut field, &mut screen, &mut session, trainer).unwrap();
        }
        assert!(!field.trainer_label.trim().is_empty(), "trainer {trainer}");
        assert_eq!(screen.battle.foe_label, field.trainer_label, "trainer {trainer}: the rules say the label the field says");
        // The mons that come out carry their kind's own name, and the line the rules make for a foe's next one has both names.
        let next: Mon = screen.battle.foe_bench.first().cloned().unwrap_or_else(|| screen.battle.mons[1].clone());
        assert!(!next.name.trim().is_empty(), "trainer {trainer}");
        let line = format!("{} sent out {}!", screen.battle.foe_label, next.name.to_uppercase());
        assert!(!line.starts_with(' ') && !line.contains(" sent out !"), "{line:?}");
    }
}


/// B-8 (R-2 D-7): a place that falls in the middle of a turn is refilled at once by the team chooser, and the turn goes on. The
/// player's two (1 HP) meet the twins' two, each with QUICK ATTACK only: the first strike of the turn is a faint, whichever place
/// it falls on. The turn stops there (`replacement_owed`), the chooser opens for that place and no other, refuses the Pokemon
/// already out, takes the third; the newcomer does not move this turn (Cmd_switchineffects cancels its action) and the turn
/// runs on: the foe's second strike, the end of the turn, and the next turn's choices begin.
#[test]
fn a_fallen_place_is_refilled_and_the_turn_goes_on() {
    let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
    let mut game = Game::new(&world, "route8");
    let mut session = Session::open(Default::default(), false, &mut game, &world);
    let mut party = pair(&mut session);
    party.push(pair(&mut session).remove(0));
    party[0].hp = 1;
    party[1].hp = 1;
    session.state.party = party;
    let mut field = Field::new(0);
    let mut screen = Screen::new(false);
    start_double_battle(&mut field, &mut screen, &mut session, 484).unwrap();
    // The twins know QUICK ATTACK only: it goes first, it hits (a 1 HP Pokemon falls), whichever of the two each aims at.
    for b in [1usize, 3] {
        screen.battle.mons[b].moves = vec!["MOVE_QUICK_ATTACK".into()];
        screen.battle.mons[b].pp = vec![30];
    }
    double_in_battle(&mut field, &mut screen, &mut session);
    assert_eq!(screen.double_pick.as_ref().map(|p| p.battler), Some(0), "the choices begin with battler 0");
    for b in [0usize, 2] {
        assert_eq!(screen.double_pick.as_ref().map(|p| p.battler), Some(b));
        screen.act(Action::Move(0), &mut session);
        assert!(screen.double_pick.as_ref().is_some_and(|p| p.aiming.is_some()), "TACKLE has a target to pick");
        confirm(&mut screen);
    }
    assert!(screen.error.is_empty(), "{}", screen.error);
    assert!(screen.battle.double_turn_waiting(), "the turn stopped at the faint");
    let place = [0usize, 2].into_iter().find(|&b| screen.battle.replacement_owed[b]).expect("a place of the player's is owed a replacement");
    let partner = place ^ 2;
    let fallen = screen.battle.party_active[place];
    assert_eq!(screen.battle.mons[place].hp, 0);
    // The chooser opens for that place alone.
    double_in_battle(&mut field, &mut screen, &mut session);
    assert_eq!(field.double_fill, Some(place));
    assert!(screen.team.as_ref().is_some_and(|t| t.forced), "no way back");
    // Never one that is out already (either place's) or one that is down.
    for slot in [screen.battle.party_active[partner], fallen] {
        screen.act(Action::Slot(slot), &mut session);
        assert!(screen.team.as_ref().is_some_and(|t| t.note.is_some()), "slot {slot} is refused");
        assert!(screen.switch_to.is_none());
    }
    // The third comes in; the turn goes on.
    screen.act(Action::Slot(2), &mut session);
    assert_eq!(screen.switch_to, Some((2, true)));
    double_in_battle(&mut field, &mut screen, &mut session);
    assert_eq!(screen.battle.party_active[place], 2, "the third Pokemon is in the fallen one's place");
    assert!(session.state.party[fallen].hp == 0, "the fallen one is down in the team");
    assert!(screen.battle.log.iter().any(|l| l.starts_with("Go! ")), "its send-out line: {:?}", screen.battle.log);
    assert!(!screen.battle.double_turn_waiting(), "the turn ran on to its end");
    assert!(screen.battle.winner.is_none() && screen.battle.turn == 1);
    assert!(!screen.battle.case6_due, "case 6 ran once the place was filled");
    assert!(screen.error.is_empty(), "{}", screen.error);
    assert!(screen.double_pick.is_some(), "the next turn's choices begin");
}
