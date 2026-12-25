//! Scripted battles: a battle the player takes no part in, played from a ROW OF DATA by this one part (BL-3248). FireRed has two
//! (battle_controller_oak_old_man.c): the old man's lesson in Viridian City and Oak's first-battle hints; the lesson is the row
//! below. The next one is another row, not another module: who stands on the player's side, the wild Pokemon with its level and
//! gender, the bag's contents, and the timed actions and lines.
//!
//! The old man's lesson (a fault of the releases before 0.10.5: the special's arm was empty, the player got the TEACHY TV and no
//! lesson). FireRed (ViridianCity_EventScript_DoTutorialBattle, scripts.inc 218-233): the offer, `special StartOldManTutorialBattle`
//! (battle_setup.c 301: CreateMaleMon WEEDLE level 5, BATTLE_TYPE_OLD_MAN_TUTORIAL), `waitstate`, "There! Now tell me ...", the
//! scene variable, the TEACHY TV. The controller plays the old man by a script of its own: "Wild WEEDLE appeared!" (a pause of 127
//! frames), no "Go!", the action menu with "What will the old man do?" whose cursor moves to BAG by itself (SimulateInputChooseAction:
//! 64 frames, then 64 more), the BAG opens holding HIS OWN items (InitOldManBag: the player's bag is backed up, a POTION and a POKe
//! BALL are put in, and it is restored after), Task_Bag_OldManTutorial switches the pocket at frames 102 and 204, picks the ball at 306
//! and closes at 408 (item_menu.c 2106-2136), "The old man used POKe BALL!", the throw, three shakes, the click, "Gotcha!" with a
//! pause of 127 frames, B_OUTCOME_CAUGHT (no givecaughtmon): nothing is kept, no line says where it went.
//!
//! Here it is a REAL battle through the game's own battle path: the same stage, camera, director, ball and close catch shot, the old
//! man where RED stands (his Let's Go model by the people table, else the closest person's: never RED, and drawn even with the people's
//! models off, since FireRed draws his back picture then), the command bar shown with its highlight moving to BAG, the game's own battle
//! BAG opened on the row's items (the player's bag is never read or written), its pockets switched and the ball picked at FireRed's frames,
//! then the throw. No input of the player's moves anything; an open OPTION page (Tab) holds the lesson where it is; Esc and the start
//! menu do nothing in a battle; closing the window quits as always, with nothing written. A lesson always ends: a throw that errors, or one
//! that takes too long, ends the battle and the script goes on. The state of the session is only read: the stand-in the engine needs
//! on the player's side is never drawn, shown or written back, and the WEEDLE is made with an RNG of its own.
use super::battle_director::{Beat, Fx, View};
use super::battle_screen::{BagPick, Screen};
use bevy::prelude::*;
use firered_native_prototype::battle::ScriptedThrow;
use firered_native_prototype::core::Data;
use firered_native_prototype::sound::CryMode;

/// One timed action of a scripted side, in frames of 60 a second from the moment its menu is up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Act {
    /// The menu's highlight goes to BAG.
    Highlight,
    /// The BAG opens on the row's items.
    OpenBag,
    /// The BAG shows this pocket (0 ITEMS, 1 KEY ITEMS, 2 POKe BALLS).
    Pocket(usize),
    /// The highlight goes to this item of the open pocket.
    Pick(&'static str),
    /// The BAG closes.
    CloseBag,
    /// The side throws this ball at the wild Pokemon.
    Throw(&'static str),
}

/// A scripted battle as data.
#[derive(Debug, PartialEq)]
pub(super) struct Row {
    /// Who stands where the player's trainer stands: a people picture, then the ones whose model stands in if it has none.
    pub stands: &'static [&'static str],
    /// The wild Pokemon: its kind, level and whether it is male (CreateMaleMon).
    pub wild: &'static str,
    pub level: u8,
    pub male: bool,
    /// The bag's items by pocket (ITEMS, KEY ITEMS, POKe BALLS): item name and count.
    pub bag: [&'static [(&'static str, u16)]; 3],
    /// "Wild X appeared!" pauses this many frames; the question the menu asks.
    pub appeared_frames: f32,
    pub question: &'static str,
    /// The timed actions, in order.
    pub actions: &'static [(u32, Act)],
    /// What the side's throw says and how it plays (`Battle::scripted_throw`).
    pub throw: ScriptedThrow,
    /// A scripted battle that has not ended after this many seconds of its own clock is ended (it always ends).
    pub limit_secs: f32,
}

