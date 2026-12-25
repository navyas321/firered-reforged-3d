//! 0.11.0 "a look for every move", step L3: THE KIT. The parts a look is drawn from, all data-driven (a row's pieces, never code per
//! move): the shared shapes and the kit's own plain pictures, the emitters' particle rule (a particle's place, size, opacity and
//! colour at any moment is computed from its number and the time alone, so a look can be drawn at any moment, frozen for a picture,
//! and gone the moment it ends), the projectile mover (straight, an arc, or homing: it closes on a joint that is read every frame),
//! and the colour of a type along its ramp. move_look.rs puts the pieces on the stage.
//!
//! THE SEAM for step L7's particle library: [`dense_or_own`]. An emitter marked `dense` in a row is asked of it: with DENSE PARTICLES
//! on (and a GPU that can run the library) the library's emitter (dense.rs, wired in move_look.rs) draws it and the kit makes no
//! entities for it; with the row off the kit's own emitter draws it, as before. Nothing else of the library is here.
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use firered_native_prototype::move_looks::{Aim, Emitter, PathKind};
use std::collections::HashMap;

/// Who draws an emitter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Emitting {
    /// The kit's own emitter (billboards, one entity a particle).
    Own,
    /// A particle library's (step L7): the kit makes no entities for it.
    Dense,
}

/// L7's seam, the ONE function: who draws this emitter. A row's `dense` flag asks for the library's; the answer is the library's
/// only when the player has the row on and the GPU can run it (`dense_on`), else the kit's own.
pub fn dense_or_own(e: &Emitter, dense_on: bool) -> Emitting {
    if e.dense && dense_on { Emitting::Dense } else { Emitting::Own }
}

/// The kit's own plain pictures, by name, and the frames of each one's sheet.
pub const PICTURES: [(&str, u32); 17] = [
    ("soft", 1), ("spark", 1), ("ring", 1), ("puff", 4), ("streak", 1), ("drop", 1), ("shard", 1), ("leaf", 1), ("arrow_up", 1), ("arrow_down", 1),
    // The status conditions' own sprites (FireRed's Z letter, magenta heart, duck, cube of ice, ghostly spirit and devil), drawn as shapes.
    ("heart", 1), ("zed", 1), ("duck", 1), ("cube", 1), ("ghost", 1), ("devil", 1), ("star", 1),
];
const N: usize = 64;

/// The picture a CORE is drawn with (THE CORE RULE: an alpha-blended core beside every additive piece). The kit's own pictures are white with
/// a real alpha, so their core wears the same one; a Let's Go picture (`lg:...`) is made to be ADDED: its opaque black stands for "nothing", it
/// has no alpha (295 of Setup's 307 are 255 all over), and blended as it is, its black square shows as a box. Its core is the kit's soft round
/// picture instead: a core never wears a picture without an alpha source.
/// THE ONE RULE of what a draw may wear: a picture with no alpha source (a Let's Go picture) is only ever ADDED, or drawn through the kit's
/// soft core; every blended draw (a core, a smoke particle) takes `core_picture`.
pub fn picture_for<'a>(picture: Option<&'a str>, additive: bool) -> Option<&'a str> {
    if additive { picture } else { core_picture(picture) }
}

/// A picture's sheet: its cells across and down. The kit's own pictures are strips of their frames; a Let's Go picture worn by a slot that
/// divides it into cells names them (`letsgo_dress::sheet`, BUG-740ff713: FLAMETHROWER's fire strip is eight flames, one drawn at a time);
/// any other picture is one cell.
pub fn sheet_of(picture: &str) -> (u32, u32) {
    if let Some((_, frames)) = PICTURES.iter().find(|(p, _)| *p == picture) {
        return ((*frames).max(1), 1);
    }
    match picture.strip_prefix(firered_native_prototype::letsgo_dress::PICTURE_PREFIX) {
        Some(worn) => firered_native_prototype::letsgo_dress::sheet(worn).1,
        None => (1, 1),
    }
}

/// How many frames (cells) a picture's sheet holds (`sheet_of`).
pub fn frames_of(picture: &str) -> u32 {
    let (across, down) = sheet_of(picture);
    across * down
}

/// Where cell `frame` of a sheet of `across` x `down` cells lies on the picture: read across, then down (a frame past the last is the last).
pub fn cell_uv(across: u32, down: u32, frame: u32) -> bevy::math::Affine2 {
    let (across, down) = (across.max(1), down.max(1));
    let f = frame.min(across * down - 1);
    bevy::math::Affine2::from_scale_angle_translation(
        Vec2::new(1. / across as f32, 1. / down as f32),
        0.,
        Vec2::new((f % across) as f32 / across as f32, (f / across) as f32 / down as f32),
    )
}

pub fn core_picture(picture: Option<&str>) -> Option<&str> {
    match picture {
        Some(name) if !PICTURES.iter().any(|(p, _)| *p == name) => Some("soft"),
        other => other,
    }
}

