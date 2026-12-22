//! The TEACHY TV's battle lessons on the game's own battle path: a wild battle on the lesson's own party (InitPokedudePartyAndOpponent), the
//! player's whole state put aside before it and put back after it (the C backs up the party and the bag; here the whole state, so a lesson
//! changes no money, no EXP, no Pokedex entry, no flag, no bag count).
use super::persistence::Session;
use super::teachy_tv::{self, Lesson};
use firered_native_prototype::core::{State, Pokemon};

/// What was put aside, and the lesson's foe.
pub(super) struct Saved {
    pub state: State,
}

/// The items of the lesson's own bag (item_menu.c InitPokedudeBag 2160-2173).
const LESSON_BAG: [(&str, u16); 7] = [("ITEM_POTION", 1), ("ITEM_ANTIDOTE", 1), ("ITEM_TEACHY_TV", 1), ("ITEM_TM_CASE", 1), ("ITEM_POKE_BALL", 5), ("ITEM_GREAT_BALL", 1), ("ITEM_NEST_BALL", 1)];

/// Puts the player's state aside, gives the session the lesson's party and bag, and returns the lesson's foe.
pub(super) fn begin(session: &mut Session, lesson: Lesson) -> Result<(Saved, Pokemon), String> {
    let saved = Saved { state: session.state.clone() };
    let Session { data, state, .. } = &mut *session;
    // A lesson is the same every time it is watched: its battle draws from a generator of its own (put back with the rest of the state), so no critical hit or miss
    // of this run's luck takes the foe out before the POKe DUDE's voice-over on it (the app test saw ODDISH faint to a lucky HYPER FANG in the full suite run).
    state.rng = firered_native_prototype::core::Rng { state: 0x7EAC_4E00 + lesson as u32, calls: 0 };
    let (own, foe) = teachy_tv::make_sides(data, &mut state.rng, lesson)?;
    state.party = own;
    for slot in state.bag.pockets.iter_mut().flatten() {
        *slot = firered_native_prototype::core::Slot::default();
    }
    for (name, n) in LESSON_BAG {
        let id = data.id(name)?;
        state.bag.add(data, &mut state.events, id, n);
    }
    Ok((saved, foe))
}

/// Puts everything back, whatever the lesson did (it ended, was quit, or failed).
pub(super) fn restore(session: &mut Session, saved: Saved) {
    session.state = saved.state;
}


use super::battle_director::Beat;
use super::battle_screen::{Action, Screen};
use super::teachy_tv::{Choice, Cmd, Run};
use bevy::prelude::*;

/// Where a lesson's scripted player is: a menu waiting out its delay, the move menu, the bag, the party list.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Step { Menu, Move, Bag, Pick(usize) }

/// A lesson being played on the battle screen: its tables and the clock of the menu that is up.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Playing { pub run: Run, frames: f32, step: Step, bag_item: Option<&'static str> }

impl Playing {
    pub fn new(lesson: Lesson) -> Option<Playing> {
        Run::new(lesson).map(|run| Playing { run, frames: 0., step: Step::Menu, bag_item: None })
    }
}

/// The voice-over pages as the battle's beats: each page waits for A (the C waits for A_BUTTON).
pub(super) fn voice_pages(text: &str) -> Vec<Beat> {
    let pages = teachy_tv::pages(text);
    let n = pages.len();
    pages.into_iter().enumerate().map(|(i, p)| Beat::Page(p, i + 1 < n)).collect()
}

/// A list of beats of the battle (its opening, or a turn's events) with the voice-over put where the C prints it: before the foe's move line,
/// the experience line, the "fast asleep" line, and before the buttons that end the list (the player's next action menu).
pub(super) fn with_voice(run: &mut Run, beats: Vec<Beat>) -> Vec<Beat> {
    let mut out = Vec::with_capacity(beats.len());
    let last = beats.len().saturating_sub(1);
    for (i, b) in beats.into_iter().enumerate() {
        let cue = match &b {
            Beat::Line(l) | Beat::Message(l, _) | Beat::Page(l, _) => {
                if l.starts_with("Wild ") && l.contains(" used ") {
                    Some(Cmd::FoeUsedMove)
                } else if l.contains(" gained ") && l.contains("EXP") {
                    Some(Cmd::GainedExp)
                } else if l.contains("fast asleep") {
                    Some(Cmd::FoeAsleep)
                } else {
                    None
                }
            }
            Beat::Choose if i == last => Some(Cmd::Action),
            Beat::Return => Some(Cmd::End),
            _ => None,
        };
        if let Some(text) = cue.and_then(|c| run.cue(c)) {
            out.extend(voice_pages(text));
        }
        out.push(b);
    }
    out
}

