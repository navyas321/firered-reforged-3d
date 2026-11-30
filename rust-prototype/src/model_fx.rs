//! Eyes that blink, gas that drifts and flames that move (BL-3122, BL-2931; design EYES-that-blink-and-move.md EB-1 to
//! EB-14 and BL-2931-model-effects.md X-1 to X-6).
//!
//! The import writes with each Pokemon's model the values Let's Go's own animation files hold for these things (tools/letsgo/
//! lg_motion.py): in the scene's extras `lg_motion` the pack's blink (the clip `eye01` and the config's blink order), the eye
//! tracks of each body clip, and the loop clip `loop01` (the gas's and the flames' scroll and step, the puff joints' scale); in
//! each eye material's extras `lg_eye` the two pictures and the numbers. Nothing here is a number typed in for one Pokemon:
//! a blink is the frames of the pack's own states at their own seconds; the gas steps by the pack's own `transU` track and
//! slides by its own translates; a flame scrolls by its own.
//!
//! Each instance of a model gets its own copy of the materials this moves (`attach`), so two Pokemon of one kind never share
//! a blink or a moment of the loop. `drive` sets the values every frame (only when they change); `joints` sets the scale of
//! the puff joints the loop clip scales.
use super::*;
use crate::letsgo_material::{FieldMaterial, LgSeen, LgOwners, F_EYE, F_FLAME_MOVES, KIND_CHAR, KIND_FIRE, KIND_GAS};
/// The importer's bit for the eye picture's slot (t4).
const F_T4: u32 = 16;
use bevy::gltf::{GltfMaterialExtras, GltfMaterialName, GltfMeshName, GltfSceneExtras};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

// ---------------------------------------------------------------------------------------------------------------
// Tracks and the data read from `lg_motion`
// ---------------------------------------------------------------------------------------------------------------

/// A numeric track as the file stores it: keys of (frame, value), in frames of the clip.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Track(pub Vec<(f32, f32)>);

impl Track {
    fn read(v: &serde_json::Value) -> Option<Track> {
        let keys: Vec<(f32, f32)> = v["keys"].as_array()?.iter().filter_map(|k| Some((k[0].as_f64()? as f32, k[1].as_f64()? as f32))).collect();
        (!keys.is_empty()).then_some(Track(keys))
    }

    /// The value at `frame`: held at the first and last key, between keys either linear (`hold` false) or held at the
    /// earlier key (`hold` true: a stepped track, whose step is two keys a frame apart; read as a step it changes at the
    /// later key's frame).
    pub(super) fn at(&self, frame: f32, hold: bool) -> f32 {
        let k = &self.0;
        if frame <= k[0].0 {
            return k[0].1;
        }
        let i = k.partition_point(|key| key.0 <= frame);
        if i >= k.len() {
            return k[k.len() - 1].1;
        }
        let (a, b) = (k[i - 1], k[i]);
        if hold || b.0 <= a.0 {
            a.1
        } else {
            a.1 + (b.1 - a.1) * (frame - a.0) / (b.0 - a.0)
        }
    }
}

/// The four values an eye material's tracks may change (EB-1): the frame's translate and the iris's.
pub(super) const EYE_VALUES: [&str; 4] = ["ColorUVTranslateU", "ColorUVTranslateV", "Layer1UVTranslateU", "Layer1UVTranslateV"];

/// One eye material's values, each None where the data does not set it.
type EyeValues = [Option<f32>; 4];

/// One state of the pack's blink: how long it lasts and the values it sets, per material.
#[derive(Clone, Debug)]
pub(super) struct BlinkStep {
    pub seconds: f32,
    pub values: HashMap<String, EyeValues>,
}

/// A body clip's own eye tracks (EB-5, EB-7): per material, per value.
#[derive(Clone, Debug, Default)]
pub(super) struct ClipEyes {
    pub frames: f32,
    pub fps: f32,
    pub tracks: HashMap<String, [Option<Track>; 4]>,
}

