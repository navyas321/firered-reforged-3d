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
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
