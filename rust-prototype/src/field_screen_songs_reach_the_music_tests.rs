//! `mod songs_reach_the_music_tests` of `field_screen.rs`, moved out of it whole (tools/split_hot_files.py): nothing here changed.
use super::*;
use crate::music::{Music, MAP_SONGS};
use firered_native_prototype::{core::{OtId, Pokemon}, Cell, Game, Input};

/// A folder of the songs Setup made (every one of MAP_SONGS but `skip`).
fn songs(tag: &str, skip: &[&str]) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("fr3d-songs-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("music")).unwrap();
    for f in MAP_SONGS.iter().map(|(_, f)| *f).chain(["battle_trainer", "battle_wild", "victory_trainer", "victory_wild", "caught"]) {
        if !skip.contains(&f) {
            std::fs::write(dir.join("music").join(format!("{f}.wav")), b"").unwrap();
        }
    }
    dir
}

fn app(world: &firered_native_prototype::World, map: &str, at: Cell, facing: Cell, dir: &std::path::Path, vars: &[(u16, u16)], battles: bool) -> App {
    let intro = firered_native_prototype::intro::Intro::load(std::path::Path::new("data/intro.json")).unwrap();
    let mut game = Game::new(world, map);
    game.position = at;
    game.facing = facing;
    let mut session = Session::new_game_as(Default::default(), &mut game, world, firered_native_prototype::core::Play::Story);
    // A fight the script's battle must be won (a loss whites the player out to Pallet Town, FireRed's own rule for this rival), whatever
    // the random numbers are: a strong lead for the tests that fight.
    let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, if battles { 50 } else { 5 }, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
    session.state.party.push(mon);
    for (var, value) in vars {
        session.state.events.var_set(*var, *value).unwrap();
    }
    let mut prefs = Preferences::load(Default::default());
    prefs.field_scripts = true;
    prefs.actor_scenes = true;
    prefs.battle_slice = true;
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
    .insert_resource(Replay::new(battles, Default::default(), false))
    .insert_resource(crate::battle_screen::Screen::new(false))
    .init_resource::<crate::battle_director::Director>()
    .init_resource::<crate::evolution_screen::Evolution>()
    .insert_resource(crate::welcome_screen::WelcomeScreen::new(intro))
    .insert_resource(Music::new(dir.to_path_buf(), true))
    .insert_resource(crate::roaming::Roamers::new(1))
    .insert_resource(crate::sound_device::SoundPlayer::new(std::path::PathBuf::from("no-such-folder"), true))
    .init_resource::<crate::team_screen::Team>()
    .init_resource::<crate::boxes_screen::BoxesScreen>()
    .init_resource::<crate::script_music::ScriptMusic>()
    .insert_resource(crate::shop_screen::ShopScreen::new(firered_native_prototype::shops::Shops::default()))
    .insert_resource(ButtonInput::<KeyCode>::default())
    .insert_resource(Time::<()>::default())
    .add_systems(Update, (crate::sound_device::advance, update, crate::music::update).chain());
    app.world_mut().spawn((Window::default(), bevy::window::PrimaryWindow));
    app
}

/// One FireRed frame; A pressed when asked.
fn frame(app: &mut App, press: bool) {
    app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f64(1. / firered_native_prototype::TICK_HZ));
    {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.release(KeyCode::Space);
        keys.clear();
        if press {
            keys.press(KeyCode::Space);
        }
    }
    app.update();
}

fn wanted(app: &App) -> &'static str {
    app.world().resource::<Music>().wanted.unwrap_or("(none)")
}

fn volume(app: &App) -> f32 {
    app.world().resource::<crate::script_music::ScriptMusic>().volume()
}

