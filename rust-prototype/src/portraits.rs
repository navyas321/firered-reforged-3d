//! Card portraits (BL-2961 U-5 and section 8; step L1): each team member's 3D model drawn once into a
//! small picture when the team changes, not six live cameras. A model gets its own render layer, camera
//! and light, off in a corner of the world. Framing takes two passes, because an animated model (a flier
//! in flight, a long tail) is not where its resting bounds say: an orthographic camera first draws it
//! with room to spare, the drawn pixels are measured, and the view is moved and narrowed so the whole
//! model fills the same share of every picture, centred (orthographic, so the measure holds exactly). Then the final render is copied into a still picture and the cameras, lights
//! and models are removed. The cards show the still pictures.
use super::models::{self, Catalog, Character, Role};
use bevy::camera::primitives::Aabb;
use bevy::camera::{RenderTarget, ScalingMode, visibility::RenderLayers};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::prelude::*;
use bevy::render::render_resource::{TextureDimension, TextureFormat};
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};

/// Render layers 24 to 29 hold the six portrait models.
pub const LAYER_BASE: usize = 24;
/// Picture size in pixels: a card draws it at 86 px at 720p (172 at 1440p), the big disc at 274 (548).
const SIZE: u32 = 512;
/// Frames drawn before each copy (textures and the material swap take a few frames after the scene is
/// ready; a moved camera needs a frame or two).
const FRAMES: u32 = 30;
/// How far the camera stands from its aim (orthographic: only the direction matters).
const STAND_OFF: f32 = 20.;
const LIGHT_LUX: f32 = 3000.;
/// The whole drawn model fills this share of the picture (its longer side), centred.
const FILL: f32 = 0.86;
/// The first pass draws the resting bounds at this share, leaving room for the pose.
const FIRST_FILL: f32 = 0.4;
/// The three-quarter view the camera looks from (towards the model's face).
const VIEW: Vec3 = Vec3::new(0.45, 0.12, 0.89);
/// First passes retried at most this often (30 frames each) for a model still not drawn.
const MAX_RETRIES: u32 = 20;
/// A pixel counts as drawn above this alpha.
const DRAWN: u8 = 8;

#[derive(Component)]
pub(super) struct PortraitPart;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Phase {
    #[default]
    Waiting,
    /// The first pass's copies are asked for (measure).
    Measuring,
    /// Reframed; drawing again.
    Reframed,
    /// The final copies are asked for.
    Copying,
}

/// The team's pictures, by team slot.
#[derive(Resource, Default)]
pub(super) struct Portraits {
    /// The still pictures (filled in as each final render is copied; the cards use these).
    pub images: Vec<Handle<Image>>,
    /// The cameras' render targets.
    targets: Vec<Handle<Image>>,
    /// Which copy request belongs to which slot.
    copies: Vec<Entity>,
    copied: usize,
    /// Each slot's measured drawn box in the first pass (pixels: left, top, right, bottom).
    drawn: Vec<Option<[u32; 4]>>,
    /// Each camera's aim point and the height of its view in metres.
    aim: Vec<(Vec3, f32)>,
    models: Vec<Entity>,
    cameras: Vec<Entity>,
    phase: Phase,
    frames: u32,
    /// First passes retried because a model had not been drawn yet (its shaders still compiling).
    retries: u32,
    pub done: bool,
    /// Each model's framing (for the style sheet's result file).
    pub framing: Vec<String>,
}

/// Where portrait `i` stands, far from every map.
fn origin(i: usize) -> Vec3 {
    Vec3::new(3000. + i as f32 * 20., 0., 3000.)
}

impl Portraits {
    /// Starts drawing a picture of each kind (by team slot); replaces any earlier set.
    pub fn draw(&mut self, c: &mut Commands, images: &mut Assets<Image>, catalog: &Catalog, keys: &[String], parts: &Query<Entity, With<PortraitPart>>) {
        for e in parts.iter() {
            c.entity(e).despawn();
        }
        *self = Portraits::default();
        for (i, key) in keys.iter().enumerate().take(6) {
            let layer = RenderLayers::layer(LAYER_BASE + i);
            let image = images.add(Image::new_target_texture(SIZE, SIZE, TextureFormat::Rgba8UnormSrgb));
            let at = origin(i);
            let model = models::spawn(c, catalog, key, Role::Portrait(i), at);
            c.entity(model).insert(PortraitPart);
            let h = catalog.height(key).max(0.3);
            let centre = at + Vec3::Y * (catalog.float_height(key) + h * 0.5);
            let camera = c
                .spawn((
                    PortraitPart,
                    Camera3d::default(),
                    Camera { target: RenderTarget::Image(image.clone().into()), order: -3, clear_color: ClearColorConfig::Custom(Color::NONE), ..default() },
                    Transform::from_translation(centre + VIEW.normalize() * STAND_OFF).looking_at(centre, Vec3::Y),
                    view(h * 4.),
                    Tonemapping::None,
                    Msaa::Sample4,
                    layer.clone(),
                ))
                .id();
            c.spawn((
                PortraitPart,
                DirectionalLight { illuminance: LIGHT_LUX, shadows_enabled: false, ..default() },
                Transform::from_translation(at + Vec3::new(-3., 6., 4.)).looking_at(at, Vec3::Y),
                layer,
            ));
            self.targets.push(image);
            self.images.push(Handle::default());
            self.drawn.push(None);
            self.aim.push((centre, h * 4.));
            self.models.push(model);
            self.cameras.push(camera);
        }
    }

