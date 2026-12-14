//! D-1029: the story smoke's Repel act (`story_smoke::repel`) through the game's own path. The act presses the keys of a player (ENTER for START, the
//! cursor to BAG, A, the ITEMS pocket, A on the MAX REPEL, A on USE) into the game's own START menu and BAG systems, frame after frame, each key chosen
//! from the screens as they are; the test lets it run until it stops and reads the game's own record of the use.
use super::tower_tests::{frame, rig};
use super::*;
use firered_native_prototype::Cell;

/// The act's own state, and whether it has stopped holding the frame.
#[derive(Resource, Default)]
struct Act {
    state: super::super::story_smoke::RepelUse,
    stopped: bool,
}

/// What the smoke's `drive` does in PreUpdate: the act decides this frame's key from the screens, before the game's systems read the keys.
fn drive(
    mut act: ResMut<Act>,
    session: Res<Session>,
    menu: Res<super::super::start_menu::StartMenu>,
    bag: Res<super::super::bag_screen::BagScreen>,
    team: Res<super::super::team_screen::Team>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
) {
    let act = &mut *act;
    if !act.stopped {
        act.stopped = !super::super::story_smoke::repel(&mut act.state, &session, &menu, &bag, &team, &mut keys);
    }
}

#[test]
fn the_smoke_uses_a_max_repel_through_start_bag_and_use() {
    let (mut app, dir) = rig("pallet", Cell(5, 5), false, &[]);
    app.insert_resource(Time::<Real>::default())
        .init_resource::<Act>()
        .init_resource::<super::super::bag_screen::BagScreen>()
        .init_resource::<super::super::start_menu::StartMenu>()
        .init_resource::<super::super::trainer_card::TrainerCard>()
        .init_resource::<super::super::pokedex_screen::PokedexScreen>()
        .init_resource::<super::super::launcher::Launcher>()
        .init_resource::<super::super::hand_back::HandBack>()
        .init_resource::<super::super::ride_field::RideAsk>()
        .init_resource::<super::super::fame_screen::FameScreen>()
        .init_resource::<super::super::escape_scene::EscapeScene>()
        .init_resource::<super::super::fishing_scene::FishingScene>()
        .init_resource::<super::super::itemfinder_scene::ItemfinderScene>()
        .init_resource::<super::super::vs_seeker_scene::VsSeekerScene>()
        .add_systems(PreUpdate, drive)
        .add_systems(Update, (super::super::hand_back::new_frame, super::super::bag_screen::controls, super::super::start_menu::controls).chain());
    let (item, steps) = {
        let mut session = app.world_mut().resource_mut::<Session>();
        let Session { data, state, .. } = &mut *session;
        let item = data.ids["ITEM_MAX_REPEL"];
        let steps = data.items.get(&item).and_then(|i| i.fields.get("holdEffectParam")).and_then(|v| v.as_u64()).expect("MAX REPEL's holdEffectParam");
        let firered_native_prototype::core::State { bag, events, .. } = &mut *state;
        assert!(bag.add(data, events, item, 99), "99 MAX REPEL go in the bag");
        assert_eq!(events.var_get(0x4020).unwrap(), 0, "no REPEL is working");
        (item, steps)
    };
    for _ in 0..6000u32 {
        frame(&mut app, false);
        if app.world().resource::<Act>().stopped {
            break;
        }
    }
    assert!(app.world().resource::<Act>().stopped, "the act never stopped");
    let session = app.world().resource::<Session>();
    assert_eq!(u64::from(session.state.events.var_get(0x4020).unwrap()), steps, "the REPEL works for the item's own steps");
    let held: u32 = session.state.bag.pockets[session.data.pocket(item).unwrap()].iter().filter(|s| s.item == item).map(|s| u32::from(s.quantity)).sum();
    assert_eq!(held, 98, "one MAX REPEL was used up");
    assert!(!app.world().resource::<super::super::start_menu::StartMenu>().open, "the START menu is shut again");
    assert!(!app.world().resource::<super::super::bag_screen::BagScreen>().open, "the BAG is shut again");
    let _ = std::fs::remove_dir_all(dir);
}