/// Plays frames, A on the first and on every fourth frame a line waits; the songs wanted in their order (a repeat is one), each with
/// the frame it began and the lowest volume it had; ends when `done` says so or after `limit` frames.
fn play(app: &mut App, limit: u32, done: impl Fn(&App) -> bool) -> Vec<(&'static str, u32, f32)> {
    let mut seen: Vec<(&'static str, u32, f32)> = Vec::new();
    let mut ended: Option<u32> = None;
    // The script is over only once it has run, and not while a battle holds the field: the field is not active during one, and
    // the entry of a map can take longer than the first frames (the player's A is not taken before it).
    let mut ran = false;
    for n in 0..limit {
        // A every fourth frame, as a player taps: it starts the talk (once the map's entry is over) and reads the lines on.
        frame(app, n % 4 == 0 && ended.is_none());
        let (song, vol) = (wanted(app), volume(app));
        match seen.last_mut() {
            Some(last) if last.0 == song => last.2 = last.2.min(vol),
            _ => seen.push((song, n, vol)),
        }
        ran |= app.world().resource::<Field>().active();
        if ended.is_none() && ran && n > 20 && !app.world().resource::<crate::battle_screen::Screen>().active && done(app) {
            ended = Some(n);
        }
        // After the script, long enough for a fade it started to finish (fadedefaultbgm: 128 frames).
        if ended.is_some_and(|e| n >= e + 200) {
            break;
        }
    }
    seen
}

fn jigglypuff(world: &firered_native_prototype::World, dir: &std::path::Path) -> App {
    // Where A reaches it: the cell below it, facing up (the singer stands at (2, 2)).
    let mut a = app(world, "pewter_center", Cell(2, 3), Cell(0, -1), dir, &[], false);
    // A on it, through the game's own interaction (the update does not make one): its script is the one waiting to start.
    {
        let mut simulation = a.world_mut().resource_mut::<Simulation>();
        simulation.game.field_scripts = true;
        simulation.game.interact(world);
        assert!(simulation.game.pending_script.is_some(), "A below (2, 3) facing up reaches a script: {:?}", simulation.game.pending_script);
    }
    a
}

/// Pewter's singing JIGGLYPUFF, from A on it: the Center's song falls to nothing in the 64 frames the script waits (`fadeoutbgm 0`),
/// its own song then sounds at full volume for the 455 frames of `delay`, and the Center's song comes back (and is the one the
/// save keeps). The song the game wants is what is asserted.
#[test]
fn jigglypuffs_song_reaches_the_music_and_the_centers_song_is_kept_in_the_save() {
    let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
    let dir = songs("jiggly", &[]);
    let mut a = jigglypuff(&world, &dir);
    let seen = play(&mut a, 2500, |a| a.world().resource::<Session>().state.saved_music == 303 && !a.world().resource::<Field>().active());
    let order: Vec<&str> = seen.iter().map(|s| s.0).collect();
    assert_eq!(order, ["song-303", "song-276", "song-303"], "the Center's, JIGGLYPUFF's, the Center's again: {seen:?}");
    // The song falls a sixteenth every four frames; the script goes on in the frame the last step is taken, and its song starts at
    // full volume before the music system looks again, so the last step the music sees is the sixteenth before silence.
    assert!(seen[0].2 <= 1. / 16., "the Center's song fell to the last step of the fade before the next began (fadeoutbgm): {seen:?}");
    assert_eq!(seen[1].2, 1., "JIGGLYPUFF's song at full volume");
    let sung = seen[2].1 - seen[1].1;
    assert!(sung >= 455, "`delay 455` after the song starts: {sung}");
    assert_eq!(a.world().resource::<Session>().state.saved_music, 303, "the save keeps the Center's song");
    let _ = std::fs::remove_dir_all(dir);
    // The same without the song's file: silence for its whole stretch, one line and one number.
    let dir = songs("jiggly-missing", &["song-276"]);
    let mut a = jigglypuff(&world, &dir);
    let seen = play(&mut a, 2500, |a| a.world().resource::<Session>().state.saved_music == 303 && !a.world().resource::<Field>().active());
    let order: Vec<&str> = seen.iter().map(|s| s.0).collect();
    assert_eq!(order, ["song-303", "", "song-303"], "silence where JIGGLYPUFF's song is missing: {seen:?}");
    assert_eq!(a.world().resource::<crate::script_music::ScriptMusic>().unrendered, [276], "named once");
    let _ = std::fs::remove_dir_all(dir);
}

/// OAK's lab as the story enters it (the scene variable at 1): the map's OnTransition script saves OAK's song, and the lab plays it
/// from the first frame of the entry, not the lab's own; it is the save's.
#[test]
fn oaks_lab_plays_oaks_song_as_the_story_enters_it() {
    let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
    let dir = songs("lab", &[]);
    // VAR_MAP_SCENE_PALLET_TOWN_PROFESSOR_OAKS_LAB = 1: OAK walked his player in.
    let mut a = app(&world, "lab", Cell(6, 12), Cell(0, -1), &dir, &[(0x4055, 1)], false);
    let seen = play(&mut a, 60, |_| false);
    assert_eq!(seen.first().map(|s| s.0), Some("song-302"), "OAK's song from the entry: {seen:?}");
    assert_eq!(a.world().resource::<Session>().state.saved_music, 302);
    let _ = std::fs::remove_dir_all(dir);
}

/// The early rival on Route 22 (`playbgm MUS_ENCOUNTER_RIVAL`, the battle, `playbgm MUS_RIVAL_EXIT`, `fadedefaultbgm`): the songs
/// the game wants, in FireRed's order, the battle's song fading out for 80 frames after the battle before the map's starts.
#[test]
fn the_rivals_entrance_asks_the_songs_in_firereds_order() {
    let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
    let dir = songs("rival", &[]);
    // VAR_MAP_SCENE_ROUTE22 = 1; the player arrives on the rival's trigger (33, 5).
    let mut a = app(&world, "route22", Cell(33, 5), Cell(1, 0), &dir, &[(0x4054, 1)], true);
    let seen = play(&mut a, 6000, |a| a.world().resource::<Session>().state.events.var_get(0x4054) == Ok(2) && !a.world().resource::<Field>().active());
    // (The map's own song may not have been heard before the entry's trigger began the rival's.)
    let order: Vec<&str> = seen.iter().map(|s| s.0).filter(|s| !s.starts_with("victory")).skip_while(|s| *s == "song-293").collect();
    // The player wins the fight (a strong lead), so the script goes on to its post-battle lines at once and `playbgm MUS_RIVAL_EXIT`
    // takes over from the battle's fading song as soon as they are read (the lines are passed by the A taps of this test);
    // `fadedefaultbgm` then brings the map's song back.
    assert_eq!(order, ["song-315", "battle_trainer", "song-316", "song-293"], "{seen:?}");
    // The battle's song began to fall when the battle ended (FadeOutMapMusic), and the exit song is the one that falls under
    // `fadedefaultbgm` before the map's song comes.
    let fight = seen.iter().position(|s| s.0 == "battle_trainer").unwrap();
    assert!(seen[fight].2 < 1., "the battle's song began to fade out after the battle: {seen:?}");
    assert!(seen[fight + 1].2 < 0.1, "the exit song faded out under fadedefaultbgm: {seen:?}");
    let _ = std::fs::remove_dir_all(dir);
}
