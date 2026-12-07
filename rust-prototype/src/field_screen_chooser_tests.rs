//! `mod chooser_tests` of `field_screen.rs`, moved out of it whole (tools/split_hot_files.py): nothing here changed.
use super::*;
use super::super::evolution_screen::{self, Evolution};
use super::super::team_screen::{self, Effect, Mode, Press, Team};
use firered_native_prototype::{core::{OtId, Pokemon}, Cell, Game, Input};

/// FLAG_DID_MIMIEN_TRADE (include/constants/flags.h 609): REYLEY's trade has been done. FLAG_SYS_GAME_CLEAR (1378: SYS_FLAGS 0x800 + 0x2C):
/// the game is cleared, which is when Daisy grooms (her script's first branch).
const FLAG_DID_MIMIEN_TRADE: u16 = 0x248;
const FLAG_SYS_GAME_CLEAR: u16 = 0x82c;

/// What the player does at the chooser.
#[derive(Clone, Copy)]
pub(super) enum Pick {
    /// Down this many cards, then A.
    Slot(usize),
    /// B.
    Cancel,
    /// The Move Deleter: down `slot` cards and A at the chooser, then at the move chooser down `move_at` moves and A (B when None).
    Forget { slot: usize, move_at: Option<usize> },
}

/// Route 24 in the owner's state: the five trainers of NUGGET BRIDGE are beaten, nothing else (the camper SHANE is not). The player steps onto
/// the bridge's last cells with his own key, from the west and from the south, and the Rocket's scene (Route24_EventScript_RocketTrigger,
/// BattleRocket) runs: the Nugget and its line, the offer, the ROCKET song (MUS_ENCOUNTER_ROCKET, 283) from the offer to the battle with the
/// Rocket (trainer 356, the script's last step the field takes; the lines after it are run by the script trace in field.rs). The sound clock
/// runs, as in the game. Returns what the player saw and heard, and whether the battle began.
fn rocket_scene_from(start: Cell, key: Cell, free: bool, run: bool) -> (bool, Vec<String>, Vec<&'static str>, String, u16, bool) {
    // A PIKACHU leads the team and follows him, as the owner plays (follow_field.rs: drawn from the trail, it is no object on the map).
    let mut app = app_in("Route24", &[("PIKACHU", 12)], &[], &[]);
    let world = app.world().resource::<Simulation>().world.clone();
    let intro = firered_native_prototype::intro::Intro::load(std::path::Path::new("data/intro.json")).unwrap();
    let dir = std::env::temp_dir().join(format!("fr3d-route24-rocket-{}-{}-{}", std::process::id(), start.0, start.1));
    std::fs::create_dir_all(dir.join("music")).unwrap();
    let rocket_song = super::super::music::encounter_file(283).unwrap();
    for f in [rocket_song, "battle_trainer"] {
        std::fs::write(dir.join("music").join(format!("{f}.wav")), b"").unwrap();
    }
    app.world_mut().resource_mut::<Preferences>().actor_scenes = true;
    app.insert_resource(super::super::music::Music::new(dir.clone(), true))
        .init_resource::<super::super::battle_director::Director>()
        .insert_resource(super::super::welcome_screen::WelcomeScreen::new(intro))
        .init_resource::<super::super::follow_field::Follow>()
        .add_systems(Update, super::super::follow_field::observe)
        .add_systems(Update, super::super::music::update.after(update));
    app.add_systems(Update, super::super::sound_device::advance);
    app.world_mut().spawn((Window::default(), bevy::window::PrimaryWindow));
    // The bridge's five trainers have been fought (none of them stops him), nobody else.
    {
        let probe = Field::new(0);
        let map = app.world().resource::<Simulation>().game.map.clone();
        for npc in &world.map(&map).npcs {
            if ["Ethan", "Reli", "Timmy", "Ali", "Cale"].iter().any(|n| npc.script == format!("Route24_EventScript_{n}")) {
                let id = Vm::start(&probe.data, &npc.script).ok().and_then(|vm| vm.peek_trainer(&probe.data)).expect("a trainer");
                app.world_mut().resource_mut::<Session>().state.events.flag_set(0x500 + id);
            }
        }
    }
    for _ in 0..30 {
        app.update();
    }
    {
        let mut sim = app.world_mut().resource_mut::<Simulation>();
        sim.game.position = start;
        sim.game.facing = key;
        sim.game.motion = None;
        // Free movement is the way the game is played (main.rs `tick` calls the free controller every tick), the keys a vector.
        sim.free = firered_native_prototype::free::Controller::new(&sim.game);
        sim.free_active = free;
    }
    let mut lines: Vec<String> = Vec::new();
    let mut heard: Vec<&'static str> = Vec::new();
    let mut began = false;
    let mut sighted = String::new();
    for n in 0..3000u32 {
        app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(17));
        {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.reset_all();
            if n % 4 == 0 {
                keys.press(KeyCode::Space);
            }
        }
        {
            let mut sim = app.world_mut().resource_mut::<Simulation>();
            let sim = &mut *sim;
            if free {
                let Simulation { game, world, free, .. } = sim;
                free.tick(game, world, [key.0 as f32, key.1 as f32], run, false);
            } else if !sim.game.script_locked && sim.game.pending_script.is_none() && sim.game.dialogue.is_none() {
                sim.game.tick(&sim.world, Input { direction: Some(key), ..Default::default() });
            }
        }
        app.update();
        if sighted.is_empty() && app.world().resource::<Field>().sighting.is_some() {
            sighted = format!("a trainer's sighting began at frame {n} with the player at {:?}", app.world().resource::<Simulation>().game.position);
        }
        let line = app.world().resource::<Simulation>().game.dialogue.as_ref().and_then(|(_, pages, at)| pages.get(*at).cloned());
        if let Some(line) = line {
            if lines.last() != Some(&line) {
                lines.push(line);
            }
        }
        let wanted = app.world().resource::<super::super::music::Music>().wanted.unwrap_or("");
        if heard.last() != Some(&wanted) {
            heard.push(wanted);
        }
        if let Some(battle) = Some(app.world().resource::<super::super::battle_screen::Screen>()).filter(|b| b.active) {
            let _ = battle;
            began = true;
            break;
        }
    }
    // The player wins; the script goes on to its end (the defeat line, the Rocket's last words, the scene's variable), the player free.
    if began {
        {
            let mut battle = app.world_mut().resource_mut::<super::super::battle_screen::Screen>();
            battle.battle.winner = Some(0);
            battle.active = false;
        }
        for n in 0..3000u32 {
            app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(17));
            {
                let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
                keys.reset_all();
                if n % 4 == 0 {
                    keys.press(KeyCode::Space);
                }
            }
            app.update();
            let line = app.world().resource::<Simulation>().game.dialogue.as_ref().and_then(|(_, pages, at)| pages.get(*at).cloned());
            if let Some(line) = line {
                if lines.last() != Some(&line) {
                    lines.push(line);
                }
            }
            let wanted = app.world().resource::<super::super::music::Music>().wanted.unwrap_or("");
            if heard.last() != Some(&wanted) {
                heard.push(wanted);
            }
            let sim = app.world().resource::<Simulation>();
            if app.world().resource::<Field>().vm.is_none() && sim.game.pending_script.is_none() && !sim.game.script_locked && sim.game.dialogue.is_none() {
                break;
            }
        }
        // The battle's song fades out for FadeOutMapMusic(5)'s eighty frames, then the map's (or the saved) song starts (script_music.rs).
        for _ in 0..300 {
            app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(17));
            app.update();
            let wanted = app.world().resource::<super::super::music::Music>().wanted.unwrap_or("");
            if heard.last() != Some(&wanted) {
                heard.push(wanted);
            }
        }
    }
    let sim = app.world().resource::<Simulation>();
    let free_again = app.world().resource::<Field>().vm.is_none() && sim.game.pending_script.is_none() && !sim.game.script_locked && sim.game.dialogue.is_none();
    let scene = app.world().resource::<Session>().state.events.var_get(0x406b).unwrap_or(0xffff);
    let because = format!("{sighted} | {}", app.world().resource::<Field>().ended_because);
    let _ = std::fs::remove_dir_all(dir);
    (began, lines, heard, because, scene, free_again)
}

