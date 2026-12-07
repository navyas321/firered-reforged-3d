//! `mod mount_draw_tests` of `models.rs`, moved out of it whole (tools/split_hot_files.py): nothing here changed.
use super::*;
use bevy::ecs::system::RunSystemOnce;

/// The owner's find (0.17.3, Vermilion): RED rode with no bicycle drawn. A mount whose scene is ready and holds a mesh the camera may see is
/// drawn; one with no mesh, one that failed to load and one hidden are not, and `mount_draw` says which.
#[test]
fn a_ridden_mount_is_drawn_only_with_a_visible_mesh() {
    let mut world = bevy::ecs::world::World::new();
    let mut character = Character::new("thing_bicycle", Role::Mount);
    character.ready = true;
    let root = world.spawn((character, Visibility::Inherited, GlobalTransform::from_xyz(1., 0., 1.))).id();
    let read = |world: &mut bevy::ecs::world::World| {
        world
            .run_system_once(
                |roots: Query<(Entity, &Character, &Visibility, &GlobalTransform)>, children: Query<&Children>, meshes: Query<(&InheritedVisibility, &GlobalTransform), With<Mesh3d>>| {
                    mount_draw(&roots, &children, &meshes)
                },
            )
            .unwrap()
    };
    let counts = |d: Option<MountDraw>| d.map(|d| (d.ready, d.failed, d.meshes, d.seen));
    assert_eq!(counts(read(&mut world)), Some((true, false, 0, 0)), "a mount with no mesh is nothing to see");
    let mesh = world.spawn((Mesh3d(Handle::default()), InheritedVisibility::VISIBLE, GlobalTransform::from_xyz(1., 0.5, 1.), ChildOf(root))).id();
    let d = read(&mut world).unwrap();
    assert_eq!((d.meshes, d.seen), (1, 1), "a visible mesh under the mount is drawn");
    assert!(d.far < 1. && d.root == Vec3::new(1., 0., 1.) && d.player.is_none(), "its meshes stand at the mount: {d:?}");
    world.spawn((Character::new("red", Role::Player), Visibility::Inherited, GlobalTransform::from_xyz(1., 0., 1.)));
    assert_eq!(read(&mut world).unwrap().player, Some(Vec3::new(1., 0., 1.)), "and RED's place is read too");
    world.entity_mut(root).insert(Visibility::Hidden);
    assert_eq!(counts(read(&mut world)), Some((true, false, 1, 0)), "a hidden mount is not");
    world.entity_mut(root).insert(Visibility::Inherited);
    world.entity_mut(mesh).insert(InheritedVisibility::HIDDEN);
    assert_eq!(counts(read(&mut world)), Some((true, false, 1, 0)), "a mesh the camera may not see is not");
    world.entity_mut(root).get_mut::<Character>().unwrap().failed = true;
    assert_eq!(read(&mut world).map(|d| d.failed), Some(true), "a failed load is told");
}
