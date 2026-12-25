//! A motion's own face: the cell a Pokemon's eyes, mouth and cheeks show while a motion plays, from the block `lg_faces` the maker
//! writes into its model (tools/letsgo/lg_motion.py, bdsp_faces.py): for each motion and material, keys [frame, shift u, shift v],
//! each held until the next. A model without the block is drawn as before.
use super::{shifted, Playback, MOTIONS};
use bevy::gltf::{GltfMaterialName, GltfSceneExtras};
use bevy::prelude::*;
use std::sync::Arc;
use std::collections::HashMap;

/// One material's keys in one motion, in frame order.
#[derive(Debug, Default)]
struct Track(Vec<(f32, Vec2)>);
impl Track {
    /// The shift held at `frame`: the last key at or before it, the resting cell before the first.
    fn at(&self, frame: f32) -> Vec2 {
        self.0.iter().take_while(|k| k.0 <= frame).last().map_or(Vec2::ZERO, |k| k.1)
    }
}

struct Motion {
    fps: f32,
    tracks: HashMap<String, Track>,
}

/// One model's block: its face materials, and what each motion shows on them.
#[derive(Default)]
struct Block {
    parts: Vec<String>,
    motions: HashMap<String, Motion>,
}

/// `lg_faces` of a scene's extras text.
fn block_of(extras: &str) -> Option<Block> {
    let v: serde_json::Value = serde_json::from_str(extras).ok()?;
    let block = v.get("lg_faces")?;
    let key = |k: &serde_json::Value| Some((k.get(0)?.as_f64()? as f32, Vec2::new(k.get(1)?.as_f64()? as f32, k.get(2)?.as_f64()? as f32)));
    let parts = block.get("parts")?.as_object()?.keys().cloned().collect();
    let motions = block.get("clips")?.as_object()?.iter().filter_map(|(name, clip)| {
        let tracks = clip.get("tracks")?.as_object()?.iter().filter_map(|(part, keys)| Some((part.clone(), Track(keys.as_array()?.iter().filter_map(key).collect())))).collect();
        Some((name.clone(), Motion { fps: clip.get("fps")?.as_f64()? as f32, tracks }))
    }).collect();
    Some(Block { parts, motions })
}

/// A mesh part with a face material: its own mesh, and a copy for every other cell the model's motions show, made as the model arrives.
#[derive(Component)]
pub(crate) struct FacePart {
    block: Arc<Block>,
    name: String,
    open: Handle<Mesh>,
    cells: Vec<(Vec2, Handle<Mesh>)>,
    /// The playing motion keys this part: the motion's face stands, and the blink leaves it alone.
    pub(super) held: bool,
}

/// A model's scene looked at once for its block.
#[derive(Component)]
pub(crate) struct FaceScanned;

/// Finds the face parts of every model once, and makes each one's cells.
pub(crate) fn face_scan(mut c: Commands, scenes: Query<(Entity, &GltfSceneExtras), Without<FaceScanned>>, children: Query<&Children>,
    parts: Query<(&GltfMaterialName, &Mesh3d)>, mut meshes: ResMut<Assets<Mesh>>) {
    for (scene, extras) in &scenes {
        c.entity(scene).try_insert(FaceScanned);
        let Some(block) = extras.value.contains("lg_faces").then(|| block_of(&extras.value)).flatten() else { continue };
        let block = Arc::new(block);
        for d in children.iter_descendants(scene) {
            let Ok((name, mesh)) = parts.get(d) else { continue };
            // The maker writes a see-through material's name with `__blend` after it.
            let name = name.0.strip_suffix("__blend").unwrap_or(&name.0);
            if !block.parts.iter().any(|p| p == name) {
                continue;
            }
            let mut cells: Vec<(Vec2, Handle<Mesh>)> = Vec::new();
            for track in block.motions.values().filter_map(|m| m.tracks.get(name)) {
                for &(_, shift) in &track.0 {
                    if shift == Vec2::ZERO || cells.iter().any(|(s, _)| *s == shift) {
                        continue;
                    }
                    match meshes.get(&mesh.0).and_then(|m| shifted(m, shift)) {
                        Some(copy) => cells.push((shift, meshes.add(copy))),
                        None => eprintln!("models: a face stays at rest: the mesh of {name} is not held in memory as picture coordinates"),
                    }
                }
            }
            c.entity(d).try_insert(FacePart { block: block.clone(), name: name.to_string(), open: mesh.0.clone(), cells, held: false });
        }
    }
}

/// The motions whose face the clip now playing may be listed under, the first the block has.
fn playing_names(pb: &Playback) -> [&str; 2] {
    if let Some(name) = &pb.riding {
        return [name, name];
    }
    let node = pb.clips[pb.current];
    if pb.current != 0 && node == pb.clips[0] {
        ["Idle", "Idle"]                       // a pack without that motion plays its idle
    } else if matches!(pb.current, 3 | 6) && pb.clips[3] == pb.clips[6] {
        ["Attack", "Special"]                  // one attack clip stands in for the other
    } else {
        [MOTIONS[pb.current], MOTIONS[pb.current]]
    }
}