/// The shared shapes and pictures, made once (at the game's start: setup in move_look.rs).
#[derive(Resource)]
pub struct Kit {
    pub sphere: Handle<Mesh>,
    pub cone: Handle<Mesh>,
    pub ring: Handle<Mesh>,
    /// A filled flat disc: what a ground mark is (a scorch drawn as the thin ring read as a halo).
    pub disc: Handle<Mesh>,
    pub cylinder: Handle<Mesh>,
    pub slash: Handle<Mesh>,
    pub quad: Handle<Mesh>,
    pub pictures: HashMap<&'static str, Handle<Image>>,
    /// Let's Go's pictures a player's Setup made (O4), by the name a row wears (`lg:<stem>`); empty without Let's Go.
    pub external: HashMap<String, Handle<Image>>,
}

impl Kit {
    pub fn new(meshes: &mut Assets<Mesh>, images: &mut Assets<Image>) -> Kit {
        Kit {
            sphere: meshes.add(Sphere::new(1.).mesh().uv(24, 12)),
            cone: meshes.add(Cone::new(0.5, 1.)),
            ring: meshes.add(Annulus::new(0.82, 1.)),
            disc: meshes.add(Circle::new(1.)),
            cylinder: meshes.add(Cylinder::new(1., 1.)),
            slash: meshes.add(slash_mesh()),
            quad: meshes.add(Rectangle::new(1., 1.)),
            pictures: PICTURES.iter().map(|(name, frames)| (*name, images.add(picture(name, *frames)))).collect(),
            external: HashMap::new(),
        }
    }
    /// A picture by name ("soft" when the kit has none of that name).
    pub fn picture(&self, name: &str) -> Handle<Image> {
        if let Some(h) = self.external.get(name) {
            return h.clone();
        }
        self.pictures.get(name).or_else(|| self.pictures.get("soft")).cloned().unwrap_or_default()
    }
}

/// The shared materials (the COST rule of move_look.rs): one for each picture, sheet frame, blend, and colour and opacity stepped
/// (colour to 4 bits a channel, opacity to twelfths), made the first time it is wanted and kept. A look makes none of its own.
#[derive(Resource)]
pub struct Materials {
    cache: HashMap<Key, Handle<StandardMaterial>>,
    /// What a piece wears before it is drawn (and is not drawn in).
    pub clear: Handle<StandardMaterial>,
    /// How many shared materials have been made (none may be made while a look plays: the hidden run asserts it; it is also logged beside a slow frame).
    pub made: u32,
}

impl Materials {
    pub fn new(assets: &mut Assets<StandardMaterial>) -> Materials {
        let clear = assets.add(StandardMaterial { base_color: Color::srgba(1., 1., 1., 0.), unlit: true, alpha_mode: AlphaMode::Add, ..default() });
        Materials { cache: HashMap::new(), clear, made: 0 }
    }
    /// Lets go of every material that wears a picture from outside the kit (Let's Go's effects): a battle's end.
    pub fn forget_external(&mut self) {
        self.cache.retain(|key, _| key.0 == u16::MAX || usize::from(key.0) < PICTURES.len());
    }
    /// The shared material for a picture (None: plain), its sheet `frame`, additive light or alpha (`add`), a colour and an opacity
    /// (None when the opacity steps to nothing: it is not drawn).
    pub fn get(&mut self, assets: &mut Assets<StandardMaterial>, kit: &Kit, picture: Option<&str>, frame: u32, add: bool, rgb: [f32; 3], alpha: f32) -> Option<Handle<StandardMaterial>> {
        let key = key_of(picture, frame, add, rgb, alpha)?;
        Some(self.ensure(assets, kit, key))
    }
    /// The shared material of a key, made when it is not there (the warm-up makes every key the rows can ask for, so a look never does).
    pub fn ensure(&mut self, assets: &mut Assets<StandardMaterial>, kit: &Kit, key: Key) -> Handle<StandardMaterial> {
        if let Some(h) = self.cache.get(&key) {
            return h.clone();
        }
        let (which, frame, add, a, c) = key;
        let external = external_names();
        let picture = PICTURES.get(usize::from(which)).map(|(n, _)| *n).or_else(|| usize::from(which).checked_sub(PICTURES.len()).and_then(|i| external.get(i)).map(String::as_str));
        let (across, down) = picture.map_or((1, 1), sheet_of);
        let frame = u32::from(frame);
        let handle = assets.add(StandardMaterial {
            base_color: Color::srgba(f32::from(c[0]) / COLOUR_STEPS, f32::from(c[1]) / COLOUR_STEPS, f32::from(c[2]) / COLOUR_STEPS, f32::from(a) / ALPHA_STEPS),
            base_color_texture: picture.map(|p| kit.picture(p)),
            uv_transform: cell_uv(across, down, frame),
            unlit: true,
            // Effects are things in the world: depth-tested, never written to depth, never lit (see move_look.rs).
            alpha_mode: if add { AlphaMode::Add } else { AlphaMode::Blend },
            cull_mode: None,
            double_sided: true,
            fog_enabled: false,
            ..default()
        });
        self.made += 1;
        self.cache.insert(key, handle.clone());
        handle
    }
}

/// The names of Let's Go's pictures a player's rows wear (`lg:<stem>`, in order), set once at the game's start before anything is made: a
/// picture's place in this list is its place in a material's key (after the kit's own).
static EXTERNAL: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();

/// Sets the list (once; a second call is ignored).
pub fn set_external(names: Vec<String>) {
    let _ = EXTERNAL.set(names);
}