/// The loop clip `loop01` (BL-2931 E4).
#[derive(Clone, Debug, Default)]
pub(super) struct Loop {
    pub frames: f32,
    pub fps: f32,
    /// Per material name, per value name.
    pub materials: HashMap<String, HashMap<String, Track>>,
    /// Per joint name, its scale keys.
    pub joint_scale: HashMap<String, Vec<(f32, [f32; 3])>>,
    /// Meshes the loop clip holds hidden for its whole length (a fixed visibility flag of 0).
    pub hidden: HashSet<String>,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Motion {
    pub pack: String,
    /// The eye materials the config's eye layer may change; the only ones that blink or move (EB-3).
    pub eyes: HashSet<String>,
    pub blink: Vec<BlinkStep>,
    pub clips: HashMap<String, ClipEyes>,
    pub loop_clip: Option<Loop>,
    /// Per body clip, the meshes it holds hidden (a fixed visibility flag of 0 in the clip's own file): Koffing's and
    /// Weezing's first gas is hidden in every clip, Koffing's second one in its attack.
    pub clip_hidden: HashMap<String, HashSet<String>>,
}

impl Motion {
    /// Reads a scene's `lg_motion` extras; None when the model has none (a person, an older import).
    pub(super) fn read(extras: &str) -> Option<Motion> {
        let root: serde_json::Value = serde_json::from_str(extras).ok()?;
        let m = &root["lg_motion"];
        if !m.is_object() {
            return None;
        }
        let eyes: HashSet<String> = m["eye_layer"].as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();
        let values_of = |v: &serde_json::Value| -> HashMap<String, EyeValues> {
            let mut out = HashMap::new();
            for (mat, vals) in v.as_object().into_iter().flatten() {
                let mut ev: EyeValues = [None; 4];
                for (i, name) in EYE_VALUES.iter().enumerate() {
                    ev[i] = vals[name].as_f64().map(|x| x as f32);
                }
                out.insert(mat.clone(), ev);
            }
            out
        };
        let blink = m["blink"]["blink"]
            .as_array()
            .map(|steps| steps.iter().map(|s| BlinkStep { seconds: s["seconds"].as_f64().unwrap_or(0.) as f32, values: values_of(&s["values"]) }).collect())
            .unwrap_or_default();
        let mut clips = HashMap::new();
        for (name, c) in m["clips"].as_object().into_iter().flatten() {
            let mut ce = ClipEyes { frames: c["frames"].as_f64().unwrap_or(0.) as f32, fps: c["fps"].as_f64().unwrap_or(30.) as f32, tracks: HashMap::new() };
            for (mat, vals) in c["tracks"].as_object().into_iter().flatten() {
                let mut t: [Option<Track>; 4] = Default::default();
                for (i, vn) in EYE_VALUES.iter().enumerate() {
                    t[i] = Track::read(&vals[vn]);
                }
                if t.iter().any(Option::is_some) {
                    ce.tracks.insert(mat.clone(), t);
                }
            }
            if !ce.tracks.is_empty() {
                clips.insert(name.clone(), ce);
            }
        }
        let loop_clip = m["loop"].as_object().and_then(|_| {
            let l = &m["loop"];
            let mut out = Loop { frames: l["frames"].as_f64()? as f32, fps: l["fps"].as_f64().unwrap_or(30.) as f32, ..Default::default() };
            for (mat, vals) in l["materials"].as_object().into_iter().flatten() {
                let tracks: HashMap<String, Track> = vals.as_object().into_iter().flatten().filter_map(|(k, v)| Some((k.clone(), Track::read(v)?))).collect();
                if !tracks.is_empty() {
                    out.materials.insert(mat.clone(), tracks);
                }
            }
            for (joint, tr) in l["joints"].as_object().into_iter().flatten() {
                let keys: Vec<(f32, [f32; 3])> = tr["scale"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|k| {
                        let v = k[1].as_array()?;
                        Some((k[0].as_f64()? as f32, [v.first()?.as_f64()? as f32, v.get(1)?.as_f64()? as f32, v.get(2)?.as_f64()? as f32]))
                    })
                    .collect();
                if !keys.is_empty() {
                    out.joint_scale.insert(joint.clone(), keys);
                }
            }
            // A clip layer drives only what the pack's config mask lists for it (ruled): the loop layer's mask lists material
            // values and joints, so visibility is read from the loop clip only if its mask ever lists any.
            let lists_visibility = l["mask"]["visibility"].as_array().is_some_and(|a| !a.is_empty());
            for (mesh, tr) in l["visibility"].as_object().into_iter().flatten().filter(|_| lists_visibility) {
                if tr["kind"].as_u64() == Some(1) && tr["keys"][0][1].as_i64() == Some(0) {
                    out.hidden.insert(mesh.clone());
                }
            }
            (out.frames > 0. && (!out.materials.is_empty() || !out.joint_scale.is_empty())).then_some(out)
        });
        let mut clip_hidden: HashMap<String, HashSet<String>> = HashMap::new();
        for (clip, meshes) in m["loop"]["body_clip_visibility"].as_object().into_iter().flatten() {
            for (mesh, tr) in meshes.as_object().into_iter().flatten() {
                if tr["kind"].as_u64() == Some(1) && tr["keys"][0][1].as_i64() == Some(0) {
                    clip_hidden.entry(clip.clone()).or_default().insert(mesh.clone());
                }
            }
        }
        Some(Motion { pack: m["pack"].as_str().unwrap_or("").to_string(), eyes, blink, clips, loop_clip, clip_hidden })
    }

    /// Whether this model's eyes blink: it has an eye layer and the pack's blink states (EB-3). A model with an eye material
    /// but no eye layer, or none, keeps today's look.
    pub(super) fn blinks(&self) -> bool {
        !self.eyes.is_empty() && !self.blink.is_empty()
    }

    /// The seconds one blink lasts, as the pack's own states add up.
    pub(super) fn blink_seconds(&self) -> f32 {
        self.blink.iter().map(|s| s.seconds).sum()
    }
}

// ---------------------------------------------------------------------------------------------------------------
// The blink's clock (EB-4)
// ---------------------------------------------------------------------------------------------------------------

/// A small deterministic generator (SplitMix64) so a blink's timing can be tested on a clock the test drives.
#[derive(Clone, Debug)]
pub(super) struct Rng(u64);

impl Rng {
    pub(super) fn new(seed: u64) -> Self {
        Rng(seed ^ 0x9E37_79B9_7F4A_7C15)
    }
    pub(super) fn next_f32(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        ((z >> 40) as f32) / ((1u64 << 24) as f32)
    }
}

/// Blinks come 2 to 6 seconds after the last one; one in six is a double (a second blink a moment after the first).
/// The files do not say when a blink is fired; these are ordinary values for drawn characters (EB-4, A-151).
pub(super) const BLINK_GAP: (f32, f32) = (2.0, 6.0);
pub(super) const DOUBLE_ONE_IN: f32 = 6.0;
/// The pause between the two blinks of a double.
pub(super) const DOUBLE_PAUSE: (f32, f32) = (0.12, 0.3);

#[derive(Clone, Debug)]
pub(super) struct BlinkClock {
    rng: Rng,
    next_at: f32,
    started: Option<f32>,
    /// The blink running is the first of a double: the next comes after a short pause.
    first_of_double: bool,
    /// The blink about to start is the second of a double (never itself the start of another).
    second_due: bool,
}

impl BlinkClock {
    /// `now` is the clock's time when the model appears: its first blink comes within the usual gap, at a moment of its own.
    pub(super) fn new(seed: u64, now: f32) -> Self {
        let mut rng = Rng::new(seed);
        let first = BLINK_GAP.0 + (BLINK_GAP.1 - BLINK_GAP.0) * rng.next_f32();
        BlinkClock { rng, next_at: now + first, started: None, first_of_double: false, second_due: false }
    }