/// Shows on every face part the cell the playing motion holds at this moment. A part the motion does not key is left to the blink where
/// it has one (`EyeStep`), and rests otherwise.
pub(crate) fn face_play(players: Query<(&AnimationPlayer, &Playback)>, children: Query<&Children>, mut parts: Query<(&mut FacePart, &mut Mesh3d, Has<super::EyeStep>)>) {
    for (player, pb) in &players {
        let Some(at) = player.animation(pb.clips[pb.current]).map(|a| a.seek_time()) else { continue };
        let names = playing_names(pb);
        for d in children.iter_descendants(pb.owner) {
            let Ok((mut part, mut mesh, blinks)) = parts.get_mut(d) else { continue };
            let shift = names.iter().find_map(|n| part.block.motions.get(*n))
                // A frame's own time may fall a hair short of it.
                .and_then(|m| m.tracks.get(&part.name).map(|t| t.at(at * m.fps + 0.001)));
            if part.held != shift.is_some() {
                part.held = shift.is_some();
            }
            let want = match shift {
                Some(s) => part.cells.iter().find(|(c, _)| *c == s).map_or(&part.open, |(_, h)| h),
                None if !blinks => &part.open,
                None => continue,
            };
            if mesh.0 != *want {
                mesh.0 = want.clone();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::animation::graph::AnimationNodeIndex;
    use bevy::mesh::VertexAttributeValues;

    #[test]
    fn the_face_systems_run_in_the_game() {
        let registered = include_str!("../main.rs");
        assert!(registered.contains("models::face_scan, models::face_play, models::sleep_eyes"), "the systems are in the app's Update set");
    }

    #[test]
    fn a_key_holds_until_the_next() {
        let (a, b) = (Vec2::new(0., -0.75), Vec2::new(0., -0.5));
        let t = Track(vec![(0., a), (16., b)]);
        assert_eq!((t.at(15.9), t.at(16.0), t.at(40.)), (a, b, b));
        assert_eq!(Track(vec![(4., a)]).at(3.9), Vec2::ZERO);
    }

    /// A model file as the maker writes it: one part of the material Eye, the block saying its Hurt motion shows the cell 0.75 down
    /// the sheet for the first 16 frames of 21.
    fn model() -> Vec<u8> {
        model_of("[[0,0.0,-0.75],[16,0.0,0.0]]")
    }

    fn model_of(keys: &str) -> Vec<u8> {
        let floats: Vec<f32> = vec![0., 0., 0., 1., 0., 0., 0., 1., 0., /* uv */ 0., 0., 0.5, 0., 0., 0.25];
        let bin: Vec<u8> = floats.iter().flat_map(|f| f.to_le_bytes()).collect();
        let json = r#"{"asset":{"version":"2.0"},"scene":0,
          "scenes":[{"nodes":[0],"extras":{"lg_faces":{"version":1,"parts":{"Eye":{"rest":[0,0],"scale":[2,1]}},
            "clips":{"Hurt":{"frames":21,"fps":30,"tracks":{"Eye":KEYS}}}}}}],
          "nodes":[{"mesh":0}],
          "meshes":[{"primitives":[{"attributes":{"POSITION":0,"TEXCOORD_0":1},"material":0}]}],
          "materials":[{"name":"Eye"}],
          "buffers":[{"byteLength":60}],
          "bufferViews":[{"buffer":0,"byteOffset":0,"byteLength":36},{"buffer":0,"byteOffset":36,"byteLength":24}],
          "accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]},
            {"bufferView":1,"componentType":5126,"count":3,"type":"VEC2"}]}"#;
        let mut json = json.replace("KEYS", keys).into_bytes();
        while json.len() % 4 != 0 {
            json.push(b' ');
        }
        let mut glb = b"glTF".to_vec();
        glb.extend(2u32.to_le_bytes());
        glb.extend(((12 + 8 + json.len() + 8 + bin.len()) as u32).to_le_bytes());
        glb.extend((json.len() as u32).to_le_bytes());
        glb.extend(b"JSON");
        glb.extend(json);
        glb.extend((bin.len() as u32).to_le_bytes());
        glb.extend(b"BIN\0");
        glb.extend(bin);
        glb
    }

    fn uvs(app: &App, mesh: &Handle<Mesh>) -> Vec<[f32; 2]> {
        match app.world().resource::<Assets<Mesh>>().get(mesh).and_then(|m| m.attribute(Mesh::ATTRIBUTE_UV_0)) {
            Some(VertexAttributeValues::Float32x2(uv)) => uv.clone(),
            _ => panic!("no picture coordinates"),
        }
    }

    /// `bytes` written to a file and read by the game's own glTF reader into an App that runs the two systems: the app, the model's
    /// root, its face part, and the file's folder (kept for as long as the app reads it).
    fn read(bytes: Vec<u8>) -> (App, Entity, Entity, firered_native_prototype::TestPath) {
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-faces-{}", firered_native_prototype::test_run_id()));
        std::fs::create_dir_all(&dir).expect("the test makes its own folder");
        std::fs::write(dir.join("m.glb"), bytes).expect("the test writes its file");
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin { file_path: dir.to_string_lossy().into(), ..default() }, TransformPlugin, bevy::scene::ScenePlugin, bevy::gltf::GltfPlugin::default()))
            .init_asset::<Mesh>()
            .init_asset::<Image>()
            .init_asset::<StandardMaterial>()
            .register_type::<Transform>()
            .register_type::<GlobalTransform>()
            .register_type::<bevy::transform::components::TransformTreeChanged>()
            .register_type::<Visibility>()
            .register_type::<InheritedVisibility>()
            .register_type::<ViewVisibility>()
            .register_type::<bevy::camera::visibility::VisibilityClass>()
            .register_type::<bevy::camera::primitives::Aabb>()
            .register_type::<Mesh3d>()
            .register_type::<MeshMaterial3d<StandardMaterial>>()
            .register_type::<Name>()
            .register_type::<ChildOf>()
            .register_type::<Children>()
            .register_type::<bevy::gltf::GltfExtras>()
            .register_type::<GltfSceneExtras>()
            .register_type::<GltfMaterialName>()
            .register_type::<bevy::gltf::GltfMeshName>()
            .register_type::<bevy::gltf::GltfMaterialExtras>()
            .add_systems(Update, (face_scan, face_play).chain());
        app.finish();
        app.cleanup();
        let scene: Handle<Scene> = app.world().resource::<AssetServer>().load(bevy::gltf::GltfAssetLabel::Scene(0).from_asset("m.glb"));
        let root = app.world_mut().spawn(SceneRoot(scene.clone())).id();
        let mut part = None;
        for _ in 0..600 {
            app.update();
            let mut found = app.world_mut().query_filtered::<Entity, With<FacePart>>();
            part = found.iter(app.world()).next();
            if part.is_some() {
                break;
            }
            assert!(!matches!(app.world().resource::<AssetServer>().load_state(&scene), bevy::asset::LoadState::Failed(_)), "the file is read");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let part = part.expect("the file's eye part is found");
        (app, root, part, dir)
    }

    /// Every cell a model's motions show has its copy one frame after the model is ready, before any motion has asked for one.
    #[test]
    fn the_copies_are_made_as_the_model_arrives() {
        let (app, _, part, _dir) = read(model_of("[[0,0.0,-0.75],[5,0.0,-0.5],[10,0.0,-0.25],[16,0.0,0.0]]"));
        let face = app.world().get::<FacePart>(part).unwrap();
        assert_eq!(face.cells.len(), 3);
        assert_eq!(app.world().get::<Mesh3d>(part).unwrap().0, face.open);
    }

    /// The real path: the file read by the game's own glTF reader, its scene spawned, the two systems run.
    #[test]
    fn a_motion_s_face_is_shown_on_a_model_read_from_its_file() {
        let (mut app, root, part, _dir) = read(model());
        let cells = app.world().get::<FacePart>(part).unwrap().cells.len();
        assert_eq!(cells, 1, "its copy is made before any motion asks for it");
        let open = app.world().get::<Mesh3d>(part).unwrap().0.clone();
        let mut player = AnimationPlayer::default();
        let clips: [AnimationNodeIndex; 15] = std::array::from_fn(AnimationNodeIndex::new);
        player.play(clips[4]).seek_to(2. / 30.);
        let playback = Playback { owner: root, clips, current: 4, named: Vec::new(), riding: None, phase: 0. };
        let actor = app.world_mut().spawn((player, playback)).id();
        app.update();
        let shown = app.world().get::<Mesh3d>(part).unwrap().0.clone();
        assert_ne!(shown, open);
        assert_eq!(uvs(&app, &shown), uvs(&app, &open).iter().map(|p| [p[0], p[1] - 0.75]).collect::<Vec<_>>());
        // Frame 20: the motion's own eyes are the resting ones again.
        app.world_mut().get_mut::<AnimationPlayer>(actor).unwrap().animation_mut(clips[4]).unwrap().seek_to(20. / 30.);
        app.update();
        assert_eq!(app.world().get::<Mesh3d>(part).unwrap().0, open);
        // Idle keys nothing here: a part left on a cell comes back to rest.
        app.world_mut().get_mut::<Mesh3d>(part).unwrap().0 = shown.clone();
        {
            let mut player = app.world_mut().get_mut::<AnimationPlayer>(actor).unwrap();
            player.stop_all();
            player.play(clips[0]);
        }
        app.world_mut().get_mut::<Playback>(actor).unwrap().current = 0;
        app.update();
        assert_eq!(app.world().get::<Mesh3d>(part).unwrap().0, open);
    }
}