/// One frame of the scripted player: when its menu has been up for the C's 64 frames it presses what the tables say (`Run`): FIGHT and a move,
/// the BAG and its item, or the party and the Pokemon to shift to. The foe's move for the turn is set when the action is chosen.
pub(super) fn drive(mut screen: ResMut<Screen>, mut director: ResMut<super::battle_director::Director>, mut session: ResMut<Session>, time: Res<Time>, p: Res<super::Preferences>) {
    if !screen.active || screen.lesson.is_none() || p.menu {
        return;
    }
    let dt = time.delta_secs().min(0.1) * f32::from(p.game_speed.max(1)) * 60.;
    let busy = screen.team.is_some() || screen.bag.is_some();
    if !director.choosing() && !busy {
        if let Some(l) = screen.lesson.as_mut() {
            l.frames = 0.;
            l.step = Step::Menu;
        }
        return;
    }
    let Some(mut play) = screen.lesson.take() else { return };
    play.frames += dt;
    let due = play.frames >= f32::from(teachy_tv::MENU_FRAMES as u16);
    match play.step {
        Step::Menu if due && !busy => {
            play.frames = 0.;
            let slot = play.run.foe_move();
            screen.battle.script_foe = Some(slot);
            match play.run.choice() {
                Choice::Fight => {
                    play.step = Step::Move;
                    if let Some(text) = play.run.cue(Cmd::Move) {
                        director.player.voice(voice_pages(text));
                    }
                }
                Choice::Item => {
                    if let Some(text) = play.run.cue(Cmd::Bag) {
                        director.player.voice(voice_pages(text));
                    }
                    play.step = Step::Bag;
                    screen.act(Action::Bag, &mut session);
                }
                Choice::Switch => {
                    if let Some(text) = play.run.cue(Cmd::Pokemon) {
                        director.player.voice(voice_pages(text));
                    }
                    play.step = Step::Pick(1);
                    screen.act(Action::Team, &mut session);
                }
            }
        }
        Step::Move if due => {
            let slot = play.run.own_move();
            play.frames = 0.;
            play.step = Step::Menu;
            screen.act(Action::Move(slot), &mut session);
        }
        Step::Bag if due => {
            // The bag opened on the lesson's own items: the ANTIDOTE of the status lesson, the POKe BALL of the catching one.
            play.frames = 0.;
            let want = if play.run.lesson == Lesson::Status { "ITEM_ANTIDOTE" } else { "ITEM_POKE_BALL" };
            let id = session.data.id(want).ok();
            // The ANTIDOTE is in the ITEMS pocket, the POKe BALL in the POKe BALLS one: the bag is shown on the pocket the item is in.
            if let Some(b) = screen.bag.as_mut() {
                b.pocket = if play.run.lesson == Lesson::Status { 0 } else { 2 };
            }
            let at = screen.bag.as_ref().and_then(|b| {
                let list = super::battle_screen::battle_items(&session, b.pocket);
                list.iter().position(|(item, _)| Some(*item) == id)
            });
            match at {
                Some(i) => {
                    play.step = if play.run.lesson == Lesson::Status { Step::Pick(0) } else { Step::Menu };
                    screen.act(Action::BagItem(i), &mut session);
                }
                None => play.bag_item = None,
            }
        }
        Step::Pick(slot) if due && screen.team.is_some() => {
            play.frames = 0.;
            play.step = Step::Menu;
            screen.act(Action::Slot(slot), &mut session);
        }
        _ => {}
    }
    screen.lesson = Some(play);
}
#[cfg(test)]
mod tests {
    use super::*;
    use super::super::persistence;
    use firered_native_prototype::core::OtId;
    use firered_native_prototype::Game;

    fn session() -> Session {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let first = world.maps.first().expect("a map").id.clone();
        let mut game = Game::new(&world, &first);
        persistence::Session::open(Default::default(), false, &mut game, &world)
    }

