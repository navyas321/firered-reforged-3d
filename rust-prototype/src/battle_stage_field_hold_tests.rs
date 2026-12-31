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
    assert!(held(&mut app, FIELD_HOLD_MAX + 2.), "a model still coming is waited for, however long");
    app.world_mut().get_mut::<Character>(foe).expect("the foe").failed = true;
    assert!(!held(&mut app, 0.1), "one that has failed is passed over");
}

/// BUG-5e1a7c72: the lawn's pipelines were still being made when ten seconds had passed, and a whole turn was played over a
/// battle with no ground. No time lifts the cover over a piece that is still coming.
#[test]
fn a_ground_that_comes_after_twelve_seconds_is_not_revealed_ahead_of_it() {
    let mut app = App::new();
    app.add_plugins(bevy::asset::AssetPlugin::default()).init_asset::<Scene>().init_resource::<Director>().init_resource::<super::super::title_gate::PipelinesIdle>()
        .init_resource::<Time<Real>>().add_systems(Update, hold_reveal);
    let ready = app.world_mut().resource_mut::<Assets<Scene>>().add(Scene::new(bevy::ecs::world::World::new()));
    app.world_mut().spawn((StagePart, SceneRoot(ready)));
    let held = |app: &mut App, seconds: f32| {
        app.world_mut().resource_mut::<Time<Real>>().advance_by(std::time::Duration::from_secs_f32(seconds));
        app.update();
        app.world().resource::<Director>().player.hold_reveal
    };
    for second in 0..12 {
        assert!(held(&mut app, 1.), "second {second}");
    }
    app.world_mut().resource_mut::<super::super::title_gate::PipelinesIdle>().0 = true;
    assert!(!held(&mut app, 0.1), "the ground has come");
}

#[test]
fn a_ground_that_failed_to_load_is_revealed_and_named() {
    use bevy::asset::LoadState;
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default(), bevy::scene::ScenePlugin)).init_resource::<Director>().add_systems(Update, hold_reveal);
    let gone: Handle<Scene> = app.world().resource::<AssetServer>().load("no-such-arena.scn.ron");
    app.world_mut().spawn((StagePart, SceneRoot(gone.clone())));
    for _ in 0..600 {
        app.update();
        if matches!(app.world().resource::<AssetServer>().load_state(&gone), LoadState::Failed(_)) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(matches!(app.world().resource::<AssetServer>().load_state(&gone), LoadState::Failed(_)), "the made-up file fails");
    app.update();
    assert!(!app.world().resource::<Director>().player.hold_reveal, "a file that will not come is not waited for");
    let line = late_line(&["letsgo/battle/btl_N_grass.glb".to_string(), "the render pipelines".to_string()], 3.2);
    assert!(line.contains("3 s") && line.contains("btl_N_grass") && line.contains("render pipelines"), "{line}");
}

/// The arena's pictures are read beside its scene, not as part of it: a ground whose picture is on its way is not drawn.
#[test]
fn a_ground_whose_picture_is_still_loading_is_not_revealed() {
    use super::super::letsgo_material::{FieldMaterial, LgExt, LgSeen};
    use bevy::ecs::system::RunSystemOnce;
    let mut app = App::new();
    // (the task pools: a picture asked for is loaded on them, and no other test may have made them yet)
    app.add_plugins((bevy::app::TaskPoolPlugin::default(), bevy::asset::AssetPlugin::default())).init_asset::<Scene>().init_asset::<Image>().init_asset::<FieldMaterial>().init_resource::<Director>();
    let ready = app.world_mut().resource_mut::<Assets<Scene>>().add(Scene::new(bevy::ecs::world::World::new()));
    let arena = app.world_mut().spawn((StagePart, SceneRoot(ready))).id();
    // asked for, and no update has run to answer it
    let coming: Handle<Image> = app.world().resource::<AssetServer>().load("fx/the-lawn.png");
    let mut lawn = FieldMaterial { base: StandardMaterial::default(), extension: LgExt::default() };
    lawn.base.base_color_texture = Some(coming);
    let lawn = app.world_mut().resource_mut::<Assets<FieldMaterial>>().add(lawn);
    app.world_mut().spawn((MeshMaterial3d(lawn), LgSeen, ChildOf(arena)));
    app.world_mut().run_system_once(hold_reveal).expect("the hold runs");
    assert!(app.world().resource::<Director>().player.hold_reveal);
}

/// The one shader read from a file: where it will not come its pipelines wait for good, and the battle does not wait with them.
#[test]
fn a_shader_that_will_not_come_does_not_hold_the_battle() {
    use bevy::asset::LoadState;
    use bevy::shader::Shader;
    let mut app = App::new();
    let nowhere = std::env::temp_dir().join("fr3d-no-shader-here").to_string_lossy().into_owned();
    app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin { file_path: nowhere, ..Default::default() })).init_asset::<Scene>().init_asset::<Shader>()
        .init_resource::<Director>().init_resource::<super::super::title_gate::PipelinesIdle>().add_systems(Update, hold_reveal);
    let gone: Handle<Shader> = app.world().resource::<AssetServer>().load("shaders/letsgo_field.wgsl");
    for _ in 0..600 {
        app.update();
        if matches!(app.world().resource::<AssetServer>().load_state(&gone), LoadState::Failed(_)) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(matches!(app.world().resource::<AssetServer>().load_state(&gone), LoadState::Failed(_)), "the made-up folder holds no shader");
    app.update();
    assert!(!app.world().resource::<Director>().player.hold_reveal, "its pipelines will never stand");
}
