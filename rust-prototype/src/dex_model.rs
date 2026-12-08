//! The POKéDEX's 3D model (BL-3025 point 5): the highlighted kind, when caught and its Let's Go model is
//! there, stands live in the panel's big disc, turning slowly and playing its idle, instead of a still picture.
//! One model, one camera and one light on their own render layer far from every map, drawing into a picture the
//! disc shows; they go when the kind changes or the POKéDEX closes. Without the model the disc keeps the kind's
//! other picture (portraits::of_kind).
//!
//! Framed from a measure taken at import (FT-9, D-315, BL-3125): the importer writes each kind's turning envelope, the
//! cylinder (distance from the turn axis, lowest and highest point) its model stays inside over every frame of its idle.
//! The view is set once from it (portraits::cylinder_view: on the axis, the cylinder's outline filling `DEX_FILL` of the
//! picture), so no moment of any turn is cut, and the model is shown on its first frame, turning and playing its idle.
//! An import from before FT-9 has no envelope: its model is framed from its meshes' boxes and posed parts, also at once.
//!
//! The style sheet's check (`verify`, `--style-dex`) measures what is drawn over `IDLE_MOMENTS` x `ANGLES` held
//! moments in the shown view: the proof of the import's cylinder, never part of the page.
use super::models::{self, Catalog, Character, Role};
use super::portraits::{self, SIZE, STAND_OFF, VIEW};
use bevy::camera::primitives::Aabb;
use bevy::camera::{RenderTarget, visibility::RenderLayers};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};

/// Portrait slot 7 (render layer 31): after the team's six and RED's.
pub(super) const SLOT: usize = 7;
/// Where the model stands, far from every map and from the team's portraits.
const AT: Vec3 = Vec3::new(4000., 0., 4000.);
/// The turning envelope's outline fills this share of the picture's side.
pub(super) const DEX_FILL: f32 = 0.8;
/// Turns per second.
const TURN: f32 = 0.08;
/// The style sheet's check: this many moments of the idle, each at this many turns, each held this many frames.
pub(super) const IDLE_MOMENTS: usize = 8;
pub(super) const ANGLES: usize = 8;
const POSE_FRAMES: u32 = 3;
/// Every part's box is given again this many frames after the model is shown (the renderer takes a box when it
/// changes; given once, a portrait's could be missed, portraits.rs).
const REBOX_FRAMES: u32 = 2;
/// The style sheet's check starts this many frames after the model is shown: in its first frames a model can still
/// be drawn empty (its pipelines being made; measured: the first one or two held moments of 24 kinds came back empty,
/// none later), which says nothing of the view.
const CHECK_AFTER: u32 = 30;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Phase {
    #[default]
    Waiting,
    Shown,
    /// The style sheet's check of the shown view, moment by moment.
    Checking,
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
    /// The model's file did not load: it will never be ready.
    pub failed: bool,
    phase: Phase,
    frames: u32,
    idle_s: f32,
    /// The view was set from the import's envelope (else from the meshes' boxes at once).
    framed_by_envelope: bool,
    /// The check's moment being drawn, the copy asked for it, and whether it came back.
    sample: usize,
    asked: Option<Entity>,
    copied: bool,
    /// The style sheet asks for the check of the shown view (FT-9's proof); per moment, the box of drawn pixels
    /// (None: nothing drawn); `checked_done` once all are in.
    pub verify: bool,
    pub checked: Vec<Option<[u32; 4]>>,
    pub checked_done: bool,
}

impl DexModel {
    /// The live picture of `key`, once it is framed.
    pub fn picture(&self, key: &str) -> Option<super::ui_parts::Portrait> {
        (self.ready && self.key.as_deref() == Some(key)).then(|| super::ui_parts::Portrait::Model(self.image.clone()))
    }

    /// Whether the shown view came from the import's turning envelope.
    pub fn framed_by_envelope(&self) -> bool {
        self.framed_by_envelope
    }

    fn clear(&mut self, c: &mut Commands) {
        for e in self.parts.drain(..).chain(self.model.take()) {
            c.entity(e).despawn();
        }
        *self = DexModel { image: std::mem::take(&mut self.image), verify: self.verify, ..default() };
    }
}

/// The check's moment `k` of `IDLE_MOMENTS` x `ANGLES`: (seconds into the idle, turn in radians). The moments are
/// spread evenly over the whole idle (each a different time) and the turns go round eight times, so a quick
/// repeating motion (a wing beat) is not met at the same phase each time.
pub(super) fn moment(k: usize, idle_s: f32) -> (f32, f32) {
    let n = IDLE_MOMENTS * ANGLES;
    (idle_s * k as f32 / n as f32, std::f32::consts::TAU * (k % ANGLES) as f32 / ANGLES as f32)
}

