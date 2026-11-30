//! Card portraits (BL-2961 U-5 and section 8; step L1): each team member's 3D model drawn once into a
//! small picture when the team changes, not six live cameras. A model gets its own render layer, camera
//! and light, off in a corner of the world. Framing takes two passes, because an animated model (a flier
//! in flight, a long tail) is not where its resting bounds say: an orthographic camera first draws it
//! with room to spare, the drawn pixels are measured, and the view is moved and narrowed so the whole
//! model fills the same share of every picture, centred (orthographic, so the measure holds exactly). Then the final render is copied into a still picture and the cameras, lights
//! and models are removed. The cards show the still pictures.
use super::models::{self, Catalog, Character, Role};
use super::ui_parts::Portrait;
use std::collections::HashSet;
use bevy::camera::primitives::Aabb;
use bevy::camera::{RenderTarget, ScalingMode, visibility::{NoFrustumCulling, RenderLayers}};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::prelude::*;
use bevy::render::render_resource::{TextureDimension, TextureFormat};
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};

/// Render layers 24 to 29 hold the six team models, and 30 RED's for the Trainer Card (BL-3025 point 4).
pub const LAYER_BASE: usize = 24;
/// Picture size in pixels: a card draws it at 86 px at 720p (172 at 1440p), the big disc at 274 (548).
pub(super) const SIZE: u32 = 512;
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
/// A model not on screen after this many frames is given up (its card keeps the fallback picture).
const WAIT_LIMIT: u32 = 600;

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
    /// The still pictures by team slot (filled in as each final render is copied; the cards use these
    /// through `picture`).
    pub images: Vec<Handle<Image>>,
    /// The team slot each drawn picture belongs to (a kind with no model is not drawn).
    slots: Vec<usize>,
    /// The kinds by team slot, and each slot's picture until (or unless) its model's is ready. RED comes
    /// after the team (slot `team`) when his model is there.
    keys: Vec<String>,
    /// How many of the slots are the team's.
    team: usize,
    fallback: Vec<Portrait>,
    /// Drawn pictures whose model drew nothing at all.
    blank: Vec<bool>,
    /// Frames spent waiting for the models to appear.
    waited: u32,
    /// Kinds whose model never appeared (a missing or broken file): not drawn again.
    pub failed: HashSet<String>,
    /// A model was given up: draw the set again without it.
    pub redraw: bool,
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
    /// The first (wide) pass's last copy of each drawn picture, RGBA8 (for the style sheet's checks).
    first: Vec<Vec<u8>>,
}

/// The player's model key (the Trainer Card's picture).
const TRAINER: &str = "red";

/// Where portrait `i` stands, far from every map.
fn origin(i: usize) -> Vec3 {
    Vec3::new(3000. + i as f32 * 20., 0., 3000.)
}

impl Portraits {
    /// Starts drawing a picture of each kind (by team slot, model keys); replaces any earlier set.
    pub fn draw(&mut self, c: &mut Commands, images: &mut Assets<Image>, server: &AssetServer, catalog: &Catalog, keys: &[String], parts: &Query<Entity, With<PortraitPart>>) {
        for e in parts.iter() {
            c.entity(e).despawn();
        }
        let failed = std::mem::take(&mut self.failed);
        *self = Portraits { failed, ..default() };
        let mut all = keys[..keys.len().min(6)].to_vec();
        self.team = all.len();
        // RED, for the Trainer Card, drawn with the team (the same pass, one more camera).
        if catalog.has(TRAINER) && !self.failed.contains(TRAINER) {
            all.push(TRAINER.to_string());
        }
        let keys = &all[..];
        self.keys = keys.to_vec();
        self.images = vec![Handle::default(); keys.len()];
        self.fallback = keys.iter().map(|k| fallback(server, k)).collect();
        let todo = drawable(keys, |k| catalog.has(k) && !self.failed.contains(k));
        for i in todo {
            let key = &keys[i];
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
            self.slots.push(i);
            self.blank.push(false);
            self.drawn.push(None);
            self.aim.push((centre, h * 4.));
            self.models.push(model);
            self.cameras.push(camera);
        }
        // Nothing to draw (no kind has a model): the fallbacks are the pictures.
        self.done = self.models.is_empty();
    }

    /// Team slot `i`'s picture: its model's, once every picture is ready and if it drew; else FireRed's
    /// battle picture or the letter disc.
    pub fn picture(&self, i: usize) -> Portrait {
        let drawn = self.slots.iter().position(|s| *s == i).filter(|d| self.done && !self.blank[*d]);
        match drawn {
            Some(_) => Portrait::Model(self.images[i].clone()),
            None => self.fallback.get(i).cloned().unwrap_or(Portrait::Letter('?')),
        }
    }

    /// A kind's picture on any screen (BL-3025): the team's model picture when a team member is that kind
    /// and it is drawn, else the kind's fallback (FireRed's battle picture, else its letter).
    pub fn of_kind(&self, server: &AssetServer, key: &str) -> Portrait {
        self.keys[..self.team]
            .iter()
            .position(|k| k == key)
            .map(|i| self.picture(i))
            .filter(|p| matches!(p, Portrait::Model(_)))
            .unwrap_or_else(|| fallback(server, key))
    }

