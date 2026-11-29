//! Card portraits (BL-2961 U-5 and section 8; step L1): each team member's 3D model drawn once into a
//! small picture when the team changes, not six live cameras. A model gets its own render layer, camera
//! and light, off in a corner of the world; once every model has stood idle for a few frames, the cameras
//! stop and the pictures stay as they are.
use super::models::{self, Catalog, Character, Role};
use bevy::camera::{RenderTarget, visibility::RenderLayers};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;

/// Render layers 24 to 29 hold the six portrait models.
pub const LAYER_BASE: usize = 24;
/// Picture size in pixels: a card draws it at 74 px at 720p (148 at 1440p), the big disc at 274 (548).
const SIZE: u32 = 512;
/// Frames a ready model is drawn before its camera stops.
/// Frames every model is drawn, once all are visible, before the cameras stop (their textures and the
/// material swap take a few frames after the scene is ready).
const FRAMES: u32 = 30;

#[derive(Component)]
pub(super) struct PortraitPart;

/// The team's pictures, by team slot.
#[derive(Resource, Default)]
pub(super) struct Portraits {
    pub images: Vec<Handle<Image>>,
    models: Vec<Entity>,
    cameras: Vec<Entity>,
    frames: u32,
    pub done: bool,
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
            // Framed by the kind's own height (a floating kind where it floats), a three-quarter view.
            let h = catalog.height(key).max(0.3);
            let centre = at + Vec3::Y * (catalog.float_height(key) + h * 0.5);
            let distance = h * 0.62 / (FOV_DEG.to_radians() / 2.).tan();
            let eye = centre + Vec3::new(distance * 0.45, h * 0.12, distance * 0.89);
            let model = models::spawn(c, catalog, key, Role::Portrait(i), at);
            c.entity(model).insert(PortraitPart);
            let camera = c
                .spawn((
                    PortraitPart,
                    Camera3d::default(),
                    Camera { target: RenderTarget::Image(image.clone().into()), order: -3, clear_color: ClearColorConfig::Custom(Color::NONE), ..default() },
                    Transform::from_translation(eye).looking_at(centre, Vec3::Y),
                    Projection::Perspective(PerspectiveProjection { fov: FOV_DEG.to_radians(), near: 0.05, ..default() }),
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
            self.images.push(image);
            self.models.push(model);
            self.cameras.push(camera);
        }
    }
}

const FOV_DEG: f32 = 26.;
const LIGHT_LUX: f32 = 3000.;

/// Counts frames once every model stands animated and visible, then stops the cameras: the pictures are
/// done.
pub(super) fn update(mut portraits: ResMut<Portraits>, roots: Query<(&Character, &InheritedVisibility)>, mut cameras: Query<&mut Camera>) {
    if portraits.done || portraits.models.is_empty() {
        return;
    }
    if !portraits.models.iter().all(|e| roots.get(*e).is_ok_and(|(r, v)| r.animated() && v.get())) {
        return;
    }
    portraits.frames += 1;
    if portraits.frames >= FRAMES {
        for e in portraits.cameras.clone() {
            if let Ok(mut cam) = cameras.get_mut(e) {
                cam.is_active = false;
            }
        }
        portraits.done = true;
    }
}