#[test]
fn route24_rocket_scene_from_the_bridge_to_the_battle_with_its_song() {
    let rocket_song = super::super::music::encounter_file(283).unwrap();
    for (what, start, key, free) in [("from the west", Cell(9, 15), Cell(1, 0), false), ("from the south", Cell(11, 16), Cell(0, -1), false), ("from the west, free", Cell(9, 15), Cell(1, 0), true), ("from the south, free", Cell(11, 16), Cell(0, -1), true), ("from the west, free, running", Cell(6, 15), Cell(1, 0), true), ("from the far south, along the bridge", Cell(11, 33), Cell(0, -1), false), ("from the far south, along the bridge, free", Cell(11, 33), Cell(0, -1), true)] {
        let (began, lines, heard, because, scene, free_again) = rocket_scene_from(start, key, free, what.ends_with("running"));
        assert!(began, "{what}: the Rocket's battle never began: {lines:?} {heard:?} {because}");
        assert!(lines.iter().any(|l| l.contains("RED received a NUGGET")), "{what}: {lines:?}");
        assert!(lines.iter().any(|l| l.contains("join TEAM ROCKET")), "{what}: {lines:?}");
        // The Rocket song is asked for after the offer and is what is wanted when the battle begins.
        assert!(heard.contains(&rocket_song), "{what}: MUS_ENCOUNTER_ROCKET was never asked for: {heard:?}");
        // After the battle: the Rocket's last words, the scene marked done (VAR_MAP_SCENE_ROUTE24 1), the player free; the map's own song is back.
        assert!(lines.iter().any(|l| l.contains("top leader in TEAM ROCKET")), "{what}: {lines:?}");
        assert_eq!((scene, free_again), (1, true), "{what}: the scene did not end: {lines:?} {heard:?}");
        assert_ne!(heard.last(), Some(&rocket_song), "{what}: the Rocket song stays after the scene: {heard:?}");
    }
}