    /// Every team slot's picture.
    pub fn pictures(&self) -> Vec<Portrait> {
        (0..self.team).map(|i| self.picture(i)).collect()
    }

    /// The kind in team slot `i`, its first (wide) pass's picture (RGBA8, `SIZE` square) when it was drawn,
    /// and whether its final picture came out with nothing drawn (the style sheet's every-kind check, BL-3112).
    pub fn first_pass(&self, i: usize) -> (Option<&str>, Option<&[u8]>, bool) {
        let d = self.slots.iter().position(|s| *s == i);
        let first = d.and_then(|d| self.first.get(d)).filter(|v| !v.is_empty()).map(Vec::as_slice);
        (self.keys.get(i).map(String::as_str), first, d.is_some_and(|d| self.blank[d]))
    }

    /// RED's picture for the Trainer Card, once his model has been drawn (None without it).
    pub fn trainer(&self) -> Option<Portrait> {
        (self.keys.len() > self.team).then(|| self.picture(self.team)).filter(|p| matches!(p, Portrait::Model(_)))
    }

    fn ask_copies(&mut self, c: &mut Commands) {
        self.copied = 0;
        self.copies = self.targets.clone().into_iter().map(|t| c.spawn(Screenshot::image(t)).observe(copied).id()).collect();
    }
}

/// The team slots whose kind has a model (the others keep their fallback picture).
fn drawable(keys: &[String], has: impl Fn(&str) -> bool) -> Vec<usize> {
    (0..keys.len()).filter(|&i| has(&keys[i])).collect()
}

/// A kind's picture without its model: FireRed's front battle picture when the player's ROM provided one
/// (assets/battle), else its first letter.
pub(super) fn fallback(server: &AssetServer, key: &str) -> Portrait {
    let file = super::battle_screen::sprite_path(key, true);
    if models::asset_root().join(&file).is_file() { Portrait::Battle(server.load(file)) } else { letter(key) }
}