    /// Seconds into the running blink at `now`, or None while the eyes are open. `total` is the blink's length; `allowed`
    /// is false while the playing clip holds an eye frame other than the open one (EB-6): no blink starts and a running
    /// one ends at once.
    pub(super) fn step(&mut self, now: f32, total: f32, allowed: bool) -> Option<f32> {
        if !allowed {
            self.started = None;
            self.first_of_double = false;
            self.second_due = false;
            self.next_at = self.next_at.max(now);
            return None;
        }
        if let Some(s) = self.started {
            if now - s < total {
                return Some(now - s);
            }
            self.started = None;
            let gap = if self.first_of_double { DOUBLE_PAUSE } else { BLINK_GAP };
            self.second_due = self.first_of_double;
            self.first_of_double = false;
            self.next_at = now + gap.0 + (gap.1 - gap.0) * self.rng.next_f32();
        }
        if now >= self.next_at {
            self.first_of_double = !self.second_due && self.rng.next_f32() < 1.0 / DOUBLE_ONE_IN;
            self.second_due = false;
            self.started = Some(now);
            return Some(0.0);
        }
        None
    }
}

// ---------------------------------------------------------------------------------------------------------------
// What a moment of the eyes, the gas and the flames is (pure: tested on a clock a test drives)
// ---------------------------------------------------------------------------------------------------------------

/// The four values of one eye material at a moment. Order of precedence: the rest values (the numbers of the material); the
/// pack's own blink state while a blink runs; the playing clip's own tracks (EB-5, EB-7), which win where they set a value.
pub(super) fn eye_values(rest: [f32; 4], blink: Option<&EyeValues>, clip: Option<(&[Option<Track>; 4], f32)>) -> [f32; 4] {
    let mut v = rest;
    if let Some(b) = blink {
        for i in 0..4 {
            if let Some(x) = b[i] {
                v[i] = x;
            }
        }
    }
    if let Some((tracks, frame)) = clip {
        for i in 0..4 {
            if let Some(t) = &tracks[i] {
                v[i] = t.at(frame, false);
            }
        }
    }
    v
}

/// EB-6: whether the clip holds this eye's frame at something other than the open one at this moment.
pub(super) fn clip_holds_frame(rest: [f32; 4], tracks: &[Option<Track>; 4], frame: f32) -> bool {
    (0..2).any(|i| tracks[i].as_ref().is_some_and(|t| (t.at(frame, false) - rest[i]).abs() > 1e-4))
}

/// The state of the blink `seconds` into it (the pack's states, each for its own seconds, in the pack's order).
pub(super) fn blink_state(steps: &[BlinkStep], seconds: f32) -> Option<&BlinkStep> {
    let mut t = 0.0;
    for s in steps {
        t += s.seconds;
        if seconds < t {
            return Some(s);
        }
    }
    steps.last()
}

/// The frame of a loop or clip `fps` frames a second, `seconds` in, wrapping at `frames`.
pub(super) fn loop_frame(seconds: f32, fps: f32, frames: f32) -> f32 {
    if frames <= 0. {
        return 0.;
    }
    (seconds * fps).rem_euclid(frames)
}

/// The gas's two values at a loop frame: the mask's translate (u, v) read as the pack steps it (held, one cell at a time) and
/// the fill's two layers' translates (read smoothly); a value the loop does not set stays at `rest`.
pub(super) fn gas_values(l: &Loop, mask: &str, fill: &str, frame: f32, rest: (Vec4, Vec4)) -> (Vec4, Vec4) {
    let get = |mat: &str, name: &str, hold: bool, d: f32| l.materials.get(mat).and_then(|m| m.get(name)).map_or(d, |t| t.at(frame, hold));
    let a = Vec4::new(get(mask, "transU", true, rest.0.x), get(mask, "transV", true, rest.0.y), 0., 0.);
    let b = Vec4::new(
        get(fill, "Blend0UVTranslateU", false, rest.1.x),
        get(fill, "Blend0UVTranslateV", false, rest.1.y),
        get(fill, "Blend1UVTranslateU", false, rest.1.z),
        get(fill, "Blend1UVTranslateV", false, rest.1.w),
    );
    (a, b)
}

/// A flame's picture offsets at a loop frame: the change since the clip's first frame of the fill's two layers' translates.
pub(super) fn flame_offsets(l: &Loop, fill: &str, frame: f32) -> Vec4 {
    let get = |name: &str| l.materials.get(fill).and_then(|m| m.get(name)).map_or(0., |t| t.at(frame, false) - t.at(0., false));
    Vec4::new(get("Blend0UVTranslateU"), get("Blend0UVTranslateV"), get("Blend1UVTranslateU"), get("Blend1UVTranslateV"))
}

/// A joint's scale at a loop frame, read smoothly between the pack's keys.
pub(super) fn joint_scale(keys: &[(f32, [f32; 3])], frame: f32) -> Vec3 {
    if frame <= keys[0].0 {
        return Vec3::from(keys[0].1);
    }
    let i = keys.partition_point(|k| k.0 <= frame);
    if i >= keys.len() {
        return Vec3::from(keys[keys.len() - 1].1);
    }
    let (a, b) = (keys[i - 1], keys[i]);
    let t = if b.0 > a.0 { (frame - a.0) / (b.0 - a.0) } else { 0. };
    Vec3::from(a.1).lerp(Vec3::from(b.1), t)
}

// ---------------------------------------------------------------------------------------------------------------
// The systems
// ---------------------------------------------------------------------------------------------------------------

enum PartKind {
    /// An eye material: its rest values (frame translate u, v, iris translate u, v).
    Eye { rest: [f32; 4] },
    /// A gas mesh's material: the fill material that goes with it, and where the model rests.
    Gas { fill: String, rest: (Vec4, Vec4) },
    /// A flame's material.
    Flame,
}

struct Part {
    handle: Handle<FieldMaterial>,
    /// The material's name in the pack.
    name: String,
    kind: PartKind,
    /// The first values set are logged once (what the pictures were made with).
    logged: std::sync::atomic::AtomicBool,
}

/// A model whose eyes, gas or flames the game moves.
#[derive(Component)]
pub(super) struct Fx {
    motion: Arc<Motion>,
    parts: Vec<Part>,
    joints: Vec<(Entity, String)>,
    /// The gas meshes (entity, the pack's mesh name), shown or hidden by the clip playing.
    gas_meshes: Vec<(Entity, String)>,
    blink: BlinkClock,
    /// Where in the loop this instance starts, so two of a kind are never in step.
    phase: f32,
}

/// A model with nothing to move (a person, an import from before the data).
#[derive(Component)]
pub(super) struct FxNone;

/// Hidden switches for the pictures (test only): `--fx off` draws every model as before this change (baked eyes, no gas, still
/// flames); `--fx-eyes open|shut` holds every blink at the open eye or at the pack's deepest blink state; `--fx-loop <frame>`
/// holds the gas and flames at that frame of the pack's loop.
#[derive(Resource, Default, Clone, Debug)]
pub(super) struct FxTest {
    pub off: bool,
    pub shut: Option<bool>,
    pub loop_frame: Option<f32>,
}

impl FxTest {
    pub(super) fn from_args(args: &[String]) -> Self {
        let after = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).map(String::as_str);
        FxTest {
            off: after("--fx") == Some("off"),
            shut: after("--fx-eyes").map(|v| v == "shut"),
            loop_frame: after("--fx-loop").and_then(|v| v.parse().ok()),
        }
    }
}