/// A game standing on the map whose decomp name is `source` (a house, a town) with `team` (kind, level) and variables set.
pub(super) fn app_in(source: &str, team: &[(&str, u8)], flags: &[u16], vars: &[(u16, u16)]) -> App {
    let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
    let id = world.maps.iter().find(|m| m.source == source).unwrap_or_else(|| panic!("{source} is not in the world")).id.clone();
    let mut game = Game::new(&world, &id);
    game.field_scripts = true;
    let mut session = Session::open(Default::default(), false, &mut game, &world);
    for (kind, level) in team {
        let id = session.data.ids[&format!("SPECIES_{kind}")];
        let mon = Pokemon::create(&session.data, &mut session.state.rng, id, *level, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
        session.state.party.push(mon);
    }
    for flag in flags {
        session.state.events.flag_set(*flag);
    }
    for (var, value) in vars {
        session.state.events.var_set(*var, *value).unwrap();
    }
    let mut prefs = Preferences::load(Default::default());
    prefs.field_scripts = true;
    prefs.actor_scenes = false;
    prefs.music = false;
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
    .init_resource::<super::super::script_music::ScriptMusic>()
    .insert_resource(super::super::battle_screen::Screen::new(false))
    .insert_resource(super::super::roaming::Roamers::new(1))
    .insert_resource(super::super::sound_device::SoundPlayer::new(std::path::PathBuf::from("no-such-folder"), true))
    .init_resource::<Team>()
    .init_resource::<Evolution>()
    .init_resource::<super::super::boxes_screen::BoxesScreen>()
    .init_resource::<super::super::script_music::ScriptMusic>()
    .insert_resource(super::super::shop_screen::ShopScreen::new(firered_native_prototype::shops::Shops::default()))
    .insert_resource(ButtonInput::<KeyCode>::default())
    .insert_resource(Time::<()>::default())
    .add_systems(Update, update);
    // The map's entry scripts and the person are in place before the player speaks.
    for _ in 0..30 {
        app.update();
    }
    app
}

/// A trainer spoken to from behind or from the side turns to the player (faceplayer, trainer_battle.inc: EventScript_TryDoNormalTrainerBattle),
/// before the battle and after it, through the real keys: A on the trainer, and he faces the player when his first line is up and
/// stays turned while it is open. Every trainer of a few maps, so the kinds of trainer (still, walking, looking around) are all met.
#[test]
fn a_trainer_talked_to_turns_to_the_player_before_and_after_the_battle() {
    let (mut bad, mut skipped, mut checked, mut caught) = (Vec::new(), Vec::new(), 0, 0);
    for source in ["Route3", "ViridianForest", "PewterCity_Gym", "Route24", "Route25"] {
        let probe = app_in(source, &[("CHARMANDER", 12)], &[], &[]);
        let scripts: Vec<(String, u16)> = probe
            .world()
            .resource::<Field>()
            .actors
            .actors
            .iter()
            .filter(|a| a.present && a.object.trainer_type != 0)
            .map(|a| (a.object.script.clone(), a.object.local_id))
            .collect();
        drop(probe);
        for (script, _id) in scripts {
            for fought in [false, true] {
                for side in ["behind", "side"] {
                    let mut app = app_in(source, &[("CHARMANDER", 12)], &[], &[]);
                    // The game as played: the map's scenes and the people's own movements are on.
                    app.world_mut().resource_mut::<Preferences>().actor_scenes = true;
                    for _ in 0..30 {
                        app.update();
                    }
                    if fought {
                        // Every trainer has been beaten.
                        for trainer in 1..1000 {
                            app.world_mut().resource_mut::<Session>().state.events.flag_set(0x500 + trainer);
                        }
                    }
                    let (at, away) = {
                        let field = app.world().resource::<Field>();
                        let a = field.actors.actors.iter().find(|a| a.object.script == script).unwrap();
                        (a.at, a.facing)
                    };
                    let towards = if side == "behind" { Cell(-away.0, -away.1) } else { Cell(-away.1, away.0) };
                    {
                        let mut sim = app.world_mut().resource_mut::<Simulation>();
                        sim.game.position = at.offset(towards);
                        sim.game.facing = Cell(-towards.0, -towards.1);
                        let world = sim.world.clone();
                        sim.game.interact(&world);
                        if sim.game.pending_script.as_ref().map(|s| s.0.as_str()) != Some(script.as_str()) {
                            skipped.push(format!("{source} {script} from {side}: A does not reach him"));
                            continue;
                        }
                    }
                    let mut said = false;
                    for frame in 0..900 {
                        app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(17));
                        {
                            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
                            keys.reset_all();
                            if frame % 4 == 0 && said {
                                keys.press(KeyCode::Space);
                            }
                        }
                        app.update();
                        if app.world().resource::<Simulation>().game.dialogue.is_some() {
                            said = true;
                            checked += 1;
                            let field = app.world().resource::<Field>();
                            let a = field.actors.actors.iter().find(|a| a.object.script == script).unwrap();
                            // The cell the player was put on can lie in another trainer's line of sight; that trainer's sighting has
                            // then started (FireRed's own: Red would have been caught stepping in, before he could press A). Counted, few.
                            if field.sighting.is_some() {
                                caught += 1;
                            } else if a.facing != towards {
                                bad.push(format!("{source} {script} (fought {fought}, from {side}): facing {:?}, player at {towards:?}", a.facing));
                            }
                            break;
                        }
                    }
                    if !said {
                        bad.push(format!("{source} {script} (fought {fought}, from {side}): no line"));
                    }
                }
            }
        }
    }
    assert!(checked >= 20, "{checked} talks checked; skipped {skipped:#?}");
    assert!(caught <= 2, "{caught} talks were cut by another trainer's sighting");
    assert!(bad.is_empty(), "{bad:#?}");
}