    fn ask_copies(&mut self, c: &mut Commands) {
        self.copied = 0;
        self.copies = self.targets.clone().into_iter().map(|t| c.spawn(Screenshot::image(t)).observe(copied).id()).collect();
    }
}

/// An orthographic view `span` metres high and wide.
fn view(span: f32) -> Projection {
    Projection::Orthographic(OrthographicProjection { scaling_mode: ScalingMode::Fixed { width: span, height: span }, ..OrthographicProjection::default_3d() })
}

/// The world-space box around every mesh under `root` (its resting pose).
fn bounds(root: Entity, children: &Query<&Children>, meshes: &Query<(&Aabb, &GlobalTransform)>) -> Option<(Vec3, Vec3)> {
    let mut lo = Vec3::splat(f32::MAX);
    let mut hi = Vec3::splat(f32::MIN);
    let mut any = false;
    for e in children.iter_descendants(root) {
        let Ok((aabb, gt)) = meshes.get(e) else { continue };
        let (c, h) = (Vec3::from(aabb.center), Vec3::from(aabb.half_extents));
        for corner in 0..8 {
            let s = Vec3::new(if corner & 1 == 0 { -1. } else { 1. }, if corner & 2 == 0 { -1. } else { 1. }, if corner & 4 == 0 { -1. } else { 1. });
            let p = gt.transform_point(c + h * s);
            lo = lo.min(p);
            hi = hi.max(p);
            any = true;
        }
    }
    any.then_some((lo, hi))
}

/// The box of drawn pixels in an RGBA8 picture: left, top, right, bottom (exclusive).
fn drawn_box(data: &[u8], size: u32) -> Option<[u32; 4]> {
    let (mut l, mut t, mut r, mut b) = (size, size, 0, 0);
    for y in 0..size {
        for x in 0..size {
            if data.get(((y * size + x) * 4 + 3) as usize).is_some_and(|a| *a > DRAWN) {
                l = l.min(x);
                t = t.min(y);
                r = r.max(x + 1);
                b = b.max(y + 1);
            }
        }
    }
    (r > l && b > t).then_some([l, t, r, b])
}

/// Where the camera should aim and how high its view should be so a drawn box measured at (aim, span)
/// becomes centred and fills `FILL` of the picture.
fn reframe(aim: Vec3, span: f32, eye_dir: Vec3, drawn: [u32; 4]) -> (Vec3, f32) {
    let size = SIZE as f32;
    let per_px = span / size;
    let forward = -eye_dir;
    let right = forward.cross(Vec3::Y).normalize();
    let up = right.cross(forward).normalize();
    let dx = (drawn[0] + drawn[2]) as f32 / 2. - size / 2.;
    let dy = (drawn[1] + drawn[3]) as f32 / 2. - size / 2.;
    let new_aim = aim + right * dx * per_px - up * dy * per_px;
    let extent = (drawn[2] - drawn[0]).max(drawn[3] - drawn[1]) as f32;
    (new_aim, span * extent / (size * FILL))
}

