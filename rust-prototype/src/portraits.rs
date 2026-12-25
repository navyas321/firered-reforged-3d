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
/// How far the camera stands from its aim (orthographic: only the direction matters).
pub(super) const STAND_OFF: f32 = 20.;
pub(super) const LIGHT_LUX: f32 = 3000.;
/// Where a picture's light stands from the model it lights: above, to the left and in front.
pub(super) const LIGHT_FROM: Vec3 = Vec3::new(-3., 6., 4.);
/// The whole drawn model fills this share of the picture (its longer side), centred.
pub(super) const FILL: f32 = 0.86;
/// The first pass draws the resting bounds at this share, leaving room for the pose.
pub(super) const FIRST_FILL: f32 = 0.4;
/// The three-quarter view the camera looks from (towards the model's face).
pub(super) const VIEW: Vec3 = Vec3::new(0.45, 0.12, 0.89);
/// A pixel counts as drawn above this alpha.
const DRAWN: u8 = 8;

#[derive(Component)]
pub(super) struct PortraitPart;

/// A part of the PC boxes' portraits (their own set, `BoxPortraits`): never despawned with the team's.
#[derive(Component)]
pub(super) struct BoxPart;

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
    /// Where this set's slots start among the render layers and the places far from the map (0 for the team's; the boxes' set stands after them).
    base: usize,
    /// The save is a girl's and her model is installed: the Trainer Card's picture is hers.
    pub girl: bool,
    /// The still pictures by team slot (filled in as each final render is copied; the cards use these
    /// through `picture`).
    pub images: Vec<Handle<Image>>,
    /// Each kind's finished picture, kept across redraws and reorders: the 3D picture follows the Pokemon (its kind), never the
    /// slot, and a card keeps showing it while the set is drawn again (owner 2026-12-07: the 3D sprites flashed to 2D when
    /// a Pokemon was moved).
    kept: std::collections::HashMap<String, Handle<Image>>,
    /// The team slot each drawn picture belongs to (a kind with no model is not drawn).
    slots: Vec<usize>,
    /// The kinds by team slot, and each slot's picture until (or unless) its model's is ready. RED comes
    /// after the team (slot `team`) when his model is there.
    keys: Vec<String>,
    /// How many of the slots are the team's.
    team: usize,
    fallback: Vec<Portrait>,
    /// FireRed's egg icon for a party card (BR-9), when the player's file made it (assets/battle/egg_card_icon.png).
    egg_icon: Option<Portrait>,
    /// Drawn pictures whose model drew nothing at all.
    blank: Vec<bool>,
    /// A model that drew nothing in a frame that drew every mesh it shows with its pipeline (or whose pipeline can never be made): not a
    /// load still to come but a broken model or view. Each is said here; the smokes fail on any (`errors`), and its card keeps its other
    /// picture. Kept across the set's redraws.
    pub errors: Vec<String>,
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
    /// FT-8: the moment of each model's idle its portrait holds (seconds), where the face is most level.
    holds: Vec<f32>,
    cameras: Vec<Entity>,
    phase: Phase,
    /// The extract count (`ViewsDrawn::extracts`) when the pass's pose and views were set: its copy is asked for once every camera's view
    /// was drawn whole in a frame that cannot have missed them. None until the pass is set.
    since: Option<u64>,
    pub done: bool,
    /// Each model's framing (for the style sheet's result file).
    pub framing: Vec<String>,
    /// The first (wide) pass's last copy of each drawn picture, RGBA8 (for the style sheet's checks).
    first: Vec<Vec<u8>>,
    /// Each drawn picture's final view (aim, height of the view in metres), by draw index.
    finals: std::collections::HashMap<usize, (Vec3, f32)>,
    /// Each drawn model's own height in metres, by draw index: the bounds of its meshes as it stands (hair and ears
    /// included), measured with the first view.
    model_h: std::collections::HashMap<usize, f32>,
    /// What each final picture shows of its model's size, by team slot (0.10.1, Y-13): see `stage_scale`.
    stage_pics: std::collections::HashMap<usize, super::stage_scale::Pic>,
}

/// The PC boxes' set stands after the team's, RED's and the extras' slots (layers `LAYER_BASE + BOX_BASE` on).
pub(super) const BOX_BASE: usize = 20;
/// How many kinds a box's set draws at once.
pub(super) const BOX_BATCH: usize = 10;

/// The pictures of the Pokemon in the PC boxes (D-568): each kind (species, form, shiny: the model's key) is drawn once, in sets of
/// `BOX_BATCH`, then kept (at half size) for every box: opening one costs nothing a frame.
#[derive(Resource)]
pub(super) struct BoxPortraits {
    set: Portraits,
    /// The kinds the set in flight draws, in slot order.
    batch: Vec<String>,
    cache: std::collections::HashMap<String, Handle<Image>>,
    /// Kinds with no picture of their model (no model, or it drew nothing): they keep the 2D picture.
    none: HashSet<String>,
    /// Counts the pictures that arrived (the screen draws again when it changes).
    pub generation: u32,
}

impl Default for BoxPortraits {
    fn default() -> Self {
        Self { set: Portraits { base: BOX_BASE, ..default() }, batch: Vec::new(), cache: default(), none: default(), generation: 0 }
    }
}

impl BoxPortraits {
    /// A kind's kept picture of its model.
    pub fn model(&self, key: &str) -> Option<Portrait> {
        self.cache.get(key).map(|h| Portrait::Model(h.clone()))
    }
    /// The models of the boxes' sets that drew nothing in a frame drawn whole, or whose pipeline can never be made (`Portraits::errors`).
    pub fn errors(&self) -> &[String] {
        &self.set.errors
    }
    /// A set is being drawn.
    pub fn busy(&self) -> bool {
        !self.batch.is_empty()
    }
    fn settled(&self, key: &str) -> bool {
        self.cache.contains_key(key) || self.none.contains(key)
    }
}

/// A picture at half its size (each pixel the mean of four, weighted by their alpha so a clear edge takes no colour from the clear).
fn shrink(img: &Image) -> Option<Image> {
    let data = img.data.as_ref()?;
    let n = SIZE as usize;
    if data.len() != n * n * 4 {
        return None;
    }
    let m = n / 2;
    let mut out = vec![0u8; m * m * 4];
    for y in 0..m {
        for x in 0..m {
            let (mut r, mut g, mut b, mut a) = (0u32, 0u32, 0u32, 0u32);
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let i = ((2 * y + dy) * n + 2 * x + dx) * 4;
                let w = u32::from(data[i + 3]);
                r += u32::from(data[i]) * w;
                g += u32::from(data[i + 1]) * w;
                b += u32::from(data[i + 2]) * w;
                a += w;
            }
            let o = (y * m + x) * 4;
            if a > 0 {
                out[o] = (r / a) as u8;
                out[o + 1] = (g / a) as u8;
                out[o + 2] = (b / a) as u8;
                out[o + 3] = (a / 4) as u8;
            }
        }
    }
    let mut size = img.texture_descriptor.size;
    size.width = m as u32;
    size.height = m as u32;
    Some(Image::new(size, TextureDimension::D2, out, img.texture_descriptor.format, bevy::asset::RenderAssetUsages::RENDER_WORLD))
}