/// The old man's lesson, from the C's own numbers (controller 278-304, item_menu.c 2106-2136; the bag opens after the menu's 128).
pub(super) const OLD_MAN: Row = Row {
    stands: &["OBJ_EVENT_GFX_OLD_MAN_1", "OBJ_EVENT_GFX_OLD_MAN_2", "OBJ_EVENT_GFX_FAT_MAN", "OBJ_EVENT_GFX_MAN", "OBJ_EVENT_GFX_GENTLEMAN"],
    wild: "WEEDLE",
    level: 5,
    male: true,
    bag: [&[("ITEM_POTION", 1)], &[], &[("ITEM_POKE_BALL", 1)]],
    appeared_frames: 127.,
    question: "What will the\nold man do?",
    actions: &[
        (64, Act::Highlight),
        (128, Act::OpenBag),
        (128 + 102, Act::Pocket(1)),
        (128 + 204, Act::Pocket(2)),
        (128 + 306, Act::Pick("ITEM_POKE_BALL")),
        (128 + 408, Act::CloseBag),
        (128 + 408, Act::Throw("ITEM_POKE_BALL")),
    ],
    throw: ScriptedThrow { used: "STRINGID_OLDMANUSEDITEM", shakes: 3, caught: "STRINGID_GOTCHAPKMNCAUGHT2", pause_frames: 127 },
    limit_secs: 60.,
};

/// A scripted battle on the battle screen: its row, who stands (resolved with the models, None: nobody), where its clock is.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Scene {
    pub row: &'static Row,
    pub man: Option<&'static str>,
    /// Seconds of the scripted side's own clock since its menu came up (None until then) and since the scene began.
    menu_secs: Option<f32>,
    age: f32,
    next: usize,
    /// The menu's highlight is on BAG.
    pub highlight: bool,
}

impl Scene {
    /// The items of a pocket of the row's bag, by number.
    pub fn items(&self, data: &Data, pocket: usize) -> Vec<(u16, u16)> {
        self.row.bag.get(pocket).into_iter().flat_map(|p| p.iter()).filter_map(|(name, n)| Some((data.id(name).ok()?, *n))).collect()
    }
}

/// The model of the person who stands: the first of the row's pictures the catalog has a model for.
pub(super) fn stands(row: &Row, catalog: &super::models::Catalog) -> Option<&'static str> {
    super::models::foe_trainer_key(catalog, row.stands)
}

/// The lesson's opening in FireRed's order: the start as a wild battle's, the WEEDLE's cry, "Wild WEEDLE appeared!" (it passes by
/// itself), the question while the menu plays itself; the actions are `drive`'s, once the menu is up.
pub(super) fn beats(row: &Row, foe: &str) -> Vec<Beat> {
    vec![
        Beat::Fx(Fx::Rings),
        Beat::Fx(Fx::Smear),
        Beat::Fx(Fx::White),
        Beat::View(View::Main),
        Beat::Fx(Fx::WhiteFade),
        Beat::Cry(1, CryMode::Normal),
        Beat::Message(format!("Wild {} appeared!", foe.to_uppercase()), row.appeared_frames),
        Beat::Line(row.question.into()),
        Beat::Choose,
    ]
}