/// The blink state furthest from the open eye (the pack's deepest: its shut frame).
pub(super) fn deepest_state<'a>(steps: &'a [BlinkStep], rest: &HashMap<String, [f32; 4]>) -> Option<&'a BlinkStep> {
    let depth = |s: &BlinkStep| s.values.iter().map(|(m, v)| rest.get(m).map_or(0., |r| (0..2).map(|i| v[i].map_or(0., |x| (x - r[i]).abs())).sum::<f32>())).sum::<f32>();
    steps.iter().max_by(|a, b| depth(a).total_cmp(&depth(b)))
}

/// The models' parsed data, one per distinct `lg_motion` text.
#[derive(Resource, Default)]
pub(super) struct FxCache(HashMap<u64, Option<Arc<Motion>>>);

const CLIP_NAMES: [&str; 6] = models::MOTIONS;

fn seed_of(e: Entity, pack: &str) -> u64 {
    let mut h = e.to_bits() ^ 0xA5A5_5A5A_1234_8765;
    for b in pack.bytes() {
        h = h.wrapping_mul(0x100_0000_01B3) ^ b as u64;
    }
    h
}

fn text_key(text: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    h.finish()
}

#[allow(clippy::too_many_arguments)]
pub(super) fn attach(
    mut c: Commands,
    time: Res<Time>,
    test: Res<FxTest>,
    roots: Query<(Entity, &models::Character), (Without<Fx>, Without<FxNone>)>,
    children: Query<&Children>,
    scene_extras: Query<&GltfSceneExtras>,
    meshes: Query<(&MeshMaterial3d<FieldMaterial>, Option<&GltfMaterialName>, Option<&GltfMaterialExtras>, Option<&GltfMeshName>)>,
    pending: Query<(), (With<GltfMaterialExtras>, Without<LgSeen>)>,
    names: Query<&Name>,
    mut field: ResMut<Assets<FieldMaterial>>,
    mut owners: ResMut<LgOwners>,
    mut cache: ResMut<FxCache>,
) {
    for (root, ch) in &roots {
        if !ch.ready {
            continue;
        }
        let all: Vec<Entity> = std::iter::once(root).chain(children.iter_descendants(root)).collect();
        // Wait until every material of the model has been moved onto the game's own (letsgo_material::swap).
        if all.iter().any(|e| pending.contains(*e)) {
            continue;
        }
        let Some(extras) = all.iter().find_map(|e| scene_extras.get(*e).ok()) else {
            c.entity(root).insert(FxNone);
            continue;
        };
        if test.off {
            // As before this change: nothing moves and the gas is not drawn.
            for e in &all {
                if meshes.get(*e).is_ok_and(|(h, _, _, _)| field.get(&h.0).is_some_and(|m| m.extension.p.kind == KIND_GAS)) {
                    c.entity(*e).insert(Visibility::Hidden);
                }
            }
            c.entity(root).insert(FxNone);
            continue;
        }
        let key = text_key(&extras.value);
        let motion = cache.0.entry(key).or_insert_with(|| Motion::read(&extras.value).map(Arc::new)).clone();
        let Some(motion) = motion else {
            c.entity(root).insert(FxNone);
            continue;
        };
        let mut parts: Vec<Part> = Vec::new();
        let mut gas_meshes: Vec<(Entity, String)> = Vec::new();
        for e in &all {
            let Ok((handle, name, mat_extras, mesh_name)) = meshes.get(*e) else { continue };
            let Some(name) = name.map(|n| n.0.clone()) else { continue };
            if let (Some(mn), Ok((h, ..))) = (mesh_name, meshes.get(*e)) {
                if field.get(&h.0).is_some_and(|m| m.extension.p.kind == KIND_GAS) {
                    gas_meshes.push((*e, mn.0.clone()));
                }
            }
            // This material is already the instance's own copy (a second mesh of one material).
            if let Some(p) = parts.iter().find(|p| p.name == name) {
                c.entity(*e).insert(MeshMaterial3d(p.handle.clone()));
                continue;
            }
            let Some(m) = field.get(&handle.0) else { continue };
            let (kind, flags) = (m.extension.p.kind, m.extension.p.flags);
            let part = if kind == KIND_CHAR && motion.blinks() && motion.eyes.contains(&name) && flags & F_T4 != 0 {
                let p = &m.extension.p;
                Some((PartKind::Eye { rest: [p.eye_origin.z, p.eye_origin.w, p.eye_cur.z, p.eye_cur.w] }, F_EYE))
            } else if kind == KIND_GAS && motion.loop_clip.is_some() {
                let fill = mat_extras
                    .and_then(|x| serde_json::from_str::<serde_json::Value>(&x.value).ok())
                    .and_then(|j| j["lg"]["fill"].as_str().map(str::to_string))
                    .unwrap_or_default();
                Some((PartKind::Gas { fill, rest: (m.extension.p.fx_a, m.extension.p.fx_b) }, 0))
            } else if kind == KIND_FIRE && motion.loop_clip.as_ref().is_some_and(|l| l.materials.contains_key(&name)) {
                Some((PartKind::Flame, F_FLAME_MOVES))
            } else {
                None
            };
            let Some((kind, set)) = part else { continue };
            let Some(h) = crate::letsgo_material::instance(&mut field, &mut owners, &handle.0, set) else { continue };
            parts.push(Part { handle: h.clone(), name, kind, logged: std::sync::atomic::AtomicBool::new(false) });
            c.entity(*e).insert(MeshMaterial3d(h));
        }
        let mut joints = Vec::new();
        if let Some(l) = &motion.loop_clip {
            for e in &all {
                if let Ok(n) = names.get(*e) {
                    if l.joint_scale.contains_key(n.as_str()) {
                        joints.push((*e, n.to_string()));
                    }
                }
            }
        }
        eprintln!(
            "[model-fx] {}: {:?} at {:.2} s: {} eye part(s), {} gas/flame part(s), {} joint(s), blinks {}",
            motion.pack,
            root,
            time.elapsed_secs(),
            parts.iter().filter(|p| matches!(p.kind, PartKind::Eye { .. })).count(),
            parts.iter().filter(|p| !matches!(p.kind, PartKind::Eye { .. })).count(),
            joints.len(),
            motion.blinks()
        );
        let seed = seed_of(root, &motion.pack);
        let phase = Rng::new(seed ^ 7).next_f32() * motion.loop_clip.as_ref().map_or(0., |l| l.frames / l.fps.max(1.));
        c.entity(root).insert(Fx { motion, parts, joints, gas_meshes, blink: BlinkClock::new(seed, time.elapsed_secs()), phase });
    }
}