    #[test]
    fn a_lesson_gives_its_own_party_and_bag_and_puts_the_players_state_back() {
        let mut s = session();
        s.state.money = 1234;
        s.state.coins = 7;
        let before = serde_json::to_value(&s.state).unwrap();
        for lesson in [Lesson::Battle, Lesson::Status, Lesson::Matchups, Lesson::Catching] {
            let (saved, foe) = begin(&mut s, lesson).unwrap();
            assert_eq!(s.state.party.len(), if lesson == Lesson::Matchups { 2 } else { 1 });
            assert!(foe.hp > 0);
            let ball = s.data.id("ITEM_POKE_BALL").unwrap();
            assert!(s.state.bag.has(&s.data, ball, 5), "the lesson's own bag");
            // What a lesson's battle would change: money, a Pokedex entry, a flag, the party's hit points, a ball.
            s.state.money += 500;
            s.state.coins += 1;
            s.state.events.flag_set(0x264);
            s.state.party[0].hp = 1;
            let id = s.data.id("SPECIES_MEW").unwrap();
            s.state.pokedex.set_seen(id, 0).unwrap();
            restore(&mut s, saved);
            assert_eq!(serde_json::to_value(&s.state).unwrap(), before, "{lesson:?}: the state is back whole");
        }
    }

    /// What one lesson showed, played through the field's own list, the battle screen and the director frame by frame with no window.
    struct Played { saw_battle: bool, voice: Vec<String>, ended: bool, diffs: Vec<String>, said: Vec<Vec<String>>, fades: Vec<f32>, b_pressed: bool, moving_after_b: Option<&'static str> }

    fn json_diff(path: &str, a: &serde_json::Value, b: &serde_json::Value, out: &mut Vec<String>) {
        if out.len() >= 10 || a == b {
            return;
        }
        match (a, b) {
            (serde_json::Value::Object(x), serde_json::Value::Object(y)) => {
                for (k, v) in x {
                    json_diff(&format!("{path}.{k}"), v, y.get(k).unwrap_or(&serde_json::Value::Null), out);
                }
            }
            _ => out.push(format!("{path}: {a} -> {b}")),
        }
    }

    /// The TEACHY TV is opened as the BAG opens it (`tv_open`), the lesson at `row` of the list is chosen, A passes the lines, and when the list
    /// is back CANCEL leaves. A save with the TM CASE in the BAG, so the list has seven rows.
    fn play(row: u16) -> Played {
        play_with_b(row, None)
    }