/// What the player and the game did in one talk.
pub(super) struct Talk {
    /// Every line the box and the trade's scene said, in order.
    pub(super) said: Vec<String>,
    /// The kind in the traded slot when the scene's last line waited for A: still the one sent (the C swaps when A ends it).
    at_a: Option<u16>,
}

/// The player walks up to the person whose script is `script` and presses A (`Game::interact`), then plays the talk to its end:
/// A through the lines, `answers` to the YES / NO questions in order (YES when they run out), `pick` at the chooser.
pub(super) fn talk(app: &mut App, script: &str, answers: &[u16], pick: Pick) -> Talk {
    {
        let mut sim = app.world_mut().resource_mut::<Simulation>();
        let map = sim.world.map(&sim.game.map);
        let at = map.npcs.iter().find(|n| n.script == script).unwrap_or_else(|| panic!("nobody here says {script}")).at;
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
    let (mut said, mut started, mut answered, mut at_a) = (Vec::new(), false, 0, None);
    for frame in 0..6000 {
        app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(17));
        {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.reset_all();
            if frame % 4 == 0 {
                keys.press(KeyCode::Space);
            }
        }
        // The sound player's clock runs a fanfare out (`waitfanfare`), as its own system does in the game.
        app.world_mut().resource_mut::<super::super::sound_device::SoundPlayer>().sounds.advance(0.05);
        app.update();
        if app.world().resource::<Field>().active() {
            started = true;
        }
        let mut note = |line: String| {
            if said.last() != Some(&line) {
                said.push(line);
            }
        };
        if let Some((_, pages, at)) = &app.world().resource::<Simulation>().game.dialogue {
            if let Some(line) = pages.get(*at) {
                note(line.clone());
            }
        }
        if let Some(run) = &app.world().resource::<Evolution>().run {
            note(evolution_screen::line(run, ""));
        }
        // A YES / NO question (the list part, choice_screen.rs).
        if app.world().resource::<Field>().wants_choice() {
            app.world_mut().resource_mut::<Field>().answer_choice(answers.get(answered).copied().unwrap_or(1), true);
            answered += 1;
        }
        // The Move Deleter's second screen: the moves of the Pokemon chosen, A on one (Team's own keys, then the answer the script reads).
        if app.world().resource::<Team>().deleter {
            let world = app.world_mut();
            let mut team = std::mem::take(&mut *world.resource_mut::<Team>());
            let Pick::Forget { move_at, .. } = pick else { panic!("the Move Deleter's chooser opened for a pick that is not his") };
            {
                let mut session = world.resource_mut::<Session>();
                let session = &mut *session;
                let slot = team.cursor;
                let (data, mon) = (&session.data, &mut session.state.party[slot]);
                let name = mon.nickname.clone().unwrap_or_default();
                for _ in 0..move_at.unwrap_or(0) {
                    team_screen::menu_press(&mut team, Press::Down, mon, &name, data);
                }
                team_screen::menu_press(&mut team, if move_at.is_some() { Press::Confirm } else { Press::Back }, mon, &name, data);
                assert!(!team.open, "A or B closes the move chooser");
                team_screen::answer_deleter(&mut session.state, &mut team);
            }
            *world.resource_mut::<Team>() = team;
        }
        if app.world().resource::<Team>().open {
            // The script waits while the chooser is open: the field does not run (waitstate).
            assert!(app.world().resource::<Team>().mode == Mode::Choose && app.world().resource::<Field>().active());
            let world = app.world_mut();
            let mut team = std::mem::take(&mut *world.resource_mut::<Team>());
            assert_eq!(team.cursor, 0, "InitPartyMenu leaves the cursor on the first card");
            let len = world.resource::<Session>().state.party.len();
            let effect = match pick {
                Pick::Slot(down) | Pick::Forget { slot: down, .. } => {
                    for _ in 0..down {
                        team.press(Press::Down, len, "");
                    }
                    team.press(Press::Confirm, len, "")
                }
                Pick::Cancel => team.press(Press::Back, len, ""),
            };
            assert!(!team.open, "A or B closes the chooser");
            team_screen::answer_choice(&mut world.resource_mut::<Session>().state, &effect);
            *world.resource_mut::<Team>() = team;
            assert!(matches!(effect, Effect::Chosen(_) | Effect::Cancelled));
        }
        // A trade's scene runs on the evolution stage; its last line waits for A.
        if let Some(run) = app.world().resource::<Evolution>().run.clone().filter(|r| r.trade.is_some()) {
            started = true;
            let waiting = run.phase == evolution_screen::Phase::Done;
            if waiting && at_a.is_none() {
                at_a = app.world().resource::<Session>().state.party.get(run.slot).map(|m| m.species);
            }
            // A is pressed a few frames after the last line is up.
            let a = waiting && frame % 4 == 0 && at_a.is_some() && frame > 0;
            app.world_mut().resource_scope(|world, mut evo: Mut<Evolution>| {
                world.resource_scope(|world, mut sound: Mut<super::super::sound_device::SoundPlayer>| {
                    let mut session = world.resource_mut::<Session>();
                    evo.advance_trade(&mut session, &mut sound, 1. / 60., a);
                });
            });
        }
        let sim = app.world().resource::<Simulation>();
        if started && !app.world().resource::<Field>().active() && sim.game.dialogue.is_none() && app.world().resource::<Evolution>().run.is_none() {
            return Talk { said, at_a };
        }
    }
    panic!("{script} did not end: {said:?} waiting on {}", app.world().resource::<Field>().waiting_on());
}