/// Keeps the model in step with the POKéDEX: the highlighted kind's while it is open and caught, nothing
/// otherwise; framed from the import's envelope as it is spawned, shown once it has appeared, turning and idling.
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
    (server, scenes): (Res<AssetServer>, Query<&SceneRoot>),
    (field, session, screen, fame): (Res<super::field_screen::Field>, Res<super::persistence::Session>, Res<super::battle_screen::Screen>, Res<super::fame_screen::FameScreen>),
) {
    // The POKéDEX's highlighted kind while it is open; else the Pokémon a script shows (S-4's choosing scene, mon_pic).
    // The kind's page after a first catch (after_catch.rs) shows its model too, while it is open.
    let caught_page = screen.after.as_ref().filter(|f| f.stage == super::battle_director::FlowStage::Dex).map(|f| f.key.clone());
    // The FAME CHECKER's person (fame_screen.rs) stands in the same disc while that screen is open.
    let shown = if dex.open { dex.model_key.clone() } else if fame.open { fame.model_key.clone() } else { caught_page.or_else(|| super::mon_pic::shown_key(&field, &session)) };
    let want = shown.filter(|k| catalog.as_ref().is_some_and(|cat| cat.has(k)));
    if want != m.key {
        m.clear(&mut c);
        let (Some(key), Some(catalog)) = (want, catalog.as_ref()) else { return };
        if m.image == Handle::default() {
            m.image = images.add(Image::new_target_texture(SIZE, SIZE, TextureFormat::Rgba8UnormSrgb));
        }
        let layer = RenderLayers::layer(super::portraits::LAYER_BASE + SLOT);
        let model = models::spawn(&mut c, catalog, &key, Role::Portrait(SLOT), AT);
        // FT-9: the view from the import's turning envelope, set as the model is spawned.
        let envelope = catalog.turn_envelope(&key);
        let (aim, span) = match envelope {
            Some((r, lo, hi)) => portraits::cylinder_view(AT, r, AT.y + lo, AT.y + hi, DEX_FILL),
            None => {
                let h = catalog.height(&key).max(0.3);
                (AT + Vec3::Y * (catalog.float_height(&key) + h * 0.5), h / DEX_FILL)
            }
        };
        let camera = c
            .spawn((
                Camera3d::default(),
                Camera { target: RenderTarget::Image(m.image.clone().into()), order: -2, clear_color: ClearColorConfig::Custom(Color::NONE), ..default() },
                Transform::from_translation(aim + VIEW.normalize() * STAND_OFF).looking_at(aim, Vec3::Y),
                portraits::view(span),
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
        *m = DexModel { key: Some(key), model: Some(model), parts: vec![camera, light], camera: Some(camera), image: m.image.clone(), idle_s, verify, framed_by_envelope: envelope.is_some(), ..default() };
        return;
    }
    let (Some(model), Some(camera)) = (m.model, m.camera) else { return };
    let boxes = |c: &mut Commands| portraits::unbox(c, children.iter_descendants(model).filter(|p| meshes.contains(*p)));
    match m.phase {
        Phase::Waiting => {
            // An import from before FT-9 holds the start of its idle, as before FT-9 (its framing comes from that pose).
            if let (Some(t), Ok((mut r, _))) = (held_at(m.framed_by_envelope), roots.get_mut(model)) {
                r.hold_at(t);
            }
            if scenes.get(model).is_ok_and(|s| matches!(server.load_state(s.0.id()), bevy::asset::LoadState::Failed(_))) {
                m.failed = true;
            }
            // Shown the frame the model has appeared, as before FT-9.
            if !roots.get(model).is_ok_and(|(r, v)| r.animated() && v.get()) {
                return;
            }
            if !m.framed_by_envelope {
                // An import from before FT-9: framed from the meshes' resting boxes and the posed parts together.
                let rest = portraits::bounds(model, &children, &meshes);
                if let Some(rest) = rest {
                    let posed = portraits::parts_box(model, &children, &globals).unwrap_or(rest);
                    let (lo, hi) = (rest.0.min(posed.0), rest.1.max(posed.1));
                    let (aim, size) = ((lo + hi) / 2., hi - lo);
                    if let Ok((mut t, Some(mut p))) = transforms.get_mut(camera) {
                        *t = Transform::from_translation(aim + VIEW.normalize() * STAND_OFF).looking_at(aim, Vec3::Y);
                        *p = portraits::view(size.y.max(size.x.hypot(size.z)).max(0.1) / DEX_FILL);
                    }
                }
            }
            boxes(&mut c);
            m.phase = Phase::Shown;
            m.frames = 0;
            m.ready = true;
        }
        Phase::Shown => {
            m.frames += 1;
            if let (Some(t), Ok((mut r, _))) = (held_at(m.framed_by_envelope), roots.get_mut(model)) {
                r.hold_at(t);
            }
            if m.frames == REBOX_FRAMES {
                boxes(&mut c);
            }
            if let Ok((mut t, _)) = transforms.get_mut(model) {
                t.rotate_y(time.delta_secs() * TURN * std::f32::consts::TAU);
            }
            if m.verify && !m.checked_done && m.frames > CHECK_AFTER {
                m.phase = Phase::Checking;
                m.checked.clear();
                m.sample = 0;
                m.frames = 0;
            }
        }
        Phase::Checking => {
            if m.asked.is_some() && !m.copied {
                return;
            }
            if m.asked.take().is_some() {
                m.sample += 1;
                m.frames = 0;
            }
            if m.sample >= IDLE_MOMENTS * ANGLES {
                if let Ok((mut r, _)) = roots.get_mut(model) {
                    r.hold(held_at(m.framed_by_envelope));
                }
                if let Ok((mut t, _)) = transforms.get_mut(model) {
                    t.rotation = Quat::IDENTITY;
                }
                m.checked_done = true;
                m.phase = Phase::Shown;
                m.frames = CHECK_AFTER + 1;
                return;
            }
            if m.frames == 0 {
                let (t, turn) = moment(m.sample, m.idle_s);
                if let Ok((mut r, _)) = roots.get_mut(model) {
                    r.hold_at(t);
                }
                if let Ok((mut tr, _)) = transforms.get_mut(model) {
                    tr.rotation = Quat::from_rotation_y(turn);
                }
            }
            m.frames += 1;
            if m.frames >= POSE_FRAMES {
                m.copied = false;
                let image = m.image.clone();
                m.asked = Some(c.spawn(Screenshot::image(image)).observe(copied).id());
            }
        }
    }
}

/// The pose a shown model holds: none for a model framed by its import's turning envelope (it plays its idle: the
/// envelope holds every moment of it); the start of its idle for one from an import before FT-9, as before FT-9, since
/// its framing comes from that one pose's boxes.
pub(super) fn held_at(framed_by_envelope: bool) -> Option<f32> {
    (!framed_by_envelope).then_some(0.)
}

/// A check moment's copy: its box of drawn pixels.
fn copied(event: On<ScreenshotCaptured>, mut m: ResMut<DexModel>) {
    if m.asked != Some(event.entity) {
        return;
    }
    let data = event.image.data.clone().unwrap_or_default();
    let b = portraits::drawn_box(&data, SIZE);
    m.checked.push(b);
    m.copied = true;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An import without the envelope (a player whose Let's Go files were not found at update) is held at the start of
    /// its idle, as before FT-9; one with it plays its idle.
    #[test]
    fn a_model_without_its_envelope_is_held_as_before_ft9() {
        let row = |s: &str| serde_json::from_str::<serde_json::Value>(s).unwrap();
        let old = row(r#"{"key": "magnemite", "idle_s": 2.0}"#);
        let new = row(r#"{"key": "magnemite", "idle_s": 2.0, "turn_radius_m": 0.5, "turn_low_m": 0.8, "turn_high_m": 1.4}"#);
        assert_eq!(held_at(super::super::models::turn_envelope(&old).is_some()), Some(0.), "no envelope: held");
        assert_eq!(held_at(super::super::models::turn_envelope(&new).is_some()), None, "with it: playing");
    }

    #[test]
    fn the_check_moments_cover_the_idle_and_the_whole_turn() {
        let ks: Vec<(f32, f32)> = (0..IDLE_MOMENTS * ANGLES).map(|k| moment(k, 2.0)).collect();
        assert_eq!(ks.len(), 64);
        assert_eq!(ks[0], (0., 0.));
        assert!((ks[63].0 - 2.0 * 63. / 64.).abs() < 1e-6, "64 times through the idle");
        assert_eq!(ks.iter().map(|k| k.0.to_bits()).collect::<std::collections::BTreeSet<_>>().len(), 64);
        let turns: std::collections::BTreeSet<u32> = ks.iter().map(|k| (k.1.to_degrees().round()) as u32).collect();
        assert_eq!(turns.into_iter().collect::<Vec<_>>(), [0, 45, 90, 135, 180, 225, 270, 315]);
    }
}
