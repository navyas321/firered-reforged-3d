//! The POKéDEX's 3D model (BL-3025 point 5): the highlighted kind, when caught and its Let's Go model is
//! there, stands live in the panel's big disc, turning slowly and playing its idle, instead of a still picture.
//! One model, one camera and one light on their own render layer far from every map, drawing into a picture the
//! disc shows; they go when the kind changes or the POKéDEX closes. Without the model the disc keeps the kind's
//! other picture (portraits::of_kind).
//!
//! Framed as a portrait is (FT-9, D-315, BL-3125), with the portraits' own framing code: a first wide view on the turn
//! axis is drawn and measured, then the shown view is set from what was drawn, centred and filling `DEX_FILL` of the
//! picture. The model moves (it turns and plays its idle), so the measure is the box of drawn pixels over the whole
//! of that motion: `IDLE_MOMENTS` moments evenly over the idle at each of `ANGLES` turns evenly round, each held
//! (pose and turn) and drawn, together. Only then is it shown, turning and playing its idle.
use super::models::{self, Catalog, Character, Role};
use super::portraits::{self, SIZE, STAND_OFF, VIEW};
use bevy::camera::primitives::Aabb;
use bevy::camera::{RenderTarget, visibility::RenderLayers};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};

/// Portrait slot 7 (render layer 31): after the team's six and RED's.
const SLOT: usize = 7;
/// Where the model stands, far from every map and from the team's portraits.
const AT: Vec3 = Vec3::new(4000., 0., 4000.);
/// The box of everything the model draws over its motion fills this share of the picture (its longer side), so a
/// moment between the ones measured has room to spare.
pub(super) const DEX_FILL: f32 = 0.8;
/// Turns per second.
const TURN: f32 = 0.08;
/// The motion measured: this many moments of the idle, each at this many turns.
pub(super) const IDLE_MOMENTS: usize = 8;
pub(super) const ANGLES: usize = 8;
/// Frames a held pose and turn is drawn before it is copied, and frames the first view is drawn before measuring.
const POSE_FRAMES: u32 = 3;
const WARM_FRAMES: u32 = 30;
/// A first view where nothing was drawn (shaders still being made) is measured again, at most this often.
const MAX_RETRIES: u32 = 20;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Phase {
    #[default]
    Waiting,
    /// The motion's moments drawn in the first view, measured.
    Measuring,
    /// The style sheet's check (`verify`): the same moments drawn in the shown view, each measured.
    Checking,
    Shown,
}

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
    phase: Phase,
    frames: u32,
    /// The moment being drawn (0 .. IDLE_MOMENTS * ANGLES), the copy asked for it, and whether it came back.
    sample: usize,
    asked: Option<Entity>,
    copied: bool,
    idle_s: f32,
    /// The first view (aim, height) and the box of drawn pixels over the motion in it.
    aim: (Vec3, f32),
    union: Option<[u32; 4]>,
    retries: u32,
    /// The style sheet asks for the check of the shown view (FT-9's proof); its result is `checked`.
    pub verify: bool,
    /// Per moment, the box of drawn pixels in the shown view (None: nothing drawn), with the view's union.
    pub checked: Vec<Option<[u32; 4]>>,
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
        *self = DexModel { image: std::mem::take(&mut self.image), verify: self.verify, ..default() };
    }
}

/// The pose and turn of moment `k`: (seconds into the idle, turn in radians).
pub(super) fn moment(k: usize, idle_s: f32) -> (f32, f32) {
    let (i, a) = (k % IDLE_MOMENTS, k / IDLE_MOMENTS);
    (idle_s * i as f32 / IDLE_MOMENTS as f32, std::f32::consts::TAU * a as f32 / ANGLES as f32)
}