/// Whether `key` wears a picture from outside the kit that `kit` does not hold now.
pub fn wears_unheld(key: &Key, kit: &Kit) -> bool {
    key.0 != u16::MAX && usize::from(key.0).checked_sub(PICTURES.len()).is_some_and(|i| external_names().get(i).is_some_and(|n| !kit.external.contains_key(n)))
}

fn external_names() -> &'static [String] {
    EXTERNAL.get().map_or(&[][..], |v| v.as_slice())
}

/// A shared material's identity: picture (65535 none; the kit's and Let's Go's pictures share one numbering, 16 bits wide so that no picture is dropped), sheet frame, additive, opacity step, colour steps.
pub type Key = (u16, u8, bool, u8, [u8; 3]);
/// Colour to 2 bits a channel (0 to 3 thirds) and opacity to sixths: a small closed set (all of it made at a battle's start).
const COLOUR_STEPS: f32 = 3.;
const ALPHA_STEPS: f32 = 6.;

/// The key of a picture, frame, blend, colour and opacity (None when the opacity steps to nothing: it is not drawn).
pub fn key_of(picture: Option<&str>, frame: u32, add: bool, rgb: [f32; 3], alpha: f32) -> Option<Key> {
    // THE ONE RULE at the one door every material is asked at: no path, however it got its picture, can blend one with no alpha.
    let picture = picture_for(picture, add);
    let a = (alpha.clamp(0., 1.) * ALPHA_STEPS).round() as u8;
    if a == 0 {
        return None;
    }
    let q = |c: f32| (c.clamp(0., 1.) * COLOUR_STEPS).round() as u8;
    let which = picture.and_then(|n| PICTURES.iter().position(|(p, _)| *p == n).or_else(|| external_names().iter().position(|e| e == n).map(|i| PICTURES.len() + i))).filter(|i| *i < usize::from(u16::MAX)).map_or(u16::MAX, |i| i as u16);
    // The frame is held to the sheet of the picture worn (a Let's Go sheet's core wears the one-cell "soft": one material, not one a cell).
    let frame = frame.min(picture.map_or(1, frames_of).saturating_sub(1));
    Some((which, frame.min(255) as u8, add, a, [q(rgb[0]), q(rgb[1]), q(rgb[2])]))
}

/// A picture whose light is in its RED channel alone (Let's Go's effect pictures are single-channel textures read as grey: 234 of Setup's 307
/// are RGBA with green and blue empty, three more are one-channel PNGs that load as R8 or RG8): drawn added in a type's colour (yellow for
/// THUNDERBOLT) it multiplies to red only, a red cast over the whole effect (the owner: "a little red leftover"). It is made the same grey in
/// all three channels (and keeps its alpha, when it has one). True when the image was changed.
pub fn widen_grey(image: &mut Image) -> bool {
    use bevy::render::render_resource::TextureFormat as F;
    let Some(data) = image.data.as_mut() else { return false };
    if matches!(image.texture_descriptor.format, F::Rgba8Unorm | F::Rgba8UnormSrgb) {
        // RGBA with nothing in green and blue but something in red: the red is the grey.
        let (mut red, mut other) = (0u8, 0u8);
        for p in data.chunks(4) {
            red = red.max(p[0]);
            other = other.max(p[1]).max(p[2]);
        }
        if other > 3 || red <= 3 {
            return false;
        }
        for p in data.chunks_mut(4) {
            (p[1], p[2]) = (p[0], p[0]);
        }
        return true;
    }
    let step = match image.texture_descriptor.format {
        F::R8Unorm => 1,
        F::Rg8Unorm => 2,
        _ => return false,
    };
    let out: Vec<u8> = data.chunks(step).flat_map(|p| [p[0], p[0], p[0], if step == 2 { p[1] } else { 255 }]).collect();
    image.data = Some(out);
    image.texture_descriptor.format = F::Rgba8UnormSrgb;
    true
}

/// The crescent's two edges (outer, inner) a part `k` (0 to 1) of the way along it, in the XY plane of a piece of scale 1.
pub fn slash_edges(k: f32) -> [[f32; 2]; 2] {
    let a = (k - 0.5) * 130f32.to_radians();
    let thick = 0.42 * (std::f32::consts::PI * k).sin();
    [[a.sin(), a.cos() * 0.9 - 0.45], [a.sin() * (1. - thick), (a.cos() * (1. - thick)) * 0.9 - 0.45]]
}

/// A crescent in the XY plane, a claw's mark: an arc of 130 degrees, thick in the middle and sharp at both ends.
fn slash_mesh() -> Mesh {
    const STEPS: usize = 24;
    let (mut positions, mut uvs, mut indices) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..=STEPS {
        let k = i as f32 / STEPS as f32;
        for [x, y] in slash_edges(k) {
            positions.push([x, y, 0.]);
        }
        uvs.push([k, 0.]);
        uvs.push([k, 1.]);
        if i < STEPS {
            let b = (i * 2) as u32;
            indices.extend_from_slice(&[b, b + 1, b + 2, b + 1, b + 3, b + 2]);
        }
    }
    let normals = vec![[0., 0., 1.]; positions.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(indices))
}