/// `special StartOldManTutorialBattle` (and any later row's start): the battle is set up with a stand-in for the player's side (the engine
/// needs a Pokemon there; it is never on the stage and never written back) and the row's wild Pokemon. The session is only read.
pub(super) fn start(screen: &mut Screen, session: &super::persistence::Session, row: &'static Row) -> Result<(), String> {
    screen.follow_rules(session.state.rules().split);
    if !screen.data.species.iter().any(|s| s.name.eq_ignore_ascii_case(row.wild)) {
        return Err(format!("Battle species {} is not ported", row.wild));
    }
    let id = session.data.id(&format!("SPECIES_{}", row.wild))?;
    let mut rng = firered_native_prototype::core::Rng { state: 0x0005_EED5, calls: 0 };
    // CreateMaleMon: personalities are drawn until the kind's gender comes out male (or has none).
    let mut wild = None;
    for _ in 0..256 {
        let mon = firered_native_prototype::core::Pokemon::create(&session.data, &mut rng, id, row.level, 32, None, firered_native_prototype::core::OtId::Player, 0)?;
        if !row.male || super::start_menu::gender(&session.data, &mon) != Some(super::ui_parts::Gender::Female) {
            wild = Some(mon);
            break;
        }
    }
    let wild = wild.ok_or("no male personality found")?;
    let stand_in = session.state.party.first().unwrap_or(&wild);
    let player = firered_native_prototype::battle::Mon::from_pokemon(&screen.data, &session.data, stand_in)?;
    let foe = firered_native_prototype::battle::Mon::from_pokemon(&screen.data, &session.data, &wild)?;
    screen.battle = firered_native_prototype::battle::Battle::wild(&screen.data, player, foe, 255, 1);
    screen.battle.begin()?;
    screen.opening = Vec::new();
    screen.trainer_graphics = None;
    screen.trainer_pic = None;
    screen.foe_people.clear();
    screen.active = true;
    screen.integrated = true;
    screen.team = None;
    screen.switch_to = None;
    screen.bag = None;
    screen.learn.clear();
    screen.evolve_after.clear();
    screen.demo = Some(Scene { row, man: None, menu_secs: None, age: 0., next: 0, highlight: false });
    Ok(())
}

/// Ends the scripted battle where it stands (an error, a limit): the battle is over and the script goes on.
fn end(screen: &mut Screen, why: &str) {
    eprintln!("[scripted-battle] ended: {why}");
    screen.bag = None;
    screen.active = false;
    screen.demo = None;
}

/// The scripted side's actions, by the row's clock: when its menu is up (the buttons would be), the highlight moves, the BAG opens on
/// the row's items, its pockets switch, the item is picked, the BAG closes and the ball is thrown. The clock stops while OPTION is open.
pub(super) fn drive(mut screen: ResMut<Screen>, director: Res<super::battle_director::Director>, session: Res<super::persistence::Session>, time: Res<Time>, p: Res<super::Preferences>) {
    if !screen.active || screen.demo.is_none() {
        return;
    }
    let dt = if p.menu { 0. } else { time.delta_secs().min(0.1) * f32::from(p.game_speed.max(1)) };
    let menu_up = director.player.choosing();
    let due: Vec<Act> = {
        let Some(scene) = screen.demo.as_mut() else { return };
        scene.age += dt;
        if scene.age > scene.row.limit_secs {
            Vec::new()
        } else {
            if scene.menu_secs.is_none() && menu_up {
                scene.menu_secs = Some(0.);
            }
            let Some(secs) = scene.menu_secs.as_mut() else { return };
            *secs += dt;
            let frames = (*secs * 60.) as u32;
            let mut due = Vec::new();
            while let Some(&(at, act)) = scene.row.actions.get(scene.next) {
                if at > frames {
                    break;
                }
                scene.next += 1;
                due.push(act);
            }
            due
        }
    };
    if screen.demo.as_ref().is_some_and(|s| s.age > s.row.limit_secs) {
        end(&mut screen, "its time ran out");
        return;
    }
    for act in due {
        if let Err(e) = apply(&mut screen, &session.data, act) {
            end(&mut screen, &e);
            return;
        }
    }
}