fn letter(key: &str) -> Portrait {
    Portrait::Letter(key.chars().next().filter(char::is_ascii_alphabetic).map_or('?', |c| c.to_ascii_uppercase()))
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
    mut roots: Query<(&mut Character, &InheritedVisibility)>,
    children: Query<&Children>,
    meshes: Query<(&Aabb, &GlobalTransform)>,
    mut cameras: Query<(&mut Transform, &mut Projection), With<Camera>>,
    (server, scenes, globals): (Res<AssetServer>, Query<&SceneRoot>, Query<&GlobalTransform>),
) {
    if portraits.done || portraits.models.is_empty() || portraits.redraw {
        return;
    }
    match portraits.phase {
        Phase::Waiting => {
            let ready: Vec<bool> = portraits.models.iter().map(|e| roots.get(*e).is_ok_and(|(r, v)| r.animated() && v.get())).collect();
            if ready.contains(&false) {
                // A model whose file is missing or broken never appears: give it up (its card keeps the
                // fallback picture) and draw the others again.
                portraits.waited += 1;
                let broken = |d: usize| scenes.get(portraits.models[d]).is_ok_and(|s| matches!(server.load_state(s.0.id()), bevy::asset::LoadState::Failed(_)));
                let given_up: Vec<usize> = (0..ready.len()).filter(|&d| !ready[d] && (broken(d) || portraits.waited >= WAIT_LIMIT)).collect();
                if !given_up.is_empty() {
                    for d in given_up {
                        let key = portraits.keys[portraits.slots[d]].clone();
                        portraits.framing.push(format!("{key}: its model did not appear; the card shows its other picture"));
                        portraits.failed.insert(key);
                    }
                    portraits.redraw = true;
                }
                return;
            }
            if portraits.frames == 0 {
                // One pose for both passes and the copy (BL-3106): an idle that moves between the measure and the
                // final picture (CATERPIE, measured crouched, drawn upright) put a head over the edge.
                for e in &portraits.models {
                    if let Ok((mut r, _)) = roots.get_mut(*e) {
                        r.hold_at(0.);
                    }
                    // A skinned mesh is culled by its rest pose's box, not its posed one. MAGNEMITE rests on the
                    // ground but floats in its idle, so the close second view left the rest box outside and drew
                    // nothing. A portrait's one model is never culled.
                    for part in children.iter_descendants(*e) {
                        c.entity(part).insert(NoFrustumCulling);
                    }
                }
                // Generously framed from the resting bounds, so the posed model is not cut in pass one.
                for i in 0..portraits.models.len() {
                    let (Some((lo, hi)), Ok((mut t, mut p))) = (bounds(portraits.models[i], &children, &meshes), cameras.get_mut(portraits.cameras[i])) else { continue };
                    let centre = (lo + hi) / 2.;
                    let span = (hi - lo).length().max(0.1) / FIRST_FILL;
                    *t = Transform::from_translation(centre + VIEW.normalize() * STAND_OFF).looking_at(centre, Vec3::Y);
                    *p = view(span);
                    portraits.aim[i] = (centre, span);
                    let root = globals.get(portraits.models[i]).map_or(Vec3::NAN, |g| g.translation());
                    let key = portraits.keys[portraits.slots[i]].clone();
                    portraits.framing.push(format!("{key}: first view from the mesh boxes: lo {lo:.3} hi {hi:.3}, aim {centre:.3}, view {span:.3} m; model origin {root:.3}"));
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
                    portraits.framing.push(format!("slot {i}: nothing drawn in the first pass; the card shows its other picture"));
                    portraits.blank[i] = true;
                    continue;
                };
                let (new_aim, new_span) = reframe(aim, span, VIEW.normalize(), drawn);
                if let Ok((mut t, mut p)) = cameras.get_mut(portraits.cameras[i]) {
                    *t = Transform::from_translation(new_aim + VIEW.normalize() * STAND_OFF).looking_at(new_aim, Vec3::Y);
                    *p = view(new_span);
                }
                // Where the posed model's parts (its joints and meshes) are, against the views' aims.
                let (mut plo, mut phi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
                for e in children.iter_descendants(portraits.models[i]) {
                    if let Ok(g) = globals.get(e) {
                        plo = plo.min(g.translation());
                        phi = phi.max(g.translation());
                    }
                }
                let key = portraits.keys[portraits.slots[i]].clone();
                portraits.framing.push(format!("{key}: first pass drawn box {drawn:?} of {SIZE}, view {span:.3} m -> {new_span:.3} m, aim {aim:.3} -> {new_aim:.3}; posed parts lo {plo:.3} hi {phi:.3}"));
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
        if portraits.first.len() <= slot {
            portraits.first.resize(slot + 1, Vec::new());
        }
        portraits.first[slot] = data;
    } else {
        // The final picture's own drawn box (BL-3106): a drawn pixel on the picture's edge means the model is cut.
        let team = portraits.slots[slot];
        let key = portraits.keys.get(team).cloned().unwrap_or_default();
        match drawn_box(&data, SIZE) {
            Some(b) if b[0] == 0 || b[1] == 0 || b[2] + 1 >= SIZE || b[3] + 1 >= SIZE => {
                portraits.framing.push(format!("{key}: final drawn box {b:?} of {SIZE} TOUCHES THE EDGE"));
            }
            Some(b) => {
                // The model fills its share of the picture (FILL), so no kind is framed tiny either.
                let share = (b[2] - b[0] + 1).max(b[3] - b[1] + 1) as f32 / SIZE as f32;
                let small = if share < FILL * 0.8 { " TOO SMALL" } else { "" };
                portraits.framing.push(format!("{key}: final drawn box {b:?} of {SIZE}, clear of the edge, fills {share:.2}{small}"));
            }
            // Nothing in the final picture: said, and the card shows its other picture rather than an empty disc.
            None => {
                portraits.framing.push(format!("{key}: final picture EMPTY, nothing drawn; the card shows its other picture"));
                portraits.blank[slot] = true;
            }
        }
        // A fresh picture from the copied pixels (the copy's own texture settings are for reading back,
        // not for drawing), kept on the CPU side too so the style sheet can save it.
        let still = Image::new(
            copy.texture_descriptor.size,
            TextureDimension::D2,
            data,
            copy.texture_descriptor.format,
            bevy::asset::RenderAssetUsages::RENDER_WORLD | bevy::asset::RenderAssetUsages::MAIN_WORLD,
        );
        let team = portraits.slots[slot];
        portraits.images[team] = images.add(still);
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
    fn a_kind_with_no_model_gets_no_picture_and_the_others_keep_their_slots() {
        let keys: Vec<String> = ["bulbasaur", "no-model", "pidgey"].map(String::from).into();
        let slots = drawable(&keys, |k| k != "no-model");
        assert_eq!(slots, [0, 2]);
        let fallback: Vec<Portrait> = keys.iter().map(|k| letter(k)).collect();
        let mut p = Portraits { images: vec![Handle::default(); 3], blank: vec![false; slots.len()], slots, keys, fallback, team: 3, ..default() };
        assert_eq!(p.picture(0), Portrait::Letter('B'), "the fallback until every picture is ready");
        p.done = true;
        assert!(matches!(p.picture(0), Portrait::Model(_)) && matches!(p.picture(2), Portrait::Model(_)));
        assert_eq!(p.picture(1), Portrait::Letter('N'));
        assert_eq!(p.picture(5), Portrait::Letter('?'));
        // A model that drew nothing keeps the fallback too.
        p.blank[1] = true;
        assert_eq!(p.picture(2), Portrait::Letter('P'));
        assert_eq!(letter("nidoran_f"), Portrait::Letter('N'));
        assert_eq!(letter("#412"), Portrait::Letter('?'));
        // No RED after the team: no Trainer Card picture, and the team's pictures are only the team's.
        assert_eq!(p.trainer(), None);
        assert_eq!(p.pictures().len(), 3);
    }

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
