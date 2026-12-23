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

/// A zone's water cells by their height (`height_at` is what a surfer stands on): the made models hold no water surface.
pub(super) fn water(m: &firered_native_prototype::Map) -> Vec<(f32, Vec<(i32, i32)>)> {
    let mut sheets: Vec<(f32, Vec<(i32, i32)>)> = Vec::new();
    for (z, row) in m.tiles.iter().enumerate() {
        for (x, _) in row.bytes().enumerate().filter(|(_, c)| *c == b'W') {
            let level = m.heights.get(z * m.width() + x).copied().unwrap_or(0.);
            match sheets.iter_mut().find(|(at, _)| *at == level) {
                Some((_, cells)) => cells.push((x as i32, z as i32)),
                None => sheets.push((level, vec![(x as i32, z as i32)])),
            }
        }
    }
    sheets
}

/// A zone's own drawing: its model and pieces, and those of the zones that meet it. `presentation::rebuild` asks for it in place of
/// everything it builds from FireRed's cells, after it has cleared what stood before.
pub(super) fn spawn(c: &mut Commands, server: &AssetServer, zones: &ZoneScenes, m: &firered_native_prototype::Map, laid: Option<&firered_native_prototype::world_layer::Laid>) {
    let Some((folder, name)) = &zones.0 else { return };
    let mut shown = vec![(m.id.clone(), Cell::default())];
    shown.extend(m.joined.iter().cloned());
    for (zone, offset) in shown {
        // A laid zone goes by FireRed's id in the game; its files by its own name.
        let made = laid.and_then(|l| l.zone_of(&zone)).unwrap_or(&zone);
        match drawing(folder, made, offset) {
            Err(e) => error!("zone {zone}: {e}"),
            Ok(placed) => {
                // The zone's own moving materials (FORM.md), for its model.
                let model = format!("models/{zone}.glb");
                let clip = std::fs::read_to_string(folder.join("models").join(format!("{zone}.anim.json"))).ok().and_then(|text| {
                    super::scene_anim::parse(&text).map_err(|e| error!("zone {zone}: its animation: {e}")).ok().map(std::sync::Arc::new)
                });
                for p in placed {
                    let scene: Handle<Scene> = server.load(GltfAssetLabel::Scene(0).from_asset(format!("{name}/{}", p.file)));
                    let at = Transform::from_translation(Vec3::from(p.at)).with_rotation(Quat::from_rotation_y(p.turn)).with_scale(Vec3::from(p.scale));
                    let mut root = c.spawn((super::presentation::geo(), SceneRoot(scene), at));
                    if let Some(data) = clip.as_ref().filter(|_| p.file == model) {
                        root.insert(super::scene_anim::SceneAnimRoot { data: data.clone(), bound: None, clock_start: None }).observe(super::scene_anim::ready);
                    }
                }
            }
        }
    }
}

use firered_native_prototype::Cell;

#[cfg(test)]
mod tests {
    use super::*;