/// Keeps the pictures of the set that finished and starts the next: the kinds of the box on screen that have none yet.
#[allow(clippy::too_many_arguments)]
pub(super) fn box_feed(
    mut c: Commands,
    mut boxes: ResMut<BoxPortraits>,
    screen: Res<super::boxes_screen::BoxesScreen>,
    session: Res<super::persistence::Session>,
    catalog: Option<Res<Catalog>>,
    mut images: ResMut<Assets<Image>>,
    server: Res<AssetServer>,
    parts: Query<Entity, With<BoxPart>>,
) {
    let Some(catalog) = catalog else { return };
    let boxes = &mut *boxes;
    if !boxes.batch.is_empty() {
        if boxes.set.redraw {
            // A model was given up: the set again without it.
            let keys = boxes.batch.clone();
            boxes.set.draw_box(&mut c, &mut images, &server, &catalog, &keys, &parts);
            return;
        }
        if !boxes.set.done {
            return;
        }
        for (i, key) in std::mem::take(&mut boxes.batch).into_iter().enumerate() {
            let kept = match boxes.set.picture(i) {
                Portrait::Model(h) => images.get(&h).and_then(shrink).map(|small| (h, images.add(small))),
                _ => None,
            };
            match kept {
                Some((big, small)) => {
                    images.remove(&big);
                    boxes.cache.insert(key, small);
                }
                None => {
                    boxes.none.insert(key);
                }
            }
        }
        boxes.generation += 1;
    }
    if !screen.open {
        return;
    }
    let data = &session.data;
    let mut want: Vec<String> = Vec::new();
    for b in session.state.storage.boxes[screen.box_id].iter().flatten().filter(|b| !b.is_egg) {
        let key = models::box_pokemon_key(data, b);
        if boxes.settled(&key) || want.contains(&key) {
            continue;
        }
        if !catalog.has(&key) {
            boxes.none.insert(key);
            boxes.generation += 1;
            continue;
        }
        want.push(key);
    }
    want.truncate(BOX_BATCH);
    if want.is_empty() {
        return;
    }
    boxes.batch = want.clone();
    boxes.set.draw_box(&mut c, &mut images, &server, &catalog, &want, &parts);
}

/// Where portrait `i` stands, far from every map.
pub(super) fn origin(i: usize) -> Vec3 {
    Vec3::new(3000. + i as f32 * 20., 0., 3000.)
}