/// A cheap hash of three numbers into 0 to 1 (the particles' own dice: the same numbers always give the same particle).
pub fn dice(a: u32, b: u32, c: u32) -> f32 {
    let mut h = a.wrapping_mul(0x9E37_79B1) ^ b.wrapping_mul(0x85EB_CA77) ^ c.wrapping_mul(0xC2B2_AE3D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h & 0xFFFF) as f32 / 65536.
}

/// One kit picture: white with an alpha, `frames` frames side by side.
fn picture(name: &str, frames: u32) -> Image {
    let (w, h) = (N * frames as usize, N);
    let mut px = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let frame = x / N;
            let (u, v) = (((x % N) as f32 + 0.5) / N as f32 * 2. - 1., (y as f32 + 0.5) / N as f32 * 2. - 1.);
            let a = picture_alpha(name, u, v, frame as u32);
            px.extend_from_slice(&[255, 255, 255, (a.clamp(0., 1.) * 255.) as u8]);
        }
    }
    let mut image = Image::new(Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 }, TextureDimension::D2, px, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default());
    image.sampler = bevy::image::ImageSampler::linear();
    image
}

/// A picture's opacity at (u, v), both -1 to 1 across it; `frame` varies a sheet's frames.
fn picture_alpha(name: &str, u: f32, v: f32, frame: u32) -> f32 {
    let d = (u * u + v * v).sqrt();
    match name {
        // A star of four points over a soft heart.
        "spark" => ((1. - (u.abs().powf(0.5) + v.abs().powf(0.5)).powi(2) * 0.55).max(0.)).powi(2) + (1. - d * 1.6).max(0.),
        // A thin ring.
        "ring" => (1. - ((d - 0.78) / 0.14).abs()).max(0.),
        // A cloud: a few soft blobs, each frame arranged differently.
        "puff" => {
            let mut a = 0.;
            for i in 0..5 {
                let (cx, cy) = (dice(frame, i, 1) * 1.0 - 0.5, dice(frame, i, 2) * 1.0 - 0.5);
                let r = 0.35 + dice(frame, i, 3) * 0.25;
                let e = ((u - cx).powi(2) + (v - cy).powi(2)).sqrt() / r;
                a += (1. - e).max(0.).powi(2);
            }
            a.min(1.) * (1. - d * d).max(0.)
        }
        // Long and thin, bright at its middle.
        "streak" => (1. - u.abs()).max(0.).powi(2) * (1. - (v.abs() * 5.).min(1.)),
        // A drop: round below, a point above.
        "drop" => {
            let tip = (1. - ((v + 0.9).max(0.) / 1.2 + u.abs() * 1.4)).max(0.);
            let body = (1. - ((u * u + (v - 0.25).powi(2)).sqrt() / 0.6)).max(0.);
            (tip.max(body)).powf(0.7)
        }
        // A diamond.
        "shard" => (1. - (u.abs() * 1.5 + v.abs() * 0.8)).max(0.).powf(0.6),
        // Two stacked chevrons, the stat change's arrow (pointing up; the other one is the same turned over).
        "arrow_up" | "arrow_down" => {
            let v = if name == "arrow_up" { v } else { -v };
            let chevron = |shift: f32| (1. - (v - (-0.75 + u.abs() * 1.0 + shift)).abs() / 0.26).max(0.);
            ((chevron(0.) + chevron(0.7) * 0.7) * (1. - u.abs() * 1.05).max(0.)).min(1.)
        }
        // A heart (the infatuation's): the classic curve, point down.
        "heart" => {
            let (x, y) = (u * 1.25, -v * 1.25 + 0.15);
            let f = (x * x + y * y - 1.).powi(3) - x * x * y.powi(3);
            (0.5 - f * 6.).clamp(0., 1.)
        }
        // The sleeper's letter Z: a bar over, a bar under and the stroke from the top right to the bottom left.
        "zed" => {
            let bar = |c: f32| (1. - ((v - c).abs() / 0.17).powi(4)).max(0.) * (1. - ((u.abs() - 0.0) / 0.85).powi(6)).max(0.);
            let diag = (1. - ((u + v * 0.9).abs() / 0.2).powi(4)).max(0.) * (1. - (v.abs() / 0.75).powi(6)).max(0.);
            bar(-0.68).max(bar(0.68)).max(diag).min(1.)
        }
        // The confused one's duck: a body, a head and a beak, facing right.
        "duck" => {
            let e = |cx: f32, cy: f32, rx: f32, ry: f32| (1. - (((u - cx) / rx).powi(2) + ((v - cy) / ry).powi(2))).max(0.).powf(0.35);
            let beak = (1. - (((u - 0.82).abs() / 0.2) + ((v + 0.38).abs() / 0.1))).max(0.);
            e(-0.1, 0.25, 0.7, 0.45).max(e(0.38, -0.25, 0.33, 0.33)).max(beak).min(1.)
        }
        // The ice cube: a rounded square, clear inside, bright at its edge and its upper left.
        "cube" => {
            let m = u.abs().max(v.abs());
            let body = (1. - ((m - 0.0) / 0.9).powi(8)).max(0.);
            let edge = (1. - ((m - 0.84).abs() / 0.12)).max(0.);
            let shine = (1. - (((u + 0.45).powi(2) + (v + 0.45).powi(2)).sqrt() / 0.4)).max(0.);
            (body * 0.42 + edge * 0.6 + shine * 0.5).min(1.) * (1. - ((m - 0.0) / 0.97).powi(14)).max(0.)
        }
        // A ghostly spirit (the curse's): a dome with a ragged hem, two dark eyes.
        "ghost" => {
            let hem = 0.55 + (u * 9.).sin() * 0.07;
            let dome = if v < 0. { (1. - ((u / 0.7).powi(2) + (v / 0.9).powi(2))).max(0.) } else { (1. - (u / 0.7).powi(2)).max(0.) * (1. - ((v - 0.1) / (hem + 0.2)).max(0.).powi(2)) };
            let eye = |cx: f32| (1. - (((u - cx) / 0.12).powi(2) + ((v + 0.15) / 0.17).powi(2))).max(0.);
            (dome.powf(0.4) - (eye(-0.25) + eye(0.25)) * 0.9).clamp(0., 1.)
        }
        // A little devil (the nightmare's): a round head, two horns, eyes cut out.
        "devil" => {
            let head = (1. - (((u / 0.62).powi(2)) + (((v - 0.2) / 0.62).powi(2)))).max(0.).powf(0.4);
            let horn = |s: f32| {
                let half = 0.2 * ((v + 0.95) / 0.6).clamp(0., 1.);
                if (-0.95..-0.3).contains(&v) { ((half - (u - s * 0.45).abs()) / 0.06).clamp(0., 1.) } else { 0. }
            };
            let eye = |cx: f32| (1. - (((u - cx) / 0.14).powi(2) + ((v - 0.12) / 0.1).powi(2))).max(0.);
            (head.max(horn(1.)).max(horn(-1.)) - (eye(-0.26) + eye(0.26)) * 0.9).clamp(0., 1.)
        }
        // A five-pointed star.
        "star" => {
            let a = u.atan2(-v);
            let edge = 0.28 + 0.66 * (1. - (a * 2.5).sin().abs());
            ((edge - d) / 0.1).clamp(0., 1.)
        }
        // A leaf: a pointed ellipse.
        "leaf" => (1. - (u * u * 4. + v * v * 0.9)).max(0.).powf(0.6),
        _ => (1. - d).max(0.).powi(2),
    }
}

