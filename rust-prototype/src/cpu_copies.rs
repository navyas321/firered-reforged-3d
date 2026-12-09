//! The scenery's meshes live on the GPU, not twice (the PC's memory blow-up of 2026-12-07: a ride smoke game took 9 to 13 GB).
//!
//! The glTF reader gives every mesh `RenderAssetUsages::default()` (MAIN_WORLD | RENDER_WORLD): the render world gets a copy for the GPU and
//! the main world keeps the vertex and index bytes for good, though nothing reads them after the entity's bounds are made (`calculate_bounds`
//! makes an entity's `Aabb` from the main world's mesh, once). The map scenes hold thousands of meshes, so those bytes were gigabytes.
//!
//! Here the mesh bytes go from the main world the frame after the bounds exist, for the meshes of the Let's Go scenery only (the people's
//! models read theirs: the eyes shift their picture coordinates, `models::set_eyes`). The bounds are kept by mesh so a scene that is spawned
//! again (its meshes are no longer in the main world for `calculate_bounds` to read) gives its entities the same box. The render world's copy
//! is untouched: the mesh is on the GPU as before, and goes when its last handle does (`AssetEvent::Unused`). A mesh that is not for the
//! render world yet (its `asset_usage` lacks `RENDER_WORLD`: held-map-set hands a scene file's meshes over a budget a frame) keeps its bytes
//! until it is, and lets them go the frame after.
use super::*;
use bevy::camera::primitives::Aabb;
use std::collections::HashMap;

/// The box of each scenery mesh whose bytes were let go, and what was let go.
#[derive(Resource, Default)]
pub(super) struct MeshBounds {
    by_mesh: HashMap<AssetId<Mesh>, Aabb>,
    /// Meshes whose entity got its box this frame: their bytes go next frame, after the render world's extract has taken its copy (a mesh that
    /// loaded this very frame is extracted at the frame's end, and a copy let go before that would never reach the GPU).
    due: Vec<AssetId<Mesh>>,
    /// Meshes whose entity has its box but that are not yet for the render world (`asset_usage` without `RENDER_WORLD`: a scene file's meshes
    /// wait to be handed over a budget a frame, held-map-set's `models::hand_over_meshes`): their bytes are the only copy, so they stay until
    /// the mesh is for the render world, and go the frame after that.
    waiting: HashMap<AssetId<Mesh>, Aabb>,
    /// How many meshes were let go, and how many bytes (vertex + index) they held.
    pub released: usize,
    pub released_bytes: usize,
}

impl MeshBounds {
    /// A mesh whose bytes were let go (its handle still answers for the GPU's copy).
    pub fn released(&self, id: AssetId<Mesh>) -> bool {
        self.by_mesh.contains_key(&id)
    }
}

/// Whether `entity` is part of a Let's Go scene (it or an ancestor carries the scene's mark).
fn in_scenery(entity: Entity, parents: &Query<&ChildOf>, scenes: &Query<(), With<presentation::LetsGoScene>>) -> bool {
    let mut at = entity;
    // A scene's parts stand a few levels under its root; the walk ends at a root.
    loop {
        if scenes.contains(at) {
            return true;
        }
        match parents.get(at) {
            Ok(parent) => at = parent.parent(),
            Err(_) => return false,
        }
    }
}