/// Sets every moving material's values for this moment, each only when it changes.
pub(super) fn drive(
    time: Res<Time>,
    test: Res<FxTest>,
    mut field: ResMut<Assets<FieldMaterial>>,
    mut fx: Query<(Entity, &mut Fx, &Visibility)>,
    playing: Query<(&AnimationPlayer, &models::Playback)>,
) {
    let now = time.elapsed_secs();
    let clips: HashMap<Entity, (usize, f32)> = playing.iter().map(|(p, pb)| pb.playing(p)).map(|(e, i, t)| (e, (i, t))).collect();
    for (e, mut fx, vis) in &mut fx {
        if *vis == Visibility::Hidden {
            continue;
        }
        let fx = &mut *fx;
        let motion = fx.motion.clone();
        // The playing clip's own eye tracks (EB-5), where the pack has them for this clip.
        let clip = clips.get(&e).and_then(|(i, t)| {
            let name = CLIP_NAMES[(*i).min(5)];
            let ce = motion.clips.get(name).or_else(|| (*i == 0).then(|| motion.clips.get("FieldIdle")).flatten())?;
            let frame = if *i < 3 { loop_frame(*t, ce.fps, ce.frames) } else { (*t * ce.fps).min((ce.frames - 1.).max(0.)) };
            Some((ce, frame))
        });
        // EB-6: no blink while the clip holds an eye at something other than open.
        let held = clip.is_some_and(|(ce, frame)| {
            fx.parts.iter().any(|p| match (&p.kind, ce.tracks.get(&p.name)) {
                (PartKind::Eye { rest }, Some(t)) => clip_holds_frame(*rest, t, frame),
                _ => false,
            })
        });
        let total = motion.blink_seconds();
        let blink_at = if motion.blinks() { fx.blink.step(now, total, !held) } else { None };
        let mut blink_values = blink_at.and_then(|s| blink_state(&motion.blink, s));
        if let Some(shut) = test.shut {
            let rest: HashMap<String, [f32; 4]> = fx.parts.iter().filter_map(|p| if let PartKind::Eye { rest } = &p.kind { Some((p.name.clone(), *rest)) } else { None }).collect();
            blink_values = if shut { deepest_state(&motion.blink, &rest) } else { None };
        }
        let lframe = motion.loop_clip.as_ref().map(|l| test.loop_frame.unwrap_or_else(|| loop_frame(now + fx.phase, l.fps, l.frames)));
        for part in &fx.parts {
            let (mut want_cur, mut want_a, mut want_b) = (None, None, None);
            match &part.kind {
                PartKind::Eye { rest } => {
                    let tracks = clip.and_then(|(ce, frame)| ce.tracks.get(&part.name).map(|t| (t, frame)));
                    let v = eye_values(*rest, blink_values.and_then(|b| b.values.get(&part.name)), tracks);
                    want_cur = Some(Vec4::new(v[0], v[1], v[2], v[3]));
                }
                PartKind::Gas { fill, rest } => {
                    if let (Some(l), Some(f)) = (&motion.loop_clip, lframe) {
                        let (a, b) = gas_values(l, &part.name, fill, f, *rest);
                        want_a = Some(a);
                        want_b = Some(b);
                    }
                }
                PartKind::Flame => {
                    if let (Some(l), Some(f)) = (&motion.loop_clip, lframe) {
                        want_a = Some(flame_offsets(l, &part.name, f));
                    }
                }
            }
            let Some(m) = field.get(&part.handle) else { continue };
            let p = &m.extension.p;
            let changed = want_cur.is_some_and(|v| v != p.eye_cur) || want_a.is_some_and(|v| v != p.fx_a) || want_b.is_some_and(|v| v != p.fx_b);
            if !changed {
                continue;
            }
            if !part.logged.swap(true, std::sync::atomic::Ordering::Relaxed) {
                eprintln!("[model-fx] {} first values at {:.2} s: eye {:?} a {:?} b {:?}", part.name, now, want_cur, want_a, want_b);
            }
            if let Some(m) = field.get_mut(&part.handle) {
                let p = &mut m.extension.p;
                if let Some(v) = want_cur {
                    p.eye_cur = v;
                }
                if let Some(v) = want_a {
                    p.fx_a = v;
                }
                if let Some(v) = want_b {
                    p.fx_b = v;
                }
            }
        }
    }
}