/// The colour of a type's ramp at `a` (0 hot to 1 dark), washed to white by `white`.
pub fn ramp_colour(ramp: &[[f32; 3]; 3], a: f32, white: f32) -> [f32; 3] {
    let a = a.clamp(0., 1.);
    let (from, to, k) = if a < 0.5 { (ramp[0], ramp[1], a * 2.) } else { (ramp[1], ramp[2], (a - 0.5) * 2.) };
    let mix = |i: usize| from[i] + (to[i] - from[i]) * k;
    let w = white.clamp(0., 1.);
    [mix(0) + (1. - mix(0)) * w, mix(1) + (1. - mix(1)) * w, mix(2) + (1. - mix(2)) * w]
}

/// The projectile mover: where a thing is `p` (0 to 1) of the way from `from` to `to` (the joint, read this frame): straight, in an
/// arc over it (`bend` of the distance high), or homing (swinging out sideways and closing in).
pub fn path_point(kind: PathKind, bend: f32, from: Vec3, to: Vec3, p: f32) -> Vec3 {
    let p = p.clamp(0., 1.);
    let line = from.lerp(to, p);
    let reach = to - from;
    let dist = reach.length();
    match kind {
        PathKind::Straight => line,
        PathKind::Arc => line + Vec3::Y * bend * dist * (std::f32::consts::PI * p).sin(),
        PathKind::Homing => {
            let side = if dist > 0.001 { Vec3::Y.cross(reach / dist) } else { Vec3::ZERO };
            line + side * bend * dist * (std::f32::consts::PI * p).sin() * (1. - p)
        }
    }
}

/// One particle at a moment: where it is, how big (radius, metres), how opaque, how old (0 to 1) and which frame of its sheet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Particle {
    pub pos: Vec3,
    pub radius: f32,
    pub alpha: f32,
    pub age: f32,
    pub frame: u32,
}

/// What a particle needs of the scene: where the emitter's point is when it was born (`origin(progress)`, progress 0 to 1 along
/// the emitter's way), the direction of that way, the height its sizes and speeds are measured by, the look's length in seconds
/// (for gravity), the row's direction (1 up, -1 down) and the look's serial (so no two looks throw the same way).
pub struct Scene<'a> {
    pub origin: &'a dyn Fn(f32) -> Vec3,
    pub way: Vec3,
    pub height: f32,
    /// What the particles' SIZES are measured by (the stage unit may make it more than `height`; speeds, gravity and spread keep `height`).
    pub size_height: f32,
    pub secs: f32,
    pub dir: f32,
    pub serial: u32,
    pub piece: u32,
}

/// THE RULE of the shared materials: what picks a piece's material (its colour, opacity and sheet frame) is read at whole steps of
/// its life, never between them. A battle's start walks exactly these steps (move_look::warm_set), so no moment of any look, at
/// any frame rate, can ask for a material that was not made. Sizes and places stay smooth.
pub const AGE_STEPS: u32 = 200;

/// `age` (0 to 1 of a life) at its nearest step.
pub fn age_step(age: f32) -> f32 {
    (age.clamp(0., 1.) * AGE_STEPS as f32).round() / AGE_STEPS as f32
}

