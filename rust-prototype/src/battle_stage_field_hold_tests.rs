use super::super::battle_director::Director;
use super::super::zone_scene::{Neighbour, ZonePiece};
use super::*;

/// A wild battle begun as the game started said its first line over plain sky: the field was not drawn yet.
#[test]
fn the_reveal_waits_for_the_field_the_battle_stands_on() {
    let mut app = App::new();
    app.add_plugins(bevy::asset::AssetPlugin::default()).init_asset::<Scene>().init_resource::<Director>().add_systems(Update, hold_reveal);
    // asked for, and nothing has brought it
    let coming: Handle<Scene> = app.world().resource::<Assets<Scene>>().reserve_handle();
    let held = |app: &mut App| {
        app.update();
        app.world().resource::<Director>().player.hold_reveal
    };
    app.world_mut().spawn((SceneRoot(coming.clone()), ZonePiece(1), Neighbour));
    assert!(!held(&mut app), "a neighbour's piece holds nothing");
    let own = app.world_mut().spawn((SceneRoot(coming), ZonePiece(1))).id();
    assert!(held(&mut app), "the field stood on is not in");
    let ready = app.world_mut().resource_mut::<Assets<Scene>>().add(Scene::new(bevy::ecs::world::World::new()));
    app.world_mut().entity_mut(own).insert(SceneRoot(ready));
    assert!(!held(&mut app), "in: the reveal goes on");
}