/// A gas mesh the clip playing holds hidden is hidden (the pack's own fixed visibility flags, per body clip and in the loop):
/// Koffing's and Weezing's first gas is never drawn, Koffing's second is not in its attack. A keyed visibility track of
/// the loop clip (Weezing's second gas) is not applied: the config's mask for the loop layer does not list visibility.
pub(super) fn gas_visibility(
    test: Res<FxTest>,
    fx: Query<(Entity, &Fx)>,
    playing: Query<(&AnimationPlayer, &models::Playback)>,
    mut vis: Query<&mut Visibility>,
) {
    if test.off {
        return;
    }
    let clips: HashMap<Entity, usize> = playing.iter().map(|(p, pb)| pb.playing(p)).map(|(e, i, _)| (e, i)).collect();
    for (e, fx) in &fx {
        let name = CLIP_NAMES[clips.get(&e).copied().unwrap_or(0).min(5)];
        for (mesh_entity, mesh) in &fx.gas_meshes {
            let hidden = fx.motion.loop_clip.as_ref().is_some_and(|l| l.hidden.contains(mesh)) || fx.motion.clip_hidden.get(name).is_some_and(|h| h.contains(mesh));
            let want = if hidden { Visibility::Hidden } else { Visibility::Inherited };
            if let Ok(mut v) = vis.get_mut(*mesh_entity) {
                if *v != want {
                    *v = want;
                }
            }
        }
    }
}

