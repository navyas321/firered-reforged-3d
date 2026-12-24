//! 2.0.0: what a made zone's material says that the field material does not hold (tools/letsgo/world/make_zone.py, `extras.lg`): a mesh whose
//! material has Let's Go's CastShadow off throws no shadow (`no_cast`), one with ReceiveShadow off takes none (`no_receive`).

use bevy::gltf::GltfMaterialExtras;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;

/// (throws no shadow, takes none) by a material's extras. Extras that are not the importers' say neither.
pub(super) fn shadows_off(extras: &str) -> (bool, bool) {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(extras) else { return (false, false) };
    (v["lg"]["no_cast"].as_u64() == Some(1), v["lg"]["no_receive"].as_u64() == Some(1))
}

/// Let's Go's ground (kind 1) and cliffs (kind 2) by a material's extras.
pub(super) fn terrain(extras: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(extras).is_ok_and(|v| matches!(v["lg"]["kind"].as_u64(), Some(1 | 2)))
}

/// A piece of ground or cliff.
#[derive(Component)]
pub(super) struct CaveTerrain;

/// A piece this module stopped from casting in a cave: the only kind it lets cast again.
#[derive(Component)]
pub(super) struct CaveNoShadow;

/// A cave's ground and cliffs throw no shadow. Its light comes straight down, so the ground's edge laid a half shadow over every
/// wall face; Let's Go's own cliffs cast none, and its pictures show walls unshaded (the ground's part is our stand-in). They still
/// take the shadows of people, Pokemon and objects.
pub(super) fn cave_shadows(
    mut c: Commands,
    indoors: Res<super::daynight_scene::Indoors>,
    s: Res<super::Simulation>,
    arrived: Query<(), Added<CaveTerrain>>,
    pieces: Query<(Entity, Has<NotShadowCaster>, Has<CaveNoShadow>), With<CaveTerrain>>,
) {
    if !indoors.is_changed() && arrived.is_empty() {
        return;
    }
    let cave = indoors.0 && !s.world.map(&s.game.map).indoor;
    for (entity, uncast, ours) in &pieces {
        if cave && !uncast {
            c.entity(entity).try_insert((NotShadowCaster, CaveNoShadow));
        } else if !cave && ours {
            c.entity(entity).try_remove::<(NotShadowCaster, CaveNoShadow)>();
        }
    }
}

/// Once for each mesh, as it arrives in the world; the field material that takes its glTF material's place leaves these alone.
pub(super) fn shadows(mut c: Commands, meshes: Query<(Entity, &GltfMaterialExtras), Added<GltfMaterialExtras>>) {
    for (entity, extras) in &meshes {
        let (cast, receive) = shadows_off(&extras.value);
        if cast {
            c.entity(entity).try_insert(NotShadowCaster);
        }
        if receive {
            c.entity(entity).try_insert(NotShadowReceiver);
        }
        if terrain(&extras.value) {
            c.entity(entity).try_insert(CaveTerrain);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::daynight_scene::Indoors;

    #[test]
    fn a_mesh_of_a_material_with_a_shadow_switch_off_is_marked_so() {
        let mut app = App::new();
        app.add_systems(Update, shadows);
        let mesh = |app: &mut App, lg: &str| app.world_mut().spawn(GltfMaterialExtras { value: format!("{{\"lg\":{lg}}}") }).id();
        let none = mesh(&mut app, "{\"kind\":0}");
        let no_cast = mesh(&mut app, "{\"no_cast\":1}");
        let no_receive = mesh(&mut app, "{\"no_receive\":1}");
        let other = app.world_mut().spawn(GltfMaterialExtras { value: "not json".into() }).id();
        app.update();
        let marked = |e: Entity| (app.world().get::<NotShadowCaster>(e).is_some(), app.world().get::<NotShadowReceiver>(e).is_some());
        assert_eq!([marked(none), marked(no_cast), marked(no_receive), marked(other)], [(false, false), (true, false), (false, true), (false, false)]);
    }

    /// A cave's ground and cliffs throw no shadow (its light comes straight down, and the ground's edge shaded every wall); people,
    /// objects and everything out of a cave cast as before, and a piece whose own file says no shadow stays so.
    #[test]
    fn a_cave_s_ground_and_cliffs_throw_no_shadow() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let game = firered_native_prototype::Game::new(&world, "mt_moon_1f");
        let mut app = App::new();
        app.insert_resource(crate::Simulation {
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
            controls: firered_native_prototype::Input::default(),
            moving: false,
            dirty: false,
        })
        .insert_resource(Indoors(true))
        .add_systems(Update, (shadows, cave_shadows).chain());
        let mesh = |app: &mut App, lg: &str| app.world_mut().spawn(GltfMaterialExtras { value: format!("{{\"lg\":{lg}}}") }).id();
        let ground = mesh(&mut app, "{\"kind\":1}");
        let cliff = mesh(&mut app, "{\"kind\":2}");
        let object = mesh(&mut app, "{\"kind\":0}");
        let own = mesh(&mut app, "{\"kind\":2,\"no_cast\":1}");
        app.update();
        app.update();
        let uncast = |app: &App| [ground, cliff, object, own].map(|e| app.world().get::<NotShadowCaster>(e).is_some());
        assert_eq!(uncast(&app), [true, true, false, true]);
        app.world_mut().resource_mut::<Indoors>().0 = false;
        app.update();
        assert_eq!(uncast(&app), [false, false, false, true]);
    }
}