/// `special ChoosePartyMon` (FireRed's party_menu_specials.c:14 with the team screen as its chooser): Daisy's grooming in Pallet
/// Town with two Pokemon, started by A on her. The script asks, the team screen opens as the chooser, the script waits; slot 2
/// chosen, VAR_0x8004 is 1 and FireRed's own script goes on with slot 2 (the grooming raises ITS friendship and no other's); B
/// gives FireRed's SLOT_CANCEL (7) and her line for it.
#[test]
fn daisy_grooms_the_pokemon_the_chooser_gave_and_a_cancel_gets_her_line() {
    let groom = |pick| {
        // The massage's step counter has run up to 500 (VAR_MASSAGE_COOLDOWN_STEP_COUNTER): she offers.
        let mut app = app_in("PalletTown_RivalsHouse", &[("CHARMANDER", 8), ("CHARMANDER", 8)], &[FLAG_SYS_GAME_CLEAR], &[(0x4025, 500)]);
        let before: Vec<u8> = app.world().resource::<Session>().state.party.iter().map(|m| m.friendship).collect();
        let said = talk(&mut app, "PalletTown_RivalsHouse_EventScript_Daisy", &[], pick).said;
        let session = app.world().resource::<Session>();
        (said, before, session.state.party.iter().map(|m| m.friendship).collect::<Vec<u8>>(), session.state.events.var_get(0x8004).unwrap())
    };
    let (said, before, after, slot) = groom(Pick::Slot(1));
    assert_eq!(slot, 1);
    assert!(said.iter().any(|l| l.contains("get it looking")) && said.iter().any(|l| l.contains("There you go! All done.")), "{said:?}");
    assert!(after[1] > before[1] && after[0] == before[0], "{before:?} {after:?}");
    let (said, before, after, slot) = groom(Pick::Cancel);
    assert_eq!(slot, team_screen::CHOOSE_CANCEL);
    assert!(said.iter().any(|l| l.contains("You don't need any grooming done?")), "{said:?}");
    assert!(!said.iter().any(|l| l.contains("get it looking")) && after == before, "{said:?}");
}

