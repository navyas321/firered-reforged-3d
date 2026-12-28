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

/// The files being in is not the field being drawn: a battle begun as the game started printed its first line over plain sky while the
/// ground came piece by piece. The reveal waits for the place to stand on the screen, but no longer than the hold's cap.
#[test]
fn the_reveal_waits_until_the_field_is_drawn() {
    use super::super::scenery_loaded::SceneryLoaded;
    let mut app = App::new();
    app.add_plugins(bevy::asset::AssetPlugin::default()).init_asset::<Scene>().init_resource::<Director>().init_resource::<SceneryLoaded>()
        .init_resource::<Time<Real>>().add_systems(Update, hold_reveal);
    let ready = app.world_mut().resource_mut::<Assets<Scene>>().add(Scene::new(bevy::ecs::world::World::new()));
    app.world_mut().spawn((SceneRoot(ready), ZonePiece(1)));
    let held = |app: &mut App, seconds: f32| {
        app.world_mut().resource_mut::<Time<Real>>().advance_by(std::time::Duration::from_secs_f32(seconds));
        app.update();
        app.world().resource::<Director>().player.hold_reveal
    };
    assert!(held(&mut app, 1.), "in, not yet on the screen");
    app.world_mut().resource_mut::<SceneryLoaded>().room_up = true;
    assert!(!held(&mut app, 1.), "drawn");
    app.world_mut().resource_mut::<SceneryLoaded>().room_up = false;
    assert!(held(&mut app, 1.));
    assert!(!held(&mut app, FIELD_HOLD_MAX), "a battle never waits for good");
}

/// The arena's files being in is not the arena standing: a battle said its lines over flat blue for four seconds, then showed bare
/// trunks and no Pokemon. The reveal waits for the pipelines, the stage's Let's Go materials and the battlers' models.
#[test]
fn the_reveal_waits_until_the_arena_and_the_battlers_stand() {
    use super::super::models::{Character, Role};
    let mut app = App::new();
    app.add_plugins(bevy::asset::AssetPlugin::default()).init_asset::<Scene>().init_resource::<Director>().init_resource::<super::super::title_gate::PipelinesIdle>()
        .init_resource::<Time<Real>>().add_systems(Update, hold_reveal);
    let ready = app.world_mut().resource_mut::<Assets<Scene>>().add(Scene::new(bevy::ecs::world::World::new()));
    let arena = app.world_mut().spawn((StagePart, SceneRoot(ready))).id();
    let leaf = app.world_mut().spawn((bevy::gltf::GltfMaterialExtras { value: "{}".into() }, MeshMaterial3d::<StandardMaterial>(Handle::default()), ChildOf(arena))).id();
    let foe = app.world_mut().spawn(Character::new("snorlax", Role::Battle(1))).id();
    let held = |app: &mut App, seconds: f32| {
        app.world_mut().resource_mut::<Time<Real>>().advance_by(std::time::Duration::from_secs_f32(seconds));
        app.update();
        app.world().resource::<Director>().player.hold_reveal
    };
    assert!(held(&mut app, 0.1), "the pipelines are being compiled");
    app.world_mut().resource_mut::<super::super::title_gate::PipelinesIdle>().0 = true;
    assert!(held(&mut app, 0.1), "the arena's leaves have not been given their material");
    app.world_mut().entity_mut(leaf).insert(super::super::letsgo_material::LgSeen);
    assert!(held(&mut app, 0.1), "the foe's model is not in");
    app.world_mut().get_mut::<Character>(foe).expect("the foe").ready = true;
    assert!(!held(&mut app, 0.1), "it all stands");
    app.world_mut().get_mut::<Character>(foe).expect("the foe").ready = false;
    assert!(held(&mut app, 0.1));
    assert!(!held(&mut app, FIELD_HOLD_MAX), "a battle never waits for good");
}
