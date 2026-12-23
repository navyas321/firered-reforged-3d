//! 2.0.0, a made zone drawn as the world made it (FORM.md; world_zone.rs): its whole model and its pieces, and those of the zones that meet
//! it, in place of everything the game builds from FireRed's cells. Only a zone has heights of its own: world.json's places are untouched.
use super::Simulation;
use bevy::gltf::GltfAssetLabel;
use bevy::prelude::*;
use firered_native_prototype::world_zone::drawing;
use std::path::{Path, PathBuf};

/// Where the made world lies: on disk, and as the asset server names it. None with the zones off, or the folder outside the assets.
#[derive(Resource, Default)]
pub(super) struct ZoneScenes(pub Option<(PathBuf, String)>);

impl ZoneScenes {
    pub fn new(folder: Option<&Path>, asset_root: &Path) -> Self {
        let Some(folder) = folder else { return Self::default() };
        let found = asset_path(folder, asset_root);
        if found.is_none() {
            eprintln!("[zones] {} is not under {}: the zones are walked but not drawn", folder.display(), asset_root.display());
        }
        Self(found.map(|name| (folder.to_owned(), name)))
    }
}

/// `folder` as a path under the asset folder, with forward slashes; None for a folder elsewhere.
pub(super) fn asset_path(folder: &Path, asset_root: &Path) -> Option<String> {
    let (folder, root) = (folder.canonicalize().ok()?, asset_root.canonicalize().ok()?);
    let rest = folder.strip_prefix(&root).ok()?;
    Some(rest.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/"))
}

/// The heights the game stands people and the camera on, for every zone.
pub(super) fn heights(s: Res<Simulation>, mut scenery: ResMut<super::models::Scenery>) {
    scenery.zones = s.world.maps.iter().filter(|m| !m.heights.is_empty()).map(|m| (m.id.clone(), m.clone())).collect();
}

/// In place of `presentation::rebuild` on a zone: everything built goes, and the zone's model and pieces stand, with its neighbours'.
pub(super) fn draw(
    mut c: Commands,
    mut s: ResMut<Simulation>,
    zones: Res<ZoneScenes>,
    server: Res<AssetServer>,
    old: Query<Entity, With<super::presentation::Geometry>>,
    fade: Option<Res<super::fade::Fade>>,
) {
    if !s.dirty || fade.as_ref().is_some_and(|f| f.fresh || s.went_through) {
        return;
    }
    let m = s.world.map(&s.game.map);
    if m.heights.is_empty() {
        return;
    }
    let mut shown = vec![(m.id.clone(), Cell::default())];
    shown.extend(m.joined.iter().cloned());
    s.dirty = false;
    for e in &old {
        c.entity(e).despawn();
    }
    let Some((folder, name)) = &zones.0 else { return };
    // A laid place goes by FireRed's id in the game, its files by its zones' names; one Let's Go cuts in two has both, each where it lies.
    let shown: Vec<(String, Cell)> = match &s.world.laid {
        Some(laid) => shown.iter().flat_map(|(place, offset)| laid.drawn(place, *offset)).collect(),
        None => shown,
    };
    // Two places of one zone are drawn by the same model: once.
    let mut seen = std::collections::HashSet::new();
    for (zone, offset) in shown.into_iter().filter(|s| seen.insert(s.clone())) {
        match drawing(folder, &zone, offset) {
            Err(e) => error!("zone {zone}: {e}"),
            Ok(placed) => {
                for p in placed {
                    let scene: Handle<Scene> = server.load(GltfAssetLabel::Scene(0).from_asset(format!("{name}/{}", p.file)));
                    let at = Transform::from_translation(Vec3::from(p.at)).with_rotation(Quat::from_rotation_y(p.turn)).with_scale(Vec3::from(p.scale));
                    c.spawn((super::presentation::geo(), SceneRoot(scene), at));
                }
            }
        }
    }
}

use firered_native_prototype::Cell;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_made_world_is_named_from_the_asset_folder() {
        let dir = firered_native_prototype::TestPath::new(format!("zone-scene-{}", firered_native_prototype::test_run_id()));
        let world = dir.join("assets").join("letsgo").join("world");
        std::fs::create_dir_all(&world).unwrap();
        assert_eq!(asset_path(&world, &dir.join("assets")), Some("letsgo/world".into()));
        assert_eq!(asset_path(&dir, &dir.join("assets")), None, "outside the assets");
        assert_eq!(ZoneScenes::new(None, &dir.join("assets")).0, None, "the zones off: nothing is drawn by this");
    }
}