/// FireRed's in-game trades (trade_scene.c, ingame_trades.h) from the player's A on REYLEY in Route 2's house: declined once
/// (his "Awww! Oh, well..."), then accepted: FireRed's lines of the scene in order; the Pokemon is still the one sent when the last
/// line waits for A (the C swaps in STATE_TRY_EVOLUTION, after A); then the table's MIMIEN is in the ABRA's place (MR. MIME at the
/// ABRA's level, OT REYLEY, ID 1985, personality, IVs, friendship 70, not the player's), the flag set, the POKeDEX has it; a second
/// talk says "Isn't my old MR. MIME great?"; another kind chosen is refused in FireRed's words and changes nothing.
#[test]
fn route_2s_trade_gives_the_tables_pokemon_and_the_refusals_and_after_lines_are_firereds() {
    let mut app = app_in("Route2_House", &[("CHARMANDER", 12), ("ABRA", 8)], &[], &[]);
    let declined = talk(&mut app, "Route2_House_EventScript_Reyley", &[0], Pick::Cancel).said;
    assert!(declined.iter().any(|l| l.contains("Awww!")) && !declined.iter().any(|l| l.contains("sent to")), "{declined:?}");
    assert!(app.world().resource::<Session>().state.party.iter().all(|m| m.ot_name.is_none()), "nothing changed");
    let done = talk(&mut app, "Route2_House_EventScript_Reyley", &[1], Pick::Slot(1));
    let said = done.said;
    let at = |needle: &str| said.iter().position(|l| l.contains(needle)).unwrap_or_else(|| panic!("{needle:?} not said: {said:?}"));
    assert!(at("ABRA will be\nsent to REYLEY.") < at("Bye-bye, ABRA!") && at("Bye-bye, ABRA!") < at("REYLEY sent over MIMIEN.") && at("REYLEY sent over MIMIEN.") < at("Take good care of MIMIEN!") && at("Take good care of MIMIEN!") < at("Hey, thanks!"), "{said:?}");
    let session = app.world().resource::<Session>();
    let (mime, abra) = (session.data.ids["SPECIES_MR_MIME"], session.data.ids["SPECIES_ABRA"]);
    assert_eq!(done.at_a, Some(abra), "when the last line waits for A the party still holds the ABRA");
    let got = &session.state.party[1];
    assert_eq!((got.species, got.level, got.friendship, got.ot_id, got.personality), (mime, 8, 70, 1985, 0x9cae), "the table's MR. MIME at the ABRA's level");
    assert_eq!((got.nickname.as_deref(), got.ot_name.as_deref(), got.held_item, got.ivs), (Some("MIMIEN"), Some("REYLEY"), 0, [20, 15, 17, 24, 23, 22]));
    assert!(session.state.is_other_trainer(got) && !session.state.is_other_trainer(&session.state.party[0]) && session.state.party.len() == 2);
    assert!(session.state.events.flag_get(FLAG_DID_MIMIEN_TRADE) && session.state.pokedex.caught_national(122));
    assert_eq!(session.state.party[1].hp, session.state.party[1].stats[0]);
    let again = talk(&mut app, "Route2_House_EventScript_Reyley", &[], Pick::Slot(1)).said;
    assert!(again.iter().any(|l| l.contains("Isn't my old MR. MIME great?")), "{again:?}");
    // Another kind: FireRed's refusal, nothing changes.
    let mut app = app_in("Route2_House", &[("CHARMANDER", 12), ("ABRA", 8)], &[], &[]);
    let said = talk(&mut app, "Route2_House_EventScript_Reyley", &[], Pick::Slot(0)).said;
    assert!(said.iter().any(|l| l.contains("That's no ABRA!")), "{said:?}");
    let session = app.world().resource::<Session>();
    assert!(session.state.party.iter().all(|m| m.ot_name.is_none()) && !session.state.events.flag_get(FLAG_DID_MIMIEN_TRADE));
}

/// Puts the game's own people of the map the player stands on among its people (what the field's actors do each frame with the
/// scenes on), under the rules the session holds.
fn own_people_in(app: &mut App) {
    app.world_mut().resource_scope(|world, session: Mut<Session>| {
        let mut sim = world.resource_mut::<Simulation>();
        let map = sim.game.map.clone();
        let mut actors = firered_native_prototype::actors::Actors::default();
        actors.load(&firered_native_prototype::actors::Data::source(), &map, &session.state, &[]).unwrap();
        actors.sync(&mut sim.world, &session.state);
    });
}