/// One action of the scripted side.
fn apply(screen: &mut Screen, data: &Data, act: Act) -> Result<(), String> {
    let Some(scene) = screen.demo.clone() else { return Ok(()) };
    match act {
        Act::Highlight => {
            if let Some(s) = screen.demo.as_mut() {
                s.highlight = true;
            }
        }
        Act::OpenBag => screen.bag = Some(BagPick::default()),
        Act::Pocket(n) => {
            if let Some(b) = screen.bag.as_mut() {
                b.pocket = n;
            }
        }
        Act::Pick(name) => {
            let pocket = screen.bag.as_ref().map_or(0, |b| b.pocket);
            let want = data.id(name).ok();
            let at = scene.items(data, pocket).iter().position(|(id, _)| Some(*id) == want);
            if let (Some(b), Some(at)) = (screen.bag.as_mut(), at) {
                b.cursors[pocket] = at;
            }
        }
        Act::CloseBag => screen.bag = None,
        Act::Throw(name) => {
            let ball = data.id(name)?;
            let shown = super::bag_screen::item_name(data, ball);
            screen.battle.scripted_throw(&scene.row.throw, ball, &shown)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::{Preferences, Simulation, field_screen, persistence};
    use super::*;
    use firered_native_prototype::core::{OtId, Pokemon};
    use firered_native_prototype::{Game, Input};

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
            (serde_json::Value::Array(x), serde_json::Value::Array(y)) if x.len() == y.len() => {
                for (i, (v, w)) in x.iter().zip(y).enumerate() {
                    json_diff(&format!("{path}[{i}]"), v, w, out);
                }
            }
            _ => out.push(format!("{path}: {a} -> {b}")),
        }
    }

    /// What one run of the old man's script showed.
    struct Played {
        saw_battle: bool,
        lines: Vec<String>,
        bags: (bool, bool),
        ended: bool,
        diffs: Vec<String>,
    }

    /// The old man's own script (his object's label, which A on him runs: `a_on_a_person_runs_that_person_s_own_script` and the team smoke's
    /// A press), with the scene variable as Oak's lab leaves it (1), through the field script, battle screen and director frame by frame with
    /// no window, to the TEACHY TV, on a save with `full` team and boxes or empty ones, playing `row` when one is named. The save after is
    /// compared with the save before plus what the script itself sets (the scene variable 0x4051 = 2, the TEACHY TV).
    fn play(full: bool, row: Option<&'static Row>) -> Played {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let first = world.maps.first().expect("the world holds a map").id.clone();
        let mut game = Game::new(&world, &first);
        let mut session = persistence::Session::open(Default::default(), false, &mut game, &world);
        let trainer_id = session.state.trainer_id;
        let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 5, 31, Some(0), OtId::Player, trainer_id).unwrap();
        session.state.party = vec![mon.clone(); if full { 6 } else { 1 }];
        if full {
            for slots in session.state.storage.boxes.iter_mut() {
                for slot in slots.iter_mut() {
                    *slot = Some(mon.clone().into());
                }
            }
        }
        session.state.events.var_set(0x4051, 1).unwrap();
        let before = session.state.clone();
        game.pending_script = Some(("ViridianCity_EventScript_TutorialOldMan".into(), "old man".into()));
        let mut prefs = Preferences::load(Default::default());
        prefs.field_scripts = true;
        prefs.battle_slice = true;
        prefs.actor_scenes = false;
        prefs.music = false;
        let mut app = App::new();
        app.add_plugins((bevy::app::TaskPoolPlugin::default(), bevy::asset::AssetPlugin::default()));
        let server = app.world().resource::<AssetServer>().clone();
        let mut field = field_screen::Field::new(0);
        field.lesson_row = row;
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
        .add_systems(Update, (super::super::sound_device::advance, field_screen::update, super::super::battle_screen::controls, drive, super::super::battle_director::run).chain());
        let mut played = Played { saw_battle: false, lines: Vec::new(), bags: (false, false), ended: false, diffs: Vec::new() };
        let mut after_script = 0;
        for frame in 0..30_000u32 {
            {
                let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
                keys.clear();
                keys.release(KeyCode::Space);
                // A passes FireRed's lines, as a player passes them (the battle's own lines pass by themselves).
                if frame % 9 == 0 {
                    keys.press(KeyCode::Space);
                }
            }
            app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_micros(16_667));
            app.update();
            let screen = app.world().resource::<Screen>();
            if screen.active && screen.demo.is_some() {
                played.saw_battle = true;
                played.lines = app.world().resource::<super::super::battle_director::Director>().player.shown.clone();
                if let Some(bag) = &screen.bag {
                    // The BAG holds the old man's own items: a POTION, then a POKe BALL (never the player's).
                    let data = &app.world().resource::<persistence::Session>().data;
                    let items = screen.demo.as_ref().unwrap().items(data, bag.pocket);
                    let names: Vec<String> = items.iter().map(|(id, _)| super::super::bag_screen::item_name(data, *id)).collect();
                    played.bags.0 |= bag.pocket == 0 && names == ["POTION"];
                    played.bags.1 |= bag.pocket == 2 && names == ["POKé BALL"];
                }
            }
            let field = app.world().resource::<field_screen::Field>();
            if !screen.active && field.waiting.is_none() && !field.active() {
                // The script's last lines are passed; a few frames more and it is over.
                after_script += 1;
                if after_script > 30 {
                    played.ended = true;
                    break;
                }
            }
        }
        let session = app.world().resource::<persistence::Session>();
        let mut expected = before;
        let tv = session.data.id("ITEM_TEACHY_TV").unwrap();
        // The runner writes VAR_GAME_MODERN_WORLD at every run of a script (field.rs Vm::run): the game's own bookkeeping, not the script's.
        let modern_world = u16::from(expected.rules().beyond_kanto());
        let firered_native_prototype::core::State { events, bag, .. } = &mut expected;
        events.var_set(firered_native_prototype::own_scenes::VAR_GAME_MODERN_WORLD, modern_world).unwrap();
        events.var_set(0x4051, 2).unwrap();
        assert!(bag.add(&session.data, events, tv, 1));
        let (a, b) = (serde_json::to_value(&expected).unwrap(), serde_json::to_value(&session.state).unwrap());
        json_diff("state", &a, &b, &mut played.diffs);
        played.diffs.retain(|d| !d.starts_with("state.play_seconds"));
        played
    }

    /// BL-3248, from the old man's script (the label A on him runs) to the TEACHY TV, through the game's own field script, battle screen and
    /// director: the lesson is a battle whose lines come in FireRed's order (the menu, the BAG's own two items, the ball), the player's party, BAG,
    /// POKeDEX, money, boxes and counters are the same after it but for what the script sets, and it ends by itself; with an empty set of boxes
    /// and with a full party over full boxes.
    #[test]
    fn the_old_man_s_lesson_changes_nothing_of_the_players_but_what_the_script_sets() {
        for full in [false, true] {
            let p = play(full, None);
            assert!(p.ended && p.saw_battle, "the lesson and the script end by themselves (full {full})");
            let has = |t: &str| p.lines.iter().any(|l| l.contains(t));
            assert!(has("Wild WEEDLE appeared!") && has("What will the") && has("The old man used POK") && has("Gotcha!"), "{:?}", p.lines);
            assert!(!has("Go! ") && !has("added to your team") && !has("sent to the PC") && !has("transferred"), "nothing of the player's is sent out or kept: {:?}", p.lines);
            assert!(p.bags.0 && p.bags.1, "the BAG showed the old man's own items: {:?}", p.bags);
            assert!(p.diffs.is_empty(), "full {full}: {:?}", p.diffs);
        }
    }

    /// A lesson always ends (field_screen.rs, `end`): a throw that errors, a setup that fails and the limit of its own clock each end the
    /// battle, the script goes on, the TEACHY TV is given, and the save is otherwise the same.
    #[test]
    fn a_lesson_that_cannot_go_on_ends_and_the_script_goes_on() {
        const BAD_THROW: Row = Row { actions: &[(64, Act::Highlight), (128, Act::Throw("ITEM_NO_SUCH_BALL"))], ..OLD_MAN };
        const BAD_SETUP: Row = Row { wild: "NOSUCHMON", ..OLD_MAN };
        const SHORT_CLOCK: Row = Row { limit_secs: 1., ..OLD_MAN };
        for (what, row, battle) in [("a throw error", &BAD_THROW, true), ("a failed setup", &BAD_SETUP, false), ("the limit of its clock", &SHORT_CLOCK, true)] {
            let p = play(true, Some(row));
            assert!(p.ended, "{what}: the script goes on to its end");
            assert_eq!(p.saw_battle, battle, "{what}");
            assert!(!p.lines.iter().any(|l| l.contains("Gotcha!")), "{what}: no catch: {:?}", p.lines);
            assert!(p.diffs.is_empty(), "{what}: the TEACHY TV is given and nothing else changed: {:?}", p.diffs);
        }
    }
}
