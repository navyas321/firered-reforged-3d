//! `mod trainer_battle_tests` of `field_screen.rs`, moved out of it whole (tools/split_hot_files.py): nothing here changed.
    use super::*;

    /// S-9 (Y-12), moved by G-4, T-8 and R-11: the end-for-now line is due on Route 13 and on Route 17 (the first maps past the two
    /// sleeping SNORLAX) in a Story game with the RAINBOWBADGE, once on each; not before the badge, not elsewhere (not on Route 3, 5 or
    /// 9 with the earlier badges, not on Route 12 or 16 where the SNORLAX sleep, not in Bill's cottage), not in Free play.
    #[test]
    fn the_story_says_where_it_ends_for_now_once() {
        let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "pewter");
        let mut session = Session::new_game_as(Default::default(), &mut game, &world, firered_native_prototype::core::Play::Story);
        let st = &mut session.state;
        let (said13, said17) = (firered_native_prototype::game_flags::id("FLAG_GAME_STORY_END_SAID_RAINBOW_ROUTE13"), firered_native_prototype::game_flags::id("FLAG_GAME_STORY_END_SAID_RAINBOW_ROUTE17"));
        for far in ["route13", "route17"] {
            assert!(story_ends_here(far, st).is_none(), "{far}: not before the badge");
        }
        for n in 0..3 {
            st.events.flag_set(super::super::trainer_card::FIRST_BADGE_FLAG + n);
        }
        for old in ["route3", "route5", "route9"] {
            assert!(story_ends_here(old, st).is_none(), "{old} says nothing once the RAINBOWBADGE's stretch is in");
        }
        for far in ["route13", "route17"] {
            assert!(story_ends_here(far, st).is_none(), "{far}: not before the RAINBOWBADGE");
        }
        st.events.flag_set(super::super::trainer_card::FIRST_BADGE_FLAG + 3);
        for old in ["route3", "route5", "route9", "route12", "route16", "route25_sea_cottage"] {
            assert!(story_ends_here(old, st).is_none(), "{old}: no line");
        }
        assert_eq!(story_ends_here("route13", st).map(|r| r.said), Some("FLAG_GAME_STORY_END_SAID_RAINBOW_ROUTE13"), "today's end: Route 13");
        assert_eq!(story_ends_here("route17", st).map(|r| r.said), Some("FLAG_GAME_STORY_END_SAID_RAINBOW_ROUTE17"), "and Route 17");
        st.events.flag_set(said13);
        assert!(story_ends_here("route13", st).is_none(), "once on Route 13");
        assert!(story_ends_here("route17", st).is_some(), "Route 17 has its own flag");
        st.events.flag_set(said17);
        assert!(story_ends_here("route17", st).is_none(), "once on Route 17");
        st.play = Some(firered_native_prototype::core::Play::Free);
        st.events.flag_clear(said13);
        assert!(story_ends_here("route13", st).is_none(), "not in Free play");
    }

    /// G-4: the story's end is the table's furthest built stretch. With the RAINBOWBADGE's stretch built, Route 3, Route 5 and Route 9 say
    /// nothing any more and Routes 13 and 17 say the line after the fourth badge, once each; with it not built, before the badge's
    /// stretch is in the game, the old row (Route 9, the THUNDERBADGE) stands; every row's flag is the game's own.
    #[test]
    fn only_the_furthest_built_stretch_says_where_the_story_ends() {
        let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
        for row in &STORY_ENDS {
            assert!(world.maps.iter().any(|m| m.id == row.place), "{} is in the world", row.place);
            let _ = firered_native_prototype::game_flags::id(row.said);
        }
        // The built rows are the table's first ones, so the furthest stretch is the last badge's: today the RAINBOWBADGE's, with its two
        // far ends (Route 13 past the Route 12 SNORLAX, Route 17 past the Route 16 SNORLAX).
        let built = STORY_ENDS.iter().take_while(|r| r.built).count();
        assert!(STORY_ENDS[built..].iter().all(|r| !r.built), "no built row after one that is not");
        let last = STORY_ENDS.iter().filter(|r| r.built).map(|r| r.badge).max();
        assert_eq!(last, Some(4), "today's end: the RAINBOWBADGE's stretch");
        let mut ends: Vec<&str> = STORY_ENDS.iter().filter(|r| r.built && Some(r.badge) == last).map(|r| r.place).collect();
        ends.sort();
        assert_eq!(ends, ["route13", "route17"]);
        let all = STORY_ENDS.each_ref().map(|r| StoryEnd { built: true, ..*r });
        // The THUNDERBADGE's stretch last (the RAINBOWBADGE's two rows not built): Route 9 says it, 0.13.0's end.
        let without_rainbow = [
            StoryEnd { built: true, ..STORY_ENDS[0] },
            StoryEnd { built: true, ..STORY_ENDS[1] },
            StoryEnd { built: true, ..STORY_ENDS[2] },
            StoryEnd { built: false, ..STORY_ENDS[3] },
            StoryEnd { built: false, ..STORY_ENDS[4] },
        ];
        // And the CASCADEBADGE's last: Route 5, 0.12.0's.
        let without_thunder = [
            StoryEnd { built: true, ..STORY_ENDS[0] },
            StoryEnd { built: true, ..STORY_ENDS[1] },
            StoryEnd { built: false, ..STORY_ENDS[2] },
            StoryEnd { built: false, ..STORY_ENDS[3] },
            StoryEnd { built: false, ..STORY_ENDS[4] },
        ];
        let mut game = firered_native_prototype::Game::new(&world, "pewter");
        let mut session = Session::new_game_as(Default::default(), &mut game, &world, firered_native_prototype::core::Play::Story);
        let st = &mut session.state;
        st.events.flag_set(super::super::trainer_card::FIRST_BADGE_FLAG);
        assert!(story_end_in(&all, "route3", st).is_none(), "Route 3's row is no longer said");
        assert!(story_end_in(&all, "route5", st).is_none(), "not before the CASCADEBADGE");
        st.events.flag_set(super::super::trainer_card::FIRST_BADGE_FLAG + 1);
        assert!(story_end_in(&all, "route25_sea_cottage", st).is_none(), "not said in the cottage");
        assert!(story_end_in(&all, "route5", st).is_none(), "Route 5's row is no longer said once the later stretches are built");
        assert_eq!(story_end_in(&without_thunder, "route5", st).map(|r| r.said), Some("FLAG_GAME_STORY_END_SAID_CASCADE"), "0.12.0's end, while the stretch is not built");
        st.events.flag_set(super::super::trainer_card::FIRST_BADGE_FLAG + 2);
        assert!(story_end_in(&all, "route9", st).is_none(), "Route 9's row is no longer said once the RAINBOWBADGE's stretch is built");
        assert_eq!(story_end_in(&without_rainbow, "route9", st).map(|r| r.said), Some("FLAG_GAME_STORY_END_SAID_THUNDER"), "0.13.0's end: the old row stands while the stretch is not built");
        assert!(story_end_in(&without_rainbow, "route13", st).is_none(), "Route 13 says nothing while the stretch is not built");
        assert!(story_end_in(&all, "route13", st).is_none(), "not before the RAINBOWBADGE");
        st.events.flag_set(super::super::trainer_card::FIRST_BADGE_FLAG + 3);
        assert_eq!(story_end_in(&all, "route13", st).map(|r| r.said), Some("FLAG_GAME_STORY_END_SAID_RAINBOW_ROUTE13"));
        assert_eq!(story_end_in(&all, "route17", st).map(|r| r.said), Some("FLAG_GAME_STORY_END_SAID_RAINBOW_ROUTE17"));
        assert!(story_end_in(&without_rainbow, "route13", st).is_none(), "an unbuilt row says nothing");
        st.events.flag_set(firered_native_prototype::game_flags::id("FLAG_GAME_STORY_END_SAID_RAINBOW_ROUTE13"));
        assert!(story_end_in(&all, "route13", st).is_none(), "once");
    }

    /// R-11, the Saffron gates: a build without Saffron City gives a trigger of each of the four gates the guard's own refusal and
    /// any other script is left as it is (the table names FireRed's scripts, and the own script each gives); this build has the city.
    #[test]
    fn a_saffron_gate_gives_its_refusal_until_saffron_is_built() {
        let scripts = firered_native_prototype::field::Data::source();
        for (triggers, closed) in &SAFFRON_GATES {
            assert!(scripts.labels.contains_key(*closed), "{closed} is an own script");
            for t in triggers {
                assert!(scripts.labels.contains_key(*t), "{t} is one of FireRed's");
                assert_eq!(saffron_gate_in((*t).to_string(), false), *closed, "{t}");
                assert_eq!(saffron_gate_in((*t).to_string(), true), *t, "{t}: Saffron built, FireRed's own");
            }
        }
        assert_eq!(saffron_gate_in("Route5_SouthEntrance_EventScript_Guard".to_string(), false), "Route5_SouthEntrance_EventScript_Guard", "the guard's talk is FireRed's");
        assert!(SAFFRON_BUILT, "0.19.0 built Saffron City: the gates run FireRed's own scripts");
    }

    /// R-2 D-2 (C-1 to C-6): the Twins of Route 8 are double trainers (trainerbattle mode 4). With one usable Pokemon,
    /// standing in a twin's sight starts nothing (trainer_see.c CheckTrainer) and talking shows her own "not enough"
    /// line, no battle (EventScript_NotEnoughMonsForDoubleBattle); with two usable the script reaches the battle command
    /// in mode 4.
    #[test]
    fn twins_refuse_with_one_able_pokemon() {
        use firered_native_prototype::core::{OtId, Pokemon};
        let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "route8");
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        let mut field = Field::new(0);
        field.actors.load(&field.actor_data, "route8", &session.state, &[]).unwrap();
        let core = firered_native_prototype::core::Data::source();
        let mut mon = |hp: u16| {
            let mut m = Pokemon::create(&core, &mut session.state.rng, 4, 40, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
            m.hp = hp;
            m
        };
        let (able, fainted) = (mon(30), mon(0));
        for (script, intro, not_enough, trainer) in [
            ("Route8_EventScript_Anne", "Route8_Text_AnneIntro", "Route8_Text_AnneNotEnoughMons", 484u16),
            ("Route8_EventScript_Eli", "Route8_Text_EliIntro", "Route8_Text_EliNotEnoughMons", 484u16),
        ] {
            let (i, at, facing) = field
                .actors
                .actors
                .iter()
                .enumerate()
                .find(|(_, a)| a.object.script == script)
                .map(|(i, a)| (i, a.at, a.facing))
                .expect("the twin stands on Route 8");
            let player = firered_native_prototype::Cell(at.0 + facing.0, at.1 + facing.1);
            // (party, whether the twin sees the player, the lines shown when talked to, the battle started)
            let cases: [(Vec<Pokemon>, bool); 3] = [(vec![able.clone()], false), (vec![able.clone(), fainted.clone()], false), (vec![able.clone(), able.clone()], true)];
            for (party, sees) in cases {
                session.state.party = party.clone();
                let seen = first_seeing(&field.actors, &field.data, &world, "route8", player, &session.state).map(|x| x.0);
                assert_eq!(seen, sees.then_some(i), "{script} with {} Pokemon, {} usable", party.len(), party.iter().filter(|p| p.hp != 0).count());
                let mut vm = Vm::start(&field.data, script).unwrap();
                let (mut shown, mut battle) = (vec![], None);
                for _ in 0..96 {
                    match vm.run(&field.data, &core, &mut session.state, 32).unwrap() {
                        Step::Host(Host::Message(a)) => shown.push(a),
                        Step::Host(Host::TrainerBattle { mode, trainer, .. }) => {
                            battle = Some((mode, trainer));
                            break;
                        }
                        Step::End => break,
                        _ => {}
                    }
                }
                if sees {
                    assert_eq!(battle, Some((4, trainer)), "{script}: two usable Pokemon reach the double battle");
                    assert_eq!(shown, [field.data.label(intro).unwrap()], "{script}: her intro");
                } else {
                    assert_eq!(battle, None, "{script}: no battle");
                    assert_eq!(shown, [field.data.label(not_enough).unwrap()], "{script}: her own refusal line, nothing else");
                }
            }
        }
    }

    /// 0.24.0 (Trainer Tower HOOK(battle start), HOOK(board)): the first floor's own script (TrainerTower_EventScript_DoBattle) runs to its
    /// battle through `CallTrainerTowerFunc`, the battle waits as a trainer battle of the Tower's mode, a win ends it with no money, no
    /// experience and no trainer flag, the script goes on to `ttower_clearedfloor` (the floor is cleared), and the results board reads
    /// the four best times from the save.
    #[test]
    fn a_trainer_tower_floor_runs_to_its_battle_and_a_win_clears_it() -> Result<(), String> {
        use firered_native_prototype::core::{OtId, Pokemon};
        use firered_native_prototype::trainer_tower as tower;
        let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "trainer_tower_1f");
        game.map = "trainer_tower_1f".into();
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        for _ in 0..2 {
            let id = session.state.trainer_id;
            let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 30, 31, Some(0), OtId::Player, id)?;
            session.state.party.push(mon);
        }
        // The lobby's script starts a SINGLE run (ttower_startchallenge: VAR_0x8005 the mode).
        let (sets, words) = (tower::sets(), tower::easy_chat());
        tower::call(&tower::Env { data: &session.data, sets, ec: words }, &mut session.state, tower::Call { func: tower::func::START_CHALLENGE, arg5: 0, ..tower::Call::default() })?;
        assert_eq!(session.state.tower.record().floors_cleared, 0);
        session.state.money = 1000;
        let mut prefs = Preferences::load(Default::default());
        prefs.field_scripts = true;
        prefs.battle_slice = true;
        prefs.actor_scenes = false;
        prefs.music = false;
        let mut field = Field::new(0);
        field.actors.load(&field.actor_data, "trainer_tower_1f", &session.state, &[]).unwrap();
        field.vm = Some(Vm::start(&field.data, "TrainerTower_EventScript_DoBattle")?);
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
            controls: firered_native_prototype::Input::default(),
            moving: false,
            dirty: false,
        })
        .insert_resource(session)
        .insert_resource(prefs)
        .insert_resource(field)
        .insert_resource(Replay::new(false, Default::default(), false))
        .insert_resource(crate::battle_screen::Screen::new(false))
        .insert_resource(crate::roaming::Roamers::new(1))
        .insert_resource(crate::sound_device::SoundPlayer::new(std::path::PathBuf::from("no-such-folder"), true))
        .init_resource::<crate::team_screen::Team>()
        .init_resource::<crate::evolution_screen::Evolution>()
        .init_resource::<crate::script_music::ScriptMusic>()
        .insert_resource(crate::shop_screen::ShopScreen::new(firered_native_prototype::shops::Shops::default()))
        .init_resource::<crate::boxes_screen::BoxesScreen>()
        .insert_resource(ButtonInput::<KeyCode>::default())
        .insert_resource(Time::<()>::default())
        .add_systems(Update, update);
        app.world_mut().resource_mut::<Simulation>().game.script_locked = true;
        app.update();
        assert!(app.world().resource::<Session>().error.is_empty(), "{}", app.world().resource::<Session>().error);
        assert!(app.world().resource::<crate::battle_screen::Screen>().active, "the floor's script began the battle");
        assert!(matches!(app.world().resource::<Field>().waiting, Some(Host::TrainerBattle { mode: TOWER_MODE, trainer: TOWER_TRAINER, .. })));
        {
            let battle = app.world().resource::<crate::battle_screen::Screen>();
            assert!(battle.battle.no_exp, "BATTLE_TYPE_TRAINER_TOWER gives no experience");
            assert!(!battle.battle.double && battle.battle.mons[1].level > 0);
        }
        // The player wins.
        let experience = app.world().resource::<Session>().state.party[0].experience;
        {
            let mut battle = app.world_mut().resource_mut::<crate::battle_screen::Screen>();
            battle.battle.winner = Some(0);
            battle.active = false;
        }
        app.update();
        {
            let session = app.world().resource::<Session>();
            assert!(session.error.is_empty(), "{}", session.error);
            assert_eq!(session.state.money, 1000, "the Tower pays no prize money");
            assert_eq!(session.state.party[0].experience, experience, "and gives no experience");
            assert!(!session.state.events.flag_get(0x500 + TOWER_TRAINER), "the Tower sets no trainer flag");
            assert_eq!(session.state.tower.record().floors_cleared, 1, "the script went on to ttower_clearedfloor: the floor is cleared");
        }
        assert!(!matches!(app.world().resource::<Field>().waiting, Some(Host::TrainerBattle { .. })), "the battle's wait is over");
        // The board reads each mode's best time from the save (a run's time is kept in its mode's record).
        let mut session = app.world_mut().resource_mut::<Session>();
        session.state.tower.records[2].best_time = 4000;
        let Session { data, state, .. } = &mut *session;
        let board = tower::call(&tower::Env { data: &*data, sets, ec: words }, state, tower::Call { func: tower::func::SHOW_RESULTS, ..tower::Call::default() })?.board.ok_or("no board")?;
        let text = tower::board_text(&board);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 4, "a line for each of the four modes");
        assert!(lines[2].ends_with(&tower::time_text(4000)), "{}", lines[2]);
        assert!(lines[0].ends_with(&tower::time_text(tower::MAX_TIME)), "{}", lines[0]);
        Ok(())
    }
    /// S-5 (TRAINERS-who-see-you.md T-b, trainer_see.c): a trainer in Viridian Forest that sees the player shows the
    /// "!" for 60 frames, then walks the tiles between at walking pace (16 frames a tile) to the one beside the
    /// player, facing it, and only then its own script starts. A player out of its line, or past its sight, is not seen.
    #[test]
    fn a_trainer_who_sees_the_player_shows_the_mark_and_walks_up() {
        let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "viridian_forest");
        let session = Session::open(Default::default(), false, &mut game, &world);
        let mut field = Field::new(0);
        field.actors.load(&field.actor_data, "viridian_forest", &session.state, &[]).unwrap();
        let (i, sight) = field
            .actors
            .actors
            .iter()
            .enumerate()
            .filter(|(_, a)| a.present && a.object.trainer_type != 0 && a.object.trainer_sight >= 2)
            .map(|(i, a)| (i, a.object.trainer_sight as i32))
            .next()
            .expect("a trainer with sight 2 or more in the forest");
        let (at, facing, id, script) = {
            let a = &field.actors.actors[i];
            (a.at, a.facing, a.object.local_id, a.object.script.clone())
        };
        let player = firered_native_prototype::Cell(at.0 + facing.0 * sight, at.1 + facing.1 * sight);
        assert_eq!(first_seeing(&field.actors, &field.data, &world, "viridian_forest", player, &session.state), Some((i, sight)));
        let beyond = firered_native_prototype::Cell(at.0 + facing.0 * (sight + 1), at.1 + facing.1 * (sight + 1));
        assert_ne!(first_seeing(&field.actors, &field.data, &world, "viridian_forest", beyond, &session.state).map(|x| x.0), Some(i));
        // The scene, frame by frame as the field runs it (its step, then the actors' tick).
        game.position = player;
        field.actors.exclaim(id);
        let mut sighting = Sighting::new(id, (sight - 1) as u8, script.clone());
        let around = firered_native_prototype::actors::Around { world: &world, frozen: true, selected: 0 };
        let mut frames = 0;
        let started = loop {
            if let Some(label) = sighting.advance(&mut field.actors) {
                break label;
            }
            field.actors.tick(&field.data, &mut game, &around).unwrap();
            frames += 1;
            assert!(frames < 1000, "the scene never ended");
        };
        assert_eq!(started, script);
        let a = &field.actors.actors[i];
        assert_eq!((a.at, a.facing), (firered_native_prototype::Cell(player.0 - facing.0, player.1 - facing.1), facing), "beside the player, facing it");
        let walk = 16 * (sight - 1);
        assert!((60 + walk..=63 + walk).contains(&frames), "{frames} frames: 60 for the mark, {walk} for the walk (16 a tile), and the hand-overs");
    }
    /// The owner's photo: a Rocket grunt's sighting line tagged "Original map scene". A scene that starts by itself (a sighting, a story
    /// tile, an entry script) names no label of the game's own: a sighting's speaker is the seeing trainer, by its local id, and no map
    /// has a person with an internal label for a name.
    #[test]
    fn a_scene_that_starts_by_itself_never_tags_a_line_with_an_internal_label() {
        let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "viridian_forest");
        let session = Session::open(Default::default(), false, &mut game, &world);
        let mut field = Field::new(0);
        field.actors.load(&field.actor_data, "viridian_forest", &session.state, &[]).unwrap();
        let map = world.map("viridian_forest");
        let trainers: Vec<u16> = field.actors.actors.iter().filter(|a| a.present && a.object.trainer_type != 0).map(|a| a.object.local_id).collect();
        assert!(!trainers.is_empty());
        for id in trainers {
            let npc = map.npcs.iter().find(|n| n.local_id == id).expect("the trainer is a person of the map");
            assert_eq!(person_name(map, id), Some(npc.name.clone()).filter(|n| !n.is_empty()), "a sighting names the trainer who saw the player");
        }
        assert_eq!(person_name(map, 0), None, "no one is no name");
        // Nowhere is a person named by a label of the game's own, and no scene starts with one.
        let internal = ["Original map scene", "Safari", "Repel"];
        for m in &world.maps {
            for n in &m.npcs {
                assert!(!internal.contains(&n.name.as_str()), "{}: {}", m.id, n.name);
            }
        }
        let source = [include_str!("field_screen.rs"), include_str!("field_screen_part1.rs"), include_str!("field_screen_part2.rs"), include_str!("field_screen_part3.rs"), include_str!("field_screen_part6.rs")].concat().replace("\r\n", "\n");
        let code = source.split("\n#[cfg(test)]\nmod tests").next().unwrap();
        for line in code.lines().filter(|l| l.contains("pending_script = Some((") && !l.trim_start().starts_with("//")) {
            assert!(!line.contains("Original map scene"), "{line}");
        }
    }
    /// D-569 (the owner: "that original map scene as the speaker in a LOT of places"): a scene that starts by itself names who speaks from its own
    /// script, as the game plays it: the Vermilion pier's ticket check gives the SAILOR it turns, a trainer's sighting gives the trainer's class, a
    /// sign (no person in it) gives no tag.
    #[test]
    fn a_scene_s_speaker_is_taken_from_its_own_script() {
        let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
        let field = firered_native_prototype::field::Data::source();
        let core = firered_native_prototype::core::Data::source();
        // The speaker as the field's update names it: the first person a command names before the first message.
        let speaker = |map: &str, label: &str| {
            let mut state = firered_native_prototype::core::State::new(&core, 42, 1234);
            let mut vm = Vm::start(&field, label).unwrap();
            let mut said = None;
            for _ in 0..64 {
                match vm.run(&field, &core, &mut state, 64).unwrap() {
                    Step::End => break,
                    Step::Host(Host::Message(_)) => break,
                    Step::Host(host) => {
                        said = said.or_else(|| host_speaker(world.map(map), &host));
                    }
                    _ => {}
                }
            }
            said
        };
        assert_eq!(speaker("vermilion", "VermilionCity_EventScript_CheckTicket").as_deref(), Some("Sailor"), "the pier's ticket check");
        let sign = world.maps.iter().find_map(|m| m.signs.iter().find(|s| !s.script.is_empty() && Vm::start(&field, &s.script).is_ok()).map(|s| (m.id.clone(), s.script.clone()))).expect("a sign of some map");
        assert_eq!(speaker(&sign.0, &sign.1), None, "a sign has no one to name");
        // A sighting's speaker is the trainer, by its local id: its class name, as its talk names it.
        let map = world.map("viridian_forest");
        let objects = &ActorData::source().maps["viridian_forest"].objects;
        let seen = objects.iter().find(|o| o.trainer_type != 0).expect("a trainer of Viridian Forest");
        assert!(person_name(map, seen.local_id).is_some_and(|n| !n.is_empty()), "the trainer who sees him is named");
    }
    /// R-2 D-6 (B-11): the Route 8 Twins' own two (trainer 484, built as the field builds them) decide in a double battle
    /// as the decomp draws. For each foe battler, from the generator's state as it stands: the four `simulatedRNG` draws,
    /// then ONE target draw `Random() & BIT_FLANK` (flipped when that place is absent; battle_ai_script_commands.c 302-324),
    /// the four moves scored against that target by the same scripts a single battle runs, then the one tie-break draw
    /// `Random() % numOfBestMoves` (408, with the duplicate a better later move leaves in the list), and the aim
    /// (battle_controller_opponent.c 1376-1384). One draw more than a single battle's decision makes, and none in a single.
    #[test]
    fn twins_ai_picks_a_target_then_a_move() {
        use firered_native_prototype::battle::{choose_in, Battle, DoubleAction, Mon};
        let core = firered_native_prototype::core::Data::source();
        let rules = firered_native_prototype::battle::Data::source();
        let (_, twins) = trainer_foes(&rules, &core, 484).unwrap();
        let twins: Vec<Mon> = twins.into_iter().collect();
        assert_eq!(twins.len(), 2, "ELI and ANNE share one party of two");
        let player = |name: &str| {
            let index = rules.species.iter().position(|s| s.name.eq_ignore_ascii_case(name)).unwrap();
            let mut m = Mon::create_at_level(&rules, index, 22, [31; 6], [0; 6], 0).unwrap();
            m.moves = vec!["MOVE_TACKLE".into()];
            m.pp = vec![35];
            m
        };
        let mut aims = std::collections::BTreeSet::new();
        let mut targets = [0usize; 4];
        for left_gone in [false, true] {
            let mut b = Battle::from_double(&rules, vec![player("Pidgey"), player("Pikachu")], twins.clone(), 0x0D6).unwrap();
            if left_gone {
                // The player's left place is empty (gAbsentBattlerFlags): the target draw is still made and flips to the right.
                b.mons[0].hp = 0;
                b.absent[0] = true;
            }
            for round in 0..40 {
                for foe in [1usize, 3] {
                    let start = b.rng;
                    // The decomp's draws, read off the generator.
                    let mut walk = start;
                    let simulated: [u16; 4] = std::array::from_fn(|_| 100 - walk.next() % 16);
                    let mut target = usize::from(walk.next() & 2);
                    if b.absent[target] {
                        target ^= 2;
                    }
                    // The same scripts against that target in a single battle's call: its first four draws are the same.
                    let mut single = start;
                    let want = choose_in(&rules, &b.mons[foe], &b.mons[target], &mut single, b.split, b.ai_view_for(foe, target)).unwrap();
                    let single_draws = single.calls - start.calls;
                    assert_eq!(want.simulated, simulated);
                    // Now the battle's own: one draw more than the single call made (the target's).
                    let action = b.foe_double_choice(&rules, foe).unwrap();
                    assert_eq!(b.rng.calls - start.calls, single_draws + 1, "one draw more than a single battle's decision (round {round}, battler {foe})");
                    let got = b.last_ai.clone().unwrap();
                    assert_eq!(got.simulated, simulated, "round {round}, battler {foe}");
                    // A script that draws (the same stream, one place later) may score differently; with none beyond the
                    // tie-break, the scores are the single call's.
                    if single_draws == 5 {
                        assert_eq!(got.scores, want.scores, "round {round}, battler {foe}: scored against battler {target}");
                    }
                    // numOfBestMoves as C builds it (with the duplicate a better later move leaves), and the last draw of the
                    // decision, read off the generator, picks the slot.
                    let (mut n, mut best, mut list) = (1usize, got.scores[0], [0usize; 8]);
                    for i in 1..4 {
                        if best < got.scores[i] {
                            (n, best, list[0]) = (1, got.scores[i], i);
                        }
                        if best == got.scores[i] {
                            list[n] = i;
                            n += 1;
                        }
                    }
                    let mut tail = start;
                    for _ in 0..single_draws {
                        tail.next();
                    }
                    let slot = list[usize::from(tail.next()) % n];
                    assert_eq!(b.rng.state, tail.state, "the last draw is the tie-break");
                    assert_eq!(got.slot, slot);
                    let id = b.mons[foe].moves[slot].clone();
                    let kind = firered_native_prototype::engine::active().unwrap().moves[&id].target.clone();
                    let aim = match kind.as_str() {
                        "MOVE_TARGET_USER" | "MOVE_TARGET_USER_OR_SELECTED" => foe,
                        "MOVE_TARGET_BOTH" => if left_gone { 2 } else { 0 },
                        _ => target,
                    };
                    assert_eq!(action, DoubleAction::Move { slot, target: Some(aim) }, "round {round}, battler {foe}: {id}");
                    if !left_gone {
                        targets[target] += 1;
                    } else {
                        assert_eq!(target, 2, "the empty left place flips the draw");
                    }
                    aims.insert((id, aim));
                }
            }
        }
        // Both players' places are drawn as targets, and a USER move aims at its user: the draw and the aim both show.
        assert!(targets[0] > 10 && targets[2] > 10 && targets[1] + targets[3] == 0, "{targets:?}");
        assert!(aims.iter().any(|(_, aim)| matches!(aim, 1 | 3)), "a move at its user: {aims:?}");
        assert!(aims.iter().any(|(_, aim)| matches!(aim, 0 | 2)), "a move at a player: {aims:?}");

        // A single battle's decision draws no target: `foe_decides` makes exactly the draws of `choose_in` and chooses its slot.
        let mut single = Battle::new(&rules, 0x0D6);
        single.is_wild = false;
        single.mons[1] = twins[0].clone();
        let mut same = single.rng;
        let direct = choose_in(&rules, &single.mons[1], &single.mons[0], &mut same, single.split, single.ai_view()).unwrap();
        single.foe_decides(&rules).unwrap();
        assert!(!single.double);
        assert_eq!((single.rng.calls, single.foe_decided), (same.calls, Some(direct.slot)));
    }

    use firered_native_prototype::core::{OtId, Pokemon};

    /// 0.9.1 (Brock's ONIX, SCREECH), 0.17.2 (every kind can battle): every trainer in the game's data has its party made, under
    /// both rule sets, with no panic and no error: the battle data holds every kind of FireRed's table (the Sevii Islands' and the
    /// League's kinds past the 151 among them), so no party is "not battle-ready".
    #[test]
    fn every_trainer_s_party_is_made_under_both_rules() {
        let data = firered_native_prototype::core::Data::source();
        let fire = firered_native_prototype::battle::Data::source();
        for rules in [fire.clone(), fire.with_modern_numbers().unwrap()] {
            let (mut trainers, mut made, mut failures) = (0, 0, Vec::new());
            let mut numbers: Vec<u16> = data.trainers.keys().filter_map(|k| k.parse().ok()).collect();
            numbers.sort_unstable();
            for number in numbers {
                let party = &data.trainer(number).unwrap().party;
                trainers += 1;
                match trainer_foes(&rules, &data, number) {
                    Ok((_, foes)) => {
                        assert_eq!(foes.len(), party.len(), "trainer {number}");
                        assert!(foes.iter().all(|m| !m.moves.is_empty() && m.moves.len() == m.pp.len()), "trainer {number}");
                        // The name a "sent out" line says: every Pokemon of every party has its kind's own name (never blank).
                        for (m, (kind, ..)) in foes.iter().zip(party.iter()) {
                            assert!(!m.name.trim().is_empty() && m.name == data.species_label(*kind), "trainer {number}: {:?} for kind {kind}", m.name);
                        }
                        made += foes.len();
                    }
                    Err(e) => failures.push(format!("trainer {number}: {e}")),
                }
            }
            println!(
                "{} rules: {trainers} trainers, {made} Pokemon made; {} failures",
                if rules.modern_numbers { "Modern" } else { "FireRed" },
                failures.len()
            );
            assert!(failures.is_empty(), "{failures:?}");
            assert_eq!(trainers, data.trainers.len());
        }
    }

    /// 0.17.2 (every kind can battle): the Trainer Tower floors #464 found hold FERALIGATR (Single_1, trainer 0) and MAGCARGO
    /// (Single_4, trainer 0), kinds past the 151 that the battle data did not hold. A floor party of the two, made from the Tower's own
    /// rows as `CreateBattleTowerMon` makes them, starts its battle through the Tower's own start (`start_tower_battle`: the foes become a
    /// trainer's party, the first in the field, the second on the bench), under both rule sets.
    #[test]
    fn a_tower_floor_party_of_feraligatr_and_magcargo_starts_its_battle() -> Result<(), String> {
        use firered_native_prototype::core::{OtId, Pokemon};
        use firered_native_prototype::trainer_tower as tower;
        let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "trainer_tower_1f");
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        let id = session.state.trainer_id;
        let player = Pokemon::create(&session.data, &mut session.state.rng, 4, 30, 31, Some(0), OtId::Player, id)?;
        session.state.party.push(player);
        let sets = tower::sets();
        let row = |species: &str| {
            sets.floors.values().flat_map(|f| f.trainers.iter().flatten()).flat_map(|t| &t.mons).find(|m| m.species == species).cloned().ok_or(format!("the Tower has no {species}"))
        };
        let foes = vec![
            tower::tower_mon(&session.data, &row("SPECIES_FERALIGATR")?, 30, id)?,
            tower::tower_mon(&session.data, &row("SPECIES_MAGCARGO")?, 30, id)?,
        ];
        let encounter = tower::Encounter {
            foes,
            double: false,
            no_exp: true,
            no_money: true,
            name: "MARK".into(),
            class_name: "HIKER".into(),
            pic: None,
            speeches: vec![],
        };
        for modern in [false, true] {
            let mut field = Field::new(0);
            let mut screen = crate::battle_screen::Screen::new(false);
            if modern {
                screen.data = screen.data.with_modern_numbers()?;
            }
            start_tower_battle(&mut field, &mut screen, &mut session, &encounter)?;
            assert!(screen.active && screen.battle.no_exp, "the Tower's battle began with no experience");
            assert_eq!((screen.battle.mons[1].species.as_str(), screen.battle.mons[1].level), ("Feraligatr", 30), "modern {modern}");
            assert_eq!(field.trainer_bench.iter().map(|m| m.species.as_str()).collect::<Vec<_>>(), ["Magcargo"], "modern {modern}");
        }
        Ok(())
    }

    /// The person a trainer's battle is with is the running script's object. After a script that selected a person has
    /// ended (the whiteout's Mom), a battle started with no script draws the trainer's own picture, never the leftover
    /// person; a battle started by a script of an object on the map draws that object.
    #[test]
    fn a_battle_with_no_person_draws_the_trainer_s_picture_never_a_leftover_person() {
        let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "route1");
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 8, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
        session.state.party.push(mon);
        let mut field = Field::new(0);
        let mut screen = super::super::battle_screen::Screen::new(false);
        field.actors.load(&firered_native_prototype::actors::Data::source(), "route1", &session.state, &[]).unwrap();
        let boy = field.actors.actors.iter().find(|a| a.object.graphics == "OBJ_EVENT_GFX_BOY" && a.present).map(|a| a.object.local_id).expect("the boy of Route 1");
        // A script selected the boy and is running: a battle it starts is with him.
        field.selected = boy;
        start_trainer_battle(&mut field, &mut screen, &mut session, 102).unwrap();
        assert_eq!(screen.trainer_graphics.as_deref(), Some("OBJ_EVENT_GFX_BOY"));
        // The script has ended: nobody is selected, and a battle with no person is the trainer's own picture.
        field.stop();
        start_trainer_battle(&mut field, &mut screen, &mut session, 102).unwrap();
        assert_eq!((screen.trainer_graphics.as_deref(), screen.trainer_pic.as_deref()), (None, Some("TRAINER_PIC_BUG_CATCHER")));
        // The rival of OAK's lab starts from a coordinate trigger (no one selected): his own picture too.
        start_trainer_battle(&mut field, &mut screen, &mut session, 326).unwrap();
        assert_eq!((screen.trainer_graphics.as_deref(), screen.trainer_pic.as_deref()), (None, Some("TRAINER_PIC_RIVAL_EARLY")));
    }

    /// 0.17.0 (D-521, D-533, MG-13b, MG-13f) through the real path of a trainer's battle: ERIKA's fight under MODERN with the KEY STONE
    /// in the bag has VILEPLUME (the last of her two Pokemon that share both of VENUSAUR's types) replaced by a level 29 VENUSAUR
    /// holding VENUSAURITE, the other side with a Key Stone, her team still three; with no KEY STONE, or under FireRed's own rules, her
    /// team is FireRed's (VICTREEBEL 29, TANGELA 24, VILEPLUME 29) and the other side has no Key Stone. GIOVANNI in the Hideout needs no
    /// Key Stone (MG-13a: the first Mega the player sees).
    #[test]
    fn a_leader_s_team_holds_its_stone_only_under_modern_and_with_the_key_stone() {
        let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
        let team = |screen: &super::super::battle_screen::Screen, field: &Field| -> Vec<(String, u16, Option<String>)> {
            std::iter::once(&screen.battle.mons[1]).chain(field.trainer_bench.iter()).map(|m| (m.kind_key(), m.level, m.held_item.clone())).collect()
        };
        let kinds = |t: &[(String, u16, Option<String>)]| t.iter().map(|m| (m.0.clone(), m.1)).collect::<Vec<_>>();
        for (trainer, modern, key, mega) in [(417u16, true, true, true), (417, true, false, false), (417, false, true, false), (348, true, false, true), (348, false, false, false)] {
            let mut game = firered_native_prototype::Game::new(&world, "route1");
            let mut session = Session::open(Default::default(), false, &mut game, &world);
            session.state.rules = Some(if modern { firered_native_prototype::core::Rules::modern() } else { firered_native_prototype::core::Rules::firered() });
            let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 8, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
            session.state.party.push(mon);
            if key {
                let item = firered_native_prototype::mega::KEY_STONE_ITEM;
                let firered_native_prototype::core::State { bag, events, .. } = &mut session.state;
                assert!(bag.add(&session.data, events, item, 1));
            }
            let mut field = Field::new(0);
            let mut screen = super::super::battle_screen::Screen::new(false);
            start_trainer_battle(&mut field, &mut screen, &mut session, trainer).unwrap();
            let made = team(&screen, &field);
            let own = session.data.trainer(trainer).unwrap();
            assert_eq!(made.len(), own.party.len(), "trainer {trainer}: the team is never larger");
            assert_eq!(screen.battle.mega_opponent_has_key_stone(), mega, "trainer {trainer} modern {modern} key {key}");
            let stones: Vec<_> = made.iter().filter(|m| m.2.as_deref().is_some_and(firered_native_prototype::mega::is_stone)).collect();
            if mega && trainer == 417 {
                assert_eq!(kinds(&made), [("victreebel".to_string(), 29), ("tangela".to_string(), 24), ("venusaur".to_string(), 29)]);
                assert_eq!(stones, [&("venusaur".to_string(), 29, Some("ITEM_VENUSAURITE".to_string()))]);
            } else if trainer == 417 {
                assert_eq!(kinds(&made), [("victreebel".to_string(), 29), ("tangela".to_string(), 24), ("vileplume".to_string(), 29)]);
                assert!(stones.is_empty(), "FireRed's own team holds no stone");
            } else if mega {
                assert_eq!(kinds(&made), [("onix".to_string(), 25), ("rhyhorn".to_string(), 24), ("kangaskhan".to_string(), 29)]);
                assert_eq!(stones.len(), 1);
                assert_eq!(made[2].2.as_deref(), Some("ITEM_KANGASKHANITE"), "GIOVANNI's own KANGASKHAN holds it, with no Key Stone in the player's bag");
            } else {
                assert!(stones.is_empty());
            }
        }
    }

    /// The battle's end in FireRed's words (say_battle_end): a trainer beaten says "Player defeated\n{class} {name}!" and
    /// the prize line, once; in the first battle OAK's lesson follows; a loss says the player is out of usable POKéMON
    /// and whom they lost against; an early rival's loss in the first battle has OAK pay.
    #[test]
    fn the_battle_end_is_said_in_firered_s_words() {
        let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
        let start = |trainer: u16, mode: u8| {
            let mut game = firered_native_prototype::Game::new(&world, "route1");
            let mut session = Session::open(Default::default(), false, &mut game, &world);
            let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 8, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
            session.state.party.push(mon);
            // A save whose player chose a name of his own: every line says it, never "RED" or "Player".
            session.state.player_name = Some("ASH".to_string());
            let mut field = Field::new(0);
            let mut screen = super::super::battle_screen::Screen::new(false);
            start_trainer_battle(&mut field, &mut screen, &mut session, trainer).unwrap();
            field.waiting = Some(Host::TrainerBattle { mode, trainer, flags: 0 });
            field.trainer_bench.clear();
            (field, screen, session)
        };
        let said = |screen: &super::super::battle_screen::Screen, line: &str| screen.battle.log.iter().any(|l| l == line);
        // Won against BUG CATCHER RICK: the defeat line and the prize, once.
        let (mut field, mut screen, session) = start(102, 0);
        screen.battle.winner = Some(0);
        say_battle_end(&mut field, &mut screen, &session);
        say_battle_end(&mut field, &mut screen, &session);
        let prize = session.data.trainer(102).unwrap().prize();
        assert!(said(&screen, "ASH defeated\nBUG CATCHER RICK!"), "{:?}", screen.battle.log);
        let got = format!("ASH got {}\nfor winning!", firered_native_prototype::money(prize));
        assert_eq!(screen.battle.log.iter().filter(|l| **l == got).count(), 1, "{:?}", screen.battle.log);
        assert!(!said(&screen, "OAK: Hm! Excellent!"));
        // The first battle (the Oak-lab rival) won: OAK's lesson after the prize.
        let (mut field, mut screen, session) = start(326, 9);
        screen.battle.winner = Some(0);
        say_battle_end(&mut field, &mut screen, &session);
        let at = |screen: &super::super::battle_screen::Screen, p: &str| screen.battle.log.iter().position(|l| l.starts_with(p));
        assert!(at(&screen, "ASH got ").is_some() && at(&screen, "ASH got ") < at(&screen, "OAK: Hm! Excellent!"), "{:?}", screen.battle.log);
        // Lost against RICK: out of usable POKéMON, then whom to.
        let (mut field, mut screen, session) = start(102, 0);
        screen.battle.winner = Some(1);
        say_battle_end(&mut field, &mut screen, &session);
        assert!(said(&screen, "ASH is out of\nusable POKéMON!") && said(&screen, "ASH lost against\nBUG CATCHER RICK!"), "{:?}", screen.battle.log);
        // The first battle lost: OAK pays (his last page), no whiteout line.
        let (mut field, mut screen, session) = start(326, 9);
        screen.battle.winner = Some(1);
        say_battle_end(&mut field, &mut screen, &session);
        assert!(said(&screen, "However, since you had no warning\nthis time, I'll pay for you."), "{:?}", screen.battle.log);
        assert!(!said(&screen, "ASH is out of\nusable POKéMON!"));
    }

    /// The victory scene from the player's win (#408's rest): the won trainer battle's own end lines (say_battle_end), turned into
    /// beats and played with presses: the camera cuts to the beaten trainer at "Player defeated ...", and the prize counts up from
    /// 0 to FireRed's prize (Trainer::prize) on the way, a press during the count not passing it.
    #[test]
    fn a_won_trainer_battle_shows_the_beaten_trainer_and_counts_the_prize_up() {
        use super::super::battle_director::{Beat, Player, View, turn_beats};
        let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "route1");
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 8, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
        session.state.party.push(mon);
        let mut field = Field::new(0);
        let mut screen = super::super::battle_screen::Screen::new(false);
        start_trainer_battle(&mut field, &mut screen, &mut session, 102).unwrap();
        field.waiting = Some(Host::TrainerBattle { mode: 0, trainer: 102, flags: 0 });
        field.trainer_bench.clear();
        screen.battle.events.clear();
        screen.battle.winner = Some(0);
        say_battle_end(&mut field, &mut screen, &session);
        let prize = session.data.trainer(102).unwrap().prize();
        let mut beats = vec![Beat::View(View::Versus)];
        beats.extend(turn_beats(&screen.battle.events, true, "", false));
        let mut p = Player::default();
        p.begin(beats);
        let dt = 1. / 60.;
        let (mut viewed, mut counted) = (false, Vec::<String>::new());
        for frame in 0..4000 {
            // A press every half second, one frame long.
            p.step(dt, frame % 30 == 29, false);
            viewed |= p.view == Some(View::Beaten);
            // What the message box shows (a picture of the run found it still on "Player defeated ...").
            let boxed = p.box_line();
            if let Some(l) = Some(boxed.as_str()).filter(|l| l.contains("for winning!")) {
                if counted.last().map(String::as_str) != Some(l) {
                    counted.push(l.to_string());
                }
            } else if !counted.is_empty() {
                break;
            }
        }
        assert!(viewed, "the camera cut to the beaten trainer");
        let money = firered_native_prototype::money;
        assert!(counted.first() != counted.last() && counted[0].len() <= counted[1].len(), "it starts below the prize: {counted:?}");
        assert_eq!(counted.last(), Some(&format!("RED got {}\nfor winning!", money(prize))), "{counted:?}");
        assert!(counted.len() > 3, "it counts, not jumps: {counted:?}");
    }

    /// E-1d part 1: the Oak-lab rival battle (trainers 326-328) starts as FireRed's first battle and plays on the
    /// engine: the player's first damaging move is followed by OAK's own line, not today's rules' words.
    #[test]
    fn the_oak_lab_rival_battle_is_the_first_battle_on_the_engine() {
        let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
        check_first_battle(&world).unwrap();
    }

    /// E-1b HEAL BELL and AROMATHERAPY (#97's read): the slots the engine cured lose their status in the team, the one
    /// in battle goes back with the battle's own state; the record is cleared, so the battle's end may run it again.
    #[test]
    fn a_party_cure_reaches_the_team() {
        let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "route1");
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        for _ in 0..2 {
            let mut mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 8, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
            mon.status = 1 << 3;
            session.state.party.push(mon);
        }
        let mut field = Field::new(0);
        field.wild_party_slot = 0;
        let mut screen = super::super::battle_screen::Screen::new(false);
        screen.battle.party_healed = [0b11, 0];
        party_heal_back(&mut field, &mut screen.battle, &mut session.state);
        assert_eq!((session.state.party[0].status, session.state.party[1].status, screen.battle.party_healed), (1 << 3, 0, [0, 0]));
    }

    /// A two-Pokémon trainer (Bug Catcher Rick: Weedle, Caterpie; BL-2951) sends in the second when the
    /// first faints, and only the last one fainting wins the battle.
    #[test]
    fn a_trainer_sends_in_the_next_pokemon_and_only_the_last_faint_wins() {
        let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "route1");
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 8, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
        session.state.party.push(mon);
        let mut field = Field::new(0);
        let mut screen = super::super::battle_screen::Screen::new(false);
        start_trainer_battle(&mut field, &mut screen, &mut session, 102).unwrap();
        assert_eq!(screen.battle.mons[1].species.to_uppercase(), "WEEDLE");
        assert_eq!(field.trainer_bench.len(), 1);
        screen.battle.mons[1].hp = 0;
        screen.battle.winner = Some(0);
        // The rules' own faint line (resolve_faint: FireRed's sText_TargetFainted).
        let line = screen.battle.fainted_line(1);
        screen.battle.say(line, Some("STRINGID_TARGETFAINTED"));
        next_foe(&mut field, &mut screen, &mut session, false);
        assert_eq!(screen.battle.winner, None);
        assert!(screen.battle.log.iter().any(|l| l == "Foe WEEDLE\nfainted!"), "{:?}", screen.battle.log);
        assert!(screen.battle.log.iter().any(|l| l == "BUG CATCHER RICK sent out CATERPIE!"), "{:?}", screen.battle.log);
        assert!(session.state.pokedex.seen(session.data.ids["SPECIES_CATERPIE"]));
        screen.battle.winner = Some(0);
        next_foe(&mut field, &mut screen, &mut session, false);
        assert_eq!(screen.battle.winner, Some(0), "the last one fainting wins");
    }

    /// E-1b SPIKES (#98's read): the trainer's next Pokemon fainting on SPIKES as it comes in takes the faint path: with
    /// no one left on the bench the battle is won.
    #[test]
    fn a_pokemon_fainting_on_spikes_as_it_comes_in_is_a_faint() {
        let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "route1");
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 8, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
        session.state.party.push(mon);
        let mut field = Field::new(0);
        let mut screen = super::super::battle_screen::Screen::new(false);
        start_trainer_battle(&mut field, &mut screen, &mut session, 102).unwrap();
        screen.battle.spikes[1] = 3;
        field.trainer_bench[0].hp = 1;
        let first = screen.battle.mons[1].name.clone();
        screen.battle.mons[1].hp = 0;
        screen.battle.winner = Some(0);
        screen.battle.say(format!("{first} fainted. You won!"), None);
        next_foe(&mut field, &mut screen, &mut session, false);
        assert_eq!(screen.battle.mons[1].species.to_uppercase(), "CATERPIE");
        assert_eq!((screen.battle.mons[1].hp, screen.battle.winner), (0, Some(0)), "{:?}", screen.battle.log);
        assert!(screen.battle.log.iter().any(|l| l.contains("hurt by SPIKES")), "{:?}", screen.battle.log);
    }

    /// D-275 held items: a trainer's Pokemon comes into battle holding the item its party gives it
    /// (CreateNPCTrainerParty, trainer_parties.h heldItem). RICK's WEEDLE is given a BLACK BELT here for the test.
    #[test]
    fn a_trainer_s_pokemon_holds_its_item() {
        let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "route1");
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 8, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
        session.state.party.push(mon);
        let belt = session.data.ids["ITEM_BLACK_BELT"];
        session.data.trainers.get_mut("102").unwrap().party[0].3 = belt;
        let mut field = Field::new(0);
        let mut screen = super::super::battle_screen::Screen::new(false);
        start_trainer_battle(&mut field, &mut screen, &mut session, 102).unwrap();
        assert_eq!(screen.battle.mons[1].held_item.as_deref(), Some("ITEM_BLACK_BELT"));
        assert_eq!(field.trainer_bench[0].held_item, None, "CATERPIE holds nothing");
    }

    /// ROAR and WHIRLWIND (the planning ruling of 2026-11-30, point 2): a forced switch writes the one that left back
    /// to its party slot exactly as a switch made in the battle's own flow does (one write-back, Mon::sync_to_pokemon):
    /// the same party record either way, and the one dragged in is the one in battle. On the trainer's side the one
    /// that left goes back on the bench in its party place and the dragged-in one leaves the bench.
    /// S-2: GetLeadMonFriendship's seven bands and Daisy's massage (FireRed's numbers).
    #[test]
    fn the_lead_s_friendship_bands_and_daisy_s_massage() {
        let bands: Vec<u16> = [0, 1, 49, 50, 99, 100, 149, 150, 199, 200, 254, 255].map(friendship_band).to_vec();
        assert_eq!(bands, [0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6]);
        let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "pallet");
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        let mut mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 8, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
        let start = mon.friendship;
        massage(&session.data, &mut mon);
        assert_eq!(mon.friendship, start + 3);
        mon.held_item = session.data.ids["ITEM_SOOTHE_BELL"];
        mon.poke_ball = session.data.ids["ITEM_LUXURY_BALL"];
        massage(&session.data, &mut mon);
        assert_eq!(mon.friendship, start + 3 + 4 + 1);
        mon.friendship = 254;
        massage(&session.data, &mut mon);
        assert_eq!(mon.friendship, 255);
    }
    /// What a script lit ends with it, in the one place every end goes through (`Field::stop`: the script's end, an early end, "I'm stuck"):
    /// the PC's screen is dark again.
    #[test]
    fn what_a_script_lit_goes_dark_with_it_in_one_place() {
        let mut field = Field::new(0);
        field.pc.turn_on(firered_native_prototype::Cell(11, 2), firered_native_prototype::NORTH);
        for _ in 0..60 {
            field.pc.tick();
        }
        assert!(field.pc.lit());
        field.stop();
        assert!(!field.pc.lit() && field.pc.cell.is_none());
    }
    /// Y-11: a script the runner cannot finish ends safely: what it did stays done, the player is free, one plain
    /// line is shown and the script is not started again on this map.
    #[test]
    fn a_script_that_cannot_finish_ends_safely_keeping_what_it_did() {
        let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "pallet");
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        let mut field = Field::new(0);
        field.script_label = "PalletTown_EventScript_Test".into();
        field.before = Some(session.state.clone());
        // What the script did before it stopped: a flag set and money paid.
        session.state.events.flag_set(0x2a0);
        let money = session.state.money;
        session.state.add_money(50);
        game.script_locked = true;
        let dir = std::env::temp_dir().join(format!("fr3d-end-early-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        firered_native_prototype::crash_log::set_dir(&dir);
        end_early(&mut field, &session, &mut game, "Unported original command signmsg");
        let log = std::fs::read_to_string(dir.join(firered_native_prototype::crash_log::FILE)).unwrap_or_default();
        assert!(log.contains("script ended early") && log.contains("PalletTown_EventScript_Test") && log.contains("Unported original command signmsg") && log.contains("pallet"), "{log}");
        let _ = std::fs::remove_dir_all(&dir);
        assert!(session.state.events.flag_get(0x2a0) && session.state.money == money + 50, "kept");
        assert!(!game.script_locked && !field.active() && field.before.is_none());
        assert_eq!(game.dialogue.as_ref().map(|d| d.1.clone()), Some(vec![ENDS_EARLY.to_string()]));
        assert!(field.blocked.contains("PalletTown_EventScript_Test"));
    }
    /// Review row 9: a place reachable but not built (a link attendant, the ferry) ends with the plain
    /// "closed for now" line, never the story's line and never nothing.
    #[test]
    fn an_unbuilt_place_says_it_is_closed_for_now() {
        let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "pallet");
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        let mut field = Field::new(0);
        field.script_label = "EventScript_SetSail".into();
        field.before = Some(session.state.clone());
        game.script_locked = true;
        end_early(&mut field, &session, &mut game, "Unported original special: DoSeagallopFerryScene");
        assert!(!game.script_locked && !field.active());
        assert_eq!(game.dialogue.as_ref().map(|d| d.1.clone()), Some(vec![firered_native_prototype::own_words::CLOSED_FOR_NOW_LINE.to_string()]));
    }
    /// Review row 10: when the player's Pokemon faints in a WILD battle and another can go on, FireRed asks "Use next POKéMON?"
    /// (BattleScript_HandleFaintedMon; a trainer's battle goes straight to the party screen). YES opens the party screen
    /// (or sends the only one), NO tries to run: away when it can, else "Can't escape!" and the party screen.
    #[test]
    fn a_wild_faint_asks_use_next_pokemon() {
        use super::super::battle_screen::{Action, UseNext, USE_NEXT_LINE};
        let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
        // `others`: how many Pokemon can still go on; `speeds`: the fainted one's speed and the foe's.
        let setup = |others: usize, speeds: (u16, u16), wild: bool| {
            let mut game = firered_native_prototype::Game::new(&world, "route1");
            let mut session = Session::open(Default::default(), false, &mut game, &world);
            for _ in 0..=others {
                let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 8, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
                session.state.party.push(mon);
            }
            session.state.party[0].hp = 0;
            let mut field = Field::new(0);
            let mut screen = super::super::battle_screen::Screen::new(false);
            screen.integrated = true;
            screen.battle = firered_native_prototype::battle::Battle::new(&screen.data, 5);
            screen.battle.begin().unwrap();
            screen.battle.is_wild = wild;
            screen.battle.mons[0].hp = 0;
            screen.battle.mons[0].stats[3] = speeds.0;
            screen.battle.mons[1].stats[3] = speeds.1;
            screen.battle.winner = Some(1);
            (field.wild_party_slot, field.participants) = (0, 1);
            team_in_battle(&mut field, &mut screen, &mut session);
            (field, screen, session)
        };
        // Wild, two others: the question first, the line said, the party screen not yet open.
        let (mut field, mut screen, mut session) = setup(2, (50, 50), true);
        assert!(matches!(screen.use_next, Some(UseNext { answer: None, cursor: 0, single: false, .. })), "{:?}", screen.use_next);
        assert!(screen.team.is_none() && screen.battle.winner.is_none());
        assert_eq!(screen.battle.log.last().map(String::as_str), Some(USE_NEXT_LINE));
        team_in_battle(&mut field, &mut screen, &mut session);
        assert!(screen.use_next.is_some() && screen.team.is_none(), "it waits for the answer");
        // YES: the party screen, no way back.
        screen.act(Action::UseNext(true), &mut session);
        team_in_battle(&mut field, &mut screen, &mut session);
        assert!(screen.use_next.is_none() && screen.team.as_ref().is_some_and(|t| t.forced), "YES opens the party screen");
        // The one Pokemon left asks too, and YES sends it in.
        let (mut field, mut screen, mut session) = setup(1, (50, 50), true);
        assert!(matches!(screen.use_next, Some(UseNext { single: true, .. })));
        screen.act(Action::UseNext(true), &mut session);
        team_in_battle(&mut field, &mut screen, &mut session);
        assert_eq!((field.wild_party_slot, screen.use_next.is_none()), (1, true), "the only one goes in");
        // NO, and it can run (as fast as the foe): the battle ends as RAN.
        let (mut field, mut screen, mut session) = setup(2, (60, 50), true);
        screen.act(Action::UseNext(false), &mut session);
        team_in_battle(&mut field, &mut screen, &mut session);
        assert_eq!((screen.battle.winner, screen.battle.fled, screen.team.is_none()), (Some(2), true, true));
        assert_eq!(screen.battle.log.last().map(String::as_str), Some("Got away safely!"));
        // NO, and it cannot (far slower, no tries yet): FireRed's line, then the party screen.
        let (mut field, mut screen, mut session) = setup(2, (1, 255), true);
        screen.act(Action::UseNext(false), &mut session);
        team_in_battle(&mut field, &mut screen, &mut session);
        assert!(screen.battle.log.iter().any(|l| l == "Can't escape!"), "{:?}", screen.battle.log);
        assert!(screen.battle.winner.is_none() && screen.team.as_ref().is_some_and(|t| t.forced), "the party screen follows");
        // A trainer's battle never asks (running is not FireRed's option there): straight to the party screen.
        let (_, screen, _) = setup(2, (50, 50), false);
        assert!(screen.use_next.is_none() && screen.team.as_ref().is_some_and(|t| t.forced));
    }
    /// The YES/NO question has one scheme (FireRed's yes/no box): the cursor starts on YES, left/right (D-pad) moves it, A (Space)
    /// answers the lit one, B (Shift) is always NO; no A/B glyph sits on the buttons and the message holds no controls. Through the
    /// real `controls` system: with the cursor on NO, A answers NO; on YES, A answers YES; B answers NO from YES.
    #[test]
    fn a_on_the_lit_answer_gives_that_answer_and_b_is_always_no() {
        use super::super::battle_screen::{controls, Screen, UseNext};
        let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
        let ask = |cursor: usize, key: KeyCode| {
            let mut game = firered_native_prototype::Game::new(&world, "route1");
            let session = Session::open(Default::default(), false, &mut game, &world);
            let mut screen = Screen::new(false);
            screen.active = true;
            screen.use_next = Some(UseNext { cursor, answer: None, first: 1, single: false, shift: true });
            let mut app = App::new();
            app.insert_resource(screen)
                .insert_resource(Preferences::load(Default::default()))
                .insert_resource(super::super::battle_director::Director::default())
                .insert_resource(session)
                .insert_resource(ButtonInput::<KeyCode>::default())
                .add_systems(Update, controls);
            app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(key);
            app.update();
            app.world().resource::<Screen>().use_next.as_ref().and_then(|u| u.answer)
        };
        assert_eq!(ask(1, KeyCode::Space), Some(false), "A with the cursor on NO answers NO");
        assert_eq!(ask(0, KeyCode::Space), Some(true), "A with the cursor on YES answers YES");
        assert_eq!(ask(0, KeyCode::ShiftLeft), Some(false), "B is always NO");
    }
    #[test]
    fn a_forced_switch_writes_back_as_a_chosen_one() {
        let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
        let run = |dragged: bool| {
            let mut game = firered_native_prototype::Game::new(&world, "route1");
            let mut session = Session::open(Default::default(), false, &mut game, &world);
            for _ in 0..2 {
                let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 8, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
                session.state.party.push(mon);
            }
            let mut field = Field::new(0);
            let mut screen = super::super::battle_screen::Screen::new(false);
            start_trainer_battle(&mut field, &mut screen, &mut session, 102).unwrap();
            team_in_battle(&mut field, &mut screen, &mut session);
            assert_eq!((screen.battle.party_order[0].len(), screen.battle.party_order[1].len()), (2, 2), "both parties in order");
            // The one in battle took a hit and spent PP.
            screen.battle.mons[0].hp -= 3;
            screen.battle.mons[0].pp[0] -= 1;
            if dragged {
                // As the engine's switchindataupdate leaves it: the one that left in its party place, the other in.
                let incoming = screen.battle.party_order[0][1].clone();
                screen.battle.party_order[0][0] = screen.battle.mons[0].clone();
                screen.battle.enter(0, incoming);
                screen.battle.party_active[0] = 1;
                screen.battle.forced_switch[0] = Some(1);
            } else {
                screen.switch_to = Some((1, true));
            }
            team_in_battle(&mut field, &mut screen, &mut session);
            // Each run opens its own save with its own trainer id: that number is set aside, the rest compared.
            let mut out = session.state.party[0].clone();
            out.ot_id = 0;
            (format!("{out:?}"), field.wild_party_slot, screen.party_slot, screen.battle.forced_switch)
        };
        let (forced, chosen) = (run(true), run(false));
        assert_eq!(forced.0, chosen.0, "one write-back: the same party record");
        assert_eq!((forced.1, forced.2, forced.3), (1, 1, [None, None, None, None]));
        assert_eq!((chosen.1, chosen.2), (1, 1));
        // The trainer's side: RICK's CATERPIE dragged in (party index 1), WEEDLE back on the bench in its place.
        let mut game = firered_native_prototype::Game::new(&world, "route1");
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 8, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
        session.state.party.push(mon);
        let mut field = Field::new(0);
        let mut screen = super::super::battle_screen::Screen::new(false);
        start_trainer_battle(&mut field, &mut screen, &mut session, 102).unwrap();
        team_in_battle(&mut field, &mut screen, &mut session);
        let first = screen.battle.mons[1].species.clone();
        let incoming = screen.battle.party_order[1][1].clone();
        screen.battle.party_order[1][0] = screen.battle.mons[1].clone();
        screen.battle.enter(1, incoming);
        screen.battle.party_active[1] = 1;
        screen.battle.forced_switch[1] = Some(1);
        team_in_battle(&mut field, &mut screen, &mut session);
        assert_eq!((field.trainer_active_index, field.trainer_bench_index.iter().copied().collect::<Vec<_>>()), (1, vec![0]));
        assert_eq!(field.trainer_bench[0].species, first);
        assert_eq!(screen.battle.party_order[1][1].species, screen.battle.mons[1].species, "the order is rebuilt with it in battle");
    }

    /// Held items part 5 (D-275), Cmd_getexp case 2 on the field's side: a team member on the bench that holds an EXP.
    /// SHARE gets the holders' share (gExpShareExp) without having fought, x1.5 in a trainer battle, with its line; one
    /// that neither fought nor holds one gets nothing. The bench's holders are counted for the battle (keep_parties).
    /// Outside the engine's battles (exp_items false) the item gives nothing.
    #[test]
    fn an_exp_share_on_the_bench_gets_the_holders_share() {
        let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
        let run = |items: bool| {
            let mut game = firered_native_prototype::Game::new(&world, "route1");
            let mut session = Session::open(Default::default(), false, &mut game, &world);
            for _ in 0..3 {
                let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 8, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
                session.state.party.push(mon);
            }
            session.state.party[1].held_item = session.data.ids["ITEM_EXP_SHARE"];
            // The EXP. SHARE row OFF (FireRed original): the held item, FireRed's way (D-297 ES-3).
            session.state.rules = Some(firered_native_prototype::core::Rules::firered());
            let mut field = Field::new(0);
            let mut screen = super::super::battle_screen::Screen::new(false);
            start_trainer_battle(&mut field, &mut screen, &mut session, 102).unwrap();
            team_in_battle(&mut field, &mut screen, &mut session);
            assert_eq!((screen.battle.benched_standing, screen.battle.bench_exp_shares), (0, 1), "one holder on the bench");
            let before: Vec<u32> = session.state.party.iter().map(|m| m.experience).collect();
            (screen.battle.exp_share, screen.battle.exp_share_holder, screen.battle.exp_items) = (10, 6, items);
            screen.battle.winner = Some(0);
            team_in_battle(&mut field, &mut screen, &mut session);
            let gained: Vec<u32> = session.state.party.iter().zip(before).map(|(m, b)| m.experience - b).collect();
            (gained[1], gained[2], screen.battle.log.clone())
        };
        let (holder, other, log) = run(true);
        assert_eq!((holder, other), (9, 0), "6 x1.5 for the holder; nothing for the one that neither fought nor holds");
        assert!(log.iter().any(|l| l.ends_with("gained\n9 EXP. Points!")), "{log:?}");
        assert_eq!(run(false).0, 0, "not the engine's battle: no item");
    }

    /// D-297 ES-2, ES-3, ES-4: with the EXP. SHARE row ON, a team of five with one battling gives the two others standing
    /// below level 100 half of a battler's EXP. and the EVs, with one line; a fainted one and a level 100 one get
    /// nothing; a held EXP. SHARE does nothing. OFF and no item held: only the one that battled gains.
    #[test]
    fn the_exp_share_row_shares_with_the_whole_team() {
        let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
        let run = |on: bool| {
            let mut game = firered_native_prototype::Game::new(&world, "route1");
            let mut session = Session::open(Default::default(), false, &mut game, &world);
            for level in [8, 8, 8, 8, 100] {
                let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, level, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
                session.state.party.push(mon);
            }
            session.state.party[2].held_item = session.data.ids["ITEM_EXP_SHARE"];
            session.state.party[3].hp = 0;
            let rules = if on { firered_native_prototype::core::Rules::modern() } else { firered_native_prototype::core::Rules::firered() };
            session.state.rules = Some(rules);
            let mut field = Field::new(0);
            let mut screen = super::super::battle_screen::Screen::new(false);
            start_trainer_battle(&mut field, &mut screen, &mut session, 102).unwrap();
            team_in_battle(&mut field, &mut screen, &mut session);
            assert_eq!(screen.battle.team_share, on);
            assert_eq!(screen.battle.bench_exp_shares, u32::from(!on), "the held one counts only under OFF");
            let before: Vec<(u32, [u8; 6])> = session.state.party.iter().map(|m| (m.experience, m.evs)).collect();
            (screen.battle.exp_share, screen.battle.exp_share_holder, screen.battle.exp_items) = (10, 0, true);
            screen.battle.winner = Some(0);
            team_in_battle(&mut field, &mut screen, &mut session);
            let gained: Vec<u32> = session.state.party.iter().zip(&before).map(|(m, b)| m.experience - b.0).collect();
            let evs: Vec<u8> = session.state.party.iter().zip(&before).map(|(m, b)| m.evs.iter().sum::<u8>() - b.1.iter().sum::<u8>()).collect();
            (gained, evs, screen.battle.log.clone())
        };
        let (gained, evs, log) = run(true);
        // Slot 0 battled (credited by the battle itself); 1 and 2 share: (10 x1.5) / 2 = 7; 3 fainted, 4 is level 100.
        assert_eq!(gained[1..], [7, 7, 0, 0], "{log:?}");
        assert!(evs[1] > 0 && evs[2] > 0 && evs[3] == 0 && evs[4] == 0, "{evs:?}");
        assert_eq!(log.iter().filter(|l| *l == TEAM_SHARE_LINE).count(), 1, "{log:?}");
        assert!(!log.iter().any(|l| l.contains("gained 7 experience")), "one line for the rest, not one each");
        let (gained, _, log) = run(false);
        assert_eq!(gained[1..], [0, 0, 0, 0], "OFF, the holder's share 0 here: nobody else gains");
        assert!(!log.iter().any(|l| l == TEAM_SHARE_LINE));
    }

    /// The Modern EXP. SHARE line waits for A (the owner, 12-05): its id is a page id, so the battle director makes it a page that holds for
    /// the button, not a line that passes by itself.
    #[test]
    fn the_exp_share_line_waits_for_a() {
        assert!(firered_native_prototype::engine::waits_for_button(TEAM_SHARE_ID));
        assert!(TEAM_SHARE_ID.starts_with("MODERN_"), "not one of FireRed's ids");
    }

    /// BL-3234: a team member that did not battle and grows a level from the team's share is told of, in FireRed's own
    /// line, after the one line for the rest of the team.
    #[test]
    fn a_level_gained_from_the_teams_share_has_its_line() {
        let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "route1");
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        for level in [8, 8] {
            let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, level, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
            session.state.party.push(mon);
        }
        // One point short of level 9.
        let growth = session.data.species[&4].growth;
        session.state.party[1].experience = session.data.experience[growth][9] - 1;
        session.state.rules = Some(firered_native_prototype::core::Rules::modern());
        let mut field = Field::new(0);
        let mut screen = super::super::battle_screen::Screen::new(false);
        start_trainer_battle(&mut field, &mut screen, &mut session, 102).unwrap();
        team_in_battle(&mut field, &mut screen, &mut session);
        (screen.battle.exp_share, screen.battle.exp_share_holder, screen.battle.exp_items) = (10, 0, true);
        screen.battle.winner = Some(0);
        team_in_battle(&mut field, &mut screen, &mut session);
        let log = screen.battle.log.clone();
        assert_eq!(session.state.party[1].level, 9, "{log:?}");
        let shared = log.iter().position(|l| l == TEAM_SHARE_LINE).expect("the one line for the rest of the team");
        let grew = log.iter().position(|l| l == "CHARMANDER grew to\nLV. 9!").unwrap_or_else(|| panic!("no line for the level: {log:?}"));
        assert!(shared < grew, "{log:?}");
    }

    /// BATTLE STYLE SHIFT (N-7): with another healthy Pokémon, FireRed's order (BattleScript_FaintedMonTryChoose): the foe's fainted
    /// line, then "X is about to use Y." and "Will RED change POKéMON?", then a YES/NO box (Cmd_yesnobox); the party screen opens only
    /// on YES (and may be left again), NO lets the trainer's next one in with the battler kept. With one Pokémon, no question; under
    /// BATTLE STYLE SET (`shift` false) none either. The question is the player's option, the same under every preset.
    #[test]
    fn shift_asks_before_the_trainer_s_next_pokemon() {
        use super::super::battle_screen::Action;
        let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "route1");
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        for _ in 0..2 {
            let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 8, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
            session.state.party.push(mon);
        }
        let mut field = Field::new(0);
        let mut screen = super::super::battle_screen::Screen::new(false);
        screen.integrated = true;
        start_trainer_battle(&mut field, &mut screen, &mut session, 102).unwrap();
        screen.battle.winner = Some(0);
        screen.battle.say("Foe WEEDLE
fainted!", None);
        next_foe(&mut field, &mut screen, &mut session, true);
        // The lines come after the fainted line, in FireRed's order, and nothing is open yet: the party screen waits for YES.
        let log = screen.battle.log.clone();
        let fainted = log.iter().position(|l| l.contains("fainted!")).expect("the fainted line");
        let about = log.iter().position(|l| l == "BUG CATCHER RICK is about to use CATERPIE.").unwrap_or_else(|| panic!("{log:?}"));
        let will = log.iter().position(|l| l.starts_with("Will ") && l.ends_with("change POKéMON?")).unwrap_or_else(|| panic!("{log:?}"));
        assert!(fainted < about && about < will, "{log:?}");
        assert!(screen.team.is_none() && field.trainer_bench.len() == 1, "no party screen before the answer");
        assert!(screen.use_next.as_ref().is_some_and(|u| u.shift && u.answer.is_none()), "{:?}", screen.use_next);
        // Unanswered, the foe's next one does not come in.
        team_in_battle(&mut field, &mut screen, &mut session);
        next_foe(&mut field, &mut screen, &mut session, true);
        assert!(field.trainer_bench.len() == 1 && screen.team.is_none(), "it waits for the answer");
        // NO: the battler stays, the trainer's next one is sent in.
        let slot = field.wild_party_slot;
        screen.act(Action::UseNext(false), &mut session);
        team_in_battle(&mut field, &mut screen, &mut session);
        next_foe(&mut field, &mut screen, &mut session, true);
        assert!(screen.team.is_none() && screen.use_next.is_none() && field.trainer_bench.is_empty());
        assert_eq!(field.wild_party_slot, slot, "NO keeps the battler");
        assert!(screen.battle.log.iter().any(|l| l == "BUG CATCHER RICK sent out CATERPIE!"));
        // YES: the party screen opens, not forced; leaving it with no pick lets the next one in too.
        let mut field = Field::new(0);
        start_trainer_battle(&mut field, &mut screen, &mut session, 102).unwrap();
        screen.battle.winner = Some(0);
        next_foe(&mut field, &mut screen, &mut session, true);
        screen.act(Action::UseNext(true), &mut session);
        team_in_battle(&mut field, &mut screen, &mut session);
        assert!(screen.use_next.is_none() && screen.team.as_ref().is_some_and(|t| !t.forced) && field.trainer_bench.len() == 1);
        screen.team = None;
        next_foe(&mut field, &mut screen, &mut session, true);
        assert!(field.trainer_bench.is_empty());
        // BATTLE STYLE SET: no question; the next one comes in at once.
        let mut field = Field::new(0);
        start_trainer_battle(&mut field, &mut screen, &mut session, 102).unwrap();
        screen.battle.winner = Some(0);
        next_foe(&mut field, &mut screen, &mut session, false);
        assert!(screen.use_next.is_none() && screen.team.is_none() && field.trainer_bench.is_empty());
        // With only one Pokémon there is nothing to change to: no question.
        session.state.party.truncate(1);
        let mut field = Field::new(0);
        start_trainer_battle(&mut field, &mut screen, &mut session, 102).unwrap();
        screen.battle.winner = Some(0);
        next_foe(&mut field, &mut screen, &mut session, true);
        assert!(screen.use_next.is_none() && screen.team.is_none() && field.trainer_bench.is_empty());
    }

    /// CT-6a, CH-9, CH-11 (f): the CATCH FORMULA row sets the battle's formula (MODERN in the Modern preset, FIRERED in
    /// FireRed original); the kinds caught come from the POKeDEX; and a throw under each row uses its own formula: a
    /// critical capture (Modern's) is met with 300 kinds caught or more under MODERN and never under FIRERED, over the same
    /// seeds and the same foe.
    #[test]
    fn the_catch_formula_row_picks_the_formula_a_throw_uses() {
        use firered_native_prototype::battle::{Battle, Mon};
        use firered_native_prototype::core::Rules;
        let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "route1");
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        let data = firered_native_prototype::battle::Data::source();
        let pidgey = session.data.ids["SPECIES_PIDGEY"];
        assert_eq!(wild_catch_context(&session.data, &session.state, pidgey).unwrap().kinds_caught, 0, "none caught yet");
        for species in 1..=session.data.ids.values().copied().max().unwrap_or(0) {
            let _ = session.state.pokedex.set_caught(species, 0);
        }
        let kinds = session.state.pokedex.count(true, true);
        assert!(kinds > 300, "{kinds} kinds caught");
        let context = wild_catch_context(&session.data, &session.state, pidgey).unwrap();
        assert_eq!((context.kinds_caught, context.on_water), (kinds, false));
        let me = Mon::create_at_level(&data, 0, 20, [31; 6], [0; 6], 0).unwrap();
        let mut near = Mon::create_at_level(&data, 3, 20, [31; 6], [0; 6], 0).unwrap();
        (near.hp, near.status) = (1, 2);
        let criticals = |session: &mut Session, rules: Rules| {
            session.state.rules = Some(rules);
            (0..200u32)
                .filter(|seed| {
                    let mut b = Battle::wild(&data, me.clone(), near.clone(), 80, *seed);
                    set_catch_rules(&mut b, context, &session.state);
                    assert_eq!(b.modern_catch, rules.catch_formula());
                    let _ = b.catch(4).unwrap();
                    b.log.iter().any(|l| l == "A critical capture!")
                })
                .count()
        };
        assert!(criticals(&mut session, Rules::modern()) > 0, "MODERN: critical captures");
        assert_eq!(criticals(&mut session, Rules::firered()), 0, "FIRERED: none");
        // The row alone: a Modern preset with FIRERED's catch is Custom.
        let custom = Rules { catch_formula: Some(false), ..Rules::modern() };
        assert_eq!(custom.preset(), firered_native_prototype::core::Preset::Custom);
        assert_eq!(criticals(&mut session, custom), 0);
    }