/// Lets go of the main world's bytes of each scenery mesh whose entity just got its box, remembering the box. Per mesh, not per entity: a mesh
/// that any entity outside the scenery also uses (a person's model reads its bytes, `models::set_eyes`) keeps them.
pub(super) fn release(
    new: Query<(Entity, &Mesh3d, &Aabb), Added<Aabb>>,
    every: Query<(Entity, &Mesh3d)>,
    parents: Query<&ChildOf>,
    scenes: Query<(), With<presentation::LetsGoScene>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut kept: ResMut<MeshBounds>,
) {
    // The meshes due from the frame before: the extract between the two frames has taken the render world's copy.
    if !kept.due.is_empty() {
        let outside: std::collections::HashSet<AssetId<Mesh>> =
            every.iter().filter(|(e, _)| !in_scenery(*e, &parents, &scenes)).map(|(_, m)| m.0.id()).collect();
        for id in std::mem::take(&mut kept.due) {
            if outside.contains(&id) {
                // Shared with something that reads it: its bytes stay and nothing is restored for it.
                kept.by_mesh.remove(&id);
                continue;
            }
            if let Some(gone) = meshes.remove_untracked(id) {
                kept.released += 1;
                kept.released_bytes += gone.get_vertex_buffer_size() + gone.get_index_buffer_bytes().map_or(0, <[u8]>::len);
            }
        }
    }
    // The meshes that waited and are now for the render world: the extract that ends this frame takes their copy.
    if !kept.waiting.is_empty() {
        let kept = &mut *kept;
        kept.waiting.retain(|id, aabb| match meshes.get(*id) {
            None => false,
            Some(m) if for_render_world(m) => {
                kept.by_mesh.insert(*id, *aabb);
                kept.due.push(*id);
                false
            }
            Some(_) => true,
        });
    }
    for (entity, mesh, aabb) in &new {
        let id = mesh.0.id();
        // Another entity of the same mesh that has no box yet is given it by `restore`, not by the bytes.
        if kept.by_mesh.contains_key(&id) || kept.waiting.contains_key(&id) || !in_scenery(entity, &parents, &scenes) {
            continue;
        }
        if meshes.get(id).is_some_and(for_render_world) {
            kept.by_mesh.insert(id, *aabb);
            kept.due.push(id);
        } else {
            kept.waiting.insert(id, *aabb);
        }
    }
}
/// Whether the render world takes a copy of the mesh (its bytes in the main world are then not the only ones).
fn for_render_world(mesh: &Mesh) -> bool {
    mesh.asset_usage.contains(bevy::asset::RenderAssetUsages::RENDER_WORLD)
}
/// An entity of a mesh whose bytes were let go gets the mesh's box (`calculate_bounds` has nothing to read for it).
pub(super) fn restore(mut c: Commands, kept: Res<MeshBounds>, boxless: Query<(Entity, &Mesh3d), Without<Aabb>>) {
    if kept.by_mesh.is_empty() {
        return;
    }
    for (entity, mesh) in &boxless {
        if let Some(aabb) = kept.by_mesh.get(&mesh.0.id()) {
            c.entity(entity).try_insert(*aabb);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quad() -> Mesh {
        Mesh::from(Rectangle::new(2., 2.))
    }

    /// A scenery mesh's bytes go from the main world once its entity has its box, the entity keeps the box, and a later entity of the same mesh
    /// is given the same box without the bytes; a mesh outside the scenery keeps its bytes.
    #[test]
    fn scenery_meshes_are_let_go_after_their_box_and_later_entities_get_the_box() {
        let mut app = App::new();
        app.add_plugins(AssetPlugin::default()).init_asset::<Mesh>().init_resource::<MeshBounds>();
        app.add_systems(Update, (bevy::camera::visibility::calculate_bounds, release, restore).chain());
        let scenery = app.world_mut().resource_mut::<Assets<Mesh>>().add(quad());
        let person = app.world_mut().resource_mut::<Assets<Mesh>>().add(quad());
        let root = app.world_mut().spawn(presentation::LetsGoScene("pallet".into(), 0)).id();
        let part = app.world_mut().spawn((Mesh3d(scenery.clone()), ChildOf(root))).id();
        let body = app.world_mut().spawn(Mesh3d(person.clone())).id();
        app.update();
        assert!(app.world().resource::<Assets<Mesh>>().get(&scenery).is_some(), "the bytes stay the frame the box is made: the extract has not taken its copy yet");
        app.update();
        let meshes = app.world().resource::<Assets<Mesh>>();
        assert!(meshes.get(&scenery).is_none(), "the scenery mesh's bytes are let go");
        assert!(meshes.get(&person).is_some(), "a person's mesh keeps its bytes (the eyes read them)");
        let boxed = *app.world().get::<Aabb>(part).expect("the part has its box");
        assert!(app.world().get::<Aabb>(body).is_some());
        assert!(app.world().resource::<MeshBounds>().released(scenery.id()) && app.world().resource::<MeshBounds>().released == 1);
        // A mesh a scenery part and a person share keeps its bytes (the person's eyes read them), though the part got its box first.
        let shared = app.world_mut().resource_mut::<Assets<Mesh>>().add(quad());
        app.world_mut().spawn((Mesh3d(shared.clone()), ChildOf(root)));
        app.world_mut().spawn(Mesh3d(shared.clone()));
        app.update();
        app.update();
        assert!(app.world().resource::<Assets<Mesh>>().get(&shared).is_some(), "a mesh shared with an entity outside the scenery keeps its bytes");
        assert!(!app.world().resource::<MeshBounds>().released(shared.id()));
        // A scene spawned again: its part has no bytes to make a box from, and gets the one kept.
        let again = app.world_mut().spawn((Mesh3d(scenery.clone()), ChildOf(root))).id();
        app.update();
        assert_eq!(*app.world().get::<Aabb>(again).expect("the box is restored"), boxed);
    }

    /// A scenery mesh for the main world only (not handed to the render world yet) keeps its bytes however long it waits; the frame it is for
    /// the render world too, they stay (the extract that ends that frame takes the copy), and the frame after they go.
    #[test]
    fn a_mesh_not_yet_for_the_render_world_keeps_its_bytes_until_it_is() {
        use bevy::asset::RenderAssetUsages;
        let mut app = App::new();
        app.add_plugins(AssetPlugin::default()).init_asset::<Mesh>().init_resource::<MeshBounds>();
        app.add_systems(Update, (bevy::camera::visibility::calculate_bounds, release, restore).chain());
        let mut held = quad();
        held.asset_usage = RenderAssetUsages::MAIN_WORLD;
        let held = app.world_mut().resource_mut::<Assets<Mesh>>().add(held);
        let root = app.world_mut().spawn(presentation::LetsGoScene("route1".into(), 0)).id();
        let part = app.world_mut().spawn((Mesh3d(held.clone()), ChildOf(root))).id();
        for _ in 0..3 {
            app.update();
        }
        assert!(app.world().get::<Aabb>(part).is_some(), "the part has its box");
        assert!(app.world().resource::<Assets<Mesh>>().get(&held).is_some(), "the only copy of the bytes stays while the mesh waits");
        assert!(!app.world().resource::<MeshBounds>().released(held.id()) && app.world().resource::<MeshBounds>().released == 0);
        // Handed over: for both worlds.
        app.world_mut().resource_mut::<Assets<Mesh>>().get_mut(&held).unwrap().asset_usage = RenderAssetUsages::default();
        app.update();
        assert!(app.world().resource::<Assets<Mesh>>().get(&held).is_some(), "the frame it is handed over the bytes stay for the extract");
        app.update();
        assert!(app.world().resource::<Assets<Mesh>>().get(&held).is_none(), "the frame after, they go");
        assert!(app.world().resource::<MeshBounds>().released(held.id()) && app.world().resource::<MeshBounds>().released == 1);
    }

    /// The render world takes its copy of a scenery mesh at the extract that ends the frame the mesh arrived in; the main world lets go of the
    /// bytes a frame after that, so the GPU's copy is whole (Bevy's own `RenderAssetPlugin` extract, run on a real sub app and main world).
    #[test]
    fn a_released_meshs_copy_reaches_the_render_world_first() {
        use bevy::app::SubApp;
        use bevy::render::{
            mesh::RenderMesh,
            render_asset::{ExtractedAssets, RenderAssetPlugin},
            ExtractSchedule, MainWorld, RenderApp,
        };
        let mut app = App::new();
        app.add_plugins(AssetPlugin::default()).init_asset::<Mesh>().init_resource::<MeshBounds>();
        app.add_systems(PostUpdate, (bevy::camera::visibility::calculate_bounds, release, restore).chain());
        let mut render = SubApp::new();
        render.add_schedule(Schedule::new(ExtractSchedule));
        app.insert_sub_app(RenderApp, render);
        app.add_plugins(RenderAssetPlugin::<RenderMesh>::default());
        // What `RenderPlugin`'s extract does (bevy_render 0.17.3 lib.rs 457-469): the main world goes into the render world as `MainWorld`,
        // the extract schedule runs, and the world comes back. `MainWorld`'s field is private, so the world is swapped in through its DerefMut.
        let extract = |app: &mut App| {
            let mut main = std::mem::take(app.world_mut());
            let render = app.sub_app_mut(RenderApp);
            let mut slot = MainWorld::default();
            std::mem::swap(&mut *slot, &mut main);
            render.world_mut().insert_resource(slot);
            render.world_mut().run_schedule(ExtractSchedule);
            let mut slot = render.world_mut().remove_resource::<MainWorld>().expect("the extract leaves MainWorld in the render world");
            std::mem::swap(&mut *slot, &mut main);
            *app.world_mut() = main;
        };
        let taken = |app: &mut App| -> Vec<(AssetId<Mesh>, usize)> {
            app.sub_app(RenderApp).world().resource::<ExtractedAssets<RenderMesh>>().extracted.iter().map(|(id, m)| (*id, m.get_vertex_buffer_size())).collect()
        };
        let scenery = app.world_mut().resource_mut::<Assets<Mesh>>().add(quad());
        let bytes = app.world().resource::<Assets<Mesh>>().get(&scenery).unwrap().get_vertex_buffer_size();
        assert!(bytes > 0);
        let root = app.world_mut().spawn(presentation::LetsGoScene("pallet".into(), 0)).id();
        app.world_mut().spawn((Mesh3d(scenery.clone()), ChildOf(root)));
        // The frame the mesh arrived in: its box is made, and the extract that ends the frame takes the whole copy.
        app.update();
        extract(&mut app);
        assert_eq!(taken(&mut app), vec![(scenery.id(), bytes)], "the render world took the mesh whole at the extract of its first frame");
        assert!(app.world().resource::<Assets<Mesh>>().get(&scenery).is_some(), "the main world still held it then");
        // The next frame lets the main world's bytes go; nothing is extracted for that (Removed is not Unused) and the render world keeps its copy.
        app.update();
        extract(&mut app);
        assert!(app.world().resource::<Assets<Mesh>>().get(&scenery).is_none(), "the main world let the bytes go");
        let second = app.sub_app(RenderApp).world().resource::<ExtractedAssets<RenderMesh>>();
        assert!(second.extracted.is_empty() && second.removed.is_empty(), "the release is no removal for the render world: {:?}", second.removed);
    }
}