/// Keeps the model in step with the POKéDEX: the highlighted kind's while it is open and caught, nothing
/// otherwise; frames it once its meshes are there, then turns it and plays its idle.
#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    mut c: Commands,
    mut m: ResMut<DexModel>,
    dex: Res<super::pokedex_screen::PokedexScreen>,
    catalog: Option<Res<Catalog>>,
    mut images: ResMut<Assets<Image>>,
    time: Res<Time<Real>>,
    (mut roots, children, meshes, globals): (Query<(&mut Character, &InheritedVisibility)>, Query<&Children>, Query<(&Aabb, &GlobalTransform)>, Query<&GlobalTransform>),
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
                portraits::view(h * 4.),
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
        let idle_s = catalog.idle_seconds(&key);
        let verify = m.verify;
        *m = DexModel { key: Some(key), model: Some(model), parts: vec![camera, light], camera: Some(camera), image: m.image.clone(), idle_s, verify, ..default() };
        return;
    }
    let (Some(model), Some(camera)) = (m.model, m.camera) else { return };
    let set_view = |transforms: &mut Query<(&mut Transform, Option<&mut Projection>)>, aim: Vec3, span: f32| {
        if let Ok((mut t, Some(mut p))) = transforms.get_mut(camera) {
            *t = Transform::from_translation(aim + VIEW.normalize() * STAND_OFF).looking_at(aim, Vec3::Y);
            *p = portraits::view(span);
        }
    };
    let pose = |roots: &mut Query<(&mut Character, &InheritedVisibility)>, transforms: &mut Query<(&mut Transform, Option<&mut Projection>)>, k: usize, idle_s: f32| {
        let (t, turn) = moment(k, idle_s);
        if let Ok((mut r, _)) = roots.get_mut(model) {
            r.hold_at(t);
        }
        if let Ok((mut tr, _)) = transforms.get_mut(model) {
            tr.rotation = Quat::from_rotation_y(turn);
        }
    };
    match m.phase {
        Phase::Waiting => {
            if !roots.get(model).is_ok_and(|(r, v)| r.animated() && v.get()) {
                return;
            }
            if m.frames == 0 {
                // The first, wide view: on the turn axis, from the meshes' resting boxes and the posed parts.
                let rest = portraits::bounds(model, &children, &meshes);
                let Some(rest) = rest else { return };
                let posed = portraits::parts_box(model, &children, &globals).unwrap_or(rest);
                let (aim, span) = portraits::turning_first_view(AT, rest, posed);
                set_view(&mut transforms, aim, span);
                m.aim = (aim, span);
                portraits::unbox(&mut c, children.iter_descendants(model).filter(|p| meshes.contains(*p)));
                pose(&mut roots, &mut transforms, 0, m.idle_s);
            }
            m.frames += 1;
            if m.frames >= WARM_FRAMES {
                m.phase = Phase::Measuring;
                m.sample = 0;
                m.frames = 0;
                m.union = None;
            }
        }
        Phase::Measuring | Phase::Checking => {
            let total = IDLE_MOMENTS * ANGLES;
            if m.asked.is_some() && !m.copied {
                return;
            }
            if m.asked.is_some() && m.copied {
                m.asked = None;
                m.sample += 1;
                m.frames = 0;
            }
            if m.sample < total {
                if m.frames == 0 {
                    let (k, s) = (m.sample, m.idle_s);
                    pose(&mut roots, &mut transforms, k, s);
                }
                m.frames += 1;
                if m.frames >= POSE_FRAMES {
                    m.copied = false;
                    let image = m.image.clone();
                    m.asked = Some(c.spawn(Screenshot::image(image)).observe(copied).id());
                }
                return;
            }
            if m.phase == Phase::Measuring {
                match m.union {
                    // Not drawn yet (shaders still being made): measure again.
                    None if m.retries < MAX_RETRIES => {
                        m.retries += 1;
                        m.sample = 0;
                        m.frames = 0;
                    }
                    // Run past the wide view's edge: twice as wide, measured again.
                    Some(u) if portraits::at_edge(u) && m.retries < MAX_RETRIES => {
                        m.retries += 1;
                        let (aim, span) = (m.aim.0, m.aim.1 * 2.);
                        m.aim = (aim, span);
                        set_view(&mut transforms, aim, span);
                        m.union = None;
                        m.sample = 0;
                        m.frames = 0;
                    }
                    u => {
                        // The shown view, from what was drawn (portraits.rs's framing), and every part's box made
                        // anew for it, as a portrait's is (the renderer takes a box only when it changes).
                        if let Some(u) = u {
                            let (aim, span) = portraits::reframe_to(m.aim.0, m.aim.1, VIEW.normalize(), u, DEX_FILL);
                            set_view(&mut transforms, aim, span);
                        }
                        portraits::unbox(&mut c, children.iter_descendants(model).filter(|p| meshes.contains(*p)));
                        if m.verify {
                            m.phase = Phase::Checking;
                            m.checked.clear();
                            m.sample = 0;
                            m.frames = 0;
                        } else {
                            show(&mut m, &mut roots, &mut transforms, model);
                        }
                    }
                }
                return;
            }
            show(&mut m, &mut roots, &mut transforms, model);
        }
        Phase::Shown => {
            if let Ok((mut t, _)) = transforms.get_mut(model) {
                t.rotate_y(time.delta_secs() * TURN * std::f32::consts::TAU);
            }
        }
    }
}

/// Framed: the model turns from the front and plays its idle.
fn show(m: &mut DexModel, roots: &mut Query<(&mut Character, &InheritedVisibility)>, transforms: &mut Query<(&mut Transform, Option<&mut Projection>)>, model: Entity) {
    if let Ok((mut r, _)) = roots.get_mut(model) {
        r.hold(None);
    }
    if let Ok((mut t, _)) = transforms.get_mut(model) {
        t.rotation = Quat::IDENTITY;
    }
    m.phase = Phase::Shown;
    m.ready = true;
}

/// A moment's copy: its box of drawn pixels joins the first view's measure, or (checking) is kept per moment.
fn copied(event: On<ScreenshotCaptured>, mut m: ResMut<DexModel>) {
    if m.asked != Some(event.entity) {
        return;
    }
    let data = event.image.data.clone().unwrap_or_default();
    let b = portraits::drawn_box(&data, SIZE);
    if m.phase == Phase::Checking {
        m.checked.push(b);
    } else {
        m.union = portraits::merge_box(m.union, b);
    }
    m.copied = true;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_moments_cover_the_idle_and_the_whole_turn() {
        let ks: Vec<(f32, f32)> = (0..IDLE_MOMENTS * ANGLES).map(|k| moment(k, 2.0)).collect();
        assert_eq!(ks.len(), 64);
        assert_eq!(ks[0], (0., 0.));
        assert!((ks[IDLE_MOMENTS - 1].0 - 2.0 * 7. / 8.).abs() < 1e-6);
        let turns: std::collections::BTreeSet<u32> = ks.iter().map(|k| (k.1.to_degrees().round()) as u32).collect();
        assert_eq!(turns.into_iter().collect::<Vec<_>>(), [0, 45, 90, 135, 180, 225, 270, 315]);
    }
}
