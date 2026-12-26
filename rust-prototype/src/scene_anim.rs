//! LOOK-scenery-animations, part 2: a Let's Go scene's own material animation (the S.S. Anne deck's sea). The importer
//! (`tools/letsgo/material_anim.py`) writes `<scene>.anim.json` beside the made scene with only the tracks that move, and names it in
//! rooms.json (`scene.anim`). Here the sidecar is read, and one system plays it: time = seconds since the scene instance was ready (`SceneInstanceReady`), at the
//! file's fps, wrapped at its frame count; a texture-slot-1 UV translate (`TexNN_Translate_U/V`, `tex01_U/V`) is written to the
//! animated material's `uv_transform` (the first texture is the one the field material draws from the glTF's base colour).
//! Also played (BUG-96368d14): `Transparent` (the material's alpha, drawn blended while it moves) and `Emissive_Intensity` (how strongly the
//! material's own picture glows: its emissive colour is that strength and its emissive picture the base colour's).
//! Listed in the log and not played: tracks of another texture slot, rotate, scale and colour.

use bevy::gltf::GltfMaterialName;
use bevy::prelude::*;
use std::collections::HashMap;
use std::sync::Arc;

use super::letsgo_material::{FieldMaterial, LgSeen, LgUnswappable};

/// One moving track as the file gives it: kind 2 one value per frame, kind 3 keys (frame, value) read as a straight line between keys.
#[derive(Debug, Clone, PartialEq)]
pub struct Track {
    pub kind: u8,
    pub keys: Vec<(u32, f32)>,
}

impl Track {
    /// The value at `frame` (0 up to the clip's frame count): the file's own value at a key, a per-frame track at its frame, and the straight
    /// line between two keys of a framed one; before the first key the first value, after the last key the last.
    pub fn value(&self, frame: f32) -> f32 {
        let (first, last) = (self.keys[0], self.keys[self.keys.len() - 1]);
        if self.kind == 2 {
            return self.keys[(frame.floor().max(0.) as usize).min(self.keys.len() - 1)].1;
        }
        if frame <= first.0 as f32 {
            return first.1;
        }
        if frame >= last.0 as f32 {
            return last.1;
        }
        let i = self.keys.windows(2).position(|w| frame >= w[0].0 as f32 && frame < w[1].0 as f32).expect("a frame inside the keys");
        let (a, b) = (self.keys[i], self.keys[i + 1]);
        a.1 + (b.1 - a.1) * (frame - a.0 as f32) / (b.0 - a.0) as f32
    }
}

/// The slot-1 UV translate of one material.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MatAnim {
    pub u: Option<Track>,
    pub v: Option<Track>,
    /// `Transparent`: the material's alpha, 0 to 1.
    pub alpha: Option<Track>,
    /// `Emissive_Intensity`: the strength of the glow of the material's own picture.
    pub glow: Option<Track>,
    /// `EmissionColor` and `RimColor`: a track for each of red, green and blue.
    pub emission: Option<[Track; 3]>,
    pub rim: Option<[Track; 3]>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SceneAnimData {
    pub frames: u32,
    pub fps: u32,
    pub materials: HashMap<String, MatAnim>,
    /// (material, track) pairs of the file that are not played (another slot, alpha, glow, rotate, scale, colour).
    pub unplayed: Vec<(String, String)>,
}