impl Portraits {
    /// Starts drawing a picture of each kind (by team slot, model keys); replaces any earlier set.
    pub fn draw(&mut self, c: &mut Commands, images: &mut Assets<Image>, server: &AssetServer, catalog: &Catalog, keys: &[String], parts: &Query<Entity, With<PortraitPart>>) {
        self.draw_with(c, images, server, catalog, keys, &[], parts);
    }
    /// `draw`, and after RED the pictures `extra` asks for (Oak's welcome: OAK and NIDORAN F, S-3). An extra never
    /// takes the POKéDEX model's slot or a later one (dex_model's render layer): one that would is left out.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_with(&mut self, c: &mut Commands, images: &mut Assets<Image>, server: &AssetServer, catalog: &Catalog, keys: &[String], extra: &[String], parts: &Query<Entity, With<PortraitPart>>) {
        self.draw_set(c, images, server, catalog, keys, extra, parts.iter().collect());
    }
    /// The PC boxes' set: up to `BOX_BATCH` kinds (no RED, no extras), in parts of their own.
    pub fn draw_box(&mut self, c: &mut Commands, images: &mut Assets<Image>, server: &AssetServer, catalog: &Catalog, keys: &[String], parts: &Query<Entity, With<BoxPart>>) {
        self.draw_set(c, images, server, catalog, keys, &[], parts.iter().collect());
    }
    #[allow(clippy::too_many_arguments)]
    fn draw_set(&mut self, c: &mut Commands, images: &mut Assets<Image>, server: &AssetServer, catalog: &Catalog, keys: &[String], extra: &[String], old: Vec<Entity>) {
        for e in old {
            c.entity(e).despawn();
        }
        let failed = std::mem::take(&mut self.failed);
        let kept = std::mem::take(&mut self.kept);
        let errors = std::mem::take(&mut self.errors);
        let (base, girl) = (self.base, self.girl);
        *self = Portraits { failed, kept, errors, base, girl, ..default() };
        let mark = |c: &mut Commands, e: Entity| {
            if base > 0 { c.entity(e).try_insert(BoxPart); } else { c.entity(e).try_insert(PortraitPart); }
        };
        self.egg_icon = models::asset_root().join("battle/egg_card_icon.png").is_file().then(|| Portrait::Battle(server.load("battle/egg_card_icon.png")));
        let mut all = keys[..keys.len().min(if base > 0 { BOX_BATCH } else { 6 })].to_vec();
        self.team = all.len();
        // RED, for the Trainer Card, drawn with the team (the same pass, one more camera).
        let player = self.player();
        if base == 0 && catalog.has(player) && !self.failed.contains(player) {
            all.push(player.to_string());
        }
        for key in extra {
            if all.len() < super::dex_model::SLOT {
                all.push(key.clone());
            }
        }
        let keys = &all[..];
        self.keys = keys.to_vec();
        self.images = vec![Handle::default(); keys.len()];
        self.fallback = keys.iter().map(|k| fallback(server, k)).collect();
        let todo = drawable(keys, |k| catalog.has(k) && !self.failed.contains(k));
        for i in todo {
            let key = &keys[i];
            let layer = RenderLayers::layer(LAYER_BASE + base + i);
            let image = images.add(Image::new_target_texture(SIZE, SIZE, TextureFormat::Rgba8UnormSrgb));
            let at = origin(base + i);
            let model = models::spawn(c, catalog, key, Role::Portrait(base + i), at);
            c.entity(model).try_insert(models::StillPicture);
            mark(c, model);
            let h = catalog.height(key).max(0.3);
            let centre = at + Vec3::Y * (catalog.float_height(key) + h * 0.5);
            let camera = c
                .spawn((
                    Camera3d::default(),
                    Camera { target: RenderTarget::Image(image.clone().into()), order: -3, clear_color: ClearColorConfig::Custom(Color::NONE), ..default() },
                    Transform::from_translation(centre + VIEW.normalize() * STAND_OFF).looking_at(centre, Vec3::Y),
                    view(h * 4.),
                    Tonemapping::None,
                    Msaa::Sample4,
                    layer.clone(),
                    super::gpu_uploads::WatchDrawn,
                ))
                .id();
            mark(c, camera);
            let light = c
                .spawn((
                DirectionalLight { illuminance: LIGHT_LUX, shadows_enabled: false, ..default() },
                Transform::from_translation(at + LIGHT_FROM).looking_at(at, Vec3::Y),
                layer,
            ))
                .id();
            mark(c, light);
            self.targets.push(image);
            self.slots.push(i);
            self.blank.push(false);
            self.drawn.push(None);
            self.aim.push((centre, h * 4.));
            self.models.push(model);
            self.holds.push(catalog.portrait_s(key));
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
            // Not ready yet (the set is being drawn again): the kind's kept picture, never the 2D one while a 3D one exists.
            None => match self.keys.get(i).and_then(|k| self.kept.get(k)) {
                Some(h) if !self.slots.contains(&i) || !self.done => Portrait::Model(h.clone()),
                _ => self.fallback.get(i).cloned().unwrap_or(Portrait::Letter('?')),
            },
        }
    }

    /// The kind's own 3D picture, if one was ever finished: it follows the Pokemon wherever it moves.
    pub fn kept_of(&self, key: &str) -> Option<Portrait> {
        self.kept.get(key).map(|h| Portrait::Model(h.clone()))
    }

    /// Team slot `i`'s picture when the set holds the kind `key` there, else the kind's own fallback (FireRed's battle picture, else its
    /// letter): a screen that shows a party the set has not been drawn for yet (the boxes' Summary lends the party) never shows
    /// another kind's picture on a card.
    pub fn picture_of(&self, server: &AssetServer, i: usize, key: &str) -> Portrait {
        self.picture_by_kind(i, key).unwrap_or_else(|| fallback(server, key))
    }

    /// `picture_of` without the fallback: None where the card needs the kind's FireRed picture or letter (no model of the kind was ever finished
    /// and the set's slot `i` holds another kind).
    fn picture_by_kind(&self, i: usize, key: &str) -> Option<Portrait> {
        match self.picture(i) {
            p @ Portrait::Model(_) if self.keys.get(i).is_some_and(|k| k == key) => Some(p),
            // The party was reordered or is being drawn again: the picture is the kind's, found by the kind.
            _ => self.kept_of(key).or_else(|| self.keys.get(i).is_some_and(|k| k == key).then(|| self.picture(i))),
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

    /// An egg's card picture: FireRed's egg icon, or a letter E where the file has none.
    pub fn egg_icon(&self) -> Portrait {
        self.egg_icon.clone().unwrap_or(Portrait::Letter('E'))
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

    /// The player's model key (the Trainer Card's picture).
    fn player(&self) -> &'static str {
        models::player_key(self.girl, |_| true)
    }

    /// The player's picture for the Trainer Card, once his model has been drawn (None without it).
    pub fn trainer(&self) -> Option<Portrait> {
        self.extra(self.player())
    }
    /// A picture drawn after the team's (RED's, or one `draw_with` asked for), once its model has been drawn.
    pub fn extra(&self, key: &str) -> Option<Portrait> {
        let i = self.team + self.keys[self.team..].iter().position(|k| k == key)?;
        Some(self.picture(i)).filter(|p| matches!(p, Portrait::Model(_)))
    }

    /// How a drawn picture sits against its model's size (the view's metres across, where the model stands, the box
    /// drawn), for a stage that shows figures at one scale (`stage_scale`): None until the picture is drawn.
    pub fn stage_pic(&self, key: &str) -> Option<super::stage_scale::Pic> {
        let i = self.team + self.keys[self.team..].iter().position(|k| k == key)?;
        self.extra(key)?;
        self.stage_pics.get(&i).copied()
    }

    /// Every picture of the set is drawn (or given up) and none waits to be drawn again: what `picture` and `trainer` say now is final.
    pub fn settled(&self) -> bool {
        self.done && !self.redraw
    }

    /// A kind's picture cannot be made (its model never appeared, or drew nothing): the stage treats it as a model that is
    /// not there (Y-13c). False while it is still being drawn.
    pub fn unmakeable(&self, key: &str) -> bool {
        if self.failed.contains(key) {
            return true;
        }
        let Some(i) = self.keys.get(self.team..).and_then(|k| k.iter().position(|k| k == key)) else { return false };
        self.done && !self.stage_pics.contains_key(&(self.team + i))
    }

    fn ask_copies(&mut self, c: &mut Commands) {
        self.copied = 0;
        self.copies = self.targets.clone().into_iter().map(|t| c.spawn(Screenshot::image(t)).observe(copied).id()).collect();
    }
}

/// True when the party's kinds are the same set as before and only their order changed (a swap, a move): the pictures follow
/// the kinds, so nothing needs drawing again. `team` is how many of the keys are the party's; the rest (RED, extras) must match.
pub(super) fn only_reordered(old: &[String], new: &[String], team: usize) -> bool {
    if old.len() != new.len() || team > new.len() || new[team..] != old[team..] {
        return false;
    }
    let (mut a, mut b) = (new[..team].to_vec(), old[..team].to_vec());
    a.sort();
    b.sort();
    a == b
}

/// The team slots whose kind has a model (the others keep their fallback picture).
fn drawable(keys: &[String], has: impl Fn(&str) -> bool) -> Vec<usize> {
    (0..keys.len()).filter(|&i| has(&keys[i])).collect()
}

/// A kind's picture without its model: FireRed's front battle picture when the player's ROM provided one
/// (assets/battle), else its party icon (0.21.0), else its first letter.
pub(super) fn fallback(server: &AssetServer, key: &str) -> Portrait {
    let root = models::asset_root();
    match pick(|file| root.join(file).is_file(), key) {
        Pick::Front(file) => Portrait::Battle(server.load(file)),
        Pick::Icon(file) => Portrait::Icon(server.load(file)),
        Pick::Letter => letter(key),
    }
}

/// The file a kind's party icon is read from (made by tools/import_battle_art.py: two 32 by 32 frames, the first on top).
pub(super) fn icon_path(key: &str) -> String {
    format!("battle/{}_icon.png", firered_native_prototype::forms::kanto_key(key).to_lowercase())
}

/// Which of a kind's pictures the fallback draws (`has` says whether a file under the assets exists).
#[derive(Debug, PartialEq)]
pub(super) enum Pick {
    Front(String),
    Icon(String),
    Letter,
}

pub(super) fn pick(has: impl Fn(&str) -> bool, key: &str) -> Pick {
    // A shiny key (`models::worn_key` for a kind with no model) draws FireRed's front in its shiny colours (import_battle_art.py writes
    // <key>_front_shiny.png for every kind); FireRed's party icons have no shiny colours, so the icon and the letter are the kind's own.
    let (kind, shiny) = super::billboard::kind_and_shiny(key);
    let front = super::billboard::picture_file(kind, super::billboard::Side::Front, shiny);
    if has(&front) {
        return Pick::Front(front);
    }
    let icon = icon_path(kind);
    if has(&icon) { Pick::Icon(icon) } else { Pick::Letter }
}

fn letter(key: &str) -> Portrait {
    Portrait::Letter(key.chars().next().filter(char::is_ascii_alphabetic).map_or('?', |c| c.to_ascii_uppercase()))
}

/// An orthographic view `span` metres high and wide.
pub(super) fn view(span: f32) -> Projection {
    Projection::Orthographic(OrthographicProjection { scaling_mode: ScalingMode::Fixed { width: span, height: span }, ..OrthographicProjection::default_3d() })
}

/// The world-space box around every mesh under `root` (its resting pose).
pub(super) fn bounds(root: Entity, children: &Query<&Children>, meshes: &Query<(&Aabb, &GlobalTransform)>) -> Option<(Vec3, Vec3)> {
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

/// The world-space box around the origins of every part under `root` (its joints and meshes) as posed now.
pub(super) fn parts_box(root: Entity, children: &Query<&Children>, globals: &Query<&GlobalTransform>) -> Option<(Vec3, Vec3)> {
    let mut points = children.iter_descendants(root).filter_map(|e| globals.get(e).ok()).map(GlobalTransform::translation).peekable();
    points.peek()?;
    Some(points.fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), p| (lo.min(p), hi.max(p))))
}