    /// `play`, with B pressed once at the moment `b_at` names ("words", or a part where the host moves).
    fn play_with_b(row: u16, b_at: Option<&'static str>) -> Played {
        use super::super::{field_screen, battle_screen::Screen, Preferences, Simulation};
        use firered_native_prototype::Input;
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let first = world.maps.first().expect("a map").id.clone();
        let mut game = Game::new(&world, &first);
        let mut session = persistence::Session::open(Default::default(), false, &mut game, &world);
        let trainer_id = session.state.trainer_id;
        let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 5, 31, Some(0), OtId::Player, trainer_id).unwrap();
        session.state.party = vec![mon];
        let case = session.data.id("ITEM_TM_CASE").unwrap();
        {
            let Session { data, state, .. } = &mut session;
            assert!(state.bag.add(data, &mut state.events, case, 1));
        }
        let before = serde_json::to_value(&session.state).unwrap();
        let mut prefs = Preferences::load(Default::default());
        prefs.field_scripts = true;
        prefs.battle_slice = true;
        prefs.actor_scenes = false;
        prefs.music = false;
        let mut app = App::new();
        app.add_plugins((bevy::app::TaskPoolPlugin::default(), bevy::asset::AssetPlugin::default()));
        let server = app.world().resource::<AssetServer>().clone();
        let mut field = field_screen::Field::new(0);
        field.tv_open = true;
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
        .insert_resource(field)
        .insert_resource(field_screen::Replay::new(false, Default::default(), false))
        .init_resource::<super::super::script_music::ScriptMusic>()
        .insert_resource(Screen::new(false))
        .insert_resource(super::super::roaming::Roamers::new(1))
        .insert_resource(super::super::sound_device::SoundPlayer::new(std::path::PathBuf::from("no-such-folder"), true))
        .init_resource::<super::super::team_screen::Team>()
        .init_resource::<super::super::boxes_screen::BoxesScreen>()
        .init_resource::<super::super::evolution_screen::Evolution>()
        .insert_resource(super::super::shop_screen::ShopScreen::new(firered_native_prototype::shops::Shops::default()))
        .insert_resource(ButtonInput::<KeyCode>::default())
        .insert_resource(Time::<()>::default())
        .init_resource::<super::super::battle_director::Director>()
        .init_resource::<super::super::battle_stage::Stages>()
        .init_resource::<super::super::follow_field::Follow>()
        .init_resource::<super::super::screens_up::ScreensUp>()
        .init_resource::<super::super::field_hud::BoxPrinter>()
        .insert_resource(super::super::models::Catalog::empty(server))
        .add_systems(Update, (super::super::sound_device::advance, field_screen::update, super::super::battle_screen::controls, field_screen::send_in, drive, super::super::battle_director::run).chain());
        let mut played = Played { saw_battle: false, voice: Vec::new(), ended: false, diffs: Vec::new(), said: Vec::new(), fades: Vec::new(), b_pressed: false, moving_after_b: None };
        let mut b_frame = None;
        let mut lists = 0;
        let mut was_list = false;
        for frame in 0..60_000u32 {
            {
                let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
                keys.clear();
                keys.release(KeyCode::Space);
                if frame % 9 == 0 {
                    keys.press(KeyCode::Space);
                }
                keys.release(KeyCode::Escape);
            }
            if let (Some(at), false) = (b_at, played.b_pressed) {
                let field = app.world().resource::<field_screen::Field>();
                let now = match at {
                    "words" => app.world().resource::<Simulation>().game.dialogue.as_ref().is_some_and(|(who, ..)| who == "POK\u{e9} DUDE"),
                    phase => field.tv_moving() == Some(phase),
                };
                if now {
                    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::Escape);
                    played.b_pressed = true;
                    b_frame = Some(frame);
                }
            }
            // The list is answered as choice_screen::controls would leave the answer: the lesson first, then CANCEL.
            {
                let mut field = app.world_mut().resource_mut::<field_screen::Field>();
                let list = field.choice.as_ref().is_some_and(|c| c.is_open());
                if list && !was_list {
                    lists += 1;
                    field.choice_answer = Some((if lists == 1 { row } else { firered_native_prototype::choice_list::SCR_MENU_CANCEL }, true));
                }
                was_list = list;
            }
            app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_micros(16_667));
            app.update();
            let screen = app.world().resource::<Screen>();
            if screen.active && screen.lesson.is_some() {
                played.saw_battle = true;
                played.voice = app.world().resource::<super::super::battle_director::Director>().player.shown.clone();
            }
            // What the POKe DUDE said in the text box, each box once.
            if let Some((who, pages, _)) = &app.world().resource::<Simulation>().game.dialogue {
                if who == "POK\u{e9} DUDE" && played.said.last() != Some(pages) {
                    played.said.push(pages.clone());
                }
            }
            let field = app.world().resource::<field_screen::Field>();
            if b_frame == Some(frame) {
                played.moving_after_b = field.tv_moving();
            }
            if let Some(level) = field.tv_fade() {
                played.fades.push(level);
            }
            if lists >= 2 && field.tv.is_none() && !screen.active {
                played.ended = true;
                break;
            }
        }
        let session = app.world().resource::<persistence::Session>();
        let mut after = serde_json::to_value(&session.state).unwrap();
        let mut b = before;
        for v in [&mut b, &mut after] {
            if let Some(o) = v.as_object_mut() {
                o.remove("play_seconds");
            }
        }
        json_diff("state", &b, &after, &mut played.diffs);
        played
    }

    /// teachy_tv.c TeachyTvRenderMsgAndSwitchClusterFuncs reads B on every frame of a lesson's script: while he walks in, speaks, walks into the grass or walks
    /// home, B ends the lesson; the list comes back and nothing more of the lesson is said or fought.
    #[test]
    fn b_ends_a_lesson_at_any_moment_of_its_script() {
        for at in ["arriving", "words", "walking", "leaving"] {
            let p = play_with_b(0, Some(at));
            assert!(p.b_pressed, "{at}: the moment came");
            assert_eq!(p.moving_after_b, None, "{at}: he is put away at once");
            assert!(p.ended, "{at}: the list comes back and is left");
            assert!(p.diffs.is_empty(), "{at}: {:?}", p.diffs);
            let outro = teachy_tv::pages(teachy_tv::texts(Lesson::Battle).1);
            match at {
                "arriving" => assert!(p.said.is_empty() && !p.saw_battle, "{at}: nothing said, nothing fought: {:?}", p.said),
                "words" => assert!(p.said.len() == 1 && !p.saw_battle, "{at}: the words are not said again: {:?}", p.said),
                "walking" => assert!(!p.saw_battle && p.said.last() != Some(&outro), "{at}: no battle: {:?}", p.said),
                _ => assert_eq!(p.said.last(), Some(&outro), "{at}: the lesson was over already"),
            }
        }
    }

    /// The first lesson, from the list to the list: the battle is the lesson's (the POKe DUDE's voice-over is shown), it ends by itself, and RED's
    /// whole state is the same after it.
    #[test]
    fn a_lesson_plays_from_the_list_and_back_and_changes_nothing_of_the_players() {
        // Each battle lesson by its row (BATTLE, STATUS, MATCHUPS, CATCHING), with the first voice-over each shows.
        for (row, first) in [(0, "speedier"), (1, "poisoned"), (2, "BUBBLE"), (3, "weaken")] {
            let p = play(row);
            assert!(p.saw_battle, "row {row}: the lesson's battle was on the screen");
            assert!(p.voice.iter().any(|l| l.contains(first)), "row {row}: the POKe DUDE's voice-over was shown: {:?}", p.voice);
            assert!(p.ended, "row {row}: the lesson and the list end by themselves");
            assert!(p.diffs.is_empty(), "row {row}: {:?}", p.diffs);
        }
    }
    /// One lesson played to its end in the rig: the greeting and the lesson's first text, the lesson (its battle with the voice-over, or its own text), its last text,
    /// the list again, CANCEL; and RED's whole state the same after it.
    fn lesson_plays_to_the_end(row: u16, lesson: Lesson, battle: bool) {
        let p = play(row);
        assert!(p.ended, "{lesson:?}: the lesson and the list end by themselves");
        assert!(p.diffs.is_empty(), "{lesson:?}: {:?}", p.diffs);
        assert_eq!(p.saw_battle, battle, "{lesson:?}: a battle lesson plays its battle, a text lesson none");
        let intro = teachy_tv::pages(&format!("{}{}", teachy_tv::TEXT_POKEDUDE_SAYS_HELLO, teachy_tv::texts(lesson).0));
        let outro = teachy_tv::pages(teachy_tv::texts(lesson).1);
        assert_eq!(p.said.first(), Some(&intro), "{lesson:?}: the greeting and the first text come first");
        assert_eq!(p.said.last(), Some(&outro), "{lesson:?}: the last text comes last");
        // The fades (BeginNormalPaletteFade to black and back): a text lesson's BAG comes after the TV fades out and goes before the next thing fades in; each time the
        // screen is black the fade reaches 1 and a run of black frames is one boundary. TMs: TV to BAG, BAG to TM CASE, TM CASE to the words; REGISTER: TV to BAG, BAG to words.
        let boundaries = p.fades.windows(2).filter(|w| w[1] == 1. && w[0] != 1.).count() + usize::from(p.fades.first() == Some(&1.));
        assert_eq!(boundaries, match lesson { Lesson::Tms => 3, Lesson::Register => 2, _ => 0 }, "{lesson:?}: the fades' black frames: {:?}", p.fades);
        assert!(p.fades.iter().all(|f| (0. ..=1.).contains(f)) && (!battle == p.fades.iter().any(|f| *f > 0. && *f < 1.)), "{lesson:?}: a text lesson fades in steps, a battle lesson not at all");
        if battle {
            assert!(!p.voice.is_empty(), "{lesson:?}: the POKe DUDE's voice-over was shown in the battle");
        }
    }

    #[test]
    fn the_battle_lesson_plays_to_its_end() {
        lesson_plays_to_the_end(0, Lesson::Battle, true);
    }

    #[test]
    fn the_status_lesson_plays_to_its_end() {
        lesson_plays_to_the_end(1, Lesson::Status, true);
    }

    #[test]
    fn the_matchups_lesson_plays_to_its_end() {
        lesson_plays_to_the_end(2, Lesson::Matchups, true);
    }

    #[test]
    fn the_catching_lesson_plays_to_its_end() {
        lesson_plays_to_the_end(3, Lesson::Catching, true);
    }

    /// The TMs lesson has no battle: after its first text the TM types text is said, then its last text.
    #[test]
    fn the_tms_lesson_plays_to_its_end() {
        lesson_plays_to_the_end(4, Lesson::Tms, false);
        let p = play(4);
        // (the TM CASE speaks its two texts one after the other over its own screen, tm_case.c Task_Pokedude_Run states 8 and 18: two boxes, not the one joined box
        // this test used to look for)
        let types = teachy_tv::pages(teachy_tv::TEXT_T_M_TYPES);
        let read = teachy_tv::pages(teachy_tv::TEXT_READ_T_M_DESCRIPTION);
        let at = |t: &Vec<String>| p.said.iter().position(|s| s == t);
        assert!(at(&types).is_some() && at(&read) > at(&types), "the TMs lesson's two texts were said, in order, between the first and the last");
    }

    /// REGISTER has no battle and no text of its own between: its first text goes straight to its last.
    #[test]
    fn the_register_lesson_plays_to_its_end() {
        lesson_plays_to_the_end(5, Lesson::Register, false);
        assert_eq!(play(5).said.len(), 2, "only the first and the last text");
    }
}
