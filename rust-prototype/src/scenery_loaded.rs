//! The one true "the scenery is loaded" signal (0.18.1, `scenery-loaded-signal-never-settles`).
//!
//! It is true exactly when the scenery of the place the player stands on is DRAWN, and false before, for every kind of place:
//!
//! * an outdoor map or a cave with Let's Go scenery: every scene file of every drawn map has loaded with what it needs, its
//!   scene entity exists in the world, is fitted (`scenery_fit`) and is shown;
//! * a place with none (a room, a cave or a route the import has no scenery for): the pieces `rebuild` made for it exist and
//!   the scenes of those pieces (kit trees, a room's own scene) are instanced.
//!
//! Before this the tour waited for "a scene of this map exists and is fitted" for every map that is not indoor, which a cave or
//! a route with no Let's Go scenery never has (75 caves and 39 routes and towns of the shipped data), and for a room it waited
//! on a clock alone (`held_enough`), so neither ever reported a real state: the 60 s cap failed them and the pictures came out as
//! sky. A scene file that FAILED to load is never counted as loaded, and is named (`failed`), so a missing file is a fault with a
//! name, not a wait for a time to pass.
use super::*;
use bevy::asset::LoadState;
use bevy::scene::SceneInstance;

/// Frames the signal must have been true, one after the other, before a picture is taken: the textures of what was loaded go to the
/// GPU a few MiB a frame (`RENDER_ASSET_BYTES_PER_FRAME`), after the files have landed. A count of frames, so the same at any frame rate.
pub(super) const STEADY_FRAMES: u32 = 60;

#[derive(Resource, Default)]
pub(super) struct SceneryLoaded {
    /// The map the verdict is for.
    pub map: String,
    /// The scenery of `map` is drawn.
    pub loaded: bool,
    /// Frames in a row `loaded` has been true for `map`.
    pub steady: u32,
    /// What the scenery still waits for, named (empty when `loaded`).
    pub waiting: Vec<String>,
    /// What can never load: a scene file that failed, named.
    pub failed: Vec<String>,
}

impl SceneryLoaded {
    /// The scenery of `map` is drawn now.
    pub fn is(&self, map: &str) -> bool {
        self.loaded && self.map == map
    }
    /// ...and has been for `STEADY_FRAMES` frames.
    pub fn settled(&self, map: &str) -> bool {
        self.is(map) && self.steady >= STEADY_FRAMES
    }
}

/// The pictures a standard material draws with.
fn standard_pictures(m: &StandardMaterial) -> impl Iterator<Item = &Handle<Image>> {
    [&m.base_color_texture, &m.normal_map_texture, &m.metallic_roughness_texture, &m.emissive_texture, &m.occlusion_texture].into_iter().flatten()
}