/// A particle's opacity at `age`: from the emitter's first value to its second, fading in over the first twelfth.
pub fn emitter_alpha(e: &Emitter, age: f32) -> f32 {
    (e.alpha[0] + (e.alpha[1] - e.alpha[0]) * age).clamp(0., 1.) * (age / 0.08).min(1.)
}

/// The frame of its sheet a particle wears at `age`, of the emitter's own count of frames.
pub fn emitter_frame(e: &Emitter, age: f32) -> u32 {
    ((age * e.frames as f32) as u32).min(e.frames.saturating_sub(1))
}

/// Particle `k` of emitter `e` at `u` (0 to 1 of the look), or None when it is not alive then. Stateless: the same `k`, `u` and scene
/// always give the same particle.
pub fn particle(e: &Emitter, k: u32, u: f32, s: &Scene) -> Option<Particle> {
    let frac = if e.count > 1 { k as f32 / (e.count - 1) as f32 } else { 0. };
    let born = e.t0 + (e.t1 - e.t0) * frac;
    let age = (u - born) / e.life.max(0.01);
    if !(0. ..=1.).contains(&age) {
        return None;
    }
    let (a1, a2, a3) = (dice(s.serial, s.piece * 64 + k, 1), dice(s.serial, s.piece * 64 + k, 2), dice(s.serial, s.piece * 64 + k, 3));
    // The way it is thrown: inside a cone of `spread` degrees round the aim (every way at 180).
    let axis = match e.aim {
        Aim::Path if s.way.length() > 0.01 => s.way.normalize(),
        Aim::Path => Vec3::Y,
        Aim::Up => Vec3::Y * if e.rises { s.dir.signum() } else { 1. },
        Aim::Out => Vec3::Y,
        Aim::Down => -Vec3::Y,
    };
    let spread = if e.aim == Aim::Out { 180f32 } else { e.spread }.to_radians();
    let cos = 1. - a1 * (1. - spread.cos());
    let sin = (1. - cos * cos).max(0.).sqrt();
    let phi = a2 * std::f32::consts::TAU;
    let helper = if axis.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
    let (b1, b2) = (axis.cross(helper).normalize(), axis.cross(axis.cross(helper).normalize()));
    let dir = axis * cos + (b1 * phi.cos() + b2 * phi.sin()) * sin;
    let secs = (u - born) * s.secs;
    let prog = if e.t1 > e.t0 { ((born - e.t0) / (e.t1 - e.t0)).clamp(0., 1.) } else { 0. };
    let start = (s.origin)(prog);
    // Light gathering in (`inward`) is the way out run backwards in time: it ends on the point.
    let secs = if e.inward { e.life * s.secs - secs } else { secs };
    let around = if e.area > 0. {
        let (r, a) = (dice(s.serial, s.piece * 64 + k, 4).sqrt() * e.area * s.height, dice(s.serial, s.piece * 64 + k, 5) * std::f32::consts::TAU);
        Vec3::new(a.cos() * r, 0., a.sin() * r)
    } else {
        Vec3::ZERO
    };
    let throw = dir * e.speed * s.height * (0.6 + 0.8 * a3);
    let pos = start + around + throw * secs - Vec3::Y * 0.5 * e.gravity * s.height * secs * secs;
    let step = age_step(age);
    Some(Particle {
        pos,
        radius: ((e.size[0] + (e.size[1] - e.size[0]) * age) * s.size_height).max(0.012),
        alpha: emitter_alpha(e, step),
        age: step,
        frame: emitter_frame(e, step),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use firered_native_prototype::move_looks::Side;

    #[test]
    fn the_kits_pictures_are_read_smoothly_when_magnified() {
        // The game's default sampler is nearest (its pixel pictures): a 64 pixel kit picture across half the screen showed square steps.
        let picture = picture("duck", 1);
        assert!(matches!(&picture.sampler, bevy::image::ImageSampler::Descriptor(d) if matches!(d.mag_filter, bevy::image::ImageFilterMode::Linear)));
    }

    fn emitter(count: u32) -> Emitter {
        Emitter {
            from: firered_native_prototype::move_looks::Place::Start,
            to: firered_native_prototype::move_looks::Place::End,
            t0: 0.2,
            t1: 0.6,
            count,
            life: 0.3,
            speed: 1.,
            spread: 40.,
            size: [0.1, 0.02],
            alpha: [1., 0.],
            on: Side::Target,
            aim: Aim::Up,
            gravity: 1.,
            picture: "soft".into(),
            frames: 4,
            trail: false,
            white: 0.,
            rises: false,
            inward: false,
            area: 0.,
            path: PathKind::Straight,
            bend: 0.,
            dense: false,
            dense_kind: String::new(),
            blend: "add".into(),
            ramp: None,
            min_screen: 0.02,
        }
    }
    fn scene<'a>(origin: &'a dyn Fn(f32) -> Vec3) -> Scene<'a> {
        Scene { origin, way: Vec3::X, height: 1., size_height: 1., secs: 1., dir: 1., serial: 7, piece: 0 }
    }

    /// A particle is alive only from its birth for its life, is the same every time it is asked, and is born where the emitter's
    /// point was at that moment (a ribbon: the point moves, the particles stay).
    #[test]
    fn a_particle_is_stateless_alive_for_its_life_and_born_on_the_way() {
        let origin = |p: f32| Vec3::new(p * 10., 0., 0.);
        let (e, s) = (emitter(5), scene(&origin));
        assert!(particle(&e, 0, 0.1, &s).is_none(), "before its birth");
        assert!(particle(&e, 0, 0.55, &s).is_none(), "after its life");
        let a = particle(&e, 0, 0.2, &s).unwrap();
        assert_eq!(Some(a), particle(&e, 0, 0.2, &s));
        assert!(a.pos.abs_diff_eq(Vec3::ZERO, 1e-4), "the first is born at the way's start: {:?}", a.pos);
        let last = particle(&e, 4, 0.6, &s).unwrap();
        assert!((last.pos.x - 10.).abs() < 1e-3, "the last at its end: {:?}", last.pos);
        // Growing, fading, its sheet frame running.
        let (young, old) = (particle(&e, 0, 0.21, &s).unwrap(), particle(&e, 0, 0.49, &s).unwrap());
        assert!(old.radius < young.radius && old.alpha < young.alpha && old.frame > young.frame);
    }

    /// Gravity pulls down and a negative one lifts; a path's three movers all reach the joint and leave from the other.
    #[test]
    fn gravity_and_the_mover() {
        let origin = |_: f32| Vec3::ZERO;
        let mut e = emitter(1);
        e.aim = Aim::Path;
        e.spread = 0.;
        e.speed = 0.;
        let s = scene(&origin);
        let low = particle(&e, 0, 0.45, &s).unwrap().pos.y;
        e.gravity = -1.;
        assert!(low < 0. && particle(&e, 0, 0.45, &s).unwrap().pos.y > 0.);
        let (from, to) = (Vec3::new(0., 0.5, 0.), Vec3::new(4., 1., 0.));
        for kind in [PathKind::Straight, PathKind::Arc, PathKind::Homing] {
            assert!(path_point(kind, 0.2, from, to, 0.).abs_diff_eq(from, 1e-5), "{kind:?}");
            assert!(path_point(kind, 0.2, from, to, 1.).abs_diff_eq(to, 1e-5), "{kind:?}");
        }
        assert!(path_point(PathKind::Arc, 0.2, from, to, 0.5).y > path_point(PathKind::Straight, 0.2, from, to, 0.5).y);
        assert!((path_point(PathKind::Homing, 0.2, from, to, 0.5).z).abs() > 0.1, "homing swings out sideways");
    }

    /// The ramp runs hot, the type's own, dark; white washes it out.
    #[test]
    fn the_ramp_runs_hot_to_dark() {
        let ramp = [[1., 1., 0.5], [1., 0.5, 0.], [0.3, 0.1, 0.]];
        assert_eq!(ramp_colour(&ramp, 0., 0.), ramp[0]);
        assert_eq!(ramp_colour(&ramp, 0.5, 0.), ramp[1]);
        let end = ramp_colour(&ramp, 1., 0.);
        assert!(end.iter().zip(ramp[2]).all(|(a, b)| (a - b).abs() < 1e-5));
        assert_eq!(ramp_colour(&ramp, 0.5, 1.), [1., 1., 1.]);
    }

    /// A sheet's material shows one of its cells (`sheet_of`, `cell_uv`), read across then down.
    #[test]
    fn a_sheet_draws_one_cell_at_a_time() {
        // BUG-740ff713: FLAMETHROWER's fire strip (eight flames across) wore the whole strip on one square; it is one flame at a time.
        assert_eq!(sheet_of("lg:fxpt_2_fire005_m@8x1"), (8, 1));
        assert_eq!(frames_of("lg:fxpt_2_smoke002_m@8x2"), 16);
        assert_eq!(sheet_of("lg:fxpt_1_circle004_m-mm"), (1, 1), "a single picture is one cell");
        assert_eq!(sheet_of("puff"), (4, 1), "the kit's own strips keep their frames");
        let at = |a, d, f| {
            let t = cell_uv(a, d, f);
            (t.transform_point2(Vec2::ZERO), t.transform_point2(Vec2::ONE))
        };
        assert_eq!(at(8, 1, 3), (Vec2::new(3. / 8., 0.), Vec2::new(4. / 8., 1.)), "the fourth flame of the strip");
        assert_eq!(at(8, 2, 9), (Vec2::new(1. / 8., 0.5), Vec2::new(2. / 8., 1.)), "the second cell of the second row");
        assert_eq!(at(1, 1, 0), (Vec2::ZERO, Vec2::ONE), "a single picture whole");
        assert_eq!(at(4, 1, 9), at(4, 1, 3), "a frame past the last is the last");
        // A key holds the frame to the sheet of the picture worn: a Let's Go sheet's core wears the kit's one-cell "soft".
        assert_eq!(key_of(Some("puff"), 9, true, [1.; 3], 1.).unwrap().1, 3);
        assert_eq!(key_of(core_picture(Some("lg:fxpt_2_fire005_m@8x1")), 5, false, [1.; 3], 1.).unwrap().1, 0);
    }

    /// The kit's pictures are not blank and not solid: each has opacity somewhere and clear somewhere.
    #[test]
    fn every_kit_picture_has_a_shape() {
        for (name, frames) in PICTURES {
            let img = picture(name, frames);
            let data = img.data.as_ref().unwrap();
            let alphas: Vec<u8> = data.chunks(4).map(|p| p[3]).collect();
            assert!(alphas.iter().any(|a| *a > 100) && alphas.iter().any(|a| *a < 20), "{name}");
        }
    }

    /// THE CORE RULE draws an alpha-blended core beside every additive piece. A picture made to be ADDED (a Let's Go picture: opaque black
    /// where it is empty, no alpha) blended as it is shows its black square as a box (the owner's EMBER photo, 0.17.1). So no core wears one:
    /// every picture a core can be asked in is a kit picture with a real alpha (clear somewhere, solid somewhere).
    #[test]
    fn a_core_never_wears_a_picture_without_an_alpha_source() {
        let mut asked: Vec<String> = PICTURES.iter().map(|(n, _)| (*n).to_string()).collect();
        asked.extend(["lg:fxpt_0_ring001_m", "lg:fxpt_0_fire001_m", "lg:anything", ""].map(String::from));
        for name in &asked {
            let core = core_picture(Some(name)).expect("a picture stays a picture");
            let (_, frames) = PICTURES.iter().find(|(p, _)| *p == core).unwrap_or_else(|| panic!("{name}: the core wears {core}, which is not a kit picture"));
            let img = picture(core, *frames);
            let alphas: Vec<u8> = img.data.as_ref().unwrap().chunks(4).map(|p| p[3]).collect();
            assert!(alphas.iter().any(|a| *a < 20) && alphas.iter().any(|a| *a > 100), "{name}: its core picture {core} has no real alpha");
        }
        // Every draw by its blend: added, any picture; blended, only one with an alpha (the census of the draw paths: a core, a smoke particle,
        // a GPU smoke particle all go through this one).
        for name in &asked {
            assert_eq!(picture_for(Some(name), true), Some(name.as_str()));
            let blended = picture_for(Some(name), false).unwrap();
            assert!(PICTURES.iter().any(|(p, _)| *p == blended), "{name}: blended as {blended}");
        }
        assert_eq!(core_picture(None), None, "a plain piece has a plain core");
        assert_eq!(core_picture(Some("puff")), Some("puff"), "a kit picture's core is its own");
    }

    /// The owner's find of 2026-12-07 (THUNDERBOLT keeps "a little red leftover" after the box fix): a grey Let's Go picture loads as one channel
    /// and is sampled as red only. `widen_grey` makes it RGBA of the same grey, and the census: every blended draw's material key, for any
    /// picture the rows can wear, is a kit picture's key (the rule is at the door `key_of`, so no path can skip it), every kit-or-dressed
    /// picture a row names is known, and the grey is no longer red.
    #[test]
    fn no_picture_is_drawn_red_or_boxed_by_any_path() {
        let mut grey = Image::new(Extent3d { width: 2, height: 1, depth_or_array_layers: 1 }, TextureDimension::D2, vec![0, 200], TextureFormat::R8Unorm, RenderAssetUsages::default());
        assert!(widen_grey(&mut grey));
        assert_eq!(grey.data.as_deref(), Some(&[0, 0, 0, 255, 200, 200, 200, 255][..]));
        let mut with_alpha = Image::new(Extent3d { width: 1, height: 1, depth_or_array_layers: 1 }, TextureDimension::D2, vec![90, 40], TextureFormat::Rg8Unorm, RenderAssetUsages::default());
        assert!(widen_grey(&mut with_alpha) && with_alpha.data.as_deref() == Some(&[90, 90, 90, 40][..]));
        let mut rgba = picture("soft", 1);
        assert!(!widen_grey(&mut rgba), "a kit picture (white) is left as it is");
        let mut red_only = Image::new(Extent3d { width: 2, height: 1, depth_or_array_layers: 1 }, TextureDimension::D2, vec![0, 0, 0, 255, 200, 0, 0, 255], TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default());
        assert!(widen_grey(&mut red_only) && red_only.data.as_deref() == Some(&[0, 0, 0, 255, 200, 200, 200, 255][..]), "light in red alone is grey");
        let mut coloured = Image::new(Extent3d { width: 1, height: 1, depth_or_array_layers: 1 }, TextureDimension::D2, vec![200, 90, 10, 255], TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default());
        assert!(!widen_grey(&mut coloured), "a picture with its own colour is left as it is");
        // The door: a blended key never wears a picture without alpha, whichever path asks.
        for name in ["lg:fxpt_0_ring001_m", "lg:fxpt_3_blur005_m", "lg:anything"] {
            assert_eq!(key_of(Some(name), 0, false, [1., 0.5, 0.], 1.), key_of(Some("soft"), 0, false, [1., 0.5, 0.], 1.), "{name}");
        }
        // Every row's every part (the file's own, undressed) wears a kit picture or none.
        let looks = firered_native_prototype::move_looks::looks();
        for (id, row) in &looks.moves {
            for p in &row.parts {
                let name = match p {
                    firered_native_prototype::move_looks::Piece::Emitter(e) => Some(e.picture.as_str()),
                    firered_native_prototype::move_looks::Piece::Mesh(m) => m.picture_name(),
                };
                assert!(name.is_none_or(|n| n == "type" || PICTURES.iter().any(|(p, _)| *p == n)), "{id}: a part wears {name:?}, which is not a kit picture");
            }
        }
    }
}