    /// The game's own drawing systems on Pallet as a zone, run five frames with a redraw asked for in each.
    fn five_frames_of_pallet_as_a_zone(scenery: super::super::models::Scenery) -> (App, firered_native_prototype::TestPath) {
        use crate::{Preferences, Simulation, daynight_scene, fade, field_screen, models, persistence, presentation};
        use bevy::scene::ScenePlugin;
        let dir = firered_native_prototype::TestPath::new(format!("zone-draw-{}", firered_native_prototype::test_run_id()));
        std::fs::create_dir_all(dir.join("world").join("models")).unwrap();
        std::fs::write(dir.join("world").join("models").join("pallet.glb"), b"fixture").unwrap();
        let mut world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        // Pallet as a zone: heights of its own, and no FireRed neighbour.
        let pallet = world.maps.iter_mut().find(|m| m.id == "pallet").unwrap();
        pallet.heights = vec![0.; pallet.width() * pallet.height()];
        pallet.connections.clear();
        let mut game = firered_native_prototype::Game::new(&world, "pallet");
        let session = persistence::Session::open(Default::default(), false, &mut game, &world);
        let mut prefs = Preferences::load(Default::default());
        prefs.letsgo_scenery = true;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin { file_path: dir.to_string_lossy().into(), ..default() }, ScenePlugin, bevy::transform::TransformPlugin))
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .init_asset::<Image>()
            .insert_resource(Simulation {
                went_through: false,
                free: firered_native_prototype::free::Controller::new(&game),
                free_vector: [0.; 2],
                free_active: false,
                free_prev: None,
                world,
                game,
                displayed: Vec3::ZERO,
                blend: true,
                ticks: 0,
                accumulator: 0.,
                controls: firered_native_prototype::Input::default(),
                moving: false,
                dirty: true,
            })
            .insert_resource(session)
            .insert_resource(prefs)
            .insert_resource(ZoneScenes(Some((dir.join("world"), "world".into()))))
            .insert_resource(scenery)
            .insert_resource(models::Kit { ready: true })
            .insert_resource(field_screen::Field::new(0))
            .init_resource::<Time<Real>>()
            .init_resource::<ClearColor>()
            .init_resource::<models::SceneResidency>()
            .init_resource::<models::RoomArt>()
            .init_resource::<presentation::WorldShift>()
            .init_resource::<presentation::SettledMeshes>()
            .init_resource::<presentation::BorderTrees>()
            .init_resource::<presentation::TerrainAhead>()
            .init_resource::<presentation::SceneAhead>()
            .init_resource::<presentation::BorderAhead>()
            .init_resource::<daynight_scene::DayLook>()
            .init_resource::<fade::Fade>()
            .add_systems(Startup, presentation::setup)
            // the field's own updates stand before the rebuild and ask for a redraw
            .add_systems(Update, (presentation::keep_scenes, |mut s: ResMut<Simulation>| s.dirty = true, presentation::rebuild).chain());
        let server = app.world().resource::<AssetServer>().clone();
        app.insert_resource(models::Catalog::empty(server));
        for _ in 0..5 {
            app.update();
        }
        (app, dir)
    }

    /// #1798's tests of the drawing passed while the game drew FireRed's blocks: they asked the helpers for names and places, and no
    /// system ran. A test of the drawing runs the game's own systems together, over frames in which the field asks for a redraw.
    #[test]
    fn a_zone_stays_drawn_by_its_model_however_often_the_field_asks_for_a_redraw() {
        use crate::{PlayerPart, presentation};
        let (mut app, _dir) = five_frames_of_pallet_as_a_zone(Default::default());
        let w = app.world_mut();
        let models = w.query_filtered::<&SceneRoot, With<presentation::Geometry>>().iter(w).filter(|r| r.0.path().is_some_and(|p| p.to_string().contains("pallet.glb"))).count();
        assert_eq!(models, 1, "the zone's model stands, once");
        // (the water is no block of the cells: the game lays it because the models hold no water surface)
        let blocks = w.query_filtered::<(), (With<presentation::Geometry>, With<Mesh3d>, Without<PlayerPart>, Without<presentation::NpcPart>, Without<presentation::OuterWater>)>().iter(w).count();
        assert_eq!(blocks, 0, "nothing is built from FireRed's cells on a zone");
        assert!(w.query::<&PlayerPart>().iter(w).next().is_some(), "the player stands in it");
    }

    /// A player's folder holds the old map files beside the made world: for a place both hold, the made zone is drawn and none of the old.
    #[test]
    fn the_made_zone_is_drawn_where_the_old_map_files_hold_the_place_too() {
        let mut scenery = super::super::models::Scenery::default();
        scenery.scenes.insert("pallet".into(), vec!["old/pallet.glb".into()]);
        scenery.own_ground.insert("pallet".into());
        let (mut app, _dir) = five_frames_of_pallet_as_a_zone(scenery);
        let w = app.world_mut();
        let standing: Vec<String> = w.query::<&SceneRoot>().iter(w).filter_map(|r| r.0.path().map(|p| p.to_string())).collect();
        assert_eq!(standing, ["world/models/pallet.glb"]);
    }

    /// The made models hold no water surface: the game lays one over a zone's water cells, at the height one surfs on there.
    #[test]
    fn a_zone_s_water_has_a_sheet_at_the_height_one_surfs_on() {
        use crate::presentation::OuterWater;
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut pallet = world.map("pallet").clone();
        let width = pallet.width();
        let wet: Vec<usize> = (0..pallet.height()).flat_map(|z| pallet.tiles[z].bytes().enumerate().filter(|(_, c)| *c == b'W').map(move |(x, _)| z * width + x)).collect();
        pallet.heights = vec![0.; width * pallet.height()];
        for &i in &wet {
            pallet.heights[i] = -0.5;
        }
        let sheets = water(&pallet);
        assert!(!wet.is_empty() && sheets.len() == 1, "one height, one sheet");
        assert_eq!((sheets[0].0, sheets[0].1.len()), (-0.5, wet.len()));
        let (mut app, _dir) = five_frames_of_pallet_as_a_zone(Default::default());
        let w = app.world_mut();
        assert_eq!(w.query::<&OuterWater>().iter(w).count(), 2, "the sheet and its bed, once");
    }

    /// FORM.md's `models/<zone>.anim.json`: the zone's moving materials play on its model, as a scenery file's do.
    #[test]
    fn a_zone_s_model_plays_its_material_animation() {
        use crate::scene_anim::SceneAnimRoot;
        let (mut app, dir) = five_frames_of_pallet_as_a_zone(Default::default());
        let clip = r#"{"frames":100,"fps":30,"materials":{"wave":{"Tex01_Translate_U":{"kind":3,"keys":[[0,0.0],[99,1.0]]}}}}"#;
        std::fs::write(dir.join("world").join("models").join("pallet.anim.json"), clip).unwrap();
        app.update();
        let w = app.world_mut();
        let playing: Vec<usize> = w.query::<(&SceneRoot, &SceneAnimRoot)>().iter(w).map(|(_, a)| a.data.materials.len()).collect();
        assert_eq!(playing, [1], "the model, once, with its one moving material");
    }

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
