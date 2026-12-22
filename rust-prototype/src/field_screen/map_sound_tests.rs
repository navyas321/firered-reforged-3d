//! BUG-11adf03a: the Town Map is heard when it opens, turns its page, is pressed on a button and closes (region_map.c Task_RegionMap,
//! Task_SwitchMapMenu 1794-1808, HandleRegionMapInput 2788-2806, Task_MapOpenAnim 2389 and 2434, Task_MapCloseAnim 2604). Only the
//! item's map has the open and close sounds (sRegionMapPermissions: MAPPERM_HAS_OPEN_ANIM).
use super::super::sound_device::take_asked_here;
use super::super::town_map_screen::{self, TownMapScreen};
use super::tower_tests::rig;
use super::*;
use firered_native_prototype::Cell;
use firered_native_prototype::sound_hooks::{Sound, lookup};
use firered_native_prototype::town_map;

fn map(item: bool) -> (App, firered_native_prototype::TestPath) {
    let (mut app, dir) = rig("pallet", Cell(6, 8), false, &[]);
    app.init_resource::<TownMapScreen>()
        .init_resource::<super::super::hand_back::HandBack>()
        .init_resource::<super::super::team_screen::Team>()
        .add_systems(Update, (super::super::hand_back::new_frame, town_map_screen::controls).chain().after(update));
    app.edit_schedule(Update, |s| {
        s.set_executor_kind(bevy::ecs::schedule::ExecutorKind::SingleThreaded);
    });
    let flag = app.world().resource::<Simulation>().world.town_map.as_ref().expect("the world has its town map").unlock.sevii_123;
    app.world_mut().resource_mut::<Session>().state.events.flag_set(flag);
    take_asked_here();
    let mut field = app.world_mut().resource_mut::<Field>();
    field.town_map = 1;
    field.town_map_item = item;
    drop(field);
    (app, dir)
}

/// One frame with `key` down (None: no key); what was heard in it, by FireRed's names.
fn frame(app: &mut App, key: Option<KeyCode>) -> Vec<&'static str> {
    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    keys.reset_all();
    if let Some(k) = key {
        keys.press(k);
    }
    drop(keys);
    app.update();
    take_asked_here()
        .into_iter()
        .filter(|h| h.starts_with("map."))
        .map(|h| match lookup(h) {
            Some(Sound::Effect(name)) => name,
            other => panic!("{h} is {other:?}, not an effect"),
        })
        .collect()
}

fn quiet(app: &mut App) -> Vec<&'static str> {
    (0..90).flat_map(|_| frame(app, None)).collect()
}

fn put(app: &mut App, cell: (i32, i32)) {
    app.world_mut().resource_mut::<TownMapScreen>().nav.cursor = cell;
}

#[test]
fn the_items_map_opens_turns_its_page_and_closes_aloud() {
    let (mut app, dir) = map(true);
    assert_eq!(frame(&mut app, None), vec!["SE_CARD_OPEN"]);
    assert_eq!(quiet(&mut app), vec!["SE_ROTATING_GATE"], "as the edges stand open");
    put(&mut app, town_map::SWITCH_CELL);
    assert_eq!(frame(&mut app, Some(KeyCode::Space)), vec!["SE_M_HYPER_BEAM2"]);
    assert_eq!(frame(&mut app, Some(KeyCode::ArrowDown)), vec!["SE_BAG_CURSOR"]);
    assert_eq!(frame(&mut app, Some(KeyCode::ArrowDown)), Vec::<&str>::new(), "no page further");
    assert_eq!(frame(&mut app, Some(KeyCode::Space)), vec!["SE_M_SWIFT"]);
    put(&mut app, town_map::CANCEL_CELL);
    assert_eq!(frame(&mut app, Some(KeyCode::Space)), vec!["SE_M_HYPER_BEAM2", "SE_CARD_FLIPPING"]);
    assert!(!app.world().resource::<TownMapScreen>().open);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_wall_map_opens_and_closes_without_the_items_sounds() {
    let (mut app, dir) = map(false);
    let mut heard = frame(&mut app, None);
    heard.extend(quiet(&mut app));
    heard.extend(frame(&mut app, Some(KeyCode::ShiftLeft)));
    assert!(!app.world().resource::<TownMapScreen>().open);
    assert_eq!(heard, Vec::<&str>::new());
    let _ = std::fs::remove_dir_all(dir);
}