/// FV-3, FV-6, FV-8, FV-11 through the real path, from the player's A on the trader in Cerulean's POKeMON CENTER: with REGIONAL FORMS
/// off nobody is there; on, FireRed's own trade flow runs (the question, the chooser, the scene, FireRed's lines). A Kanto RATTATA
/// is taken and the Alolan RATTATA comes at its level (OT KALANI, the form's own types and abilities, friendship 70), the form is
/// seen on the POKeDEX, and it is not the Kanto form the trader asks for any more (the second talk refuses it in FireRed's words); a
/// kind that is not the one asked for is refused too, and nothing changes.
#[test]
fn an_alolan_trader_takes_a_kanto_rattata_and_gives_an_alolan_one() {
    use firered_native_prototype::{core::Rules, forms};
    const SCRIPT: &str = "OwnScene_AlolanTrade_Rattata";
    let mut app = app_in("CeruleanCity_PokemonCenter_1F", &[("CHARMANDER", 12), ("RATTATA", 9)], &[], &[]);
    // Off: no one is there to talk to.
    app.world_mut().resource_mut::<Session>().state.rules = Some(Rules::firered());
    own_people_in(&mut app);
    assert!(!app.world().resource::<Simulation>().world.map("cerulean_center").npcs.iter().any(|n| n.script == SCRIPT), "REGIONAL FORMS off: no trader");
    // On.
    app.world_mut().resource_mut::<Session>().state.rules = Some(Rules::modern());
    own_people_in(&mut app);
    // A kind that is not the one asked for: FireRed's refusal, nothing changes.
    let refused = talk(&mut app, SCRIPT, &[1], Pick::Slot(0)).said;
    assert!(refused.iter().any(|l| l.contains("That's no RATTATA!")), "{refused:?}");
    assert!(app.world().resource::<Session>().state.party.iter().all(|m| m.ot_name.is_none() && m.form == forms::KANTO));
    // The trade.
    let done = talk(&mut app, SCRIPT, &[1], Pick::Slot(1));
    let session = app.world().resource::<Session>();
    let rattata = session.data.ids["SPECIES_RATTATA"];
    assert_eq!(done.at_a, Some(rattata), "while the scene waits for A the Kanto RATTATA is still in the slot");
    let got = &session.state.party[1];
    assert_eq!((got.species, got.form, got.level, got.friendship), (rattata, forms::ALOLAN, 9, 70));
    assert_eq!((got.ot_name.as_deref(), got.nickname.as_deref()), (Some("KALANI"), Some("RATTATA")));
    let row = session.data.kind_row(rattata, forms::ALOLAN).unwrap();
    let ability = row.abilities[usize::from(got.ability_num).min(1)];
    assert!(row.abilities.contains(&ability) && ability != session.data.species[&rattata].abilities[0], "the form's own ability, never the Kanto form's");
    assert_eq!(super::super::pokemon_screen::types_of(&session.data, rattata, forms::ALOLAN), vec![17, 0], "DARK and NORMAL (FireRed's numbers: no FAIRY to leave out)");
    assert!(session.state.pokedex.forms_seen(rattata) == vec![forms::ALOLAN] && session.state.pokedex.caught_national(19));
    assert!(session.state.is_other_trainer(got) && session.state.party.len() == 2);
    // Once, as each of FireRed's in-game trades is: the flag is set, a second Kanto RATTATA is not taken, nothing is asked.
    assert!(app.world().resource::<Session>().state.events.flag_get(firered_native_prototype::game_flags::id("FLAG_GAME_ALOLAN_TRADE_RATTATA")));
    app.world_mut().resource_scope(|_, mut session: Mut<Session>| {
        let second = firered_native_prototype::core::Pokemon::create(&session.data, &mut firered_native_prototype::core::Rng { state: 3, calls: 0 }, rattata, 5, 15, Some(7), firered_native_prototype::core::OtId::Player, 1).unwrap();
        session.state.party.push(second);
    });
    let again = talk(&mut app, SCRIPT, &[1], Pick::Slot(2)).said;
    assert!(again.iter().any(|l| l.contains("Thanks again")), "{again:?}");
    let session = app.world().resource::<Session>();
    assert_eq!((session.state.party[1].form, session.state.party[2].form, session.state.party[2].ot_name.is_none()), (forms::ALOLAN, forms::KANTO, true));
}

/// FV-3: one trader per kind, ten in all, each with a flag of its own (FireRed's unused 0x0B0 to 0x0BA but 0x0B6, listed in game-flags.json),
/// and the Centers they stand in are Cerulean, Vermilion, Route 10, Lavender, Celadon and Fuchsia.
#[test]
fn each_alolan_trader_has_a_flag_of_its_own_and_a_place_in_a_center() {
    let kinds = ["RATTATA", "GEODUDE", "DIGLETT", "SANDSHREW", "VULPIX", "RAICHU", "MAROWAK", "MEOWTH", "GRIMER", "EXEGGUTOR"];
    let ids: Vec<u16> = kinds.iter().map(|k| firered_native_prototype::game_flags::id(&format!("FLAG_GAME_ALOLAN_TRADE_{k}"))).collect();
    assert_eq!(ids, vec![0x0B0, 0x0B1, 0x0B2, 0x0B3, 0x0B4, 0x0B5, 0x0B7, 0x0B8, 0x0B9, 0x0BA]);
    let people = &firered_native_prototype::own_scenes::file().people;
    let mut centers = std::collections::BTreeMap::<String, usize>::new();
    for k in kinds {
        let p = people.iter().find(|p| p.id == format!("ALOLAN_TRADER_{k}")).expect(k);
        *centers.entry(p.map.clone()).or_default() += 1;
    }
    assert_eq!(centers.into_iter().collect::<Vec<_>>(), [("celadon_center".to_string(), 2), ("cerulean_center".to_string(), 2), ("fuchsia_center".to_string(), 1), ("lavender_center".to_string(), 2), ("route10_center".to_string(), 1), ("vermilion_center".to_string(), 2)]);
}

