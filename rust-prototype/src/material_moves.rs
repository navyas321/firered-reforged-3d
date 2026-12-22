//! A mesh is told when its material moves (BUG-18d92d0a: the sea bed drawn with a room's calendar; bevyengine/bevy issue 26961).
//! Bevy gives a prepared material a place in a shared table of pictures. A material whose new picture is still loading keeps its
//! old place, its meshes read that place, and when the picture is in the material moves to another one: nothing tells the meshes,
//! which go on reading a place that is given to another material, and wear its picture. So the render world's table is watched,
//! and the meshes of a material that moved are marked changed: they are extracted again and read the new place.
//! To be taken out when Bevy tells them itself (pull request 26983).

use bevy::asset::UntypedAssetId;
use bevy::pbr::RenderMaterialBindings;
use bevy::prelude::*;
use bevy::render::{Render, RenderApp, RenderSystems};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

/// The materials that moved, from the render world to the main world.
#[derive(Resource, Clone, Default)]
struct Moved(Arc<Mutex<HashSet<UntypedAssetId>>>);

/// The materials of `now` that stand somewhere else than `seen` last saw them; `seen` becomes `now`. A new material is none.
fn moved<B: PartialEq + Copy>(seen: &mut HashMap<UntypedAssetId, B>, now: impl Iterator<Item = (UntypedAssetId, B)>) -> Vec<UntypedAssetId> {
    let mut next = HashMap::with_capacity(seen.len());
    let mut out = Vec::new();
    for (id, at) in now {
        if seen.get(&id).is_some_and(|was| *was != at) {
            out.push(id);
        }
        next.insert(id, at);
    }
    *seen = next;
    out
}

fn watch(bindings: Res<RenderMaterialBindings>, to: Res<Moved>, mut seen: Local<HashMap<UntypedAssetId, (u32, u32)>>) {
    if !bindings.is_changed() {
        return;
    }
    let out = moved(&mut seen, bindings.iter().map(|(id, at)| (*id, (at.group.0, at.slot.0))));
    if !out.is_empty() {
        to.0.lock().expect("the list of moved materials").extend(out);
    }
}

/// Marks the meshes of the moved materials changed, as Bevy does for a material changed this frame.
fn mark<M: Material>(from: Res<Moved>, mut meshes: Query<(&MeshMaterial3d<M>, &mut Mesh3d)>) {
    let moved = from.0.lock().expect("the list of moved materials");
    if moved.is_empty() {
        return;
    }
    for (material, mut mesh) in &mut meshes {
        if moved.contains(&material.id().untyped()) {
            mesh.set_changed();
        }
    }
}

fn clear(from: Res<Moved>) {
    from.0.lock().expect("the list of moved materials").clear();
}

/// Added after the material plugins; without a render world (a headless test) nothing moves.
pub(super) struct MaterialMovesPlugin;

impl Plugin for MaterialMovesPlugin {
    fn build(&self, app: &mut App) {
        let list = Moved::default();
        app.insert_resource(list.clone())
            .add_systems(PostUpdate, ((mark::<StandardMaterial>, mark::<super::letsgo_material::FieldMaterial>), clear).chain());
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.insert_resource(list).add_systems(Render, watch.in_set(RenderSystems::PrepareMeshes));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(material: &Handle<StandardMaterial>) -> UntypedAssetId {
        material.id().untyped()
    }

    #[test]
    fn only_a_material_that_stands_somewhere_else_has_moved() {
        let materials = Assets::<StandardMaterial>::default();
        let (a, b, c) = (materials.reserve_handle(), materials.reserve_handle(), materials.reserve_handle());
        let mut seen = HashMap::new();
        assert!(moved(&mut seen, [(id(&a), 1), (id(&b), 2)].into_iter()).is_empty(), "a new material has not moved");
        assert_eq!(moved(&mut seen, [(id(&a), 1), (id(&b), 5), (id(&c), 2)].into_iter()), vec![id(&b)]);
        assert!(moved(&mut seen, [(id(&b), 5)].into_iter()).is_empty());
        assert_eq!(seen.len(), 1, "a material let go is forgotten");
    }

    #[test]
    fn the_meshes_of_a_moved_material_and_no_others_are_marked_changed() {
        #[derive(Resource, Default)]
        struct Marked(Vec<Entity>);
        let mut app = App::new();
        let list = Moved::default();
        app.insert_resource(list.clone()).init_resource::<Marked>().add_systems(
            Update,
            (mark::<StandardMaterial>, |changed: Query<Entity, Changed<Mesh3d>>, mut out: ResMut<Marked>| out.0 = changed.iter().collect()).chain(),
        );
        let materials = Assets::<StandardMaterial>::default();
        let (bed, other) = (materials.reserve_handle(), materials.reserve_handle());
        let a = app.world_mut().spawn((Mesh3d::default(), MeshMaterial3d(bed.clone()))).id();
        let _b = app.world_mut().spawn((Mesh3d::default(), MeshMaterial3d(other.clone()))).id();
        app.update();
        app.update();
        assert!(app.world().resource::<Marked>().0.is_empty(), "nothing moved, nothing is marked");
        list.0.lock().unwrap().insert(id(&bed));
        app.update();
        assert_eq!(app.world().resource::<Marked>().0, vec![a]);
    }
}