impl SceneAnimData {
    /// What a material of the clip looks like `seconds` in: its UV offset, and when it has the tracks its alpha and glow, written to `base`
    /// (alpha: the base colour's alpha, the material blended; glow: the emissive colour that strength, the emissive picture the base colour's).
    /// Returns whether `base` changed.
    pub fn apply(&self, material: &str, seconds: f64, turned: bool, base: &mut StandardMaterial) -> bool {
        let Some(m) = self.materials.get(material) else { return false };
        let frame = ((seconds * self.fps as f64) % self.frames as f64) as f32;
        let before = (base.uv_transform, base.base_color, base.emissive, base.alpha_mode);
        if let Some(offset) = self.offset(material, seconds) {
            base.uv_transform = super::letsgo_material::turned_uv_transform(turned, bevy::math::Affine2::from_translation(offset));
        }
        if let Some(t) = &m.alpha {
            base.base_color = base.base_color.with_alpha(t.value(frame).clamp(0., 1.));
            base.alpha_mode = AlphaMode::Blend;
        }
        if let Some(t) = &m.glow {
            let g = t.value(frame).max(0.);
            base.emissive = LinearRgba::new(g, g, g, 1.);
            if base.emissive_texture.is_none() {
                base.emissive_texture = base.base_color_texture.clone();
            }
        }
        if let Some(c) = &m.emission {
            base.emissive = LinearRgba::new(c[0].value(frame), c[1].value(frame), c[2].value(frame), 1.);
        }
        before != (base.uv_transform, base.base_color, base.emissive, base.alpha_mode)
    }
    /// The rim colour of a material at `seconds`; None where the clip has none.
    pub fn rim(&self, material: &str, seconds: f64) -> Option<Vec3> {
        let c = self.materials.get(material)?.rim.as_ref()?;
        let frame = ((seconds * self.fps as f64) % self.frames as f64) as f32;
        Some(Vec3::new(c[0].value(frame), c[1].value(frame), c[2].value(frame)))
    }
    /// The UV offset of a material at `seconds` since the scene instance was ready; None when the file has nothing of that material.
    pub fn offset(&self, material: &str, seconds: f64) -> Option<Vec2> {
        let m = self.materials.get(material)?;
        let frame = ((seconds * self.fps as f64) % self.frames as f64) as f32;
        // An axis the file has no track for is not moved (the identity offset 0); a fixed track of the file is in the sidecar as one key.
        Some(Vec2::new(m.u.as_ref().map_or(0., |t| t.value(frame)), m.v.as_ref().map_or(0., |t| t.value(frame))))
    }
}

/// Which UV axis of texture slot 1 a track name moves: `Tex01_Translate_U`, `tex01_V` ...; None for every other name.
fn slot_one_uv(name: &str) -> Option<char> {
    let n = name.to_ascii_lowercase();
    let rest = n.strip_prefix("tex01_")?;
    let axis = rest.strip_prefix("translate_").unwrap_or(rest);
    match axis {
        "u" => Some('U'),
        "v" => Some('V'),
        _ => None,
    }
}