/// The first, wide view: aimed at the middle of the meshes' resting boxes and the posed parts together, its
/// height that box's diagonal over `FIRST_FILL`.
fn first_view(rest: (Vec3, Vec3), posed: (Vec3, Vec3)) -> (Vec3, f32) {
    let (lo, hi) = (rest.0.min(posed.0), rest.1.max(posed.1));
    ((lo + hi) / 2., (hi - lo).length().max(0.1) / FIRST_FILL)
}

/// Half the size of the box a portrait's part is given (metres): more than any view of it ever holds.
const EVERYWHERE: f32 = 1.0e5;

/// These parts' boxes made ones that hold every place a view can see (BL-3112), so nothing leaves them out of
/// a view. Replaced, not removed: the renderer keeps its own copy of a part's box and takes a new one when the
/// box changes; a removed box is no change to it (measured: removed at the first pass, MAGNEMITE's final
/// picture was still empty; removed or replaced when the second view is set, it was drawn).
pub(super) fn unbox(c: &mut Commands, parts: impl Iterator<Item = Entity>) {
    let everywhere = Aabb { center: bevy::math::Vec3A::ZERO, half_extents: bevy::math::Vec3A::splat(EVERYWHERE) };
    for part in parts {
        c.entity(part).try_insert((NoFrustumCulling, everywhere));
    }
}

/// The box of drawn pixels in an RGBA8 picture: left, top, right, bottom (exclusive).
pub(super) fn drawn_box(data: &[u8], size: u32) -> Option<[u32; 4]> {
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
    reframe_to(aim, span, eye_dir, drawn, FILL)
}

/// The two boxes of drawn pixels together (left, top, right, bottom).
pub(super) fn merge_box(a: Option<[u32; 4]>, b: Option<[u32; 4]>) -> Option<[u32; 4]> {
    match (a, b) {
        (Some(a), Some(b)) => Some([a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]),
        (a, b) => a.or(b),
    }
}

/// A box of drawn pixels that touches the picture's edge (the model may run past it).
pub(super) fn at_edge(b: [u32; 4]) -> bool {
    b[0] == 0 || b[1] == 0 || b[2] + 1 >= SIZE || b[3] + 1 >= SIZE
}

/// FT-9: the POKeDEX's view of a model that turns about the vertical axis through `axis` and stays inside the cylinder
/// of `radius` from `low` to `high` (the import's turning envelope): aimed on the axis at the cylinder's middle height,
/// the cylinder's outline as the camera sees it (its width 2 x radius; its height the side's, foreshortened by the
/// camera's tilt, plus the top and bottom circles' depth) filling `fill` of the picture's side.
pub(super) fn cylinder_view(axis: Vec3, radius: f32, low: f32, high: f32, fill: f32) -> (Vec3, f32) {
    let forward = -VIEW.normalize();
    let right = forward.cross(Vec3::Y).normalize();
    let up = right.cross(forward).normalize();
    let tall = (high - low) * up.y.abs() + 2. * radius * Vec2::new(up.x, up.z).length();
    (Vec3::new(axis.x, (low + high) / 2., axis.z), (2. * radius).max(tall).max(0.05) / fill)
}

/// Where the camera should aim and how high its view should be so a drawn box measured at (aim, span) becomes
/// centred and its longer side fills `fill` of the picture.
pub(super) fn reframe_to(aim: Vec3, span: f32, eye_dir: Vec3, drawn: [u32; 4], fill: f32) -> (Vec3, f32) {
    let size = SIZE as f32;
    let per_px = span / size;
    let forward = -eye_dir;
    let right = forward.cross(Vec3::Y).normalize();
    let up = right.cross(forward).normalize();
    let dx = (drawn[0] + drawn[2]) as f32 / 2. - size / 2.;
    let dy = (drawn[1] + drawn[3]) as f32 / 2. - size / 2.;
    let new_aim = aim + right * dx * per_px - up * dy * per_px;
    let extent = (drawn[2] - drawn[0]).max(drawn[3] - drawn[1]) as f32;
    (new_aim, span * extent / (size * fill))
}

/// Where a pass stands against its cameras' views (`ViewsDrawn::since` of each, from the pass's extract): every one drawn whole (copy now),
/// one that can never be (a pipeline that cannot be made: given up like a file that did not load), or not yet.
#[derive(Debug, PartialEq, Eq)]
enum PassDraw {
    Whole,
    Failed(usize),
    NotYet,
}

fn pass_draw(views: &[Option<super::gpu_uploads::ViewDraw>]) -> PassDraw {
    use super::gpu_uploads::ViewDraw;
    if let Some(d) = views.iter().position(|v| *v == Some(ViewDraw::Failed)) {
        PassDraw::Failed(d)
    } else if !views.is_empty() && views.iter().all(|v| *v == Some(ViewDraw::Whole)) {
        PassDraw::Whole
    } else {
        PassDraw::NotYet
    }
}

/// The swap of a model's glTF materials for the game's (`letsgo_material::swap`) is done: no part of it still has a Let's Go material the
/// swap has not seen. The picture is of the game's materials, so the pass is set only after it.
fn swapped(model: Entity, children: &Query<&Children>, unswapped: &Query<(), Unswapped>) -> bool {
    !children.iter_descendants(model).any(|e| unswapped.contains(e))
}

/// A mesh part with a Let's Go material not swapped yet.
type Unswapped = (With<bevy::gltf::GltfMaterialExtras>, With<MeshMaterial3d<StandardMaterial>>, Without<super::letsgo_material::LgSeen>, Without<super::letsgo_material::LgUnswappable>);

/// Drives the two passes: frame from the resting and posed bounds, measure the drawn pixels, reframe, copy.
pub(super) fn update(
    mut c: Commands,
    mut portraits: ResMut<Portraits>,
    mut roots: Query<(&mut Character, &InheritedVisibility)>,
    children: Query<&Children>,
    meshes: Query<(&Aabb, &GlobalTransform)>,
    mut cameras: Query<(&mut Transform, &mut Projection), With<Camera>>,
    (server, scenes, globals): (Res<AssetServer>, Query<&SceneRoot>, Query<&GlobalTransform>),
    (drawn, unswapped): (Res<super::gpu_uploads::ViewsDrawn>, Query<(), Unswapped>),
) {
    step(&mut c, &mut portraits, &mut roots, &children, &meshes, &mut cameras, (&*server, &scenes, &globals), (&drawn, &unswapped));
}

/// The PC boxes' set, driven the same way (`step`).
pub(super) fn box_update(
    mut c: Commands,
    mut boxes: ResMut<BoxPortraits>,
    mut roots: Query<(&mut Character, &InheritedVisibility)>,
    children: Query<&Children>,
    meshes: Query<(&Aabb, &GlobalTransform)>,
    mut cameras: Query<(&mut Transform, &mut Projection), With<Camera>>,
    (server, scenes, globals): (Res<AssetServer>, Query<&SceneRoot>, Query<&GlobalTransform>),
    (drawn, unswapped): (Res<super::gpu_uploads::ViewsDrawn>, Query<(), Unswapped>),
) {
    step(&mut c, &mut boxes.set, &mut roots, &children, &meshes, &mut cameras, (&*server, &scenes, &globals), (&drawn, &unswapped));
}