/// SAIGE in the Underground Path's north house, the same way: a NIDORAN-male for MS. NIDO, FireRed's side of the table (never
/// LeafGreen's MR. NIDO), holding her TINY MUSHROOM; the two NIDORAN's names are FireRed's, with their signs, in the one table.
#[test]
fn saige_trades_ms_nido_with_her_held_item_and_the_names_are_firereds() {
    let mut app = app_in("UndergroundPath_NorthEntrance", &[("NIDORAN_M", 15)], &[], &[]);
    let said = talk(&mut app, "UndergroundPath_NorthEntrance_EventScript_Saige", &[1], Pick::Slot(0)).said;
    let session = app.world().resource::<Session>();
    let got = &session.state.party[0];
    assert_eq!((session.data.ids["SPECIES_NIDORAN_F"], session.data.ids["ITEM_TINY_MUSHROOM"]), (got.species, got.held_item), "{said:?}");
    assert_eq!((got.nickname.as_deref(), got.ot_name.as_deref(), got.ot_id, got.level), (Some("MS. NIDO"), Some("SAIGE"), 63184, 15));
    assert!(said.iter().any(|l| l.contains("SAIGE sent over MS. NIDO.")), "{said:?}");
    let (f, m) = (session.data.ids["SPECIES_NIDORAN_F"], session.data.ids["SPECIES_NIDORAN_M"]);
    assert_eq!((session.data.species_label(f).as_str(), session.data.species_label(m).as_str()), ("NIDORAN\u{2640}", "NIDORAN\u{2642}"));
    assert_eq!(team_screen::species_name(&session.data, session.data.ids["SPECIES_MR_MIME"]), "MR. MIME", "the Summary reads the same table");
}

/// The fishing guru's brother in Route 12's house (data/maps/Route12_FishingHouse, pokemon_size_record.c): a MAGIKARP shown to him is
/// measured by its personality and IVs; the first one sets the record and earns the NET BALL, the same again is "the same size", a
/// smaller one "doesn't measure up" to the record's length, and backing out of the chooser changes nothing. Lengths worked out by hand
/// from the table: personality 0x1234 and IVs 3, 5, 6, 2, 9, 4 make the hash 0x3D08 (15624), in the 800 band at 79 steps: 879,
/// 9 dm x 879 / 10 = 791 tenths of a centimetre = 31.1 in; hash 0 is 261 = 10.2 in.
#[test]
fn the_fishing_guru_s_brother_measures_a_magikarp_against_the_record() {
    const GURU: &str = "Route12_FishingHouse_EventScript_FishingGuruBrother";
    let mut app = app_in("Route12_FishingHouse", &[("MAGIKARP", 10)], &[0x255], &[]);
    let net_ball = app.world().resource::<Session>().data.ids["ITEM_NET_BALL"];
    {
        let mon = &mut app.world_mut().resource_mut::<Session>().state.party[0];
        mon.personality = 0x1234;
        mon.ivs = [3, 5, 6, 2, 9, 4];
    }
    let count = |app: &App| {
        let s = app.world().resource::<Session>();
        s.data.pocket(net_ball).map_or(0, |p| s.state.bag.pockets[p].iter().filter(|x| x.item == net_ball).map(|x| u32::from(x.quantity)).sum::<u32>())
    };
    // Backing out of the chooser: no record, nothing given.
    talk(&mut app, GURU, &[], Pick::Cancel);
    assert_eq!((app.world().resource::<Session>().state.events.var_get(0x4040).unwrap(), count(&app)), (0, 0));
    // The first one: a record, "Whoa! 31.1 inches!", and the NET BALL.
    let said = talk(&mut app, GURU, &[], Pick::Slot(0)).said;
    assert!(said.iter().any(|l| l.contains("Whoa!") && l.contains("31.1 inches!")), "{said:?}");
    assert_eq!((app.world().resource::<Session>().state.events.var_get(0x4040).unwrap(), count(&app)), (15624, 1));
    // The same one again.
    let said = talk(&mut app, GURU, &[], Pick::Slot(0)).said;
    assert!(said.iter().any(|l| l.contains("31.1 inches?")) && said.iter().any(|l| l.contains("same size as the one")), "{said:?}");
    // A smaller one (hash 0, 10.2 in): it does not measure up to the 31.1-inch one; the record stays.
    {
        let mon = &mut app.world_mut().resource_mut::<Session>().state.party[0];
        mon.personality = 0;
        mon.ivs = [0; 6];
    }
    let said = talk(&mut app, GURU, &[], Pick::Slot(0)).said;
    assert!(said.iter().any(|l| l.contains("10.2 inches long")) && said.iter().any(|l| l.contains("31.1-inch one")), "{said:?}");
    assert_eq!((app.world().resource::<Session>().state.events.var_get(0x4040).unwrap(), count(&app)), (15624, 1));
}