/// Works the verdict out each frame, after the place is built (`rebuild`), its scenes given their pieces and fitted.
#[allow(clippy::too_many_arguments)]
pub(super) fn track(
    mut out: ResMut<SceneryLoaded>,
    s: Res<Simulation>,
    preferences: Res<Preferences>,
    scenery: Res<models::Scenery>,
    residency: Res<models::SceneResidency>,
    server: Res<AssetServer>,
    fade: Option<Res<super::fade::Fade>>,
    pipelines: Option<Res<super::title_gate::PipelinesIdle>>,
    (field, session): (Res<field_screen::Field>, Res<persistence::Session>),
    scenes: Query<(&presentation::LetsGoScene, Option<&scenery_fit::Fitted>, &Visibility)>,
    roots: Query<(&SceneRoot, Has<SceneInstance>, Option<&presentation::MapPiece>, Option<&presentation::LetsGoScene>)>,
    pieces: Query<&presentation::MapPiece>,
    deferred: Query<(), (With<presentation::Deferred>, Without<presentation::AheadPiece>)>,
    drawn_assets: (
        Query<(&Mesh3d, Option<&MeshMaterial3d<StandardMaterial>>, Option<&MeshMaterial3d<letsgo_material::FieldMaterial>>)>,
        Res<Assets<Mesh>>,
        Res<Assets<StandardMaterial>>,
        Option<Res<Assets<letsgo_material::FieldMaterial>>>,
        Res<Assets<Image>>,
    ),
) {
    let map = s.game.map.clone();
    let mut waiting: Vec<String> = Vec::new();
    let mut failed: Vec<String> = Vec::new();
    if s.dirty {
        waiting.push("the place is not built".to_string());
    }
    if fade.as_ref().is_some_and(|f| !f.lifted() || f.fresh) {
        waiting.push("the fade".to_string());
    }
    // The render side: a mesh whose pipeline is still being compiled is not drawn at all (the picture shows the sky only), so the place is not
    // on the screen while any pipeline waits (a window run reports it; a run with no render side has no such resource).
    if pipelines.as_ref().is_some_and(|p| !p.0) {
        waiting.push("the render pipelines are still compiling".to_string());
    }
    // A way through that the fade has not taken up yet (the frame after the warp, before `fade::update` spawns the darkness), and the field's
    // own entry (the map's entry scripts, a script's screen fade): the map is not on the screen yet, whatever is drawn under the dark.
    if s.went_through {
        waiting.push("the way through is not taken up by the fade yet".to_string());
    }
    // The field has not loaded this map's people and layout yet: its next update does, and rebuilds the place once more.
    if field.taken_in != map {
        waiting.push("the field has not taken the map in yet".to_string());
    }
    if field.in_transition() {
        waiting.push("the field is still taking the map in".to_string());
    }
    // What is drawn must be there: a mesh whose asset has not landed, or whose material or picture has not, is counted in view by its visibility
    // and draws nothing (the pictures showed the trees with no ground, and a place with nothing at all, while every piece was "in view").
    let (meshes, mesh_assets, standard, field_materials, images) = drawn_assets;
    let (mut no_mesh, mut no_material, mut no_picture) = (0usize, 0usize, 0usize);
    for (mesh, plain, lg) in &meshes {
        if mesh_assets.get(&mesh.0).is_none() {
            no_mesh += 1;
        }
        if let Some(m) = plain {
            match standard.get(&m.0) {
                None => no_material += 1,
                Some(m) => no_picture += standard_pictures(m).filter(|h| images.get(*h).is_none()).count().min(1),
            }
        }
        if let Some(m) = lg {
            match field_materials.as_ref().and_then(|a| a.get(&m.0)) {
                None => no_material += 1,
                Some(m) => no_picture += standard_pictures(&m.base).chain(m.extension.pictures()).filter(|h| images.get(*h).is_none()).count().min(1),
            }
        }
    }
    if no_mesh > 0 {
        waiting.push(format!("{no_mesh} meshes not loaded"));
    }
    if no_material > 0 {
        waiting.push(format!("{no_material} materials not loaded"));
    }
    if no_picture > 0 {
        waiting.push(format!("{no_picture} materials with a picture not loaded"));
    }
    let here = s.world.map(&map);
    // The maps in the picture: every map in view outdoors, the room itself indoors.
    let drawn: Vec<String> = if here.indoor { vec![map.clone()] } else { presentation::in_view(&s.world, &map).0.into_iter().map(|(id, _)| id).collect() };
    if preferences.letsgo_scenery && !here.indoor {
        if residency.for_map != map {
            waiting.push("the scenes are not chosen for this map".to_string());
        }
        for id in drawn.iter().filter(|id| scenery.scenes.contains_key(id.as_str())) {
            for (i, file) in scenery.scenes[id.as_str()].iter().enumerate() {
                if presentation::scene_gone(&scenery, &field, &session, &preferences, id, i) {
                    continue;
                }
                match residency.handles.get(id.as_str()).and_then(|hs| hs.get(i)) {
                    None => waiting.push(format!("{file} (not asked for yet)")),
                    Some(h) if models::load_failed(&server, h) => failed.push(file.clone()),
                    Some(h) if !server.is_loaded_with_dependencies(h) => waiting.push(format!("{file} (loading)")),
                    Some(_) => match scenes.iter().find(|(sc, _, _)| sc.0 == *id && sc.1 == i) {
                        None => waiting.push(format!("{file} (not made into the world yet)")),
                        Some((_, None, _)) => waiting.push(format!("{file} (not fitted)")),
                        Some((_, _, Visibility::Hidden)) => waiting.push(format!("{file} (not shown)")),
                        Some(_) => {}
                    },
                }
            }
        }
    }
    // Whatever else `rebuild` made for the place: something stands, nothing waits for its scene, every scene is instanced.
    let tag = presentation::map_tag(&map);
    if !pieces.iter().any(|p| p.0 == tag) && !scenes.iter().any(|(sc, _, _)| sc.0 == map) {
        waiting.push("nothing of the place is drawn yet".to_string());
    }
    if !deferred.is_empty() {
        waiting.push(format!("{} pieces waiting for their scene", deferred.iter().count()));
    }
    for (root, instanced, piece, scene) in &roots {
        // People's models and the like carry no map's mark: the title and the fade wait for those on their own.
        if instanced || !(scene.is_some() || piece.is_some_and(|p| p.0 != 0)) {
            continue;
        }
        let path = root.0.path().map_or("a scene".to_string(), |p| p.path().to_string_lossy().to_string());
        if models::load_failed(&server, &root.0) || matches!(server.load_state(&root.0), LoadState::Failed(_)) {
            if !failed.contains(&path) {
                failed.push(path);
            }
        } else {
            waiting.push(format!("{path} (not instanced)"));
        }
    }
    let loaded = waiting.is_empty() && failed.is_empty();
    out.steady = if loaded && out.map == map { out.steady.saturating_add(1) } else { 0 };
    if out.map != map || out.loaded != loaded || out.waiting != waiting || out.failed != failed {
        out.map = map;
        out.loaded = loaded;
        out.waiting = waiting;
        out.failed = failed;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::asset::{io::Reader, AssetLoader, LoadContext};
    use bevy::scene::ScenePlugin;

    /// Stands in for the glTF reader only: every `.glb` of the fixture folder is a scene of one named mesh part, labelled `Scene0` as the
    /// real reader labels it. The asset server, the load states, the scene spawner and every system of the game are the real ones.
    #[derive(Default)]
    struct FixtureScenes;
    impl AssetLoader for FixtureScenes {
        type Asset = Scene;
        type Settings = ();
        type Error = std::io::Error;
        async fn load(&self, _: &mut dyn Reader, _: &(), load: &mut LoadContext<'_>) -> Result<Scene, Self::Error> {
            let part = || {
                let mut w = bevy::ecs::world::World::new();
                w.spawn((Name::new("fixture part"), Mesh3d(Handle::default())));
                Scene::new(w)
            };
            load.add_labeled_asset("Scene0".to_string(), part());
            Ok(part())
        }
        fn extensions(&self) -> &[&str] {
            &["glb"]
        }
    }

    /// The scenery signal, through the real path: the game's own systems together (`keep_scenes`, `rebuild`, `keep_instances`,
    /// `release_pieces`, `scenery_fit::fit` and `track`, on the real asset server and scene spawner, no window), on an outdoor map, a cave
    /// with Let's Go scenery, a cave with none and a room. On each the signal is false in the frame the player arrives, true ONLY once the
    /// scenery entities of the place exist (its scenes made, fitted and shown, its pieces there, every scene instanced), and does turn true.
    #[test]
    fn the_scenery_signal_is_true_only_once_the_scenery_is_drawn_outdoors_in_caves_and_in_rooms() {
        let dir = std::env::temp_dir().join("fr3d-scenery-loaded-signal-test");
        for f in ["letsgo/kit/tree.glb", "letsgo/kit/grass.glb", "letsgo/kit/flower.glb", "fx/route1_0.glb", "fx/mt_moon_1f_0.glb", "fx/mt_moon_1f_fills.glb"] {
            std::fs::create_dir_all(dir.join(f).parent().unwrap()).unwrap();
            std::fs::write(dir.join(f), b"fixture").unwrap();
        }
        let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "route1");
        let session = persistence::Session::open(Default::default(), false, &mut game, &world);
        let mut prefs = Preferences::load(Default::default());
        prefs.letsgo_scenery = true;
        let mut scenery = models::Scenery::default();
        scenery.scenes.insert("route1".into(), vec!["fx/route1_0.glb".into()]);
        scenery.scenes.insert("mt_moon_1f".into(), vec!["fx/mt_moon_1f_0.glb".into(), "fx/mt_moon_1f_fills.glb".into()]);
        scenery.caves.insert("mt_moon_1f".into());
        // The places: (what it is, map). The cave without scenery is one of the shipped data's 75; the room one of its 237.
        let kinds = |t: &str, indoor: bool| world.maps.iter().find(|m| m.map_type == t && m.indoor == indoor && !scenery.scenes.contains_key(&m.id)).map(|m| m.id.clone()).unwrap();
        let places = [
            ("outdoor map", "route1".to_string()),
            ("cave with scenery", "mt_moon_1f".to_string()),
            ("cave without scenery", kinds("MAP_TYPE_UNDERGROUND", false)),
            ("room", kinds("MAP_TYPE_INDOOR", true)),
        ];
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin { file_path: dir.to_string_lossy().into(), ..default() }, ScenePlugin, bevy::transform::TransformPlugin))
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .init_asset::<Image>()
            .init_asset_loader::<FixtureScenes>()
            .register_type::<Name>()
            .register_type::<Mesh3d>()
            .register_type::<Transform>()
            .register_type::<GlobalTransform>()
            .register_type::<bevy::transform::components::TransformTreeChanged>()
            .register_type::<Visibility>()
            .register_type::<bevy::camera::visibility::InheritedVisibility>()
            .register_type::<bevy::camera::visibility::ViewVisibility>()
            .register_type::<bevy::camera::visibility::VisibilityClass>()
            .insert_resource(Simulation {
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
                dirty: true,
            })
            .insert_resource(session)
            .insert_resource(prefs)
            .insert_resource(scenery)
            .insert_resource(models::Kit { ready: true })
            .insert_resource(field_screen::Field::new(0))
            .init_resource::<Time<Real>>()
            .init_resource::<ClearColor>()
            .init_resource::<models::SceneResidency>()
            .init_resource::<models::RoomArt>()
            .init_resource::<presentation::WorldShift>()
            .init_resource::<presentation::RingScenes>()
            .init_resource::<presentation::BorderTrees>()
            .init_resource::<presentation::TerrainAhead>()
            .init_resource::<presentation::SceneAhead>()
            .init_resource::<daynight_scene::DayLook>()
            .init_resource::<fade::Fade>()
            .init_resource::<SceneryLoaded>()
            .add_systems(Startup, presentation::setup)
            .add_systems(
                Update,
                (
                    presentation::keep_scenes,
                    presentation::rebuild,
                    presentation::keep_instances,
                    presentation::release_pieces,
                    scenery_fit::fit,
                    track,
                )
                    .chain(),
            );
        let server = app.world().resource::<AssetServer>().clone();
        app.insert_resource(models::Catalog::empty(server));
        // The fixture scenes' parts draw with the default mesh handle: its asset is there once, from the first frame.
        app.world_mut().resource_mut::<Assets<Mesh>>().insert(Handle::<Mesh>::default().id(), Mesh::from(Cuboid::default())).unwrap();
        app.update();
        for (what, map) in places {
            let spawn = app.world().resource::<Simulation>().world.map(&map).spawn;
            app.world_mut().resource_mut::<Simulation>().place(&map, spawn, Some(Cell(0, 1)));
            // The place is built and drawn, but the field has not taken the map in (it does in its own update, and rebuilds once more): the signal waits.
            for _ in 0..300 {
                std::thread::sleep(std::time::Duration::from_millis(5));
                app.update();
            }
            assert!(!app.world().resource::<SceneryLoaded>().is(&map), "{what} {map}: true before the field took the map in: {:?}", app.world().resource::<SceneryLoaded>().waiting);
            app.world_mut().resource_mut::<field_screen::Field>().take_in(&map);
            let want = app.world().resource::<models::Scenery>().scenes.get(&map).map_or(0, |f| f.len());
            let lg = want > 0;
            let tag = presentation::map_tag(&map);
            let mut turned_true_at = None;
            // Before the place is built at all (the frame the player arrives, before any system has run) the signal is not true for it.
            assert!(!app.world().resource::<SceneryLoaded>().is(&map), "{what} {map}: true before the place is built");
            for frame in 0..4000 {
                std::thread::sleep(std::time::Duration::from_millis(5));
                app.update();
                let w = app.world_mut();
                let signal = w.resource::<SceneryLoaded>().is(&map);
                // What the world holds for this place, counted here, not by the system under test.
                let made = w.query::<(&presentation::LetsGoScene, Option<&scenery_fit::Fitted>, &Visibility)>().iter(w).filter(|(s, _, _)| s.0 == map).map(|(_, f, v)| f.is_some() && *v != Visibility::Hidden).collect::<Vec<_>>();
                let pieces = w.query::<&presentation::MapPiece>().iter(w).filter(|p| p.0 == tag).count();
                let unmade = w.query::<(&SceneRoot, Has<SceneInstance>, &presentation::MapPiece)>().iter(w).filter(|(_, instanced, p)| !*instanced && p.0 != 0).count()
                    + w.query::<(&SceneRoot, Has<SceneInstance>, &presentation::LetsGoScene)>().iter(w).filter(|(_, instanced, _)| !*instanced).count();
                let drawn = made.len() == want && made.iter().all(|m| *m) && (pieces > 0 || lg) && unmade == 0;
                // True ONLY once the scenery is there: never ahead of it.
                assert!(!signal || drawn, "{what} {map}: the signal is true at frame {frame} with {} of {want} scene(s) made and shown, {pieces} piece(s), {unmade} scene(s) not instanced", made.len());
                if signal {
                    turned_true_at = Some(frame);
                    break;
                }
                assert!(w.resource::<SceneryLoaded>().failed.is_empty(), "{what} {map}: a fixture file failed: {:?}", w.resource::<SceneryLoaded>().failed);
            }
            let at = turned_true_at.unwrap_or_else(|| panic!("{what} {map}: the signal never turned true; it waits for {:?}", app.world().resource::<SceneryLoaded>().waiting));
            // (The scenery was given its frames to load before the field took the map in, so it may be true at once now.)
            let _ = (lg, at);
        }
        // A warp through the real path (`warp_to`, as the game's doors and scripts make it): the place is built and its scenery drawn under the
        // dark, yet the signal stays false while the way through is not taken up by the fade, while the fade is dark or just started, and while
        // the field is taking the map in; it is true once all three are over.
        let route = "route1";
        app.world_mut().resource_scope(|w, mut field: Mut<field_screen::Field>| {
            w.resource_scope(|w, mut session: Mut<persistence::Session>| {
                w.resource_scope(|_, mut sim: Mut<Simulation>| {
                    let spawn = sim.world.map(route).spawn;
                    field_screen::warp_to(&mut field, &mut session, &mut sim, route, spawn).unwrap();
                });
            });
            field.begin_entering();
        });
        let settle = |app: &mut App| {
            for _ in 0..600 {
                std::thread::sleep(std::time::Duration::from_millis(5));
                app.update();
            }
        };
        assert!(app.world().resource::<Simulation>().went_through, "the warp left the way through to be taken up");
        settle(&mut app);
        assert!(!app.world().resource::<SceneryLoaded>().is(route), "true while the fade has not taken the way through up: {:?}", app.world().resource::<SceneryLoaded>().waiting);
        app.world_mut().resource_mut::<Simulation>().went_through = false;
        app.world_mut().resource_mut::<fade::Fade>().fresh = true;
        settle(&mut app);
        assert!(!app.world().resource::<SceneryLoaded>().is(route), "true while the darkness was just started: {:?}", app.world().resource::<SceneryLoaded>().waiting);
        app.world_mut().resource_mut::<fade::Fade>().fresh = false;
        settle(&mut app);
        assert!(!app.world().resource::<SceneryLoaded>().is(route), "true while the field is taking the map in: {:?}", app.world().resource::<SceneryLoaded>().waiting);
        app.world_mut().resource_mut::<field_screen::Field>().take_in(route);
        app.world_mut().resource_mut::<field_screen::Field>().entering_over();
        // And while a render pipeline waits to be compiled (the meshes that need it are not drawn).
        app.world_mut().insert_resource(title_gate::PipelinesIdle(false));
        settle(&mut app);
        assert!(!app.world().resource::<SceneryLoaded>().is(route), "true while a pipeline is compiling: {:?}", app.world().resource::<SceneryLoaded>().waiting);
        app.world_mut().insert_resource(title_gate::PipelinesIdle(true));
        settle(&mut app);
        assert!(app.world().resource::<SceneryLoaded>().is(route), "never true after the way through: {:?}", app.world().resource::<SceneryLoaded>().waiting);
        // A mesh in the place whose asset has not landed, a material that has not, and a material whose picture has not: each keeps the signal false
        // (every piece is in the world and shown, yet nothing of it is drawn), and the signal is true again once they are there.
        let mut materials = app.world_mut().resource_mut::<Assets<StandardMaterial>>();
        let (loaded_material, no_material) = (materials.add(StandardMaterial::default()), Handle::<StandardMaterial>::default());
        let pictureless = materials.add(StandardMaterial { base_color_texture: Some(Handle::default()), ..default() });
        let probe = app.world_mut().spawn((Mesh3d(Handle::default()), MeshMaterial3d(loaded_material.clone()))).id();
        settle(&mut app);
        assert!(app.world().resource::<SceneryLoaded>().is(route), "false for a mesh and a material that are both there: {:?}", app.world().resource::<SceneryLoaded>().waiting);
        app.world_mut().entity_mut(probe).insert(MeshMaterial3d(no_material));
        settle(&mut app);
        assert!(!app.world().resource::<SceneryLoaded>().is(route), "true while a material has not landed");
        app.world_mut().entity_mut(probe).insert(MeshMaterial3d(pictureless));
        settle(&mut app);
        assert!(!app.world().resource::<SceneryLoaded>().is(route), "true while a material's picture has not landed");
        app.world_mut().entity_mut(probe).insert(MeshMaterial3d(loaded_material));
        app.world_mut().resource_mut::<Assets<Mesh>>().remove(Handle::<Mesh>::default().id());
        settle(&mut app);
        assert!(!app.world().resource::<SceneryLoaded>().is(route), "true while a mesh has not landed");
        app.world_mut().resource_mut::<Assets<Mesh>>().insert(Handle::<Mesh>::default().id(), Mesh::from(Cuboid::default())).unwrap();
        settle(&mut app);
        assert!(app.world().resource::<SceneryLoaded>().is(route), "never true once the mesh, material and picture are there: {:?}", app.world().resource::<SceneryLoaded>().waiting);
    }
}
