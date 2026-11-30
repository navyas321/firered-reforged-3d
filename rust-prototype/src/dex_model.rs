//! The POKéDEX's 3D model (BL-3025 point 5): the highlighted kind, when caught and its Let's Go model is
//! there, stands live in the panel's big disc, turning slowly, instead of a still picture. One model, one
//! camera and one light on their own render layer far from every map, drawing into a picture the disc
//! shows; they go when the kind changes or the POKéDEX closes. Without the model the disc keeps the kind's
//! other picture (portraits::of_kind).
use super::models::{self, Catalog, Character, Role};
use bevy::camera::primitives::Aabb;
use bevy::camera::{RenderTarget, ScalingMode, visibility::RenderLayers};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;

/// Portrait slot 7 (render layer 31): after the team's six and RED's.
const SLOT: usize = 7;
const SIZE: u32 = 512;
/// Where the model stands, far from every map and from the team's portraits.
const AT: Vec3 = Vec3::new(4000., 0., 4000.);
/// The camera's direction from its aim, as the team's portraits look.
const VIEW: Vec3 = Vec3::new(0.45, 0.12, 0.89);
const STAND_OFF: f32 = 20.;
/// The model fills this share of the picture: its height, or the width it sweeps as it turns.
const FILL: f32 = 0.9;
/// Turns per second.
const TURN: f32 = 0.08;

#[derive(Resource, Default)]
pub(super) struct DexModel {
    /// The kind shown (model key), and its parts.
    key: Option<String>,
    model: Option<Entity>,
    parts: Vec<Entity>,
    camera: Option<Entity>,
    image: Handle<Image>,
    /// Framed and drawing: the disc may show it.
    pub ready: bool,
}

impl DexModel {
    /// The live picture of `key`, once it is framed.
    pub fn picture(&self, key: &str) -> Option<super::ui_parts::Portrait> {
        (self.ready && self.key.as_deref() == Some(key)).then(|| super::ui_parts::Portrait::Model(self.image.clone()))
    }

    fn clear(&mut self, c: &mut Commands) {
        for e in self.parts.drain(..).chain(self.model.take()) {
            c.entity(e).despawn();
        }
        *self = DexModel { image: std::mem::take(&mut self.image), ..default() };
    }
}

/// Keeps the model in step with the POKéDEX: the highlighted kind's while it is open and caught, nothing
/// otherwise; frames it once its meshes are there, and turns it.
#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    mut c: Commands,
    mut m: ResMut<DexModel>,
    dex: Res<super::pokedex_screen::PokedexScreen>,
    catalog: Option<Res<Catalog>>,
    mut images: ResMut<Assets<Image>>,
    time: Res<Time<Real>>,
    (mut roots, children, meshes): (Query<(&mut Character, &InheritedVisibility)>, Query<&Children>, Query<(&Aabb, &GlobalTransform)>),
    mut transforms: Query<(&mut Transform, Option<&mut Projection>)>,
) {
    let want = dex.open.then(|| dex.model_key.clone()).flatten().filter(|k| catalog.as_ref().is_some_and(|cat| cat.has(k)));
    if want != m.key {
        m.clear(&mut c);
        let (Some(key), Some(catalog)) = (want, catalog.as_ref()) else { return };
        if m.image == Handle::default() {
            m.image = images.add(Image::new_target_texture(SIZE, SIZE, TextureFormat::Rgba8UnormSrgb));
        }
        let layer = RenderLayers::layer(super::portraits::LAYER_BASE + SLOT);
        let model = models::spawn(&mut c, catalog, &key, Role::Portrait(SLOT), AT);
        let h = catalog.height(&key).max(0.3);
        let centre = AT + Vec3::Y * (catalog.float_height(&key) + h * 0.5);
        let camera = c
            .spawn((
                Camera3d::default(),
                Camera { target: RenderTarget::Image(m.image.clone().into()), order: -2, clear_color: ClearColorConfig::Custom(Color::NONE), ..default() },
                Transform::from_translation(centre + VIEW.normalize() * STAND_OFF).looking_at(centre, Vec3::Y),
                view(h / FILL),
                Tonemapping::None,
                Msaa::Sample4,
                layer.clone(),
            ))
            .id();
        let light = c
            .spawn((
                DirectionalLight { illuminance: 3000., shadows_enabled: false, ..default() },
                Transform::from_translation(AT + Vec3::new(-3., 6., 4.)).looking_at(AT, Vec3::Y),
                layer,
            ))
            .id();
        *m = DexModel { key: Some(key), model: Some(model), parts: vec![camera, light], camera: Some(camera), image: m.image.clone(), ready: false };
        return;
    }
    let (Some(model), Some(camera)) = (m.model, m.camera) else { return };
    // Framed once, from the resting bounds, when the model has appeared.
    // One pose, as every portrait (BL-3106): the idle held at its start, so the framing from the model's bounds
    // holds for what is drawn while it turns.
    if let Ok((mut r, _)) = roots.get_mut(model) {
        r.hold_at(0.);
    }
    if !m.ready && roots.get(model).is_ok_and(|(r, v)| r.animated() && v.get()) {
        if let Some((lo, hi)) = bounds(model, &children, &meshes) {
            let centre = (lo + hi) / 2.;
            // It turns, so its widest side view is the diagonal across the ground.
            let size = hi - lo;
            let span = size.y.max(size.x.hypot(size.z)).max(0.1) / FILL;
            if let Ok((mut t, Some(mut p))) = transforms.get_mut(camera) {
                *t = Transform::from_translation(centre + VIEW.normalize() * STAND_OFF).looking_at(centre, Vec3::Y);
                *p = view(span);
            }
            m.ready = true;
        }
    }
    if let Ok((mut t, _)) = transforms.get_mut(model) {
        t.rotate_y(time.delta_secs() * TURN * std::f32::consts::TAU);
    }
}

fn view(span: f32) -> Projection {
    Projection::Orthographic(OrthographicProjection { scaling_mode: ScalingMode::Fixed { width: span, height: span }, ..OrthographicProjection::default_3d() })
}

/// The world-space box around every mesh under `root`.
fn bounds(root: Entity, children: &Query<&Children>, meshes: &Query<(&Aabb, &GlobalTransform)>) -> Option<(Vec3, Vec3)> {
    let (mut lo, mut hi, mut any) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN), false);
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