/// Reads a sidecar. A file that is not in the layout the importer writes is an error that names the problem.
pub fn parse(text: &str) -> Result<SceneAnimData, String> {
    let v: serde_json::Value = serde_json::from_str(text).map_err(|e| format!("not JSON: {e}"))?;
    let frames = v["frames"].as_u64().filter(|&f| f > 0).ok_or("no frame count")? as u32;
    let fps = v["fps"].as_u64().filter(|&f| f > 0).ok_or("no fps")? as u32;
    let mats = v["materials"].as_object().ok_or("no materials")?;
    let mut out = SceneAnimData { frames, fps, materials: HashMap::new(), unplayed: Vec::new() };
    for (m, tracks) in mats {
        for (name, t) in tracks.as_object().ok_or_else(|| format!("{m}: tracks are not an object"))? {
            let kind = t["kind"].as_u64().filter(|k| (2..=3).contains(k)).ok_or_else(|| format!("{m} {name}: kind {}", t["kind"]))? as u8;
            let lower = name.to_ascii_lowercase();
            if lower == "emissioncolor" || lower == "rimcolor" {
                let mut of: [Vec<(u32, f32)>; 3] = Default::default();
                for k in t["keys"].as_array().ok_or_else(|| format!("{m} {name}: no keys"))? {
                    let f = k[0].as_u64().ok_or_else(|| format!("{m} {name}: a key without a frame"))? as u32;
                    for (i, list) in of.iter_mut().enumerate() {
                        list.push((f, k[1][i].as_f64().ok_or_else(|| format!("{m} {name}: a key without a colour"))? as f32));
                    }
                }
                if of[0].is_empty() {
                    return Err(format!("{m} {name}: no keys"));
                }
                let entry = out.materials.entry(m.clone()).or_default();
                *(if lower == "rimcolor" { &mut entry.rim } else { &mut entry.emission }) = Some(of.map(|keys| Track { kind, keys }));
                continue;
            }
            let axis = match slot_one_uv(name) {
                Some(axis) => axis,
                None if lower == "transparent" => 'A',
                None if lower == "emissive_intensity" => 'G',
                None => {
                    out.unplayed.push((m.clone(), name.clone()));
                    continue;
                }
            };
            let mut keys = Vec::new();
            for k in t["keys"].as_array().ok_or_else(|| format!("{m} {name}: no keys"))? {
                let (f, x) = (k[0].as_u64().ok_or_else(|| format!("{m} {name}: a key without a frame"))?, k[1].as_f64().ok_or_else(|| format!("{m} {name}: a key without a value"))?);
                keys.push((f as u32, x as f32));
            }
            if keys.is_empty() {
                return Err(format!("{m} {name}: no keys"));
            }
            if keys.windows(2).any(|w| w[1].0 < w[0].0) || keys.last().is_some_and(|k| k.0 >= frames) {
                return Err(format!("{m} {name}: keys go back or past the clip's {frames} frames"));
            }
            if kind == 2 && (keys.len() != frames as usize || keys.iter().enumerate().any(|(i, k)| k.0 as usize != i)) {
                return Err(format!("{m} {name}: {} values in a clip of {frames} frames, or a frame not at its place", keys.len()));
            }
            let entry = out.materials.entry(m.clone()).or_default();
            *(match axis {
                'U' => &mut entry.u,
                'V' => &mut entry.v,
                'A' => &mut entry.alpha,
                _ => &mut entry.glow,
            }) = Some(Track { kind, keys });
        }
    }
    Ok(out)
}

/// On a scene's root: the clip, and once the scene instance is ready what it is bound to.
#[derive(Component)]
pub(super) struct SceneAnimRoot {
    pub data: Arc<SceneAnimData>,
    pub bound: Option<Bound>,
    /// The clip's frame 0 as a time of the game's clock, when every instance of the same clip must read one clock (the pieces of a built room:
    /// their drawings share material instances); None: the clip starts when the instance is ready (the deck's one scene).
    pub clock_start: Option<f64>,
}

/// What `ready` bound: the time the instance became ready (the clip's frame 0) and every mesh entity of the instance whose glTF material the
/// clip names, with that material's name.
pub(super) struct Bound {
    pub start: f64,
    pub targets: Vec<(Entity, String)>,
}

/// Binds a clip to the glTF materials of one scene instance (the (entity, material name) pairs of its meshes): every mesh whose material the
/// clip names is a target, and a material the clip names that no mesh has is an error that names it, the clip's frame count and the
/// instance's own material names. Called only once the instance is complete (`ready`), so a missing material is the data's fault.
pub fn bind<'a>(data: &SceneAnimData, meshes: impl Iterator<Item = (Entity, &'a str)>) -> Result<Vec<(Entity, String)>, String> {
    let mut all: Vec<(Entity, &str)> = meshes.collect();
    let targets: Vec<(Entity, String)> = all.iter().filter(|(_, n)| data.materials.contains_key(*n)).map(|(e, n)| (*e, n.to_string())).collect();
    let mut missing: Vec<&String> = data.materials.keys().filter(|m| !targets.iter().any(|(_, n)| n == *m)).collect();
    missing.sort();
    if let Some(m) = missing.first() {
        all.sort_by(|a, b| a.1.cmp(b.1));
        let mut have: Vec<&str> = all.iter().map(|(_, n)| *n).collect();
        have.dedup();
        return Err(format!("the clip moves material {m} and no mesh of the scene instance has it (its meshes' materials: {})", have.join(", ")));
    }
    Ok(targets)
}