/// The puff joints the loop clip scales (Koffing's and Weezing's feelers): their scale is the pack's own, in the clip's own
/// time, set after the body clip has posed the joints (the loop layer overrides them, as Let's Go's config says).
pub(super) fn joints(time: Res<Time>, test: Res<FxTest>, fx: Query<&Fx>, mut transforms: Query<&mut Transform>) {
    let now = time.elapsed_secs();
    for fx in &fx {
        let Some(l) = &fx.motion.loop_clip else { continue };
        let frame = test.loop_frame.unwrap_or_else(|| loop_frame(now + fx.phase, l.fps, l.frames));
        for (e, name) in &fx.joints {
            if let (Ok(mut t), Some(keys)) = (transforms.get_mut(*e), l.joint_scale.get(name)) {
                t.scale = joint_scale(keys, frame);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(keys: &[(f32, f32)]) -> Track {
        Track(keys.to_vec())
    }

    #[test]
    fn a_track_is_read_linear_or_held() {
        let t = track(&[(0., 0.), (4., -0.125), (5., -0.25)]);
        assert_eq!(t.at(-1., false), 0.);
        assert_eq!(t.at(2., false), -0.0625);
        // Held (a stepped track): the earlier key's value until the later key's frame.
        assert_eq!(t.at(3.9, true), 0.);
        assert_eq!(t.at(4., true), -0.125);
        assert_eq!(t.at(100., true), -0.25);
        assert_eq!(t.at(100., false), -0.25);
    }

    fn steps() -> Vec<BlinkStep> {
        let v = |x: f32| HashMap::from([("Eye".to_string(), [Some(1.), Some(x), None, None])]);
        vec![
            BlinkStep { seconds: 0.0267, values: v(0.) },
            BlinkStep { seconds: 0.0667, values: v(0.5) },
            BlinkStep { seconds: 0.0333, values: v(0.25) },
            BlinkStep { seconds: 0.0267, values: v(0.) },
        ]
    }

    #[test]
    fn a_blink_plays_the_packs_states_in_order_for_their_own_seconds() {
        let s = steps();
        let at = |t: f32| blink_state(&s, t).unwrap().values["Eye"][1].unwrap();
        assert_eq!([at(0.0), at(0.03), at(0.1), at(0.14), at(5.0)], [0., 0.5, 0.25, 0., 0.]);
    }

    /// Runs a clock for `secs` at `fps` and returns the starts of the blinks seen.
    fn blink_starts(seed: u64, secs: f32, fps: f32, total: f32, allowed: impl Fn(f32) -> bool) -> Vec<f32> {
        let mut clock = BlinkClock::new(seed, 0.);
        let (mut starts, mut was) = (vec![], false);
        let mut t = 0.;
        while t < secs {
            let on = clock.step(t, total, allowed(t));
            if on.is_some() && !was {
                starts.push(t);
            }
            was = on.is_some();
            t += 1. / fps;
        }
        starts
    }

    #[test]
    fn blinks_come_two_to_six_seconds_apart_and_one_in_six_is_a_double() {
        let total = 0.153;
        let starts = blink_starts(11, 20000., 60., total, |_| true);
        let mut gaps: Vec<f32> = starts.windows(2).map(|w| w[1] - w[0] - total).collect();
        // A double's second blink follows its first after a short pause; every other gap is 2 to 6 seconds.
        let doubles = gaps.iter().filter(|g| **g < 1.0).count();
        gaps.retain(|g| *g >= 1.0);
        let range = gaps.iter().cloned().fold((9., 0.), |a: (f32, f32), g| (a.0.min(g), a.1.max(g)));
        assert!(range.0 >= 2.0 - 0.03 && range.1 <= 6.0 + 0.03, "{range:?}");
        let groups = gaps.len() + 1;
        let share = doubles as f32 / groups as f32;
        assert!((share - 1. / 6.).abs() < 0.03, "doubles {doubles} of {groups} groups: {share}");
    }

    #[test]
    fn two_pokemon_never_blink_in_step() {
        let a = blink_starts(1, 600., 60., 0.153, |_| true);
        let b = blink_starts(2, 600., 60., 0.153, |_| true);
        let close = a.iter().filter(|x| b.iter().any(|y| (**x - *y).abs() < 0.05)).count();
        assert!(close * 20 < a.len(), "{close} of {} blinks within 50 ms of the other", a.len());
        assert_ne!(a[0], b[0]);
    }

    #[test]
    fn a_blink_never_fights_a_clip_that_holds_the_eyes() {
        // A clip holds the eyes shut from 100 s to 10100 s: not one blink starts in it.
        let starts = blink_starts(5, 10200., 30., 0.153, |t| !(100. ..10100.).contains(&t));
        assert!(starts.iter().all(|s| *s < 100. || *s >= 10100.), "a blink started inside the clip");
        assert!(starts.iter().any(|s| *s >= 10100.));
        // A running blink ends at once when a clip takes the eyes.
        let mut clock = BlinkClock::new(5, 0.);
        let mut t = 0.;
        while clock.step(t, 0.153, true).is_none() {
            t += 1. / 60.;
        }
        assert!(clock.step(t + 0.01, 0.153, true).is_some());
        assert!(clock.step(t + 0.02, 0.153, false).is_none(), "a running blink ends at once");
    }

    #[test]
    fn the_clips_own_tracks_win_where_they_set_a_value() {
        let rest = [1., 0., 0., 0.];
        let b: EyeValues = [Some(1.), Some(0.5), None, None];
        let tracks: [Option<Track>; 4] = [None, Some(track(&[(0., 0.25), (10., 0.25)])), Some(track(&[(0., 0.), (10., 0.1)])), None];
        assert_eq!(eye_values(rest, None, None), rest);
        assert_eq!(eye_values(rest, Some(&b), None), [1., 0.5, 0., 0.]);
        assert_eq!(eye_values(rest, Some(&b), Some((&tracks, 5.))), [1., 0.25, 0.05, 0.]);
        assert!(clip_holds_frame(rest, &tracks, 5.));
        assert!(!clip_holds_frame(rest, &[None, Some(track(&[(0., 0.), (9., 0.)])), None, None], 5.));
        // An iris that moves does not hold the eye shut.
        assert!(!clip_holds_frame(rest, &[None, None, Some(track(&[(0., 0.), (9., 0.1)])), None], 5.));
    }

    fn gas_loop() -> Loop {
        let mut l = Loop { frames: 40., fps: 30., ..Default::default() };
        let mask: Vec<(f32, f32)> = (0..40).map(|f| (f as f32, -0.125 * (f / 4) as f32)).collect();
        l.materials.insert("FireMask".into(), HashMap::from([("transU".to_string(), Track(mask))]));
        l.materials.insert("FireCore".into(), HashMap::from([("Blend0UVTranslateV".to_string(), track(&[(0., 0.), (40., 4.)]))]));
        l
    }

    #[test]
    fn the_gas_steps_by_the_packs_own_track_and_slides_by_its_own() {
        let l = gas_loop();
        let rest = (Vec4::new(0., 0., 0., 0.), Vec4::new(0.5, 0.25, 0.1, 0.2));
        let (a, b) = gas_values(&l, "FireMask", "FireCore", 5.7, rest);
        assert_eq!(a.x, -0.125, "a step holds between its keys (one cell every 4 frames)");
        assert!((b.y - 0.57).abs() < 1e-5, "the fill slides smoothly");
        assert_eq!((b.x, b.z, b.w), (0.5, 0.1, 0.2), "a value the loop does not set stays at the model's");
        assert_eq!(gas_values(&l, "FireMask", "FireCore", 4., rest).0.x, -0.125);
        assert_eq!(gas_values(&l, "FireMask", "FireCore", 3., rest).0.x, 0.);
        // The flame's offsets are the change since the clip's first frame.
        assert!((flame_offsets(&l, "FireCore", 10.).y - 1.0).abs() < 1e-5);
        assert_eq!(flame_offsets(&l, "FireCore", 0.), Vec4::ZERO);
        // The loop wraps.
        assert!((loop_frame(40. / 30. + 0.1, 30., 40.) - 3.0).abs() < 1e-4);
    }

    #[test]
    fn a_joint_scales_smoothly_between_the_packs_keys() {
        let k = vec![(0., [0.05; 3]), (10., [1.3; 3])];
        assert!((joint_scale(&k, 5.).x - 0.675).abs() < 1e-6);
        assert_eq!(joint_scale(&k, 99.).x, 1.3);
    }

    #[test]
    fn the_data_is_read_as_the_import_writes_it() {
        let extras = r#"{"lg_motion":{"version":1,"pack":"pm0092_00","eye_layer":{"EyeL":["ColorUVTranslateV"]},
          "blink":{"blink":[{"state":"a","seconds":0.05,"values":{"EyeL":{"ColorUVTranslateU":1.0,"ColorUVTranslateV":0.5}}}]},
          "clips":{"Hurt":{"frames":10,"fps":30,"tracks":{"EyeL":{"ColorUVTranslateV":{"kind":2,"keys":[[0,0.5],[9,0.5]]}}}},"Idle":{"frames":5,"fps":30,"tracks":{}}},
          "loop":{"frames":401,"fps":30,"materials":{"FireMask":{"transU":{"kind":2,"keys":[[0,0.0],[1,-0.125]]}}},"joints":{"FeelerK":{"scale":[[0,[0.05,0.05,0.05]]]}}}}}"#;
        let m = Motion::read(extras).unwrap();
        assert!(m.blinks() && (m.blink_seconds() - 0.05).abs() < 1e-6);
        assert!(m.eyes.contains("EyeL") && m.clips.contains_key("Hurt") && !m.clips.contains_key("Idle"));
        let l = m.loop_clip.as_ref().unwrap();
        assert_eq!(l.frames, 401.);
        assert!(l.materials["FireMask"].contains_key("transU") && l.joint_scale.contains_key("FeelerK"));
        // A model without the data, and one with an eye material but no eye layer, move nothing.
        assert!(Motion::read(r#"{"other":1}"#).is_none());
        let no_layer = Motion::read(r#"{"lg_motion":{"pack":"x","eye_layer":{},"blink":null,"clips":{}}}"#).unwrap();
        assert!(!no_layer.blinks() && no_layer.loop_clip.is_none());
    }

    #[test]
    fn a_layer_drives_only_what_its_mask_lists() {
        let text = |mask: &str| format!(r#"{{"lg_motion":{{"pack":"x","eye_layer":{{}},"clips":{{}},"loop":{{"frames":10,"fps":30,"mask":{mask},
          "materials":{{"M":{{"transU":{{"kind":2,"keys":[[0,0.0]]}}}}}},"joints":{{}},
          "visibility":{{"meshA":{{"kind":1,"keys":[[0,0]]}}}},
          "body_clip_visibility":{{"Idle":{{"meshA":{{"kind":1,"keys":[[0,0]]}},"meshB":{{"kind":1,"keys":[[0,1]]}}}}}}}}}}}}"#);
        // The loop layer's mask lists no visibility: its visibility track is not applied; the body clip's flag is.
        let m = Motion::read(&text(r#"{"bones":[],"values":{}}"#)).unwrap();
        assert!(m.loop_clip.unwrap().hidden.is_empty());
        assert!(m.clip_hidden["Idle"].contains("meshA") && !m.clip_hidden["Idle"].contains("meshB"));
        // A mask that did list visibility would apply it.
        let m = Motion::read(&text(r#"{"bones":[],"values":{},"visibility":["meshA"]}"#)).unwrap();
        assert!(m.loop_clip.unwrap().hidden.contains("meshA"));
    }

    /// Every imported Pokemon model (skipped when there are none): its data reads, and the time it takes is reported.
    #[test]
    fn every_imported_models_data_reads() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/models");
        let Ok(rd) = std::fs::read_dir(&dir) else { return };
        let (mut n, mut with_loop, mut worst) = (0, 0, (0f64, String::new(), 0usize));
        for e in rd.flatten() {
            let key = e.file_name().to_string_lossy().to_string();
            let Ok(bytes) = std::fs::read(e.path().join(format!("{key}.glb"))) else { continue };
            let len = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
            let json: serde_json::Value = serde_json::from_slice(&bytes[20..20 + len]).unwrap();
            let Some(extras) = json["scenes"][0]["extras"].as_object() else { continue };
            let text = serde_json::to_string(&extras).unwrap();
            let t = std::time::Instant::now();
            let m = Motion::read(&text).unwrap_or_else(|| panic!("{key}: lg_motion does not read"));
            let ms = t.elapsed().as_secs_f64() * 1000.;
            n += 1;
            with_loop += m.loop_clip.is_some() as usize;
            if ms > worst.0 {
                worst = (ms, key, text.len());
            }
        }
        eprintln!("[model_fx] {n} models read, {with_loop} with a loop; slowest {:.2} ms ({}, {} chars)", worst.0, worst.1, worst.2);
    }
}