/// Drives the two passes: frame from the resting bounds, measure the drawn pixels, reframe, copy.
pub(super) fn update(
    mut c: Commands,
    mut portraits: ResMut<Portraits>,
    roots: Query<(&Character, &InheritedVisibility)>,
    children: Query<&Children>,
    meshes: Query<(&Aabb, &GlobalTransform)>,
    mut cameras: Query<(&mut Transform, &mut Projection), With<Camera>>,
) {
    if portraits.done || portraits.models.is_empty() {
        return;
    }
    match portraits.phase {
        Phase::Waiting => {
            if !portraits.models.iter().all(|e| roots.get(*e).is_ok_and(|(r, v)| r.animated() && v.get())) {
                return;
            }
            if portraits.frames == 0 {
                // Generously framed from the resting bounds, so the posed model is not cut in pass one.
                for i in 0..portraits.models.len() {
                    let (Some((lo, hi)), Ok((mut t, mut p))) = (bounds(portraits.models[i], &children, &meshes), cameras.get_mut(portraits.cameras[i])) else { continue };
                    let centre = (lo + hi) / 2.;
                    let span = (hi - lo).length().max(0.1) / FIRST_FILL;
                    *t = Transform::from_translation(centre + VIEW.normalize() * STAND_OFF).looking_at(centre, Vec3::Y);
                    *p = view(span);
                    portraits.aim[i] = (centre, span);
                }
            }
            portraits.frames += 1;
            if portraits.frames >= FRAMES {
                portraits.ask_copies(&mut c);
                portraits.phase = Phase::Measuring;
            }
        }
        Phase::Measuring => {
            if portraits.copied < portraits.copies.len() {
                return;
            }
            // A model not drawn yet (its pipeline still compiling): draw and measure again.
            if portraits.drawn.iter().any(Option::is_none) && portraits.retries < MAX_RETRIES {
                portraits.retries += 1;
                portraits.phase = Phase::Waiting;
                portraits.frames = 1;
                return;
            }
            for i in 0..portraits.models.len() {
                let (aim, span) = portraits.aim[i];
                let Some(drawn) = portraits.drawn[i] else {
                    portraits.framing.push(format!("slot {i}: nothing drawn in the first pass"));
                    continue;
                };
                let (new_aim, new_span) = reframe(aim, span, VIEW.normalize(), drawn);
                if let Ok((mut t, mut p)) = cameras.get_mut(portraits.cameras[i]) {
                    *t = Transform::from_translation(new_aim + VIEW.normalize() * STAND_OFF).looking_at(new_aim, Vec3::Y);
                    *p = view(new_span);
                }
                portraits.framing.push(format!("slot {i}: first pass drawn box {drawn:?} of {SIZE}, view {span:.2} m -> {new_span:.2} m"));
            }
            portraits.phase = Phase::Reframed;
            portraits.frames = 0;
        }
        Phase::Reframed => {
            portraits.frames += 1;
            if portraits.frames >= FRAMES {
                portraits.ask_copies(&mut c);
                portraits.phase = Phase::Copying;
            }
        }
        Phase::Copying => {}
    }
}

/// A render copied: in the first pass its drawn box is measured; in the final pass it becomes that slot's
/// still picture, and once all are in, the cameras, lights and models go.
fn copied(event: On<ScreenshotCaptured>, mut c: Commands, mut portraits: ResMut<Portraits>, mut images: ResMut<Assets<Image>>, parts: Query<Entity, With<PortraitPart>>) {
    let Some(slot) = portraits.copies.iter().position(|e| *e == event.entity) else { return };
    let copy = &event.image;
    let data = copy.data.clone().unwrap_or_default();
    if portraits.phase == Phase::Measuring {
        portraits.drawn[slot] = drawn_box(&data, SIZE);
    } else {
        // A fresh picture from the copied pixels (the copy's own texture settings are for reading back,
        // not for drawing), kept on the CPU side too so the style sheet can save it.
        let still = Image::new(
            copy.texture_descriptor.size,
            TextureDimension::D2,
            data,
            copy.texture_descriptor.format,
            bevy::asset::RenderAssetUsages::RENDER_WORLD | bevy::asset::RenderAssetUsages::MAIN_WORLD,
        );
        portraits.images[slot] = images.add(still);
    }
    portraits.copied += 1;
    if portraits.phase == Phase::Copying && portraits.copied == portraits.copies.len() {
        for e in &parts {
            c.entity(e).despawn();
        }
        portraits.done = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_drawn_box_is_found_and_reframing_centres_and_fills_it() {
        let size = SIZE;
        let mut data = vec![0u8; (size * size * 4) as usize];
        // A model drawn off-centre, upper left: x 100..200, y 60..140.
        for y in 60..140 {
            for x in 100..200 {
                data[((y * size + x) * 4 + 3) as usize] = 255;
            }
        }
        let b = drawn_box(&data, size).unwrap();
        assert_eq!(b, [100, 60, 200, 140]);
        let view = VIEW.normalize();
        let (aim, span) = reframe(Vec3::ZERO, 10., view, b);
        // Narrower (the box is 100 px of 512; it should fill 86%), and the aim moved left and up.
        assert!((span - 10. * 100. / (512. * FILL)).abs() < 1e-3);
        let forward = -view;
        let right = forward.cross(Vec3::Y).normalize();
        assert!(aim.dot(right) < 0., "aim moves left");
        assert!(aim.y > 0., "aim moves up");
    }
}