/// The scene instance is complete: every node of it exists (`SceneSpawner::instance_is_ready`, bevy_scene 0.17.3 scene_spawner.rs, the moment
/// `SceneInstanceReady` is triggered on the root; the same signal `presentation::settle_scene` and `models::scene_ready` wait for). This is
/// where the clip is bound, and the clip's time starts. A material the clip names that the instance does not have stops the game by name.
pub(super) fn ready(
    event: On<bevy::scene::SceneInstanceReady>,
    time: Res<Time>,
    mut roots: Query<&mut SceneAnimRoot>,
    children: Query<&Children>,
    names: Query<&GltfMaterialName>,
) {
    let root = event.entity;
    let mut r = roots.get_mut(root).unwrap_or_else(|_| panic!("scene animation: SceneInstanceReady on {root:?}, which has no SceneAnimRoot"));
    let meshes = children.iter_descendants(root).filter_map(|e| names.get(e).ok().map(|n| (e, n.0.as_str())));
    let targets = bind(&r.data, meshes).unwrap_or_else(|e| panic!("scene animation {root:?}: {e}"));
    let start = r.clock_start.unwrap_or_else(|| time.elapsed_secs_f64());
    r.bound = Some(Bound { start, targets });
}

/// Where one bound mesh stands: its field material is there, the loader (`letsgo_material::swap`) has not finished it yet, or it finished
/// without making one (it has already logged why).
#[derive(Debug, PartialEq)]
enum Target {
    Play,
    Pending,
    NotField,
}

fn target(has_field_material: bool, loader_done: bool) -> Target {   // loader_done: marked by the loader, or a mesh the loader never reads (no glTF extras)
    match (has_field_material, loader_done) {
        (true, _) => Target::Play,
        (false, false) => Target::Pending,
        (false, true) => Target::NotField,
    }
}

