//! The quest log's field-screen part through the field's own systems (QUEST-LOG.md): a saved game with a log of two scenes, CONTINUEd.
//! The first scene's map comes up with RED on the recorded place and its sentence in the box; B goes on to the second; its end gives the
//! hands back where the live game stood, and the save's State is the very one it was (no flag, item, party or place of the log's reached it).
use super::chooser_tests::app_in;
use super::*;
use crate::quest_log_screen::{drive, QuestLogScreen};
use firered_native_prototype::quest_log::{Gait, Person, Place, QuestLog};
use firered_native_prototype::{Cell, SOUTH};

fn frame(app: &mut App, key: Option<KeyCode>) {
    app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(17));
    {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.reset_all();
        if let Some(k) = key {
            keys.press(k);
        }
    }
    app.update();
}

fn map_id(app: &App, source: &str) -> String {
    app.world().resource::<Simulation>().world.maps.iter().find(|m| m.source == source).unwrap_or_else(|| panic!("{source} is not in the world")).id.clone()
}

fn scene(log: &mut QuestLog, map: &str, from: Cell, to: Cell, ticks: u32, lines: &[(u32, &str)]) {
    log.begin(map, Place::grid(from, SOUTH, Gait::Still), Vec::<Person>::new());
    log.sample(ticks, Place::grid(to, SOUTH, Gait::Walk), true);
    for (at, text) in lines {
        log.say(*at, text);
    }
    log.end();
}

#[test]
fn a_saved_log_plays_on_its_own_maps_b_skips_a_scene_and_the_last_gives_the_hands_back_with_the_game_as_it_was() {
    let mut app = app_in("PalletTown", &[("CHARMANDER", 8)], &[], &[]);
    let (viridian, route1) = (map_id(&app, "ViridianCity"), map_id(&app, "Route1"));
    let mut log = QuestLog::default();
    scene(&mut log, &viridian, Cell(20, 20), Cell(20, 23), 120, &[(10, "He healed his POKéMON.")]);
    scene(&mut log, &route1, Cell(10, 30), Cell(10, 33), 60, &[]);
    assert_eq!(log.scenes.len(), 2);
    let (map, at, facing) = {
        let s = app.world().resource::<Simulation>();
        (s.game.map.clone(), s.game.position, s.game.facing)
    };
    let before = serde_json::to_string(&app.world().resource::<Session>().state).unwrap();
    // CONTINUE: the log goes into the save's State as saved, then the screen begins.
    app.world_mut().resource_mut::<Session>().state.quest_log = log.clone();
    let before = {
        let _ = before;
        serde_json::to_string(&app.world().resource::<Session>().state).unwrap()
    };
    app.init_resource::<QuestLogScreen>();
    app.add_systems(Update, drive.before(update));
    {
        let w = app.world_mut();
        let state_log = w.resource::<Session>().state.quest_log.clone();
        let game = w.resource::<Simulation>().game.clone();
        assert!(w.resource_mut::<QuestLogScreen>().begin(&state_log, &game), "a log of two scenes begins");
    }
    // The first scene: its map, RED on its first place, no sentence yet.
    frame(&mut app, None);
    {
        let s = app.world().resource::<Simulation>();
        assert_eq!(s.game.map, viridian, "the first scene's map is up");
        assert_eq!(s.game.position, Cell(20, 20));
        assert!(app.world().resource::<QuestLogScreen>().blocks_field());
    }
    // Its sentence comes up in the box at its moment and the game does not tick (no script starts on the map).
    for _ in 0..12 {
        frame(&mut app, None);
    }
    {
        let s = app.world().resource::<Simulation>();
        let said = s.game.dialogue.as_ref().map(|d| d.1.join(" "));
        assert_eq!(said.as_deref(), Some("He healed his POKéMON."));
        assert!(app.world().resource::<Field>().vm.is_none(), "no script runs under the log");
    }
    // RED has walked on along the recorded places.
    let walked = app.world().resource::<Simulation>().displayed.z;
    assert!(walked > 20., "RED has moved down the road, at z {walked}");
    // B ends the scene: the second map comes up, at its start.
    frame(&mut app, Some(KeyCode::Escape));
    {
        let s = app.world().resource::<Simulation>();
        assert_eq!(s.game.map, route1, "B went on to the second scene");
        assert_eq!(s.game.position, Cell(10, 30));
        assert!(s.game.dialogue.is_none());
    }
    // The last scene plays to its end (no key) and the hands are given back.
    for _ in 0..400 {
        frame(&mut app, None);
        if !app.world().resource::<QuestLogScreen>().playing() {
            break;
        }
    }
    assert!(!app.world().resource::<QuestLogScreen>().playing(), "the last scene ended");
    frame(&mut app, None);
    assert!(!app.world().resource::<QuestLogScreen>().blocks_field(), "the field is free again");
    let s = app.world().resource::<Simulation>();
    assert_eq!((s.game.map.as_str(), s.game.position, s.game.facing), (map.as_str(), at, facing), "the live game stands where it stood");
    assert!(s.game.dialogue.is_none());
    let after = serde_json::to_string(&app.world().resource::<Session>().state).unwrap();
    assert_eq!(before, after, "the log changed nothing of the save");
}

#[test]
fn a_save_without_a_log_plays_nothing() {
    let mut q = QuestLogScreen::default();
    let app = app_in("PalletTown", &[("CHARMANDER", 8)], &[], &[]);
    let game = app.world().resource::<Simulation>().game.clone();
    assert!(!q.begin(&QuestLog::default(), &game));
    assert!(!q.blocks_field());
}