#[allow(clippy::type_complexity)]
fn step(
    c: &mut Commands,
    portraits: &mut Portraits,
    roots: &mut Query<(&mut Character, &InheritedVisibility)>,
    children: &Query<&Children>,
    meshes: &Query<(&Aabb, &GlobalTransform)>,
    cameras: &mut Query<(&mut Transform, &mut Projection), With<Camera>>,
    (server, scenes, globals): (&AssetServer, &Query<&SceneRoot>, &Query<&GlobalTransform>),
    (drawn, unswapped): (&super::gpu_uploads::ViewsDrawn, &Query<(), Unswapped>),
) {
    if portraits.done || portraits.models.is_empty() || portraits.redraw {
        return;
    }
    // Each camera's view as drawn in the first frame that cannot have missed the pass's pose and views.
    let views: Vec<Option<super::gpu_uploads::ViewDraw>> = match portraits.since {
        Some(since) => portraits.cameras.iter().map(|cam| drawn.since(*cam, since)).collect(),
        None => Vec::new(),
    };
    // A model whose scene file, or any file it needs (a mesh, a texture), failed to load is given up whether or not it is ready (its card keeps
    // the fallback picture) and the others are drawn again: a ready model with a texture that failed has a material that is never prepared, so
    // its view would never be drawn whole and the set would wait for ever (Opus read 12-09). Read in every phase before the final copy.
    if portraits.phase != Phase::Copying {
        let broken = |d: usize| {
            scenes.get(portraits.models[d]).is_ok_and(|s| {
                matches!(server.load_state(s.0.id()), bevy::asset::LoadState::Failed(_))
                    || matches!(server.recursive_dependency_load_state(s.0.id()), bevy::asset::RecursiveDependencyLoadState::Failed(_))
            })
        };
        let given_up: Vec<usize> = (0..portraits.models.len()).filter(|&d| broken(d)).collect();
        if !given_up.is_empty() {
            for d in given_up {
                let key = portraits.keys[portraits.slots[d]].clone();
                portraits.framing.push(format!("{key}: a file of its model failed to load; the card shows its other picture"));
                portraits.failed.insert(key);
            }
            portraits.redraw = true;
            return;
        }
    }
    match portraits.phase {
        Phase::Waiting => {
            let ready: Vec<bool> =
                portraits.models.iter().map(|e| roots.get(*e).is_ok_and(|(r, v)| r.animated() && v.get()) && swapped(*e, children, unswapped)).collect();
            if ready.contains(&false) {
                return;
            }
            if portraits.since.is_none() {
                // One pose for both passes and the copy (BL-3106): an idle that moves between the measure and the
                // final picture (CATERPIE, measured crouched, drawn upright) put a head over the edge.
                // FT-8: the moment held is where the face is most level, worked out by the import for every kind (0, the
                // first frame, for an import from before it).
                for (e, t) in portraits.models.iter().zip(&portraits.holds) {
                    if let Ok((mut r, _)) = roots.get_mut(*e) {
                        r.hold_at(*t);
                    }
                }
                // Generously framed from where the model's parts are: the meshes' resting boxes and the posed
                // parts together, so a model its idle lifts off its rest pose (a floater) is in pass one too.
                for i in 0..portraits.models.len() {
                    let (Some(rest), Ok((mut t, mut p))) = (bounds(portraits.models[i], &children, &meshes), cameras.get_mut(portraits.cameras[i])) else { continue };
                    let posed = parts_box(portraits.models[i], &children, &globals).unwrap_or(rest);
                    let (centre, span) = first_view(rest, posed);
                    *t = Transform::from_translation(centre + VIEW.normalize() * STAND_OFF).looking_at(centre, Vec3::Y);
                    *p = view(span);
                    portraits.aim[i] = (centre, span);
                    let root = globals.get(portraits.models[i]).map_or(Vec3::NAN, |g| g.translation());
                    let key = portraits.keys[portraits.slots[i]].clone();
                    portraits.model_h.insert(i, rest.1.y - rest.0.y);
                    let ((lo, hi), (plo, phi)) = (rest, posed);
                    portraits.framing.push(format!("{key}: first view: mesh boxes lo {lo:.3} hi {hi:.3}, posed parts lo {plo:.3} hi {phi:.3}, aim {centre:.3}, view {span:.3} m; model origin {root:.3}"));
                }
                // Then every part's box holds everything (BL-3112). A skinned mesh's box is its rest pose's, in
                // the space it was bound in, while it is drawn where its joints pose it: a model whose idle lifts
                // it off its rest pose (MAGNEMITE floats 0.84 m over a 0.51 m rest box) was left out of the close
                // second view by that box, NoFrustumCulling on every part notwithstanding, and its picture came
                // out empty. A portrait's camera sees only its one model, so nothing is lost by it.
                for e in &portraits.models {
                    unbox(c, children.iter_descendants(*e).filter(|p| meshes.contains(*p)));
                }
                // The copy waits for the frame that drew all of this (the pose is held from the next frame on, the boxes go with this
                // frame's commands): every camera's view whole in the report two extracts on.
                portraits.since = Some(drawn.extracts);
                return;
            }
            match pass_draw(&views) {
                PassDraw::NotYet => {}
                PassDraw::Whole => {
                    portraits.ask_copies(c);
                    portraits.phase = Phase::Measuring;
                }
                PassDraw::Failed(d) => give_up_unmakeable(portraits, d),
            }
        }
        Phase::Measuring => {
            if portraits.copied < portraits.copies.len() {
                return;
            }
            for i in 0..portraits.models.len() {
                let (aim, span) = portraits.aim[i];
                // The copy was of a frame that drew every mesh the camera shows with its pipeline: nothing drawn is no load still to come.
                let Some(drawn) = portraits.drawn[i] else {
                    let key = portraits.keys[portraits.slots[i]].clone();
                    let error = format!("{key}: its model drew nothing in the first pass, though every mesh its view shows was drawn with its pipeline");
                    error!("[portraits] {error}");
                    portraits.framing.push(format!("{error}; the card shows its other picture"));
                    portraits.errors.push(error);
                    portraits.blank[i] = true;
                    continue;
                };
                let (new_aim, new_span) = reframe(aim, span, VIEW.normalize(), drawn);
                portraits.finals.insert(i, (new_aim, new_span));
                if let Ok((mut t, mut p)) = cameras.get_mut(portraits.cameras[i]) {
                    *t = Transform::from_translation(new_aim + VIEW.normalize() * STAND_OFF).looking_at(new_aim, Vec3::Y);
                    *p = view(new_span);
                }
                // And again as the second view is set, the pose now held (BL-3112): measured, the boxes given at
                // the first pass alone still left MAGNEMITE out when it was drawn with five others (and not when
                // drawn with one); given here too, every kind was drawn.
                unbox(c, children.iter_descendants(portraits.models[i]).filter(|p| meshes.contains(*p)));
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
            // The final copy waits for the frame that drew the moved cameras' views whole.
            portraits.since = Some(drawn.extracts);
        }
        Phase::Reframed => match pass_draw(&views) {
            PassDraw::NotYet => {}
            PassDraw::Whole => {
                portraits.ask_copies(c);
                portraits.phase = Phase::Copying;
            }
            PassDraw::Failed(d) => give_up_unmakeable(portraits, d),
        },
        Phase::Copying => {}
    }
}

/// A model whose view has a pipeline that can never be made (its shader does not compile) will never be drawn: it is given up as a file
/// that did not load is (its card keeps its other picture, the set is drawn again without it), and said as an error.
fn give_up_unmakeable(portraits: &mut Portraits, d: usize) {
    let key = portraits.keys[portraits.slots[d]].clone();
    let error = format!("{key}: a pipeline of its model can never be made (its shader does not compile)");
    error!("[portraits] {error}");
    portraits.framing.push(format!("{error}; the card shows its other picture"));
    portraits.errors.push(error);
    portraits.failed.insert(key);
    portraits.redraw = true;
}

/// A render copied: in the first pass its drawn box is measured; in the final pass it becomes that slot's
/// still picture, and once all are in, the cameras, lights and models go.
fn copied(
    event: On<ScreenshotCaptured>,
    mut c: Commands,
    (mut portraits, mut boxes): (ResMut<Portraits>, ResMut<BoxPortraits>),
    mut images: ResMut<Assets<Image>>,
    (parts, box_parts): (Query<Entity, With<PortraitPart>>, Query<Entity, With<BoxPart>>),
) {
    if portraits.copies.contains(&event.entity) {
        on_copy(&event, &mut portraits, &mut c, &mut images, parts.iter().collect());
    } else if boxes.set.copies.contains(&event.entity) {
        on_copy(&event, &mut boxes.set, &mut c, &mut images, box_parts.iter().collect());
    }
}

fn on_copy(event: &ScreenshotCaptured, portraits: &mut Portraits, c: &mut Commands, images: &mut Assets<Image>, parts: Vec<Entity>) {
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
        let final_box = drawn_box(&data, SIZE);
        if let (Some(b), Some((aim, span)), Some(model_h)) = (final_box, portraits.finals.get(&slot).copied(), portraits.model_h.get(&slot).copied()) {
            let foot = super::stage_scale::foot_px(origin(portraits.base + team), aim, span, VIEW.normalize());
            portraits.stage_pics.insert(team, super::stage_scale::Pic { span_m: span, foot, drawn: b, model_h });
        }
        match final_box {
            Some(b) if b[0] == 0 || b[1] == 0 || b[2] + 1 >= SIZE || b[3] + 1 >= SIZE => {
                portraits.framing.push(format!("{key}: final drawn box {b:?} of {SIZE} TOUCHES THE EDGE"));
            }
            Some(b) => {
                // The model fills its share of the picture (FILL), so no kind is framed tiny either.
                let share = (b[2] - b[0] + 1).max(b[3] - b[1] + 1) as f32 / SIZE as f32;
                let small = if share < FILL * 0.8 { " TOO SMALL" } else { "" };
                portraits.framing.push(format!("{key}: final drawn box {b:?} of {SIZE}, clear of the edge, fills {share:.2}{small}"));
            }
            // Nothing in the final picture of a frame drawn whole: an error (the smokes fail on it); the card shows its other picture
            // rather than an empty disc.
            None => {
                let error = format!("{key}: final picture EMPTY, nothing drawn, though every mesh its view shows was drawn with its pipeline");
                error!("[portraits] {error}");
                portraits.framing.push(format!("{error}; the card shows its other picture"));
                portraits.errors.push(error);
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
        if let Some(key) = portraits.keys.get(team).cloned() {
            if portraits.blank[slot] {
                portraits.kept.remove(&key);
            } else {
                let handle = portraits.images[team].clone();
                portraits.kept.insert(key, handle);
            }
        }
    }
    portraits.copied += 1;
    if portraits.phase == Phase::Copying && portraits.copied == portraits.copies.len() {
        for e in parts {
            c.entity(e).despawn();
        }
        portraits.done = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ICON-1-386: the party screen's fallback asks for the front picture, then the kind's party icon, then its letter.
    #[test]
    fn the_party_screen_looks_the_party_icon_up_after_the_front_picture() {
        assert_eq!(icon_path("Chikorita"), "battle/chikorita_icon.png");
        let both = |f: &str| f == "battle/chikorita_front.png" || f == "battle/chikorita_icon.png";
        assert_eq!(pick(both, "chikorita"), Pick::Front("battle/chikorita_front.png".into()));
        let icon_only = |f: &str| f == "battle/chikorita_icon.png";
        assert_eq!(pick(icon_only, "chikorita"), Pick::Icon("battle/chikorita_icon.png".into()));
        assert_eq!(pick(|_| false, "chikorita"), Pick::Letter, "no file at all is today's look: the letter");
        assert_eq!(pick(icon_only, "bulbasaur"), Pick::Letter, "another kind's icon is not this kind's");
    }

    /// A shiny Pokemon whose look has no model shows FireRed's front picture in its shiny colours (FireRed's summary does), not the
    /// plain one: the key keeps its shiny suffix when no model is held (`worn_key_in`), and `pick` reads <kind>_front_shiny.png.
    #[test]
    fn a_shiny_kind_with_no_model_shows_its_shiny_front() {
        use std::collections::HashSet;
        let held: HashSet<String> = ["bulbasaur", "bulbasaur_shiny", "pikachu"].iter().map(|s| s.to_string()).collect();
        assert_eq!(super::super::models::worn_key_in(Some(&held), "chikorita".into(), true), "chikorita_shiny", "no model: the shiny key stays");
        assert_eq!(super::super::models::worn_key_in(Some(&held), "bulbasaur".into(), true), "bulbasaur_shiny", "a shiny model is worn");
        assert_eq!(super::super::models::worn_key_in(Some(&held), "pikachu".into(), true), "pikachu", "a model with no shiny one: the kind's own model");
        assert_eq!(super::super::models::worn_key_in(Some(&held), "chikorita".into(), false), "chikorita");
        let files = |f: &str| f == "battle/chikorita_front.png" || f == "battle/chikorita_front_shiny.png" || f == "battle/chikorita_icon.png";
        assert_eq!(pick(files, "chikorita_shiny"), Pick::Front("battle/chikorita_front_shiny.png".into()));
        assert_eq!(pick(files, "chikorita"), Pick::Front("battle/chikorita_front.png".into()));
        let plain_only = |f: &str| f == "battle/chikorita_front.png" || f == "battle/chikorita_icon.png";
        assert_eq!(pick(plain_only, "chikorita_shiny"), Pick::Icon("battle/chikorita_icon.png".into()), "no shiny front: the icon (FireRed's icons have no shiny colours), never the plain front");
        // SQUIRTLE's plain front is battle/squirtle.png (the first ten's names); its shiny front follows the rule.
        assert_eq!(pick(|f| f == "battle/squirtle_front_shiny.png", "squirtle_shiny"), Pick::Front("battle/squirtle_front_shiny.png".into()));
    }

    /// Owner 2026-12-07: moving a Pokemon (box move, party SELECT switch) flashed its 3D picture to the 2D one while the set
    /// was drawn again. A reorder draws nothing again, and while a set is being drawn each kind keeps its finished picture.
    #[test]
    fn a_moved_pokemon_never_shows_the_2d_picture_while_a_3d_one_exists() {
        let s = |v: &[&str]| v.iter().map(|k| k.to_string()).collect::<Vec<_>>();
        assert!(only_reordered(&s(&["a", "b", "RED"]), &s(&["b", "a", "RED"]), 2), "a swap draws nothing again");
        assert!(!only_reordered(&s(&["a", "b", "RED"]), &s(&["b", "c", "RED"]), 2), "a new kind is drawn");
        assert!(!only_reordered(&s(&["a", "b"]), &s(&["a"]), 1) && !only_reordered(&s(&["a", "b", "x"]), &s(&["a", "b", "y"]), 2));
        let keys = s(&["a", "b"]);
        let (ha, hb): (Handle<Image>, Handle<Image>) = (bevy::asset::uuid_handle!("00000000-0000-0000-0000-000000000001"), bevy::asset::uuid_handle!("00000000-0000-0000-0000-000000000002"));
        let fallback: Vec<Portrait> = keys.iter().map(|k| letter(k)).collect();
        let kept = [("a".to_string(), ha.clone()), ("b".to_string(), hb.clone())].into_iter().collect();
        let mut p = Portraits { images: vec![ha.clone(), hb.clone()], blank: vec![false; 2], slots: vec![0, 1], keys, fallback, team: 2, kept, done: true, ..default() };
        // After the swap the slot order is b, a: each card asks by its own kind and gets its own 3D picture.
        let server_free = |p: &Portraits, i: usize, key: &str| p.picture_by_kind(i, key).expect("kept");
        assert_ne!(p.picture(0), server_free(&p, 0, "b"), "the slot's own picture is the old order's: a card asking by slot shows the other kind");
        assert_eq!(server_free(&p, 0, "b"), Portrait::Model(hb.clone()));
        assert_eq!(server_free(&p, 1, "a"), Portrait::Model(ha.clone()));
        // While the set is drawn again (not done), no slot's card is the 2D picture.
        p.done = false;
        assert_eq!(p.picture(0), Portrait::Model(ha.clone()));
        assert_eq!(p.picture(1), Portrait::Model(hb));
    }

    /// The smoke waits for the set's own signal, not a count of frames: a set is settled only when it is drawn (or given up) and not to be drawn again.
    #[test]
    fn a_set_is_settled_only_when_drawn_and_not_to_be_drawn_again() {
        let mut p = Portraits::default();
        assert!(!p.settled(), "nothing drawn yet");
        p.done = true;
        assert!(p.settled());
        p.redraw = true;
        assert!(!p.settled(), "a model was given up: the set is drawn again");
    }

    /// A pass's copy is asked for only when every camera's view was drawn whole in a frame that cannot have missed the pass; a view not
    /// drawn yet, or not reported yet, waits; a pipeline that can never be made gives that model up (its index).
    #[test]
    fn a_copy_waits_for_every_view_drawn_whole() {
        use super::super::gpu_uploads::ViewDraw;
        assert_eq!(pass_draw(&[Some(ViewDraw::Whole), Some(ViewDraw::Whole)]), PassDraw::Whole);
        assert_eq!(pass_draw(&[Some(ViewDraw::Whole), Some(ViewDraw::Short)]), PassDraw::NotYet, "a pipeline still being made");
        assert_eq!(pass_draw(&[Some(ViewDraw::Whole), None]), PassDraw::NotYet, "no report of that frame yet");
        assert_eq!(pass_draw(&[Some(ViewDraw::Short), Some(ViewDraw::Failed)]), PassDraw::Failed(1));
        assert_eq!(pass_draw(&[]), PassDraw::NotYet, "the pass is not set yet");
    }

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

    /// D-568: a kept box picture is half the size, a clear pixel takes no colour from its drawn neighbour, and a whole picture stays itself.
    #[test]
    fn a_kept_box_picture_is_half_size_and_keeps_its_colours() {
        let n = SIZE as usize;
        let mut data = vec![0u8; n * n * 4];
        for y in 0..n {
            for x in 0..n {
                // The left half red and drawn, the right half clear but "black" (a render's clear is transparent black).
                if x < n / 2 {
                    data[(y * n + x) * 4..(y * n + x) * 4 + 4].copy_from_slice(&[200, 40, 40, 255]);
                }
            }
        }
        let img = Image::new(bevy::render::render_resource::Extent3d { width: SIZE, height: SIZE, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, bevy::asset::RenderAssetUsages::default());
        let small = shrink(&img).expect("a picture of the drawn size");
        assert_eq!((small.width(), small.height()), (SIZE / 2, SIZE / 2));
        let px = |x: usize, y: usize| -> [u8; 4] { let m = n / 2; small.data.as_ref().unwrap()[(y * m + x) * 4..(y * m + x) * 4 + 4].try_into().unwrap() };
        assert_eq!(px(3, 3), [200, 40, 40, 255], "a drawn pixel stays itself");
        assert_eq!(px(n / 2 - 3, 3)[3], 0, "a clear pixel stays clear");
        assert!(shrink(&Image::default()).is_none(), "a picture of another size is not kept");
    }

    /// Where world point `p` falls in the picture of an orthographic view aimed at `aim`, `span` metres high,
    /// looking from `eye_dir` (pixels from the top left), as the cameras above are set up.
    fn pixel(aim: Vec3, span: f32, eye_dir: Vec3, p: Vec3) -> Vec2 {
        let t = Transform::from_translation(aim + eye_dir * STAND_OFF).looking_at(aim, Vec3::Y);
        let d = p - aim;
        let size = SIZE as f32;
        Vec2::new(size / 2. + d.dot(*t.right()) / span * size, size / 2. - d.dot(*t.up()) / span * size)
    }

    /// The eight corners of a box.
    fn corners(lo: Vec3, hi: Vec3) -> Vec<Vec3> {
        (0..8).map(|k| Vec3::new(if k & 1 == 0 { lo.x } else { hi.x }, if k & 2 == 0 { lo.y } else { hi.y }, if k & 4 == 0 { lo.z } else { hi.z })).collect()
    }

    /// The pixel box `points` cover in a view, and whether all of them are inside the picture with a pixel
    /// to spare (a point on or past the edge is a cut model).
    fn drawn_in(points: &[Vec3], aim: Vec3, span: f32) -> ([u32; 4], bool) {
        let px: Vec<Vec2> = points.iter().map(|p| pixel(aim, span, VIEW.normalize(), *p)).collect();
        let (lo, hi) = px.iter().fold((Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
        let size = SIZE as f32;
        let inside = lo.x >= 1. && lo.y >= 1. && hi.x <= size - 1. && hi.y <= size - 1.;
        let clamp = |v: f32| v.clamp(0., size) as u32;
        ([clamp(lo.x.floor()), clamp(lo.y.floor()), clamp(hi.x.ceil()), clamp(hi.y.ceil())], inside)
    }

    /// BL-3112: whatever its shape, and however far its idle lifts it off its rest pose (MAGNEMITE floats
    /// 1.65 times its rest height), a model is whole in the first view, and the second view framed from it holds
    /// it whole, centred and filling `FILL`. The rest box is not where the model is drawn: in some of these
    /// cases it lies wholly outside the second view, which is why a portrait's parts get a box that holds
    /// everything (`unbox`).
    #[test]
    fn every_shape_and_float_is_framed_on_its_model_in_both_views() {
        let mut rest_outside = 0;
        let mut cases = 0;
        for h in [0.2_f32, 0.5, 1., 2.2] {
            for (w, d) in [(0.3, 0.3), (1., 0.5), (3., 1.), (0.5, 3.)] {
                for lift in [0., 0.5, 1., 1.65, 3., 5.] {
                    for side in [0., 0.5] {
                        cases += 1;
                        let (w, d) = (w * h, d * h);
                        let at = origin(3);
                        let rest = (at + Vec3::new(-w / 2., 0., -d / 2.), at + Vec3::new(w / 2., h, d / 2.));
                        let shift = Vec3::new(side * w, lift * h, 0.);
                        let posed = corners(rest.0 + shift, rest.1 + shift);
                        // The posed parts are bone origins: the model's own (on the ground) and its body's middle,
                        // never its outer edge.
                        let middle = (rest.0 + rest.1) / 2. + shift;
                        let parts = (at.min(middle), at.max(middle));
                        let (aim, span) = first_view(rest, parts);
                        let (first, whole) = drawn_in(&posed, aim, span);
                        let what = format!("height {h}, {w:.2} x {d:.2}, lifted {lift} heights, {side} widths aside");
                        assert!(whole, "{what}: cut in the first view ({first:?})");
                        let (aim2, span2) = reframe(aim, span, VIEW.normalize(), first);
                        let (second, whole) = drawn_in(&posed, aim2, span2);
                        assert!(whole, "{what}: framed off its model in the second view ({second:?})");
                        // The share the game itself calls TOO SMALL below (copied), and centred to a twentieth.
                        let share = (second[2] - second[0]).max(second[3] - second[1]) as f32 / SIZE as f32;
                        assert!(share >= FILL * 0.8, "{what}: fills {share:.3}, not {FILL}");
                        let centre = Vec2::new((second[0] + second[2]) as f32, (second[1] + second[3]) as f32) / 2.;
                        assert!((centre - Vec2::splat(SIZE as f32 / 2.)).length() < SIZE as f32 / 20., "{what}: off centre at {centre}");
                        let r = drawn_in(&corners(rest.0, rest.1), aim2, span2).0;
                        rest_outside += usize::from(r[2] == 0 || r[3] == 0 || r[0] >= SIZE || r[1] >= SIZE);
                    }
                }
            }
        }
        assert!(rest_outside > 0 && rest_outside < cases, "the sweep holds models whose rest box is wholly outside their second view ({rest_outside} of {cases})");
    }

    /// FT-9: the POKeDEX's turning, idling model, framed from the import's turning envelope. Whatever its shape, its
    /// float and how far it sits off the turn axis: at every one of 64 turns x 16 idle moments it is whole, and the box
    /// of the 8 x 8 moments the style sheet's check measures is centred to a twentieth vertically and fills six to nine
    /// tenths in its larger dimension.
    #[test]
    fn a_turning_idling_model_is_framed_by_its_cylinder() {
        use super::super::dex_model::{ANGLES, DEX_FILL, IDLE_MOMENTS};
        let axis = Vec3::new(4000., 0., 4000.);
        for h in [0.2_f32, 0.5, 1., 2.2] {
            for (w, d) in [(0.3, 0.3), (1., 0.5), (3., 1.), (0.5, 3.)] {
                for lift in [0., 0.5, 1.65, 3.] {
                    for side in [0., 0.5] {
                        let (w, d) = (w * h, d * h);
                        let what = format!("height {h}, {w:.2} x {d:.2}, lifted {lift} heights, {side} widths off the axis");
                        // The idle bobs a quarter height up and down; the model sits `side` widths off the axis.
                        let posed = |t: f32, turn: f32| -> Vec<Vec3> {
                            let bob = (t * std::f32::consts::TAU).sin() * 0.25 * h;
                            let q = Quat::from_rotation_y(turn);
                            corners(Vec3::new(side * w - w / 2., 0., -d / 2.), Vec3::new(side * w + w / 2., h, d / 2.))
                                .into_iter().map(|p| axis + q * (p + Vec3::Y * (lift * h + bob))).collect()
                        };
                        // The import's measure: every frame of the idle (here 32), unturned.
                        let pts: Vec<Vec3> = (0..32).flat_map(|i| posed(i as f32 / 32., 0.)).collect();
                        let radius = pts.iter().map(|p| Vec2::new(p.x - axis.x, p.z - axis.z).length()).fold(0f32, f32::max);
                        let (low, high) = pts.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p.y), hi.max(p.y)));
                        let (aim, span) = cylinder_view(axis, radius, low, high, DEX_FILL);
                        for k in 0..64 * 16 {
                            let (t, turn) = ((k % 16) as f32 / 16., std::f32::consts::TAU * (k / 16) as f32 / 64.);
                            let (b, whole) = drawn_in(&posed(t, turn), aim, span);
                            assert!(whole, "{what}: cut at turn {} of 64, moment {} of 16 ({b:?})", k / 16, k % 16);
                        }
                        let mut measured = None;
                        for k in 0..IDLE_MOMENTS * ANGLES {
                            let (t, turn) = super::super::dex_model::moment(k, 1.0);
                            measured = merge_box(measured, Some(drawn_in(&posed(t, turn), aim, span).0));
                        }
                        let u = measured.unwrap();
                        let size = SIZE as f32;
                        let fill = (u[2] - u[0]).max(u[3] - u[1]) as f32 / size;
                        assert!((0.6..=0.9).contains(&fill), "{what}: the moments together fill {fill:.3}");
                        let cy = (u[1] + u[3]) as f32 / 2.;
                        assert!((cy - size / 2.).abs() <= size / 20., "{what}: off centre vertically at {cy}");
                    }
                }
            }
        }
    }

    /// BL-3112: a portrait's parts are given a box (replaced, so the renderer takes it) that holds every place a
    /// portrait's views look at, wherever the pose puts the model: their rest pose's box can no longer leave
    /// them out of a view.
    #[test]
    fn a_portrait_s_parts_get_a_box_that_holds_every_view() {
        let mut world = World::new();
        let rest = Aabb::from_min_max(Vec3::ZERO, Vec3::new(0.9, 0.52, 0.4));
        let parts: Vec<Entity> = (0..3).map(|_| world.spawn(rest).id()).collect();
        let mut queue = bevy::ecs::world::CommandQueue::default();
        let mut c = Commands::new(&mut queue, &world);
        unbox(&mut c, parts.iter().copied());
        queue.apply(&mut world);
        // The farthest portrait from the world's middle, and a view around it larger than any first view.
        let far = origin(LAYER_BASE) + Vec3::splat(100.);
        for p in parts {
            let b = world.get::<Aabb>(p).copied().expect("a box");
            assert_ne!(b, rest, "{p} keeps its rest pose's box");
            let (lo, hi) = (Vec3::from(b.min()), Vec3::from(b.max()));
            assert!(lo.cmple(-far).all() && hi.cmpge(far).all(), "{p}'s box {lo} .. {hi} does not hold {far}");
            assert!(world.get::<NoFrustumCulling>(p).is_some(), "{p} may be given its rest box again");
        }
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