/// One system for every bound scene: each target mesh gets the clip's UV offset at the scene's time written to its field material's
/// `uv_transform`. A target whose field material the loader has not made yet is left for the next frame (the loader marks every mesh it is done
/// with: `LgSeen` or `LgUnswappable`); one it finished without a field material stops the game by name.
pub(super) fn play(
    time: Res<Time>,
    roots: Query<&SceneAnimRoot>,
    meshes: Query<(Option<&MeshMaterial3d<FieldMaterial>>, Has<LgSeen>, Has<LgUnswappable>, Has<bevy::gltf::GltfMaterialExtras>)>,
    mut field: ResMut<Assets<FieldMaterial>>,
) {
    let now = time.elapsed_secs_f64();
    for r in &roots {
        let Some(b) = &r.bound else { continue };
        for (entity, name) in &b.targets {
            let (material, seen, unswappable, has_extras) = meshes.get(*entity).unwrap_or_else(|_| panic!("scene animation: the mesh {entity:?} of material {name} is gone from its scene"));
            match target(material.is_some(), seen || unswappable || !has_extras) {   // `letsgo_material::swap` reads only meshes with extras: one without is never marked
                Target::Pending => continue,
                Target::NotField => panic!("scene animation: the mesh {entity:?} of material {name} was finished by the loader without a field material (see its error above)"),
                Target::Play => {}
            }
            let handle = &material.expect("a Play target has its field material").0;
            let mut wanted = field.get(handle).unwrap_or_else(|| panic!("scene animation: the field material of {name} on {entity:?} is not in Assets<FieldMaterial>")).base.clone();
            if !r.data.materials.contains_key(name) {
                panic!("scene animation: material {name} is bound but not in the clip");
            }
            if super::letsgo_material::own_sheet(field.get(handle).expect("read above")) {
                continue;      // a made world's sheet runs at its own pace (water_rate): a clip would slide it a second time
            }
            let turned = super::letsgo_material::v_turned(field.get(handle).expect("read above"));
            if r.data.apply(name, now - b.start, turned, &mut wanted) {
                field.get_mut(handle).expect("the material was just read").base = wanted;
            }
            if let Some(rim) = r.data.rim(name, now - b.start) {
                if super::letsgo_material::rim_of(field.get(handle).expect("read above")) != rim {
                    super::letsgo_material::set_rim(field.get_mut(handle).expect("the material was just read"), rim);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = r#"{"frames":100,"fps":30,"materials":{
        "wave_com":{"Tex01_Translate_U":{"kind":3,"keys":[[0,0.0],[50,1.0],[99,2.0]]},
                    "Tex02_Translate_U":{"kind":3,"keys":[[0,0.0],[99,1.0]]},"Transparent":{"kind":3,"keys":[[0,0.0],[99,1.0]]}}}}"#;

    fn data() -> SceneAnimData {
        parse(TEXT).unwrap()
    }

    #[test]
    fn the_slot_one_uv_tracks_the_alpha_and_the_glow_are_played_and_the_rest_are_listed() {
        let d = data();
        assert_eq!(d.materials["wave_com"].u.as_ref().unwrap().keys, vec![(0, 0.0), (50, 1.0), (99, 2.0)]);
        assert!(d.materials["wave_com"].v.is_none());
        let mut un = d.unplayed.clone();
        un.sort();
        assert_eq!(un, vec![("wave_com".to_string(), "Tex02_Translate_U".to_string())]);
        assert_eq!(d.materials["wave_com"].alpha.as_ref().unwrap().keys, vec![(0, 0.0), (99, 1.0)], "Transparent is played now");
    }

    /// BUG-96368d14: a screen's `Transparent` track fades its alpha and a lamp's `Emissive_Intensity` track makes it glow, as Let's Go plays them.
    /// A colour of the file's clip is played: the machine's ball glows orange, then cyan (`EmissionColor`), and its rim goes red to teal.
    #[test]
    fn a_colour_track_sets_the_glow_and_the_rim() {
        let d = parse(r#"{"frames":2,"fps":30,"materials":{"ball":{"EmissionColor":{"kind":2,"keys":[[0,[1.0,0.5,0.0]],[1,[0.0,0.5,1.0]]]},
            "RimColor":{"kind":2,"keys":[[0,[0.7,0.1,0.1]],[1,[0.3,0.7,0.6]]]}}}}"#).unwrap();
        let mut base = StandardMaterial::default();
        assert!(d.apply("ball", 0., false, &mut base));
        assert_eq!(base.emissive, LinearRgba::new(1., 0.5, 0., 1.));
        d.apply("ball", 1. / 30., false, &mut base);
        assert_eq!(base.emissive, LinearRgba::new(0., 0.5, 1., 1.));
        assert_eq!((d.rim("ball", 0.), d.rim("ball", 1. / 30.), d.rim("other", 0.)), (Some(Vec3::new(0.7, 0.1, 0.1)), Some(Vec3::new(0.3, 0.7, 0.6)), None));
    }

    #[test]
    fn transparent_fades_the_alpha_and_emissive_intensity_makes_the_picture_glow() {
        let d = parse(r#"{"frames":4,"fps":4,"materials":{"lamp":{"Emissive_Intensity":{"kind":2,"keys":[[0,0.4],[1,0.6],[2,1.0],[3,0.6]]}},"screen":{"Transparent":{"kind":3,"keys":[[0,0.0],[3,1.0]]}}}}"#).unwrap();
        assert!(d.unplayed.is_empty());
        let mut lamp = StandardMaterial { base_color_texture: Some(Handle::default()), ..default() };
        assert!(d.apply("lamp", 0., false, &mut lamp));
        assert_eq!(lamp.emissive, LinearRgba::new(0.4, 0.4, 0.4, 1.), "the glow's strength is the track's value");
        assert_eq!(lamp.emissive_texture, lamp.base_color_texture, "the picture that glows is the material's own");
        assert!(d.apply("lamp", 0.5, false, &mut lamp));
        assert_eq!(lamp.emissive, LinearRgba::new(1., 1., 1., 1.));
        assert_eq!(lamp.alpha_mode, AlphaMode::Opaque, "a glowing lamp is not made see-through");
        let mut screen = StandardMaterial::default();
        assert!(d.apply("screen", 0.5, false, &mut screen));
        assert!((screen.base_color.alpha() - 2. / 3.).abs() < 1e-5, "alpha {}", screen.base_color.alpha());
        assert_eq!(screen.alpha_mode, AlphaMode::Blend, "a fading screen is drawn blended");
        assert_eq!(screen.emissive, StandardMaterial::default().emissive, "no glow track, no glow");
        assert!(!d.apply("screen", 0.5, false, &mut screen), "nothing changed, nothing written");
        assert!(!d.apply("nothing", 0.5, false, &mut screen));
    }

    #[test]
    fn the_plain_texture_names_of_the_sea_are_slot_one_too() {
        assert_eq!(slot_one_uv("tex01_U"), Some('U'));
        assert_eq!(slot_one_uv("Tex01_Translate_V"), Some('V'));
        assert_eq!(slot_one_uv("tex02_U"), None);
        assert_eq!(slot_one_uv("Tex01_Rotate"), None);
    }

    #[test]
    fn a_key_gives_the_files_own_value_and_between_keys_the_straight_line() {
        let t = data().materials["wave_com"].u.clone().unwrap();
        assert_eq!(t.value(0.), 0.);
        assert_eq!(t.value(50.), 1.);
        assert_eq!(t.value(25.), 0.5);
        assert_eq!(t.value(74.5), 1.5);
        assert_eq!(t.value(99.), 2.);
    }

    #[test]
    fn a_v_track_moves_the_second_axis_and_an_absent_axis_stays_at_zero() {
        let d = parse(r#"{"frames":4,"fps":4,"materials":{"sea":{"tex01_V":{"kind":3,"keys":[[0,-3.0],[3,0.0]]}}}}"#).unwrap();
        assert_eq!(d.offset("sea", 0.).unwrap(), Vec2::new(0., -3.));
        assert_eq!(d.offset("sea", 0.25).unwrap(), Vec2::new(0., -2.));
    }

    #[test]
    fn a_per_frame_track_gives_its_value_at_the_frame() {
        let t = Track { kind: 2, keys: vec![(0, 5.), (1, 6.), (2, 7.)] };
        assert_eq!((t.value(0.), t.value(1.9), t.value(2.)), (5., 6., 7.));
    }

    #[test]
    fn the_clip_wraps_to_frame_zero() {
        let d = data();
        // 100 frames at 30 fps: 100 / 30 seconds is the wrap
        assert_eq!(d.offset("wave_com", 0.).unwrap(), Vec2::ZERO);
        assert_eq!(d.offset("wave_com", 100. / 30.).unwrap(), d.offset("wave_com", 0.).unwrap());
        assert_eq!(d.offset("wave_com", 50. / 30. + 100. / 30.).unwrap(), d.offset("wave_com", 50. / 30.).unwrap());
        assert!(d.offset("hull", 1.).is_none());
    }

    #[test]
    fn a_file_off_the_layout_is_named() {
        assert!(parse("{").unwrap_err().starts_with("not JSON"));
        assert_eq!(parse(r#"{"fps":30,"materials":{}}"#).unwrap_err(), "no frame count");
        assert_eq!(parse(r#"{"frames":10,"fps":30,"materials":{"a":{"Tex01_Translate_U":{"kind":1,"keys":[[0,1.0]]}}}}"#).unwrap_err(), "a Tex01_Translate_U: kind 1");
        assert_eq!(parse(r#"{"frames":10,"fps":30,"materials":{"a":{"Tex01_Translate_U":{"kind":3,"keys":[[0,1.0],[10,2.0]]}}}}"#).unwrap_err(),
            "a Tex01_Translate_U: keys go back or past the clip's 10 frames");
        assert_eq!(parse(r#"{"frames":10,"fps":30,"materials":{"a":{"Tex01_Translate_U":{"kind":2,"keys":[[0,1.0],[1,2.0]]}}}}"#).unwrap_err(),
            "a Tex01_Translate_U: 2 values in a clip of 10 frames, or a frame not at its place");
    }

    #[test]
    fn a_clip_binds_to_the_meshes_that_have_its_materials() {
        let d = data();
        let (a, b, c) = (Entity::from_raw_u32(1).unwrap(), Entity::from_raw_u32(2).unwrap(), Entity::from_raw_u32(3).unwrap());
        let got = bind(&d, [(a, "hull"), (b, "wave_com"), (c, "wave_com")].into_iter()).unwrap();
        assert_eq!(got, vec![(b, "wave_com".to_string()), (c, "wave_com".to_string())]);
    }

    #[test]
    fn a_clip_material_no_mesh_has_is_named_with_the_instances_own_materials() {
        let d = data();
        let (a, b) = (Entity::from_raw_u32(1).unwrap(), Entity::from_raw_u32(2).unwrap());
        assert_eq!(
            bind(&d, [(a, "hull"), (b, "deck")].into_iter()).unwrap_err(),
            "the clip moves material wave_com and no mesh of the scene instance has it (its meshes' materials: deck, hull)"
        );
    }

    /// `play` as the game runs it: a world with the time, the field materials, a scene root with its bound mesh.
    fn world_with(has_field_material: bool, extras: bool, seen: bool) -> (World, Entity, Handle<FieldMaterial>) {
        use bevy::gltf::GltfMaterialExtras;
        let mut world = World::new();
        let mut time = Time::<()>::default();
        time.advance_by(std::time::Duration::from_millis(250));
        world.insert_resource(time);
        let mut assets = Assets::<FieldMaterial>::default();
        let handle = assets.add(FieldMaterial { base: StandardMaterial::default(), extension: Default::default() });
        world.insert_resource(assets);
        let mut mesh = world.spawn_empty();
        if has_field_material {
            mesh.insert(MeshMaterial3d(handle.clone()));
        }
        if extras {
            mesh.insert(GltfMaterialExtras { value: "{}".into() });
        }
        if seen {
            mesh.insert(LgSeen);
        }
        let mesh = mesh.id();
        let d = parse(r#"{"frames":4,"fps":4,"materials":{"sea":{"tex01_V":{"kind":3,"keys":[[0,-3.0],[3,0.0]]}}}}"#).unwrap();
        world.spawn(SceneAnimRoot { data: Arc::new(d), clock_start: None, bound: Some(Bound { start: 0., targets: vec![(mesh, "sea".to_string())] }) });
        (world, mesh, handle)
    }

    fn run_play(world: &mut World) {
        use bevy::ecs::system::RunSystemOnce;
        world.run_system_once(play).unwrap();
    }

    #[test]
    fn play_writes_the_clips_offset_to_the_bound_meshs_field_material() {
        let (mut world, _, handle) = world_with(true, true, true);
        run_play(&mut world);
        assert_eq!(world.resource::<Assets<FieldMaterial>>().get(&handle).unwrap().base.uv_transform, bevy::math::Affine2::from_translation(Vec2::new(0., -2.)));
    }

    /// 11. apply: a turned material's moving picture keeps its turn: the shift is in Let's Go's numbers, then the picture is read from the bottom.
    #[test]
    fn a_moving_picture_of_a_turned_material_keeps_its_turn() {
        let d = parse(r#"{"frames":4,"fps":4,"materials":{"m":{"tex01_U":{"kind":3,"keys":[[0,0.5],[3,0.5]]},"tex01_V":{"kind":3,"keys":[[0,0.25],[3,0.25]]}}}}"#).unwrap();
        for (turned, want) in [(true, Vec2::new(0.6, 1.0 - 0.45)), (false, Vec2::new(0.6, 0.45))] {
            let mut m = StandardMaterial::default();
            assert!(d.apply("m", 0.0, turned, &mut m));
            let got = m.uv_transform.transform_point2(Vec2::new(0.1, 0.2));
            assert!((got - want).length() < 1e-5, "turned {turned}: {got:?}");
        }
    }

    /// 12. play: one turned and one unturned material of the same clip are each written with their own transform.
    #[test]
    fn play_keeps_the_turn_of_a_turned_material_and_leaves_an_unturned_one() {
        let (mut world, _, plain) = world_with(true, true, true);
        let (mut world2, _, turned) = world_with(true, true, true);
        *world2.resource_mut::<Assets<FieldMaterial>>().get_mut(&turned).unwrap() = super::super::letsgo_material::turned_material_for_tests();
        run_play(&mut world);
        run_play(&mut world2);
        let shift = bevy::math::Affine2::from_translation(Vec2::new(0., -2.));
        assert_eq!(world.resource::<Assets<FieldMaterial>>().get(&plain).unwrap().base.uv_transform, shift);
        let t = world2.resource::<Assets<FieldMaterial>>().get(&turned).unwrap().base.uv_transform;
        assert!((t.transform_point2(Vec2::new(0.1, 0.2)) - Vec2::new(0.1, 1.0 - (0.2 - 2.0))).length() < 1e-5, "{t:?}");
    }

    #[test]
    fn a_mesh_the_loader_has_not_finished_is_left_for_the_next_frame() {
        let (mut world, _, handle) = world_with(false, true, false);
        run_play(&mut world);
        assert_eq!(world.resource::<Assets<FieldMaterial>>().get(&handle).unwrap().base.uv_transform, StandardMaterial::default().uv_transform);
    }

    #[test]
    #[should_panic(expected = "was finished by the loader without a field material")]
    fn a_mesh_the_loader_finished_without_a_field_material_stops_by_name() {
        let (mut world, _, _) = world_with(false, true, true);
        run_play(&mut world);
    }

    #[test]
    #[should_panic(expected = "was finished by the loader without a field material")]
    fn a_bound_mesh_with_no_gltf_extras_has_no_field_material_and_stops_by_name() {
        let (mut world, _, _) = world_with(false, false, false);
        run_play(&mut world);
    }

    /// `ready` as the game gets it: a real app with Bevy's scene spawner makes a scene whose meshes carry glTF material names; when the
    /// spawner reports the instance ready, the root is bound to exactly the entities of the clip's material.
    #[test]
    fn ready_binds_the_meshes_of_a_scene_the_spawner_made() {
        use bevy::scene::{Scene, SceneRoot, ScenePlugin};
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default(), ScenePlugin));
        app.register_type::<GltfMaterialName>();
        let mut made = World::new();
        made.spawn(GltfMaterialName("hull".into()));
        made.spawn(GltfMaterialName("wave_com".into()));
        made.spawn(GltfMaterialName("wave_com".into()));
        let scene = app.world_mut().resource_mut::<Assets<Scene>>().add(Scene::new(made));
        let root = app.world_mut().spawn((SceneRoot(scene), SceneAnimRoot { data: Arc::new(data()), clock_start: None, bound: None })).observe(ready).id();
        assert!(app.world().get::<SceneAnimRoot>(root).unwrap().bound.is_none(), "nothing is bound before the instance is ready");
        app.update();
        app.update();
        let mut names = app.world_mut().query::<(Entity, &GltfMaterialName)>();
        let mut want: Vec<(Entity, String)> = names.iter(app.world()).filter(|(_, n)| n.0 == "wave_com").map(|(e, n)| (e, n.0.clone())).collect();
        want.sort();
        let bound = app.world().get::<SceneAnimRoot>(root).unwrap().bound.as_ref().expect("the spawner reported the instance ready, so `ready` ran");
        let mut got = bound.targets.clone();
        got.sort();
        assert_eq!(got, want);
    }
}
