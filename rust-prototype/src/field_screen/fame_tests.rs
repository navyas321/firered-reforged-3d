//! The FAME CHECKER (0.17.0) through the game's own path, under both rule presets: the player faces the sign of OAK's lab in Pallet Town and
//! presses A (`PalletTown_EventScript_OaksLabSign`: `famechecker FAMECHECKER_OAK, 0`), the script runs to its end, then the BAG's USE on
//! the FAME CHECKER opens the screens and the keys take the cursor to OAK, into his facts, and out again. Checked against FireRed's own
//! words (data/text/fame_checker.inc: ProfOak0 asks "What does this person do?" and answers "OAK POKéMON RESEARCH LAB") and its rules
//! (fame_checker.c: the list ends in CANCEL; a silhouette never replaces colour; A opens the facts of a person who has one).
//! The BAG itself is opened by setting it open (the start menu's entry is not driven).
use super::tower_tests::{frame, rig, settle};
use super::*;
use firered_native_prototype::Cell;
use firered_native_prototype::core::Rules;

fn press(app: &mut App, key: KeyCode) {
    app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_micros(16_667));
    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    keys.reset_all();
    keys.press(key);
    drop(keys);
    app.update();
    frame(app, false);
}

/// OAK's lab sign, in Pallet Town: the player stands below it, faces it, and presses A.
fn press_a_on_the_sign(app: &mut App) -> Vec<String> {
    {
        let mut sim = app.world_mut().resource_mut::<Simulation>();
        let sim = &mut *sim;
        let at = sim.world.map("pallet").signs.iter().find(|s| s.script == "PalletTown_EventScript_OaksLabSign").expect("OAK's lab sign").at;
        sim.game.position = Cell(at.0, at.1 + 1);
        sim.game.facing = Cell(0, -1);
        sim.game.motion = None;
        sim.game.tick(&sim.world, firered_native_prototype::Input { interact: true, ..Default::default() });
        assert!(sim.game.pending_script.is_some(), "A on the sign starts its script");
    }
    let mut said = Vec::new();
    settle(app, &mut said);
    said
}

#[test]
fn a_sign_unlocks_a_fact_and_the_screens_show_it_under_both_presets() {
    for rules in [Rules::firered(), Rules::modern()] {
        let (mut app, dir) = rig("pallet", Cell(5, 5), false, &[]);
        app.init_resource::<super::super::bag_screen::BagScreen>()
            .init_resource::<super::super::fame_screen::FameScreen>()
            .init_resource::<super::super::hand_back::HandBack>()
            .init_resource::<super::super::ride_field::RideAsk>()
            .init_resource::<super::super::start_menu::StartMenu>()
            .init_resource::<super::super::escape_scene::EscapeScene>()
            .init_resource::<super::super::fishing_scene::FishingScene>()
            .init_resource::<super::super::itemfinder_scene::ItemfinderScene>()
            .init_resource::<super::super::vs_seeker_scene::VsSeekerScene>()
            .add_systems(Update, (super::super::hand_back::new_frame, super::super::bag_screen::controls, super::super::fame_screen::controls).chain());
        let item = {
            let mut session = app.world_mut().resource_mut::<Session>();
            session.state.rules = Some(rules);
            let Session { data, state, .. } = &mut *session;
            let item = data.ids["ITEM_FAME_CHECKER"];
            let firered_native_prototype::core::State { bag, events, .. } = &mut *state;
            assert!(bag.add(data, events, item, 1), "the FAME CHECKER goes in the bag");
            item
        };
        // A new game: OAK is on the list, met, with no fact.
        let fresh = {
            let session = app.world().resource::<Session>();
            super::super::fame_screen::shown(session, &super::super::fame_screen::FameScreen::default())
        };
        assert_eq!(fresh.names.first().map(|n| n.1), Some(0), "no fact is found in a new game");

        // The sign: A on it, the script runs to its end.
        let said = press_a_on_the_sign(&mut app);
        assert!(said.iter().any(|l| l.contains("RESEARCH LAB")), "{said:?}");

        // The BAG, the key items, USE on the FAME CHECKER (A, then A on USE).
        let pocket = (0..5).find(|p| super::super::bag_screen::items(app.world().resource::<Session>(), *p).iter().any(|(id, _)| *id == item)).expect("the FAME CHECKER is in a pocket");
        {
            let mut bag = app.world_mut().resource_mut::<super::super::bag_screen::BagScreen>();
            bag.open = true;
            bag.pocket = pocket;
            let at = super::super::bag_screen::items(app.world().resource::<Session>(), pocket).iter().position(|(id, _)| *id == item).unwrap();
            app.world_mut().resource_mut::<super::super::bag_screen::BagScreen>().cursors[pocket] = at;
        }
        for _ in 0..4 {
            if app.world().resource::<super::super::fame_screen::FameScreen>().open {
                break;
            }
            press(&mut app, KeyCode::Space);
        }
        assert!(app.world().resource::<super::super::fame_screen::FameScreen>().open, "USE on the FAME CHECKER opens its screen");
        assert!(app.world().resource::<super::super::bag_screen::BagScreen>().hidden, "the BAG waits behind it");

        // The list: OAK with one fact, then CANCEL. A on OAK opens his facts: the first is found, with FireRed's words.
        let list = {
            let session = app.world().resource::<Session>();
            super::super::fame_screen::shown(session, &app.world().resource::<super::super::fame_screen::FameScreen>())
        };
        assert_eq!(list.names.first().cloned(), Some(("OAK".to_string(), 1)), "{list:?}");
        assert_eq!(list.names.len(), 2, "OAK and CANCEL: nobody else has been met");
        press(&mut app, KeyCode::Space);
        let facts = {
            let session = app.world().resource::<Session>();
            super::super::fame_screen::shown(session, &app.world().resource::<super::super::fame_screen::FameScreen>())
        };
        assert_eq!(facts.found, vec![true, false, false, false, false, false], "{facts:?}");
        assert_eq!(facts.words[2], "What does this person do?");
        assert_eq!(facts.words[3], "OAK POKéMON RESEARCH LAB");

        // B goes back to the list, B closes it and the BAG is back.
        press(&mut app, KeyCode::Escape);
        press(&mut app, KeyCode::Escape);
        assert!(!app.world().resource::<super::super::fame_screen::FameScreen>().open);
        assert!(!app.world().resource::<super::super::bag_screen::BagScreen>().hidden && app.world().resource::<super::super::bag_screen::BagScreen>().open, "the BAG comes back");
        let _ = std::fs::remove_dir_all(dir);
    }
}
