//! 0.11.0 "a look for every move", steps L1, L3 (ML-5, ML-8, ML-9, ML-10, ML-15): draws the move the director is playing
//! (battle_director's `MoveLook` beat) from its row's pieces (move_looks.rs) with the kit (move_kit.rs): plain shapes, billboard
//! emitters and ribbons, coloured along the type's ramp (written into the row). A piece leaves the user's joint and arrives at the
//! target's, both read from the models' bones EVERY frame, AFTER the frame's transforms are propagated (`draw` runs in PostUpdate
//! after the propagation, and writes its pieces' global places itself, so a piece is never a frame behind the joint it follows).
//! The user's own body moves with it (ML-15 a) and the target is pushed back at the hit by the row's `push`: that is
//! `Player::body`, set by `body` before the models place themselves and exactly zero outside a look.
//!
//! SIZES (ML-8, ML-10): a piece is measured on the model its row says (`ref`: what a Pokemon shoots by its own height, what
//! lands on the target by the target's, a ring on the ground by the Pokemon that makes it), never under `MIN_HEIGHT_M`, and
//! never narrower on screen than the piece's `min_screen` (the generator's readability rule: its width as a part of the frame's height at the battle's camera); meshes
//! and particles are clamped alike. The three sizes by power are in the row's parts.
//!
//! DRAW ORDER: effects are things in the world. They are depth-tested against the models and the trainers (RED in the
//! foreground can hide part of an effect as he hides part of the stage), never write depth, are never lit and never cast or receive
//! shadows, and are never over the UI. There is no always-on-top.
//!
//! COST: the kit and every shape and picture, in both blends, are built at the game's start and drawn once off-screen at a
//! battle's start (`warm`), so nothing is compiled, built or uploaded while a look plays. A particle's or part's opacity and colour
//! are not written into its own material: materials are SHARED, one for each (picture, sheet frame, blend, colour and opacity
//! stepped to 4 bits and twelfths) made when first wanted and kept (`move_kit::Materials`), and a piece's material handle is
//! written only when its step changes. Nothing is made or dropped by a look but its entities, and `clear_pieces` takes those off.
//! Nothing here outlives the look: every piece is despawned the frame the look ends, is cut, or the battle does.
use super::move_kit::{self, Kit, Materials};
use super::*;
use super::letsgo_material::FieldMaterial;
use bevy::image::ImageLoaderSettings;
use super::{battle_director, battle_screen, battle_stage, made_play, models};
use firered_native_prototype::move_looks::{self, Aim, Emitter, Part, Piece, Place, Plane, Shape, Side};
use std::collections::HashMap;

/// The frame's height as a part of the distance from the battle's camera (2 tan of half its 42 degrees), and the floor of a part's
/// size as a part of the frame's height.
const FRAME_PER_DISTANCE: f32 = 0.7679;
/// The frames the warm pieces stay (the graphics card makes what they need in that time).
const WARM_FRAMES: u32 = 90;
/// A model counts as at least this tall (metres) when a piece is measured on it.
const MIN_HEIGHT_M: f32 = 0.3;
/// THE STAGE UNIT (the one rule that sizes every move's effects from the actual stage): a piece is measured on its Pokemon's own
/// height, but never on less than this part of the distance between the user and the target on the stage, nor than this part of the
/// frame's height at the middle of the two (as the battle's own camera sees it). A small Pokemon on a stage whose two stand far
/// apart then still throws an effect a player can see; a big one is measured on its own height as before.
const UNIT_PER_SEPARATION: f32 = 0.22;
const UNIT_PER_FRAME: f32 = 0.12;
/// THE FLOOR RULE (see THE REACH RULE below): a piece is never smaller than its role's share (`min_screen` times this) of the target's
/// reach at the piece's own distance, so the floor is frame-relative like the stage unit, never a number for one move.
const FLOOR_K: f32 = 8.3;
/// THE REACH RULE: every effect is sized from the target's SCREEN size, not from world units. The reach is the target's height as a
/// part of the frame's height at the camera (its bounds through the battle's lens), never under this part of the frame: a far, small
/// target and a near one both get an effect a player reads. Everything below is measured in `reach_m`, the reach in metres at a piece's
/// own distance from the camera.
const MIN_REACH_FRAC: f32 = 0.25;
/// What lands on the target at the hit covers at least the target's reach across (a radius of this part of it).
const COVER_PER_REACH: f32 = 0.5;
/// THE SKIN RULE: a piece that lands on the target's body is laid on the body's camera-facing surface, this part of the target's own
/// height towards the camera from the joint, so the depth test does not hide it inside the body. A head that stands out further than
/// half the body is wide (a Caterpie's) cut through a flat piece laid at 0.35 of the height: patches of its face stayed unlit.
const SKIN_PER_HEIGHT: f32 = 0.6;

/// THE SKIN RULE: how far from a joint of the target's body, towards the camera (flat), a piece is laid.
fn skin_offset(eye: Vec3, at: Vec3, height: f32) -> Vec3 {
    Vec3::new(eye.x - at.x, 0., eye.z - at.z).normalize_or_zero() * SKIN_PER_HEIGHT * height.max(MIN_HEIGHT_M)
}
/// THE CORE RULE: every additive (unlit, light-adding) piece has an alpha-blended core of its own colour beside it, this part of its
/// size and opacity, so it reads on sand and snow where added light vanishes.
const CORE_SCALE: f32 = 0.8;
const CORE_ALPHA: f32 = 0.6;
/// What lands on the target is on the screen at least this long (seconds): a cut of 0.15 of a one-second look was nine frames.
const MIN_HIT_SECS: f32 = 0.3;
/// How far the middle of the crescent's stroke stands from the mesh's own origin, as a part of its scale (`move_kit`'s slash).
const SLASH_MIDDLE: f32 = 0.261;

/// The colour of a mesh part's core: its own colour where it has one (a move drawn in its own colour), else the type's.
fn core_colour(part: &Part, tint: [f32; 3]) -> [f32; 3] {
    part.rgb.map_or(tint, |c| [f32::from(c[0]) / 255., f32::from(c[1]) / 255., f32::from(c[2]) / 255.])
}

/// From when to when (parts of the look) one copy of a mesh part shows: a part that lands on the target stays `MIN_HIT_SECS` at least.
fn life_of(part: &Part, copy: u32, look_secs: f32) -> (f32, f32) {
    let delay = copy as f32 * part.lag;
    let (mut s, mut e) = (part.t0 + delay, part.t1 + delay);
    if part.on == Side::Target && part.from == Place::End && part.to == Place::End && part.plane != Plane::Ground {
        let least = MIN_HIT_SECS / look_secs.max(0.01);
        e = e.max(s + least).min(1.);
        // A short look (one strike of several) has too little left after its hit: the piece comes a few frames sooner.
        s = s.min(e - least).max(0.);
    }
    (s, e.min(1.))
}

/// THE CROSS RULE: cuts born together at one place with different rolls cross each other, so each stroke goes through the point
/// (the crescent's own middle stands off its origin: turned about it, two cuts made a bent line and no cross).
fn crosses(part: &Part, parts: &[Piece]) -> bool {
    part.shape == Shape::Slash
        && parts.iter().any(|p| matches!(p, Piece::Mesh(o) if o.shape == Shape::Slash && o.to == part.to && o.t0 == part.t0 && (o.roll - part.roll).abs() > 0.01))
}

/// Where a cut of radius `r` at `p` lies: turned by its roll to face the camera, the stroke's middle through `p` when it crosses
/// another, and whole above the floor. THE FLOOR RULE: a cut as wide as the reach rule makes it reached under the ground on a small
/// target, which hid its lower strokes (two crossed cuts read as one flat wedge). Such a piece is drawn toward the eye along its own
/// lines of sight, smaller and nearer, so the picture is the same and no point of it lies under the floor.
fn cut_at(p: Vec3, r: f32, roll: f32, crossing: bool, facing: Quat, eye: Vec3, floor_y: f32) -> Transform {
    let turn = facing * Quat::from_rotation_z(0.6 + roll);
    let off = if crossing { turn * (Vec3::Y * SLASH_MIDDLE * 2. * r) } else { Vec3::ZERO };
    let lies = Transform::from_translation(p - off).with_rotation(turn).with_scale(Vec3::splat(2. * r));
    let lowest = (0..=24).flat_map(|i| move_kit::slash_edges(i as f32 / 24.)).map(|[x, y]| lies.transform_point(Vec3::new(x, y, 0.)).y).fold(f32::MAX, f32::min);
    if lowest >= floor_y || eye.y <= floor_y {
        return lies;
    }
    let k = ((eye.y - floor_y) / (eye.y - lowest)).clamp(0.05, 1.);
    Transform { translation: eye + (lies.translation - eye) * k, rotation: turn, scale: lies.scale * k }
}

/// The least height (metres) a piece is measured on in this battle: from where the two Pokemon stand and where the battle's own
/// camera stands (the layout's, so it holds still while the director's shots swing the real camera). Horizontal distance only;
/// a move on its own user (no distance) is measured by the camera alone. Always finite and above zero.
pub(super) fn stage_unit(eye: Vec3, user: Vec3, target: Vec3) -> f32 {
    let apart = Vec3::new(user.x - target.x, 0., user.z - target.z).length();
    let away = (eye - (user + target) * 0.5).length();
    let unit = (UNIT_PER_SEPARATION * apart).max(UNIT_PER_FRAME * FRAME_PER_DISTANCE * away);
    if unit.is_finite() { unit.max(MIN_HEIGHT_M) } else { MIN_HEIGHT_M }
}
/// A status condition's look is the small signs about one Pokemon (ducks, a Z, bubbles): the floor and the stage unit, made so
/// that a move is seen across the stage, would make them as large as the Pokemon or larger.
fn own_signs(id: &str) -> bool {
    id.starts_with("B_ANIM_STATUS_")
}

/// The height a look's parts are measured on: the Pokemon's own, for a move never under the stage unit.
fn size_for(id: &str, own: f32, unit: f32) -> f32 {
    if own_signs(id) { own } else { own.max(unit) }
}

/// THE FLOOR RULE's least size for a part of the look `id` at a place whose reach is `reach` metres.
fn floor_for(id: &str, reach: f32, min_screen: f32) -> f32 {
    if own_signs(id) { 0. } else { FLOOR_K * reach * min_screen }
}

/// A mesh part's radius: as large as its row says, never under the floor nor what it has to cover, and 1.8 m at most beyond those.
fn mesh_radius(wanted: f32, least: f32, cover: f32) -> f32 {
    wanted.max(least).max(cover).min(1.8f32.max(least).max(cover))
}

/// A Pokemon that has gone from the stage (it fainted in the look) keeps its last height; before any is known, this.
const UNKNOWN_HEIGHT_M: f32 = 0.7;

/// Makes the kit and the shared materials once, at the game's start. Let's Go's pictures and models are not asked for here
/// (`hold_look_files`: at a battle, for the moves of those who stand in it).
pub(super) fn setup(mut c: Commands, mut meshes: ResMut<Assets<Mesh>>, mut images: ResMut<Assets<Image>>, mut assets: ResMut<Assets<StandardMaterial>>) {
    let kit = Kit::new(&mut meshes, &mut images);
    c.insert_resource(LookScenes::default());
    c.insert_resource(made_play::HeldModels::default());
    c.insert_resource(Materials::new(&mut assets));
    c.insert_resource(DrawStats::default());
    c.insert_resource(kit);
}

/// The pictures a move's model programs sample are held with the battle's others, so none is read from the disk when its model
/// comes (SEISMIC TOSS's sky came three pictures after its globe).
fn hold_program_pictures(kit: &mut Kit, server: &AssetServer, made: &firered_native_prototype::made_move::Made) {
    let screen = made.screen_pictures();
    for (file, wrap) in made.program_pictures() {
        // (by the tables' mark: a program's picture is never widened as a grey one)
        kit.external.entry(format!("{}letsgo_effects/{file}", made_play::TABLE_MARK)).or_insert_with(|| made_play::program_picture(server, file, wrap, screen.contains(file)));
    }
}

/// O4 (MO-37): for a player with Let's Go, asks for the pictures and effect models of the dressed rows of the moves of those in the
/// battle (and of the look playing: a move called by another), from the files Setup made; lets them go when the battle's screen goes.
/// Before this every move's were loaded at the game's start (378 MB, held twice). Without Let's Go there are none.
pub(super) fn hold_look_files(screen: Res<battle_screen::Screen>, director: Res<battle_director::Director>, mut kit: ResMut<Kit>, mut mats: ResMut<Materials>, mut scenes: ResMut<LookScenes>, server: Res<AssetServer>, mut held: ResMut<made_play::HeldModels>) {
    if !screen.active {
        if !held.0.is_empty() {
            held.0.clear();
        }
        if !kit.external.is_empty() || !scenes.0.is_empty() {
            kit.external.clear();
            scenes.0.clear();
            scenes.1.clear();
            mats.forget_external();
        }
        return;
    }
    let playing = director.player.look.as_ref().map(|l| l.move_id.as_str());
    // A move made as its game made it: its own pictures and models, so none is still loading when its step comes.
    // (both turns of a two-turn move: the charge's file names models and pictures its strike does not)
    let asked = screen.battle.mons.iter().flat_map(|m| &m.moves).map(String::as_str).chain(playing).chain(director.player.moves_to_come().map(|(id, _)| id.as_str()));
    for made in asked.filter_map(|id| firered_native_prototype::made_move::plays(id, false)).flat_map(firered_native_prototype::made_move::Made::turns) {
        let (pictures, models) = made.files_drawn();
        for picture in pictures {
            made_play::image_of(&mut kit, &server, "letsgo_effects", picture);
        }
        for file in models {
            scenes.0.entry(format!("letsgo_effects/{file}")).or_insert_with_key(|path| server.load(GltfAssetLabel::Scene(0).from_asset(path.clone())));
            if !held.0.contains_key(file) {
                held.0.insert(file.to_string(), made.looks(file));
            }
        }
        for (file, clip) in made.motions_drawn() {
            scenes.1.entry(format!("{file}#{clip}")).or_insert_with(|| server.load(GltfAssetLabel::Animation(clip).from_asset(format!("letsgo_effects/{file}"))));
        }
        hold_program_pictures(&mut kit, &server, made);
        for table in made.tables_drawn() {
            let path = format!("letsgo_effects/{table}");
            // (the tables are read as stored; a gloss is a picture of colours)
            let linear = !made.glosses().contains(&table);
            kit.external.entry(format!("made:{path}")).or_insert_with(|| server.load_with_settings(path, move |s: &mut ImageLoaderSettings| made_play::picture_settings(linear, s)));
        }
    }
    let Some(rows) = move_looks::dress() else { return };
    let moves = screen.battle.mons.iter().flat_map(|m| &m.moves).map(String::as_str).chain(playing);
    let (pictures, models) = firered_native_prototype::letsgo_dress::needed_of(rows, moves);
    for worn in pictures {
        // A sheet's worn name carries its cells (letsgo_dress::sheet); its picture is its stem's file.
        let stem = firered_native_prototype::letsgo_dress::sheet(&worn).0;
        kit.external.entry(format!("{}{worn}", firered_native_prototype::letsgo_dress::PICTURE_PREFIX)).or_insert_with(|| server.load(format!("letsgo_effects/pictures/{stem}.png")));
    }
    for file in models {
        scenes.0.entry(file).or_insert_with_key(|file| server.load(GltfAssetLabel::Scene(0).from_asset(file.clone())));
    }
}

/// Makes every grey Let's Go picture an RGBA one once it has loaded (move_kit::widen_grey): a one-channel picture is sampled as red only.
pub(super) fn widen_grey_pictures(kit: Option<Res<Kit>>, mut images: ResMut<Assets<Image>>, mut done: Local<std::collections::HashSet<AssetId<Image>>>) {
    let Some(kit) = kit else { return };
    widen_held(&kit.external, &mut images, &mut done);
}

/// The pass of `widen_grey_pictures` over the pictures held.
pub(super) fn widen_held(held: &HashMap<String, Handle<Image>>, images: &mut Assets<Image>, done: &mut std::collections::HashSet<AssetId<Image>>) {
    // (A picture let go with its battle is widened again when it is read again.)
    done.retain(|id| held.values().any(|h| h.id() == *id));
    if done.len() >= held.len() {
        return;
    }
    // A light's table is numbers by channel, never a grey picture (BUG-5e1a7b75); by the picture, since one file may be held both ways.
    let tables: std::collections::HashSet<AssetId<Image>> = held.iter().filter(|(key, _)| key.starts_with(made_play::TABLE_MARK)).map(|(_, h)| h.id()).collect();
    for h in held.values() {
        if done.contains(&h.id()) || tables.contains(&h.id()) {
            continue;
        }
        // (Not loaded yet: asked again next frame; `get_mut` also marks the asset modified, so only a loaded one is asked.)
        let Some(img) = images.get(h) else { continue };
        let may_be_grey = img.data.is_some();
        done.insert(h.id());
        if may_be_grey {
            if let Some(img) = images.get_mut(h) {
                move_kit::widen_grey(img);
            }
        }
    }
}

/// Let's Go's effect models the dressed rows ask for, loaded at the game's start (O4); empty without Let's Go.
#[derive(Resource, Default)]
pub(super) struct LookScenes(pub HashMap<String, Handle<Scene>>, pub HashMap<String, Handle<AnimationClip>>);

/// One of Let's Go's effect models on the look playing: which look (its serial) and which of the row's models.
#[derive(Component)]
pub(super) struct LookModel {
    serial: u32,
    index: usize,
}

/// Draws the effect models of a dressed look (O4): each is made when its look begins, shown from its `t0` to its `t1` at its place, and gone
/// with the look. A row with none (every row without Let's Go) costs one query over nothing.
pub(super) fn models_on_look(
    mut c: Commands,
    screen: Res<battle_screen::Screen>,
    director: Res<battle_director::Director>,
    scenes: Res<LookScenes>,
    catalog: Option<Res<models::Catalog>>,
    characters: Query<&models::Character>,
    mut live: Query<(Entity, &LookModel, &mut Transform, &mut Visibility)>,
    mut last: Local<[f32; 4]>,
) {
    let look = director.player.look.clone().filter(|l| screen.active && l.delay <= 0. && firered_native_prototype::made_move::plays(&l.move_id, l.charging).is_none());
    let row = look.as_ref().and_then(|l| move_looks::looks().row_for(&l.move_id, l.charging)).filter(|r| !r.models.is_empty());
    let (Some(look), Some(row)) = (look, row) else {
        for (e, ..) in &live {
            c.entity(e).despawn();
        }
        return;
    };
    for (e, m, ..) in &live {
        if m.serial != look.serial {
            c.entity(e).despawn();
        }
    }
    if !live.iter().any(|(_, m, ..)| m.serial == look.serial) {
        for (index, part) in row.models.iter().enumerate() {
            if let Some(scene) = scenes.0.get(&part.file) {
                c.spawn((LookModel { serial: look.serial, index }, SceneRoot(scene.clone()), Transform::default(), Visibility::Hidden));
            }
        }
        return;
    }
    let layout = battle_stage::Layout::of(&screen);
    let heights = heights_now(&characters, &catalog, &mut last);
    let target_side = if look.at_self { look.side } else { look.target };
    let spot = |side: usize| layout.battler(side) + director.player.body[side];
    let (user, target) = (spot(look.side), spot(target_side));
    let unit = stage_unit(layout.eye(), layout.battler(look.side), layout.battler(target_side));
    let u = (look.t / look.row_length.max(0.01)).clamp(0., 1.);
    for (_, m, mut tr, mut vis) in &mut live {
        let Some(part) = row.models.get(m.index).filter(|_| m.serial == look.serial) else { continue };
        if u < part.t0 || u > part.t1 {
            *vis = Visibility::Hidden;
            continue;
        }
        let w = (u - part.t0) / (part.t1 - part.t0).max(0.01);
        let place = |p: Place| match p {
            Place::Start => user + Vec3::Y * heights[look.side] * 0.5,
            Place::End => target + Vec3::Y * heights[target_side] * 0.5,
            Place::Over => target + Vec3::Y * heights[target_side] * 2.,
            Place::Mid => (user + target) * 0.5 + Vec3::Y * heights[look.side] * 0.5,
        };
        let height = (if part.on == Side::User { heights[look.side] } else { heights[target_side] }).max(unit);
        tr.translation = place(part.from).lerp(place(part.to), w);
        tr.scale = Vec3::splat((part.r * height).max(0.1));
        *vis = Visibility::Inherited;
    }
}

/// What an effect model's material wears on a look in its own colour `tint`: the colour, where the model has no picture; one with a
/// picture keeps its colours (None).
fn painted(base: &StandardMaterial, tint: [f32; 3]) -> Option<StandardMaterial> {
    if base.base_color_texture.is_some() {
        return None;
    }
    let mut out = base.clone();
    out.base_color = Color::srgba(tint[0], tint[1], tint[2], base.base_color.alpha());
    Some(out)
}

/// A mesh of an effect model that has been given its look's colour.
#[derive(Component)]
pub(super) struct LookTinted;

/// Gives the meshes of the look's effect models the look's colour, once the Let's Go materials are on them (`letsgo_material::swap`).
pub(super) fn tint_look_models(
    mut c: Commands,
    director: Res<battle_director::Director>,
    models: Query<(Entity, &LookModel)>,
    children: Query<&Children>,
    meshes: Query<&MeshMaterial3d<FieldMaterial>, Without<LookTinted>>,
    mut field: ResMut<Assets<FieldMaterial>>,
    mut made: Local<HashMap<(AssetId<FieldMaterial>, [u32; 3]), Handle<FieldMaterial>>>,
) {
    if models.is_empty() {
        return;
    }
    let row = director.player.look.as_ref().filter(|l| firered_native_prototype::made_move::plays(&l.move_id, l.charging).is_none()).and_then(|l| move_looks::looks().row_for(&l.move_id, l.charging));
    let Some(row) = row else { return };
    for (root, model) in &models {
        let Some(tint) = row.models.get(model.index).and_then(|m| m.tint) else { continue };
        for entity in children.iter_descendants(root) {
            let Ok(material) = meshes.get(entity) else { continue };
            let key = (material.0.id(), tint.map(f32::to_bits));
            let handle = match made.get(&key) {
                Some(h) => h.clone(),
                None => {
                    let Some(mut m) = field.get(&material.0).cloned() else { continue };
                    let Some(base) = painted(&m.base, tint) else { continue };
                    m.base = base;
                    let h = field.add(m);
                    made.insert(key, h.clone());
                    h
                }
            };
            c.entity(entity).try_insert((MeshMaterial3d(handle), LookTinted));
        }
    }
}

/// A tiny piece drawn once at a battle's start for each pipeline variant (shape, picture, blend) the rows can ask for.
#[derive(Component)]
pub(super) struct Warm;

/// What the rows can ask for, by enumerating them (never a typed list): every (mesh shape, picture, additive) a piece is drawn
/// in, and every shared-material key (picture, sheet frame, blend, colour step, opacity step) a mesh part or a particle of any
/// row, or of the charge turn, has at a step of its life (`move_kit::AGE_STEPS`: a look is drawn at those steps and no others,
/// so the set is whole). A recipe or a type added to the file is in it with no change here.
pub(super) struct WarmSet {
    pub variants: Vec<(Option<Shape>, Option<String>, bool)>,
    pub keys: Vec<move_kit::Key>,
}

pub(super) fn warm_set() -> &'static WarmSet {
    static SET: std::sync::OnceLock<WarmSet> = std::sync::OnceLock::new();
    SET.get_or_init(|| {
        let looks = move_looks::looks();
        let mut variants: Vec<(Option<Shape>, Option<String>, bool)> = Vec::new();
        let mut keys: std::collections::HashSet<move_kit::Key> = std::collections::HashSet::new();
        let stats = move_looks::stat_rows();
        // MO-21, MO-31: the ground marks are drawn from the same shared materials as any mesh part, so every mark of every type is in the set.
        let mark_pieces: Vec<Piece> = firered_native_prototype::big_moments::mark_names().into_iter().filter_map(|n| firered_native_prototype::big_moments::mark_part(n, 1.0)).map(Piece::Mesh).collect();
        let statuses = firered_native_prototype::status_looks::all();
        let mut rows: Vec<(&str, &[Piece])> = looks.playing().chain(stats.iter()).chain(statuses.iter()).map(|r| (r.kind.as_str(), r.parts.as_slice())).collect();
        // The charge turn is worn by a move of any type: its parts take that move's type's colour.
        let kinds: std::collections::BTreeSet<&str> = looks.moves.values().map(|r| r.kind.as_str()).collect();
        for kind in kinds {
            rows.push((kind, looks.charge_turn.parts.as_slice()));
            // The Mega Evolution scene is worn in the colour of its form's first type.
            rows.push((kind, move_looks::mega_scene_parts()));
            rows.push((kind, mark_pieces.as_slice()));
        }
        for (kind, parts) in rows {
            let ramp = move_looks::type_ramp(kind);
            for piece in parts {
                match piece {
                    Piece::Mesh(m) => {
                        let picture = m.picture_name();
                        let v = (Some(m.shape), picture.map(str::to_string), m.additive());
                        if !variants.contains(&v) {
                            variants.push(v);
                        }
                        let rgb = m.colour(ramp[1]);
                        for i in 0..=move_kit::AGE_STEPS {
                            let alpha = mesh_alpha(m, i as f32 / move_kit::AGE_STEPS as f32);
                            keys.extend(move_kit::key_of(picture, 0, m.additive(), rgb, alpha));
                            // THE CORE RULE: the piece's alpha-blended core, in its own colour, else the type's.
                            if m.additive() {
                                keys.extend(move_kit::key_of(move_kit::core_picture(picture), 0, false, core_colour(m, ramp[1]), alpha * CORE_ALPHA));
                            }
                        }
                        if m.additive() {
                            let core = (Some(m.shape), move_kit::core_picture(picture).map(str::to_string), false);
                            if !variants.contains(&core) {
                                variants.push(core);
                            }
                        }
                    }
                    Piece::Emitter(e) => {
                        // The frames of the picture's sheet, a Let's Go sheet's cells too (BUG-740ff713), as draw_particle reads them.
                        let frames = move_kit::frames_of(&e.picture);
                        let v = (None, move_kit::picture_for(Some(e.picture.as_str()), e.blend != "alpha").map(str::to_string), e.blend != "alpha");
                        if !variants.contains(&v) {
                            variants.push(v);
                        }
                        if e.blend != "alpha" {
                            let core = (None, move_kit::core_picture(Some(e.picture.as_str())).map(str::to_string), false);
                            if !variants.contains(&core) {
                                variants.push(core);
                            }
                        }
                        let ramp = e.ramp.map_or(ramp, |r| r.map(|c| [f32::from(c[0]) / 255., f32::from(c[1]) / 255., f32::from(c[2]) / 255.]));
                        for i in 0..=move_kit::AGE_STEPS {
                            let age = i as f32 / move_kit::AGE_STEPS as f32;
                            let rgb = move_kit::ramp_colour(&ramp, age, e.white);
                            // (The emitter's own count of frames, held to the picture's sheet, as draw_particle does.)
                            let frame = move_kit::emitter_frame(e, age).min(frames.saturating_sub(1));
                            let own = move_kit::picture_for(Some(e.picture.as_str()), e.blend != "alpha");
                            keys.extend(move_kit::key_of(own, frame, e.blend != "alpha", rgb, move_kit::emitter_alpha(e, age)));
                            if e.blend != "alpha" {
                                keys.extend(move_kit::key_of(move_kit::core_picture(Some(e.picture.as_str())), frame, false, ramp[1], move_kit::emitter_alpha(e, age) * CORE_ALPHA));
                            }
                        }
                    }
                }
            }
        }
        WarmSet { variants, keys: keys.into_iter().collect() }
    })
}

/// Warms the kit when a battle begins (the opening takes seconds): every shared material the rows can ask for is made, and each
/// pipeline variant is drawn once, nearly clear and nearly nothing in size, in front of the battle camera. The pieces are taken
/// away a few frames later, and at once when the battle's screen goes (a battle that ends in under 12 frames leaves none).
pub(super) fn warm(
    mut c: Commands,
    screen: Res<battle_screen::Screen>,
    kit: Res<Kit>,
    mut mats: ResMut<Materials>,
    mut assets: ResMut<Assets<StandardMaterial>>,
    warm: Query<Entity, With<Warm>>,
    mut state: Local<(bool, u32, usize)>,
) {
    if !screen.active {
        for e in &warm {
            c.entity(e).despawn();
        }
        *state = (false, 0, 0);
        return;
    }
    // Again when a Pokemon that came in brought a move whose pictures were not held.
    if !state.0 || state.2 != kit.external.len() {
        state.0 = true;
        state.1 = 0;
        state.2 = kit.external.len();
        let set = warm_set();
        for key in set.keys.iter().filter(|k| !move_kit::wears_unheld(k, &kit)) {
            mats.ensure(&mut assets, &kit, *key);
        }
        let at = Transform::from_translation(battle_stage::STAGE + Vec3::new(0., 0.6, 0.)).with_scale(Vec3::splat(0.001));
        for (shape, picture, add) in &set.variants {
            let mesh = match shape {
                Some(Shape::Sphere) => kit.sphere.clone(),
                Some(Shape::Cone) => kit.cone.clone(),
                Some(Shape::Ring) => kit.ring.clone(),
                Some(Shape::Streak | Shape::Cylinder) => kit.cylinder.clone(),
                Some(Shape::Slash) => kit.slash.clone(),
                Some(Shape::Glow) | None => kit.quad.clone(),
            };
            // A step of opacity that is drawn (not clear), so the pipeline is made.
            if move_kit::key_of(picture.as_deref(), 0, *add, [1., 1., 1.], 0.5).is_some_and(|k| move_kit::wears_unheld(&k, &kit)) {
                continue;
            }
            let Some(material) = mats.get(&mut assets, &kit, picture.as_deref(), 0, *add, [1., 1., 1.], 0.5) else { continue };
            c.spawn((Warm, Mesh3d(mesh), MeshMaterial3d(material), at, bevy::light::NotShadowCaster, bevy::light::NotShadowReceiver));
        }
    }
    state.1 += 1;
    if state.1 == WARM_FRAMES {
        for e in &warm {
            c.entity(e).despawn();
        }
    }
}

/// What `draw` did in the frame it last ran: how long it took, whether it made the look's pieces, how many it drew, and the
/// first-time things it met (a recipe not drawn before, a shared material made). The hidden run logs it beside a slow frame.
#[derive(Resource, Default)]
pub(super) struct DrawStats {
    pub ms: f32,
    pub spawned: bool,
    pub drawn: u32,
    pub recipe: String,
    pub charging: bool,
    pub seen_recipe: bool,
}

/// A mesh part's opacity at `w` (0 to 1 of its life).
fn mesh_alpha(part: &Part, w: f32) -> f32 {
    if part.pulse { part.alpha[0].max(part.alpha[1]) * (std::f32::consts::PI * w).sin() } else { part.alpha[0] + (part.alpha[1] - part.alpha[0]) * w }
}

/// One drawn piece of a look: its piece's number in the row and which copy or particle of it. Its material is a shared one.
#[derive(Component)]
pub(super) struct LookPart {
    piece: usize,
    copy: u32,
    /// The alpha-blended core of an additive piece (THE CORE RULE), drawn beside the piece itself.
    core: bool,
}

/// Whether a piece adds light (its blend is not alpha / dark).
fn additive_piece(piece: &Piece) -> bool {
    match piece {
        Piece::Mesh(m) => m.additive(),
        Piece::Emitter(e) => e.blend != "alpha",
    }
}

/// How many entities a row's parts are made as: a piece's copies or particles, and a core beside each of an additive one's (the
/// library's `dense` emitters are made as none when it draws them).
#[cfg(test)]
fn entities_of(parts: &[Piece], dense_on: bool) -> usize {
    parts
        .iter()
        .map(|p| {
            let (count, own) = match p {
                Piece::Mesh(m) => (m.count.max(1) as usize, true),
                Piece::Emitter(e) => (e.count as usize, move_kit::dense_or_own(e, dense_on) != move_kit::Emitting::Dense),
            };
            if own { count * if additive_piece(p) { 2 } else { 1 } } else { 0 }
        })
        .sum()
}

/// What a side's Pokemon gives the look this frame: where its feet are, how tall it is, and the places of its effect joints.
struct Mon {
    feet: Vec3,
    height: f32,
    joints: HashMap<String, Vec3>,
}
impl Mon {
    /// A joint by its word (ML-8): the first of the word's chain the model has, else the middle of the model.
    fn at(&self, word: &str) -> Vec3 {
        let looks = move_looks::looks();
        let found = looks.joints.get(word).and_then(|chain| chain.iter().find_map(|n| self.joints.get(n)));
        let p = found.copied().unwrap_or(self.feet + Vec3::Y * self.height * 0.5);
        // The ground is the ground: a foot joint never sinks below the feet.
        if word == "feet" { Vec3::new(p.x, self.feet.y + 0.04, p.z) } else { p }
    }
}

/// The two models' heights now: the model's own while it is on the stage, else the last it had (a Pokemon that faints in a look
/// keeps its height: no size pops), else a default.
fn heights_now(roots: &Query<&models::Character>, catalog: &Option<Res<models::Catalog>>, last: &mut [f32; 4]) -> [f32; 4] {
    for ch in roots.iter().filter(|c| c.ready) {
        if let (Some(side), Some(catalog)) = (ch.battle_side(), catalog.as_ref()) {
            last[side] = catalog.height(&ch.key).max(0.2);
        }
    }
    last.map(|h| if h > 0. { h } else { UNKNOWN_HEIGHT_M })
}

/// Sets where each Pokemon is away from its spot for this frame's look (before the models place themselves): the user's lunge or
/// step, the target's push; zero outside a look.
pub(super) fn body(
    screen: Res<battle_screen::Screen>,
    mut director: ResMut<battle_director::Director>,
    catalog: Option<Res<models::Catalog>>,
    roots: Query<&models::Character>,
    mut last: Local<[f32; 4]>,
) {
    let look = director.player.look.clone().filter(|l| screen.active && l.delay <= 0. && firered_native_prototype::made_move::plays(&l.move_id, l.charging).is_none());
    let row = look.as_ref().and_then(|l| move_looks::looks().row_for(&l.move_id, l.charging));
    let (Some(look), Some(row)) = (look, row) else {
        if director.player.body != [Vec3::ZERO; 4] {
            director.player.body = [Vec3::ZERO; 4];
        }
        if director.player.answer != [firered_native_prototype::move_tasks::Pose::REST; 4] {
            director.player.answer = [firered_native_prototype::move_tasks::Pose::REST; 4];
        }
        return;
    };
    let layout = battle_stage::Layout::of(&screen);
    let heights = heights_now(&roots, &catalog, &mut last);
    let target_side = if look.at_self { look.side } else { look.target };
    let u = (look.t / look.row_length.max(0.01)).clamp(0., 1.);
    let size = director.player.size.unwrap_or(1);
    let (mine, theirs, pose) = body_offsets_sized(&row, look.at_self, layout.battler(look.side), layout.battler(target_side), [heights[look.side], heights[target_side]], u, size);
    let mut body = [Vec3::ZERO; 4];
    let mut answer = [firered_native_prototype::move_tasks::Pose::REST; 4];
    body[look.side] += mine;
    if target_side != look.side {
        body[target_side] += theirs;
        // The turn, the press and the lean of the answer (its offset is `theirs`, already in `body`).
        answer[target_side] = firered_native_prototype::move_tasks::Pose { offset: [0.; 3], ..pose };
    }
    if director.player.body != body {
        director.player.body = body;
    }
    if director.player.answer != answer {
        director.player.answer = answer;
    }
}

/// The user's body along the way to the target at `u` (0 to 1 of the look), `h` the part of it the hit is at (ML-15 a): out to
/// the hit, a short hold, back. A fast move (priority) is snappy going out.
pub(super) fn lunge_k(u: f32, h: f32, fast: bool) -> f32 {
    let hold = 0.10;
    let smooth = |x: f32| x * x * (3. - 2. * x);
    if u < h {
        let x = (u / h.max(0.01)).clamp(0., 1.);
        if fast { 1. - (1. - x).powi(3) } else { smooth(x) }
    } else if u < h + hold {
        1.
    } else {
        1. - smooth(((u - h - hold) / (1. - h - hold).max(0.05)).clamp(0., 1.))
    }
}
/// A step and back: 0 at both ends, 1 at the hit.
fn step_k(u: f32, h: f32) -> f32 {
    if u < h { (u / h.max(0.01)).clamp(0., 1.).powi(2) } else { (1. - (u - h) / (1. - h).max(0.05)).clamp(0., 1.) }
}
/// Where each side's Pokemon is away from its spot at `u` (the user, then the target), by the row's body word and its answer (MO-8): a hit of the
/// middle size (MO-17).
pub(super) fn body_offsets(row: &move_looks::Row, at_self: bool, user: Vec3, target: Vec3, heights: [f32; 2], u: f32) -> (Vec3, Vec3) {
    let (mine, theirs, _) = body_offsets_sized(row, at_self, user, target, heights, u, 1);
    (mine, theirs)
}

/// The same with the size of the hit (MO-17: 0 under a quarter of the target's HP lost, 1 under a half, 2 more) and the target's whole pose:
/// its offset (the second value) and the turn, press and lean the answer adds.
pub(super) fn body_offsets_sized(row: &move_looks::Row, at_self: bool, user: Vec3, target: Vec3, heights: [f32; 2], u: f32, size: u8) -> (Vec3, Vec3, firered_native_prototype::move_tasks::Pose) {
    use firered_native_prototype::{answers, move_tasks::Pose};
    let way = Vec3::new(target.x - user.x, 0., target.z - user.z);
    let gap = way.length();
    let dir = if gap > 0.01 { way / gap } else { Vec3::ZERO };
    let h = row.hit as f32 / row.length as f32;
    if at_self {
        return (Vec3::ZERO, Vec3::ZERO, Pose::REST);
    }
    let mine = match row.body.as_str() {
        // Striking distance by both models' sizes, a hand's breadth between them.
        "lunge" => dir * ((gap - (0.35 * heights[0] + 0.35 * heights[1] + 0.25)).max(0.) * lunge_k(u, h, row.fast)),
        "step" => dir * ((0.25 * heights[0]).clamp(0.1, 0.5) * step_k(u, h)),
        _ => Vec3::ZERO,
    };
    // The answer is a field of the row (a move that does no damage has none: its push is 0).
    if row.push <= 0. {
        return (mine, Vec3::ZERO, Pose::REST);
    }
    let answer = answers::Answer::named(&row.reaction);
    let reach = (row.push * heights[1]).clamp(0.08, 0.5);
    let pose = match answers::progress(answer, u, h) {
        Some(x) => answers::pose(answer, size, [dir.x, dir.y, dir.z], heights[1], reach, x),
        None => Pose::REST,
    };
    (mine, Vec3::from(pose.offset), pose)
}

/// Makes every piece of a row as an entity (hidden, wearing the clear material, until it is drawn): a mesh part and its copies,
/// an emitter's particles. No material is made. Returns how many.
pub(super) fn spawn_pieces(c: &mut Commands, kit: &Kit, clear: &Handle<StandardMaterial>, parts: &[Piece], dense_on: bool) -> usize {
    let mut made = 0;
    for (i, piece) in parts.iter().enumerate() {
        let (count, mesh) = match piece {
            Piece::Mesh(m) => {
                let mesh = match m.shape {
                    Shape::Sphere => kit.sphere.clone(),
                    Shape::Cone => kit.cone.clone(),
                    Shape::Ring => kit.ring.clone(),
                    Shape::Streak | Shape::Cylinder => kit.cylinder.clone(),
                    Shape::Slash => kit.slash.clone(),
                    Shape::Glow => kit.quad.clone(),
                };
                (m.count.max(1), mesh)
            }
            Piece::Emitter(e) => {
                if move_kit::dense_or_own(e, dense_on) == move_kit::Emitting::Dense {
                    continue;
                }
                (e.count, kit.quad.clone())
            }
        };
        let cores = if additive_piece(piece) { 2 } else { 1 };
        for copy in 0..count {
            for core in 0..cores {
                c.spawn((
                    LookPart { piece: i, copy, core: core == 1 },
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(clear.clone()),
                    Transform::default(),
                    GlobalTransform::default(),
                    Visibility::Hidden,
                    bevy::light::NotShadowCaster,
                    bevy::light::NotShadowReceiver,
                    // The pieces are placed after the frame's visibility pass has read their boxes: a box a frame old must never hide one.
                    bevy::camera::visibility::NoFrustumCulling,
                ));
                made += 1;
            }
        }
    }
    made
}

/// Takes every piece of a look off the stage (the ONE place they go; their materials are shared and stay).
pub(super) fn clear_pieces(c: &mut Commands, parts: &Query<Entity, With<LookPart>>) {
    for e in parts {
        c.entity(e).despawn();
    }
}

/// What `draw` keeps between frames (a system may take at most sixteen parameters).
#[derive(Default)]
pub(super) struct DrawLocal {
    live: Option<u32>,
    last: [f32; 4],
    seen: std::collections::HashSet<(String, bool)>,
    off: Option<bool>,
    /// The library's emitters of the look being drawn (DENSE PARTICLES on): one a `dense` emitter piece, made when its time comes.
    dense: Vec<DenseLive>,
}

/// One library emitter a look has made: hung on a free anchor that follows the piece's path.
struct DenseLive {
    piece: usize,
    anchor: Entity,
    emitter: Entity,
    /// Its time is over: its spawner was stopped and its particles finish on their own (dense::end_dense).
    ended: bool,
}

/// The anchor a library emitter hangs on while its piece is alive: it moves along the piece's path, the emitter is its child.
#[derive(Component)]
pub(super) struct LookDense;

/// How many `dense` emitters the looks asked the library for and how many it made (the picture run reports both).
pub(super) static DENSE_ASKED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
pub(super) static DENSE_MADE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// What a `dense` emitter piece asks of the library: the kit's own numbers (count over its time, life, speed, spread, gravity, size,
/// colours, picture) turned into the library's, with many small particles where the kit draws a few quads. `secs` is the look's
/// length, `height` the metres of the Pokemon the piece is measured on.
fn dense_spec_of(e: &Emitter, ramp: &[[f32; 3]; 3], (height, size_height): (f32, f32), secs: f32, way: Vec3, picture: Handle<Image>) -> dense::DenseSpec {
    use dense::{DenseKind, DenseSpec};
    let kind = match e.dense_kind.as_str() {
        "fire" => DenseKind::Fire,
        "smoke" => DenseKind::Smoke,
        "spray" => DenseKind::Spray,
        _ => DenseKind::Sparks,
    };
    let mut spec = DenseSpec::of(kind);
    let ramp = e.ramp.map_or(*ramp, |r| r.map(|c| [f32::from(c[0]) / 255., f32::from(c[1]) / 255., f32::from(c[2]) / 255.]));
    let glow = if e.blend == "alpha" { 1. } else { 1.6 };
    let mid = (e.alpha[0] + e.alpha[1]) * 0.5;
    let col = |c: [f32; 3], a: f32| Vec4::new(c[0] * glow, c[1] * glow, c[2] * glow, a.clamp(0., 1.));
    spec.colors = vec![(0., col(ramp[0], e.alpha[0])), (0.5, col(ramp[1], mid)), (1., col(ramp[2], e.alpha[1]))];
    let window = ((e.t1 - e.t0) * secs).max(0.05);
    spec.life = (e.life * secs).clamp(0.2, 2.5);
    // A few dozen kit quads become hundreds of small particles a second (the library caps what fits in one emitter).
    spec.rate = e.count as f32 / window * DENSE_PER_QUAD;
    spec.size = ((e.size[0] * size_height * 0.6).max(0.02), (e.size[1] * size_height * 0.6).max(0.01));
    spec.speed = e.speed * height;
    spec.spread = match e.aim {
        Aim::Out => std::f32::consts::PI,
        _ => e.spread.to_radians(),
    };
    spec.gravity = e.gravity * height;
    spec.additive = e.blend != "alpha";
    // The library's particles are small soft dots (the kit's own pictures are drawn for quads a hand wide).
    let _ = picture;
    spec.direction = match e.aim {
        Aim::Path if way.length() > 0.01 => way.normalize(),
        Aim::Down => -Vec3::Y,
        _ => Vec3::Y,
    };
    spec
}

/// How many library particles stand for one of the kit's quads.
const DENSE_PER_QUAD: f32 = 6.;

/// A look's library emitters, at the end of the look (they finish on their own) or when it is cut (they go at once).
fn finish_dense(c: &mut Commands, live: &mut Vec<DenseLive>, cut: bool) {
    for d in live.drain(..) {
        if cut {
            dense::cut_dense(c, d.emitter);
        } else if !d.ended {
            dense::end_dense(c, d.emitter);
        }
        if !d.ended {
            c.entity(d.anchor).despawn();
        }
    }
}

/// Draws this frame's look: the pieces are made when a look begins and taken off when it ends, is cut, or the battle's screen goes.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    mut c: Commands,
    screen: Res<battle_screen::Screen>,
    director: Res<battle_director::Director>,
    catalog: Option<Res<models::Catalog>>,
    roots: Query<(Entity, &models::Character, &GlobalTransform), Without<LookPart>>,
    characters: Query<&models::Character>,
    children: Query<&Children>,
    bones: Query<(&Name, &GlobalTransform), Without<LookPart>>,
    camera: Query<&GlobalTransform, (With<SceneCamera>, Without<LookPart>)>,
    ids: Query<Entity, With<LookPart>>,
    mut parts: Query<(&LookPart, &mut Transform, &mut GlobalTransform, &mut Visibility, &mut MeshMaterial3d<StandardMaterial>)>,
    (kit, mut mats, mut assets, stage): (Res<Kit>, ResMut<Materials>, ResMut<Assets<StandardMaterial>>, Res<battle_stage::StageState>),
    mut stats: ResMut<DrawStats>,
    mut mine: Local<DrawLocal>,
    mut dense: dense::Dense,
    mut anchors: Query<&mut Transform, (With<LookDense>, Without<LookPart>)>,
) {
    let began = std::time::Instant::now();
    let DrawLocal { live, last, seen, off, dense: live_dense } = &mut *mine;
    let dense_on = dense.on();
    // `--battle-looks-kit-off` (the hidden run's control: the same frames with no piece drawn at all).
    let kit_off = *off.get_or_insert_with(|| std::env::args().any(|a| a == "--battle-looks-kit-off"));
    let look = director.player.look.clone().filter(|l| screen.active && !kit_off && l.delay <= 0. && firered_native_prototype::made_move::plays(&l.move_id, l.charging).is_none());
    let row = look.as_ref().and_then(|l| move_looks::looks().row_for(&l.move_id, l.charging));
    stats.spawned = false;
    stats.drawn = 0;
    let (Some(look), Some(row)) = (look, row) else {
        // No look (it ended, was cut, or the screen went): nothing of one is left.
        if live.take().is_some() || !ids.is_empty() {
            clear_pieces(&mut c, &ids);
        }
        // The library's emitters: a look that ended lets its particles finish, one that was cut (or the screen gone) takes them.
        finish_dense(&mut c, live_dense, !screen.active);
        return;
    };
    let layout = battle_stage::Layout::of(&screen);
    let heights = heights_now(&characters, &catalog, last);
    // The two Pokemon: where they are, how tall, their effect joints (read this frame, after the transforms were propagated).
    let target_side = if look.at_self { look.side } else { look.target };
    let mon = |side: usize| -> Mon {
        let spot = layout.battler(side) + director.player.body[side];
        let found = roots.iter().find(|(_, ch, _)| ch.ready && ch.battle_side() == Some(side));
        let Some((entity, _, at)) = found else { return Mon { feet: spot, height: heights[side], joints: HashMap::new() } };
        let mut joints = HashMap::new();
        for bone in children.iter_descendants(entity) {
            if let Ok((name, g)) = bones.get(bone) {
                if name.as_str().starts_with("Eff") {
                    joints.insert(name.to_string(), g.translation());
                }
            }
        }
        Mon { feet: at.translation(), height: heights[side], joints }
    };
    let (user, target) = (mon(look.side), if target_side == look.side { mon(look.side) } else { mon(target_side) });
    // A new look: the last one's pieces go, this one's are made.
    if *live != Some(look.serial) {
        clear_pieces(&mut c, &ids);
        finish_dense(&mut c, live_dense, false);
        *live = Some(look.serial);
        spawn_pieces(&mut c, &kit, &mats.clear, &row.parts, dense_on);
        stats.spawned = true;
        stats.recipe = row.recipe.clone();
        stats.charging = look.charging;
        stats.seen_recipe = !seen.insert((row.recipe.clone(), look.charging));
        stats.ms = began.elapsed().as_secs_f32() * 1000.;
        // (They are drawn from the next frame on.)
        return;
    }
    let u = (look.t / look.row_length.max(0.01)).clamp(0., 1.);
    let place_of = |text: &str| -> Option<Vec3> {
        let a = move_looks::anchor(text)?;
        let m = if a.user { &user } else { &target };
        Some(m.at(&a.joint))
    };
    let ramp = move_looks::type_ramp(&row.kind);
    let tint = ramp[1];
    let facing = camera.iter().next().map_or(Quat::IDENTITY, |g| g.compute_transform().rotation);
    // (With no scene camera the battle's own eye stands in: never the world's origin.)
    let real_eye = camera.iter().next().map_or(layout.eye(), |g| g.translation());
    // BC-21: what a part's size and reach are measured from is the reference pose of the look (the wide view when it began), so one look
    // has one size from its first frame to its last whatever the camera does; only what faces the camera and the skin rule follow the real one.
    let eye = if stage.reference().0.is_finite() && stage.reference().0 != Vec3::ZERO { stage.reference().0 } else { real_eye };
    // THE SKIN RULE: a joint of the TARGET's body (not its feet) is a place inside the body; a piece that starts or ends there is laid on
    // the body's surface facing the camera, so the depth test does not hide it in the body.
    let skin = |text: &str| -> Vec3 {
        let Some(a) = move_looks::anchor(text).filter(|a| !a.user && a.joint != "feet") else { return Vec3::ZERO };
        skin_offset(real_eye, target.at(&a.joint), target.height)
    };
    let (start, end) = (
        place_of(&row.start).unwrap_or(user.feet) + skin(&row.start),
        place_of(&row.end).unwrap_or(target.feet) + skin(&row.end),
    );
    // The floor of a part's size: never under about one and a half hundredths of the frame's height on screen (the frame is
    // 2 tan(21 degrees) of the distance high at the battle's camera), so a small part is seen in the wide frame.
    // THE REACH RULE: the target's bounds through the lens (its height over the frame's height at its distance), at least MIN_REACH_FRAC of
    // the frame; a piece's floor is its role's share of that reach at the piece's own distance (`min_screen` says the role: a spark 0.02,
    // a streak 0.025, a flash 0.06, a blast 0.10; the share is 8.3 times it, so a blast is half the reach across and a spark a sixth).
    let target_dist = (target.feet + Vec3::Y * 0.5 * target.height.max(MIN_HEIGHT_M) - eye).length().max(0.5);
    let reach_frac = (target.height.max(MIN_HEIGHT_M) / (FRAME_PER_DISTANCE * target_dist)).max(MIN_REACH_FRAC);
    let reach_m = |p: Vec3| reach_frac * FRAME_PER_DISTANCE * (p - eye).length();
    let floor = |p: Vec3, min_screen: f32| floor_for(&look.move_id, reach_m(p), min_screen);
    // A piece is measured on the model its row names (never under MIN_HEIGHT_M): what a Pokemon shoots by its own height, what
    // lands on the target by the target's.
    // Where a piece rises, spreads and sits off its joint goes by the Pokemon's OWN height (`own_of`); only its SIZE takes the stage
    // unit (`size_of`: never on less than `stage_unit`).
    let unit = stage_unit(layout.eye(), layout.battler(look.side), layout.battler(target_side));
    let own_of = |side: Side| (if side == Side::User { user.height } else { target.height }).max(MIN_HEIGHT_M);
    let size_of = |side: Side| size_for(&look.move_id, own_of(side), unit);
    // What falls on the target (a bolt, rocks) starts above it by at least its reach (a far, small target is struck from as high as a near one).
    let over = place_of(&row.end).unwrap_or(target.feet) + Vec3::Y * 2. * target.height.max(MIN_HEIGHT_M).max(reach_m(target.feet)) ;
    let at = |p: Place| match p {
        Place::Start => start,
        Place::End => end,
        Place::Over => over,
        Place::Mid => (start + end) * 0.5,
    };
    let secs = row.length_secs();
    for (lp, mut tr, mut global, mut vis, mut handle) in &mut parts {
        let Some(piece) = row.parts.get(lp.piece) else { continue };
        let want = match piece {
            Piece::Emitter(e) => {
                // What lands on the target is measured on its reach (THE REACH RULE): a cluster of flames over it is as big as it looks.
                let land = if e.on == Side::Target && e.from == Place::End && e.to == Place::End { reach_m(end) } else { 0. };
                let (height, size_height) = (own_of(e.on).max(land), size_of(e.on).max(land));
                let (from, to) = (at(e.from), at(e.to));
                let origin = |p: f32| move_kit::path_point(e.path, e.bend, from, to, p);
                let scene = move_kit::Scene { origin: &origin, way: to - from, height, size_height, secs, dir: f32::from(row.dir), serial: look.serial, piece: lp.piece as u32 };
                move_kit::particle(e, lp.copy, u, &scene).and_then(|pt| draw_particle(e, &pt, &ramp, tint, row.kind.as_str(), facing, floor(pt.pos, e.min_screen), lp.core, (&kit, &mut mats, &mut assets)).map(|(t, m)| (t, m)))
            }
            Piece::Mesh(part) => {
                let (s, e) = life_of(part, lp.copy, secs);
                if u < s || u > e || e - s < 0.02 {
                    None
                } else {
                    // MO-17: what lands on the target at the hit is as big as the damage it did (the middle size is unchanged).
                    let burst = if part.on == Side::Target && part.from == Place::End && part.to == Place::End { firered_native_prototype::answers::burst_k(director.player.size.unwrap_or(1)) } else { 1. };
                    // What lands on the target covers at least its reach across (THE REACH RULE).
                    let cover = if part.on == Side::Target && part.from == Place::End && part.to == Place::End { COVER_PER_REACH * reach_m(end) } else { 0. };
                    draw_mesh(part, lp, (u - s) / (e - s), &row, &at, (user.feet, own_of(part.on), size_of(part.on) * burst, cover, real_eye), &floor, tint, facing, (&kit, &mut mats, &mut assets))
                }
            }
        };
        match want {
            Some((transform, material)) => {
                stats.drawn += 1;
                *tr = transform;
                *global = GlobalTransform::from(transform);
                if handle.0 != material {
                    handle.0 = material;
                }
                if *vis != Visibility::Inherited {
                    *vis = Visibility::Inherited;
                }
            }
            None => {
                if *vis != Visibility::Hidden {
                    *vis = Visibility::Hidden;
                }
            }
        }
    }
    // The library's emitters of the `dense` pieces: made when a piece's time comes, carried along its path, ended when its time is over.
    if dense_on {
        for (i, piece) in row.parts.iter().enumerate() {
            let Piece::Emitter(e) = piece else { continue };
            if move_kit::dense_or_own(e, dense_on) != move_kit::Emitting::Dense {
                continue;
            }
            let (from, to) = (at(e.from), at(e.to));
            let have = live_dense.iter().position(|d| d.piece == i);
            if u >= e.t0 && u <= e.t1 {
                let prog = if e.t1 > e.t0 { ((u - e.t0) / (e.t1 - e.t0)).clamp(0., 1.) } else { 0. };
                let place = move_kit::path_point(e.path, e.bend, from, to, prog);
                match have {
                    Some(k) => {
                        if !live_dense[k].ended {
                            if let Ok(mut t) = anchors.get_mut(live_dense[k].anchor) {
                                t.translation = place;
                            }
                        }
                    }
                    None => {
                        let land = if e.on == Side::Target && e.from == Place::End && e.to == Place::End { reach_m(end) } else { 0. };
                        let mut spec = dense_spec_of(e, &ramp, (own_of(e.on).max(land), size_of(e.on).max(land)), secs, to - from, kit.picture(move_kit::picture_for(Some(e.picture.as_str()), e.blend != "alpha").unwrap_or("soft")));
                        // Never smaller on the screen than the kit's own quad would be (a far or small Pokemon's particles are still seen).
                        let least = floor(place, e.min_screen) * 0.6;
                        spec.size = (spec.size.0.max(least), spec.size.1.max(least));
                        let anchor = c.spawn((LookDense, Transform::from_translation(place), GlobalTransform::default(), Visibility::Inherited)).id();
                        DENSE_ASKED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if let Some(emitter) = dense.spawn(&mut c, &spec, anchor) {
                            DENSE_MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            live_dense.push(DenseLive { piece: i, anchor, emitter, ended: false });
                        } else {
                            c.entity(anchor).despawn();
                        }
                    }
                }
            } else if u > e.t1 {
                if let Some(k) = have {
                    if !live_dense[k].ended {
                        live_dense[k].ended = true;
                        dense::end_dense(&mut c, live_dense[k].emitter);
                        c.entity(live_dense[k].anchor).despawn();
                    }
                }
            }
        }
    }
    stats.ms = began.elapsed().as_secs_f32() * 1000.;
}

/// One particle: its place and size (clamped like a mesh, under the floor it is the floor) and the shared material for its
/// picture frame, blend, colour along the ramp and opacity. None when it is clear.
fn draw_particle(
    e: &Emitter,
    pt: &move_kit::Particle,
    type_ramp: &[[f32; 3]; 3],
    _tint: [f32; 3],
    _kind: &str,
    facing: Quat,
    floor: f32,
    core: bool,
    (kit, mats, assets): (&Kit, &mut Materials, &mut Assets<StandardMaterial>),
) -> Option<(Transform, Handle<StandardMaterial>)> {
    let ramp = e.ramp.map_or(*type_ramp, |r| r.map(|c| [f32::from(c[0]) / 255., f32::from(c[1]) / 255., f32::from(c[2]) / 255.]));
    let additive = e.blend != "alpha";
    if core && !additive {
        return None;
    }
    // The frames of the picture's sheet: the kit's own strips and a Let's Go sheet's cells (BUG-740ff713: one flame of FLAMETHROWER's
    // fire strip at a time, not the eight on one square).
    let frames = move_kit::frames_of(&e.picture);
    // THE CORE RULE: the core is alpha-blended, in the ramp's own colour, a part of the particle's size and opacity.
    let material = if core {
        mats.get(assets, kit, move_kit::core_picture(Some(e.picture.as_str())), pt.frame.min(frames - 1), false, ramp[1], pt.alpha * CORE_ALPHA)?
    } else {
        // A particle blended by alpha (smoke) wears a picture with an alpha too: a Let's Go picture has none (black stands for empty).
        let picture = move_kit::picture_for(Some(e.picture.as_str()), additive);
        mats.get(assets, kit, picture, pt.frame.min(frames - 1), additive, move_kit::ramp_colour(&ramp, pt.age, e.white), pt.alpha)?
    };
    let radius = pt.radius.max(floor).min(1.8f32.max(floor)) * if core { CORE_SCALE } else { 1. };
    Some((Transform::from_translation(pt.pos).with_rotation(facing).with_scale(Vec3::splat(2. * radius)), material))
}

/// One mesh part at `w` (0 to 1 of its own life): its transform and its shared material (None when it is clear).
#[allow(clippy::too_many_arguments)]
fn draw_mesh(
    part: &Part,
    lp: &LookPart,
    w: f32,
    row: &move_looks::Row,
    at: &dyn Fn(Place) -> Vec3,
    (user_feet, height, size_height, cover, eye): (Vec3, f32, f32, f32, Vec3),
    floor: &dyn Fn(Vec3, f32) -> f32,
    tint: [f32; 3],
    facing: Quat,
    (kit, mats, assets): (&Kit, &mut Materials, &mut Assets<StandardMaterial>),
) -> Option<(Transform, Handle<StandardMaterial>)> {
    let (from, to) = (at(part.from), at(part.to));
    let reach = to - from;
    // (`height` is the Pokemon's own: where the piece rises, spreads and sits; `size_height` only sizes it.)
    let wanted = part.r * size_height * (part.grow[0] + (part.grow[1] - part.grow[0]) * w);
    let least = floor(from.lerp(to, w), part.min_screen);
    let r = mesh_radius(wanted, least, cover) * if lp.core { CORE_SCALE } else { 1. };
    // Colour and opacity. THE CORE RULE: an additive piece's core is alpha-blended, in the type's own colour, a part of its opacity.
    let alpha = mesh_alpha(part, move_kit::age_step(w));
    if lp.core && !part.additive() {
        return None;
    }
    let picture = part.picture_name();
    let material = if lp.core { mats.get(assets, kit, move_kit::core_picture(picture), 0, false, core_colour(part, tint), alpha * CORE_ALPHA)? } else { mats.get(assets, kit, picture, 0, part.additive(), part.colour(tint), alpha)? };
    // Where: along the mover's path, round a circle for copies, rising.
    let mut p = move_kit::path_point(part.path, part.bend, from, to, w);
    if part.spread > 0. && part.count > 1 {
        let a = (lp.copy as f32 / part.count as f32 + part.spin * w) * std::f32::consts::TAU;
        p += Vec3::new(a.cos(), 0., a.sin()) * part.spread * height;
    }
    p.y += part.lift * f32::from(row.dir) * height * w + part.offy * height;
    if part.plane == Plane::Ground {
        p.y = user_feet.y + 0.04 + part.lift * f32::from(row.dir) * height * w;
    }
    let way = if reach.length() > 0.01 { reach.normalize() } else { Vec3::Y };
    let transform = match part.shape {
        Shape::Sphere => Transform::from_translation(p).with_scale(Vec3::splat(r)),
        Shape::Glow => Transform::from_translation(p).with_rotation(facing).with_scale(Vec3::splat(2. * r)),
        Shape::Slash => cut_at(p, r, part.roll, crosses(part, &row.parts), facing, eye, user_feet.y + 0.02),
        Shape::Ring => {
            let rot = match part.plane {
                Plane::Ground => Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2),
                Plane::Screen => facing,
                Plane::Path => Quat::from_rotation_arc(Vec3::Z, way),
            };
            Transform::from_translation(p).with_rotation(rot).with_scale(Vec3::splat(r))
        }
        Shape::Cone => {
            let up = if part.lift != 0. { Vec3::Y * f32::from(row.dir).signum() } else { way };
            Transform::from_translation(p).with_rotation(Quat::from_rotation_arc(Vec3::Y, up)).with_scale(Vec3::new(r, r * 1.8, r))
        }
        Shape::Cylinder => Transform::from_translation(p).with_rotation(Quat::from_rotation_arc(Vec3::Y, way)).with_scale(Vec3::new(r, r * 2., r)),
        Shape::Streak if part.jag > 0. && part.count > 1 => {
            // THE BOLT RULE: this copy is one segment of a jagged bolt, between two nodes that swing to alternate sides of the line.
            let n = part.count;
            let right = facing * Vec3::X;
            let node = |k: u32| {
                let side = if k == 0 || k >= n { 0. } else if k % 2 == 1 { 1. } else { -1. };
                from.lerp(to, k as f32 / n as f32) + right * side * part.jag * reach.length()
            };
            let (a, b) = (node(lp.copy), node(lp.copy + 1));
            let span = b - a;
            let len = span.length().max(0.02);
            Transform::from_translation((a + b) * 0.5).with_rotation(Quat::from_rotation_arc(Vec3::Y, span / len)).with_scale(Vec3::new(r, len * 1.05, r))
        }
        Shape::Streak => {
            // The head runs from the start to the end; its tail follows `tail` of the way behind.
            let head = move_kit::path_point(part.path, part.bend, from, to, w);
            let tail = move_kit::path_point(part.path, part.bend, from, to, (w - part.tail).max(0.));
            let span = head - tail;
            let len = span.length().max(0.02);
            let dir = if span.length() > 0.001 { span / len } else { way };
            Transform::from_translation((head + tail) * 0.5).with_rotation(Quat::from_rotation_arc(Vec3::Y, dir)).with_scale(Vec3::new(r, len, r))
        }
    };
    Some((transform, material))
}

/// One mark on the ground (MO-21, BS-7): one flat piece, born at `born` (the clock's seconds), gone by the fade. At most six are alive (MO-30).
#[derive(Component)]
pub(super) struct LookMark {
    part: Part,
    born: f32,
    at: Vec3,
    tint: [f32; 3],
    side: usize,
}

/// The marks a hit leaves (the director's `mark`, once for each): a scorch, a puddle, frost, a crack, cut grass, dust. They are the one thing
/// of a look that outlasts it, fade within eight seconds, change nothing a player can walk on, and go with the battle.
pub(super) fn marks(
    mut c: Commands,
    time: Res<Time>,
    screen: Res<battle_screen::Screen>,
    director: Res<battle_director::Director>,
    (kit, mut mats, mut assets): (Res<Kit>, ResMut<Materials>, ResMut<Assets<StandardMaterial>>),
    mut live: Query<(Entity, &LookMark, &mut Transform, &mut MeshMaterial3d<StandardMaterial>, &mut Visibility)>,
    mut seen: Local<u32>,
) {
    use firered_native_prototype::big_moments;
    let now = time.elapsed_secs();
    if !screen.active {
        for (e, ..) in &live {
            c.entity(e).despawn();
        }
        *seen = director.player.mark.as_ref().map_or(*seen, |m| m.serial);
        return;
    }
    if let Some(ev) = director.player.mark.as_ref().filter(|m| m.serial != *seen) {
        *seen = ev.serial;
        let layout = battle_stage::Layout::of(&screen);
        let at = layout.battler(ev.side.min(layout.count() - 1));
        let tint = move_looks::type_ramp(if ev.kind.is_empty() { "NORMAL" } else { ev.kind.as_str() })[1];
        if ev.clear {
            for (e, m, ..) in &live {
                if m.side == ev.side {
                    c.entity(e).despawn();
                }
            }
            return;
        }
        // MO-30: at most six alive; the oldest go first.
        let mut alive: Vec<(f32, Entity)> = live.iter().map(|(e, m, ..)| (m.born, e)).collect();
        alive.sort_by(|a, b| a.0.total_cmp(&b.0));
        let room = big_moments::most_marks().saturating_sub(ev.marks.len());
        while alive.len() > room {
            let (_, e) = alive.remove(0);
            c.entity(e).despawn();
        }
        for (name, scale) in &ev.marks {
            let Some(part) = big_moments::mark_part(name, *scale) else { continue };
            c.spawn((
                LookMark { part, born: now, at, tint, side: ev.side },
                Mesh3d(if big_moments::mark_is_ring(name) { kit.ring.clone() } else { kit.disc.clone() }),
                MeshMaterial3d(mats.clear.clone()),
                Transform::default(),
                GlobalTransform::default(),
                Visibility::Hidden,
                bevy::light::NotShadowCaster,
                bevy::light::NotShadowReceiver,
            ));
        }
        // (They are drawn from the next frame on.)
        return;
    }
    for (e, mark, mut tr, mut handle, mut vis) in &mut live {
        let w = (now - mark.born) / big_moments::fade_secs();
        if !(0. ..=1.).contains(&w) {
            c.entity(e).despawn();
            continue;
        }
        let w = move_kit::age_step(w);
        let grow = mark.part.grow[0] + (mark.part.grow[1] - mark.part.grow[0]) * w;
        let material = mats.get(&mut assets, &kit, None, 0, mark.part.additive(), mark.part.colour(mark.tint), mesh_alpha(&mark.part, w));
        match material {
            Some(m) => {
                *handle = MeshMaterial3d(m);
                *vis = Visibility::Inherited;
            }
            None => *vis = Visibility::Hidden,
        }
        *tr = Transform::from_translation(mark.at + Vec3::Y * 0.04).with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)).with_scale(Vec3::splat(mark.part.r * 0.8 * grow));
    }
}

#[cfg(test)]
mod tests {
    /// A battle holds its moves' program pictures under the tables' mark, which it lets go with the battle's others.
    #[test]
    fn a_battle_holds_its_moves_program_pictures() {
        use bevy::asset::{AssetApp, AssetPlugin, AssetServer};
        use bevy::prelude::{Assets, Image, Mesh, MinimalPlugins};
        let mut app = bevy::app::App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()));
        app.init_asset::<Image>();
        let server = app.world().resource::<AssetServer>().clone();
        let mut kit = super::Kit::new(&mut Assets::<Mesh>::default(), &mut Assets::<Image>::default());
        let made = firered_native_prototype::made_move::Made::parse(r#"{"format":1,"move":{"rate":60,"end":60,"steps":[]},"files":{},"looks":{"models/a.glb":{
            "space":{"rim":[0,0,0],"power":1,"program":{"shader":"","pictures":["pictures/sky.png"],"wraps":[[1,1]],"blend":"over"}}}}}"#).expect("reads");
        super::hold_program_pictures(&mut kit, &server, &made);
        assert!(kit.external.contains_key("table:letsgo_effects/pictures/sky.png"), "{:?}", kit.external.keys());
    }

    #[test]
    fn a_lights_table_is_read_as_its_file_holds_it() {
        use bevy::prelude::{Assets, Image};
        use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
        let picture = |red: u8| Image::new(Extent3d { width: 2, height: 1, depth_or_array_layers: 1 }, TextureDimension::D2, vec![red, 0, 0, 255, 0, 0, 0, 255], TextureFormat::Rgba8Unorm, Default::default());
        let mut images = Assets::<Image>::default();
        let (table, grey, both) = (images.add(picture(253)), images.add(picture(200)), images.add(picture(251)));
        let held = std::collections::HashMap::from([("table:t".to_string(), table.clone()), ("made:g".to_string(), grey.clone()), ("table:b".to_string(), both.clone()), ("made:b".to_string(), both.clone())]);
        super::widen_held(&held, &mut images, &mut Default::default());
        let bytes = |h| images.get(h).unwrap().data.clone().unwrap();
        assert_eq!(bytes(&table), [253, 0, 0, 255, 0, 0, 0, 255], "a light's table: red is one number and green another");
        assert_eq!(bytes(&both), [251, 0, 0, 255, 0, 0, 0, 255], "one picture under both marks");
        assert_eq!(bytes(&grey), [200, 200, 200, 255, 0, 0, 0, 255], "a grey picture still is");
    }

    #[test]
    fn a_confused_pokemons_ducks_are_small_and_apart() {
        use super::{floor_for, mesh_radius, move_looks, size_for};
        use firered_native_prototype::move_looks::Piece;
        let id = "B_ANIM_STATUS_CONFUSION";
        let row = move_looks::looks().row_for(id, false).expect("the confused one's row");
        let Piece::Mesh(part) = &row.parts[0] else { panic!("the ducks") };
        // PIKACHU confused in MISTY's gym: its height, the stage unit of a wide stage, and the floor's reach (metres).
        let (own, unit, reach) = (0.4, 1.3, 1.15);
        let width = 2. * mesh_radius(part.r * size_for(id, own, unit), floor_for(id, reach, part.min_screen), 0.);
        let apart = 2. * part.spread * own * (std::f32::consts::PI / part.count as f32).sin();
        assert!(width < 0.15 * own, "a duck {width} m wide beside a Pokemon {own} m high");
        assert!(apart > width, "neighbours {apart} m apart and {width} m wide overlap");
    }

    #[test]
    fn every_drawn_part_of_a_look_in_its_own_colour_wears_that_colour() {
        let borrow: serde_json::Value = serde_json::from_str(include_str!("../tools/move_borrow.json")).unwrap();
        let mut checked = 0;
        for (id, entry) in borrow["moves"].as_object().unwrap() {
            let want: Vec<u8> = entry["rgb"].as_array().unwrap().iter().map(|v| v.as_u64().unwrap() as u8).collect();
            let want = [want[0], want[1], want[2]];
            let own = want.map(|v| f32::from(v) / 255.);
            let Some(row) = super::move_looks::looks().moves.get(id) else { continue };
            assert_eq!(row.own_colour(), Some(own), "{id}: what its effect models take");
            for piece in &row.parts {
                match piece {
                    super::Piece::Mesh(m) => {
                        assert_eq!(m.rgb, Some(want), "{id}: a mesh in another colour");
                        assert_eq!(super::core_colour(m, [0., 1., 0.]), own, "{id}: the core in the type's colour");
                    }
                    super::Piece::Emitter(e) => assert_eq!(e.ramp.map(|r| r[1]), Some(want), "{id}: an emitter in another colour"),
                }
            }
            checked += 1;
        }
        assert!(checked > 100, "{checked} moves");
    }

    #[test]
    fn every_moves_look_draws_something_readable() {
        let looks = super::move_looks::looks();
        let mut wrong = Vec::new();
        for (id, row) in &looks.moves {
            let (secs, known) = (row.length_secs(), looks.types.contains_key(&row.kind));
            if row.parts.is_empty() {
                wrong.push(format!("{id}: an empty look"));
            }
            let mut cuts: Vec<&super::Part> = Vec::new();
            for piece in &row.parts {
                match piece {
                    super::Piece::Mesh(m) => {
                        if !known && m.rgb.is_none() {
                            wrong.push(format!("{id}: a mesh with no colour"));
                        }
                        if m.on == super::Side::Target && m.from == super::Place::End && m.to == super::Place::End && m.plane != super::Plane::Ground {
                            let (s, e) = super::life_of(m, 0, secs);
                            if (e - s) * secs < super::MIN_HIT_SECS - 0.001 {
                                wrong.push(format!("{id}: a hit of {} s", (e - s) * secs));
                            }
                        }
                        if m.shape == super::Shape::Slash {
                            // Cuts born together are one hit: at one point.
                            if cuts.iter().any(|o| o.to == m.to && o.t0 == m.t0 && (o.from != m.from || o.offy != m.offy || o.lift != m.lift)) {
                                wrong.push(format!("{id}: cuts that start together at two points"));
                            }
                            cuts.push(m);
                        }
                    }
                    super::Piece::Emitter(e) => {
                        if e.picture.is_empty() || (!known && e.ramp.is_none()) {
                            wrong.push(format!("{id}: particles with no picture or colour"));
                        }
                    }
                }
            }
        }
        wrong.sort();
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn a_cut_on_a_small_target_stands_whole_above_the_floor() {
        use bevy::math::{Quat, Vec3};
        // CROSS POISON on a MANKEY: the camera of the main view, a cut as wide as the reach rule makes it, its middle at the small body's.
        let (eye, p) = (Vec3::new(0.9, 1.5, 5.6), Vec3::new(0., 0.35, -2.2));
        let facing = bevy::transform::components::Transform::from_translation(eye).looking_at(p, Vec3::Y).rotation;
        let sight = |t: &bevy::transform::components::Transform, v: [f32; 2]| (t.transform_point(Vec3::new(v[0], v[1], 0.)) - eye).normalize();
        for roll in [0., std::f32::consts::FRAC_PI_2] {
            let cut = super::cut_at(p, 0.9, roll, true, facing, eye, 0.02);
            let turn = facing * Quat::from_rotation_z(0.6 + roll);
            let meant = bevy::transform::components::Transform::from_translation(p - turn * (Vec3::Y * super::SLASH_MIDDLE * 1.8)).with_rotation(turn).with_scale(Vec3::splat(1.8));
            for i in 0..=24 {
                for v in fr3d_app_base::move_kit::slash_edges(i as f32 / 24.) {
                    let y = cut.transform_point(Vec3::new(v[0], v[1], 0.)).y;
                    assert!(y >= 0.019, "roll {roll}: a point of the cut at height {y}, under the floor");
                    assert!(sight(&cut, v).distance(sight(&meant, v)) < 1e-4, "the picture of the cut is the one meant");
                }
            }
        }
    }

    #[test]
    fn the_cuts_of_a_hit_cross_each_other() {
        let looks = super::move_looks::looks();
        let row = &looks.moves["MOVE_CROSS_POISON"];
        let cuts: Vec<_> = row.parts.iter().filter_map(|p| match p {
            super::Piece::Mesh(m) if m.shape == super::Shape::Slash => Some(m),
            _ => None,
        }).collect();
        assert!(cuts.len() >= 2 && cuts.iter().all(|c| super::crosses(c, &row.parts)), "{} cuts", cuts.len());
    }

    #[test]
    fn an_effect_model_takes_a_looks_own_colour_and_a_pictured_one_keeps_its_own() {
        use bevy::color::ColorToPacked;
        use bevy::prelude::{Color, StandardMaterial};
        let green = [96., 214., 84.].map(|v: f32| v / 255.);
        let white = StandardMaterial::default();
        assert_eq!(super::painted(&white, green).unwrap().base_color.to_srgba().to_u8_array(), [96, 214, 84, 255]);
        let pictured = StandardMaterial { base_color_texture: Some(Default::default()), base_color: Color::WHITE, ..Default::default() };
        assert!(super::painted(&pictured, green).is_none());
    }

    use super::*;

    fn row(body: &str, fast: bool) -> move_looks::Row {
        let mut r = move_looks::looks().row("MOVE_TACKLE").unwrap().clone();
        r.body = body.into();
        r.fast = fast;
        r
    }

    /// The stage unit: a Pokemon far from its target is measured on the stage, a huge one on itself, and no stage gives zero or a
    /// number that is not one (the user on itself, both on one spot, a camera on top of them).
    #[test]
    fn the_stage_unit_grows_with_the_distance_and_the_camera_and_is_never_zero() {
        let layout = battle_stage::Layout::SINGLE;
        let (a, b) = (layout.battler(0), layout.battler(1));
        let unit = stage_unit(layout.eye(), a, b);
        assert!(unit > 0.5, "a tiny Pokemon on the single stage is measured on a stage unit of {unit}");
        assert!(stage_unit(layout.eye(), a, a) > 0.3, "a move on its own user is measured by the camera");
        assert!(stage_unit(layout.eye(), a, b + Vec3::new(0., 0., -4.)) > unit, "farther apart, bigger");
        assert!(stage_unit(a, a, a).is_finite() && stage_unit(a, a, a) >= MIN_HEIGHT_M);
        assert!(stage_unit(Vec3::splat(f32::NAN), a, b) >= MIN_HEIGHT_M);
    }

    /// ML-15 (a): a move that touches carries the user to striking distance of the target by both sizes, it is there at the
    /// hit, and it is exactly on its spot again at the end; the target is pushed at the hit and settles.
    #[test]
    fn the_user_crosses_strikes_and_returns_and_the_target_is_pushed() {
        let (user, target) = (Vec3::new(0., 0., 1.6), Vec3::new(0., 0., -2.2));
        for heights in [[0.35, 2.2], [2.2, 0.35], [0.35, 0.35], [2.2, 2.2]] {
            let r = row("lunge", false);
            let h = r.hit as f32 / r.length as f32;
            let (mine, theirs) = body_offsets(&r, false, user, target, heights, h);
            let left = (target - (user + mine)).length();
            let want = 0.35 * heights[0] + 0.35 * heights[1] + 0.25;
            assert!((left - want).abs() < 1e-3, "{heights:?}: {left} vs {want}");
            assert_eq!(theirs, Vec3::ZERO, "not before the hit");
            assert!(body_offsets(&r, false, user, target, heights, h + 0.03).1.length() > 0., "pushed just after the hit");
            let (m0, t0) = body_offsets(&r, false, user, target, heights, 0.);
            let (m1, t1) = body_offsets(&r, false, user, target, heights, 1.);
            assert_eq!((m0, t0, m1, t1), (Vec3::ZERO, Vec3::ZERO, Vec3::ZERO, Vec3::ZERO), "on the spots at both ends");
        }
        // A step is smaller than a lunge; a special move stays on the spot; a move on the user itself moves nobody.
        let step = body_offsets(&row("step", false), false, user, target, [1., 1.], 0.5).0.length();
        assert!(step > 0. && step <= 0.5);
        assert_eq!(body_offsets(&row("spot", false), false, user, target, [1., 1.], 0.5).0, Vec3::ZERO);
        assert_eq!(body_offsets(&row("lunge", false), true, user, target, [1., 1.], 0.5), (Vec3::ZERO, Vec3::ZERO));
        // A fast move is further along the way earlier.
        assert!(lunge_k(0.1, 0.5, true) > lunge_k(0.1, 0.5, false));
    }
}


#[cfg(test)]
mod skin_tests {
    /// A head that stands out towards the camera cuts through a flat piece laid too near the joint: a dark patch on the face.
    #[test]
    fn a_piece_on_the_target_is_laid_clear_of_a_head_that_stands_out() {
        let at = bevy::prelude::Vec3::new(1., 0.5, 2.);
        let off = super::skin_offset(bevy::prelude::Vec3::new(1., 3., 8.), at, 1.0);
        assert!(off.z >= 0.55 && off.y == 0. && off.x.abs() < 1e-6, "{off}");
    }
}

#[cfg(test)]
mod spawn_tests {
    use super::*;

    /// A world with what `draw` needs: the kit, the shared materials, the battle on screen, the library's resources (DENSE PARTICLES off).
    fn rig() -> bevy::ecs::world::World {
        let mut world = bevy::ecs::world::World::new();
        world.insert_resource(Assets::<Mesh>::default());
        world.insert_resource(Assets::<Image>::default());
        world.insert_resource(Assets::<StandardMaterial>::default());
        {
            let mut meshes = world.remove_resource::<Assets<Mesh>>().unwrap();
            let mut images = world.remove_resource::<Assets<Image>>().unwrap();
            let mut assets = world.remove_resource::<Assets<StandardMaterial>>().unwrap();
            let kit = Kit::new(&mut meshes, &mut images);
            world.insert_resource(Materials::new(&mut assets));
            world.insert_resource(DrawStats::default());
            world.insert_resource(kit);
            world.insert_resource(meshes);
            world.insert_resource(images);
            world.insert_resource(assets);
        }
        world.insert_resource(battle_screen::Screen::new(true));
        world.insert_resource(battle_director::Director::default());
        world.init_resource::<battle_stage::StageState>();
        world.insert_resource(Assets::<bevy_hanabi::EffectAsset>::default());
        world.init_resource::<dense::DenseSettings>();
        world.init_resource::<dense::DenseKit>();
        world
    }

    /// DENSE PARTICLES on: the library draws a row's `dense` emitters (one emitter each, made when its time comes, no quad of the kit's
    /// for it), they finish by themselves when their time is over, and a cut takes them at once. Off, the kit draws them all.
    #[test]
    fn with_dense_particles_on_the_library_draws_the_dense_emitters_and_off_the_kit_does() {
        let mut world = rig();
        let mut schedule = Schedule::default();
        schedule.add_systems((body, draw).chain());
        let quads = |world: &mut bevy::ecs::world::World| world.query::<&LookPart>().iter(world).count();
        let anchors = |world: &mut bevy::ecs::world::World| world.query::<&LookDense>().iter(world).count();
        let finishing = |world: &mut bevy::ecs::world::World| world.query::<&dense::DenseEnding>().iter(world).count();
        let look = |serial: u32, t: f32| battle_director::Look { serial, side: 0, target: 1, move_id: "MOVE_EMBER".into(), at_self: false, charging: false, t, length: 1., turn: 0, row_length: 1., hit_secs: 0., delay: 0. };
        let row = move_looks::looks().row("MOVE_EMBER").unwrap();
        let all = entities_of(&row.parts, false);
        let dense_quads = all - entities_of(&row.parts, true);
        assert!(dense_quads > 0, "EMBER has dense emitters");
        // The row's own dense emitters' times (generated, so read here and not written down): who is alive at a moment of the look.
        let mut dense_times: Vec<(f32, f32)> = row.parts.iter().filter_map(|p| if let Piece::Emitter(e) = p { Some(e).filter(|e| e.dense) } else { None }).map(|e| (e.t0, e.t1)).collect();
        dense_times.sort_by(|a, b| a.0.total_cmp(&b.0));
        let n = dense_times.len();
        let alive = |u: f32| dense_times.iter().filter(|(a, b)| u >= *a && u <= *b).count();
        let early = (dense_times[0].0 + dense_times[0].1) * 0.5;
        let late = dense_times[n - 1].0 + 0.01;
        assert!(alive(early) >= 1 && alive(late) >= 1);
        // Off: the kit draws every emitter, the library none.
        world.resource_mut::<battle_director::Director>().player.look = Some(look(1, early));
        schedule.run(&mut world);
        schedule.run(&mut world);
        assert_eq!((quads(&mut world), anchors(&mut world)), (all, 0));
        world.resource_mut::<battle_director::Director>().player.look = None;
        schedule.run(&mut world);
        // On: the dense emitters have no quads, and the ones whose time has come are alive.
        world.insert_resource(dense::DenseSettings { enabled: true, usable: true });
        world.resource_mut::<battle_director::Director>().player.look = Some(look(2, early));
        schedule.run(&mut world);
        schedule.run(&mut world);
        assert_eq!((quads(&mut world), anchors(&mut world)), (all - dense_quads, alive(early)));
        world.resource_mut::<battle_director::Director>().player.look = Some(look(2, late));
        schedule.run(&mut world);
        assert_eq!(anchors(&mut world), alive(late), "the last one's time has come, the ones whose time is over are gone");
        // Their time is over (every emitter's is before the look's end): all let go of the look and finish by themselves.
        world.resource_mut::<battle_director::Director>().player.look = Some(look(2, 0.99));
        schedule.run(&mut world);
        schedule.run(&mut world);
        assert_eq!((anchors(&mut world), finishing(&mut world)), (0, n));
        // A look cut with its screen gone takes a live emitter at once, none is left finishing.
        world.resource_mut::<battle_director::Director>().player.look = Some(look(3, early));
        schedule.run(&mut world);
        schedule.run(&mut world);
        assert_eq!(anchors(&mut world), alive(early));
        world.resource_mut::<battle_screen::Screen>().active = false;
        schedule.run(&mut world);
        assert_eq!((quads(&mut world), anchors(&mut world), world.query::<&dense::DenseEmitter>().iter(&world).count()), (0, 0, n));
    }

    /// 0.26.0 O2, ONE test through the real path: the rows the game plays (the compiled move-looks.json, by `row_for`, as the director asks) are
    /// FireRed's 354 moves dressed by their step of strength with a signature no other move has (MO-4); DARK and GHOST draw every mesh part with
    /// the dark blend and no other type does; and the mesh drawer makes an alpha-blend material for a dark part and an additive one for the rest.
    #[test]
    fn the_rows_the_game_plays_are_dressed_by_step_and_type_and_the_dark_types_take_light_away() {
        let looks = move_looks::looks();
        let table = firered_native_prototype::battle::modern_table();
        let (mut meshes, mut images, mut assets) = (Assets::<Mesh>::default(), Assets::<Image>::default(), Assets::<StandardMaterial>::default());
        let kit = Kit::new(&mut meshes, &mut images);
        let mut mats = Materials::new(&mut assets);
        let mut signatures = std::collections::HashSet::new();
        let mut steps = [0usize; 6];
        // O3: all 556 moves, FireRed's 354 and the 202 added ones, are dressed and told apart.
        for id in table["moves"].as_object().unwrap().keys().chain(table["added_moves"].as_object().unwrap().keys()) {
            let row = looks.row_for(id, false).unwrap();
            assert!((1..=5).contains(&row.step), "{id}: step {}", row.step);
            steps[usize::from(row.step)] += 1;
            assert!(!row.signature.is_empty() && signatures.insert(row.signature.clone()), "{id}: two moves share a signature");
            assert!(row.parts.len() <= 16, "{id}: more than 16 parts");
            let dark = matches!(row.kind.as_str(), "DARK" | "GHOST");
            for piece in &row.parts {
                if let Piece::Mesh(m) = piece {
                    assert_eq!(m.additive(), !dark, "{id}: a {} part in a {} look", m.blend, row.kind);
                }
            }
            if row.step == 5 {
                assert!(row.parts.iter().any(|p| matches!(p, Piece::Mesh(m) if m.shape == Shape::Ring && m.plane == Plane::Ground)), "{id}: step 5 has its own shock ring");
            }
        }
        assert_eq!(signatures.len(), 556);
        assert!(steps[1..].iter().all(|n| *n > 0), "every step has moves: {steps:?}");
        // The real drawer: a GHOST move's first mesh part is an alpha-blend material, a NORMAL move's an additive one.
        let at = |p: Place| if p == Place::Start { Vec3::ZERO } else { Vec3::X };
        for (id, mode) in [("MOVE_SHADOW_BALL", AlphaMode::Blend), ("MOVE_TACKLE", AlphaMode::Add)] {
            let row = looks.row_for(id, false).unwrap();
            let ramp = move_looks::type_ramp(&row.kind);
            let part = row.parts.iter().find_map(|p| if let Piece::Mesh(m) = p { Some(m) } else { None }).unwrap();
            let lp = LookPart { piece: 0, copy: 0, core: false };
            let (_, handle) = draw_mesh(part, &lp, 0.5, &row, &at, (Vec3::ZERO, 1., 1., 0., Vec3::new(0., 1.5, 5.)), &|_, _| 0., ramp[1], Quat::IDENTITY, (&kit, &mut mats, &mut assets)).unwrap();
            assert_eq!(assets.get(&handle).unwrap().alpha_mode, mode, "{id}");
        }
    }

    /// Every move of the looks file (FireRed's 354 and the 182 added ones, SEED BOMB among them) DRAWS something in a battle: through the real
    /// systems (`body`, `draw`) a look of that move makes its pieces and shows at least one of them at some moment of its length, and the
    /// pieces it makes are the row's own (the drawing side of "added moves play their look in battle").
    #[test]
    fn every_move_of_the_looks_file_draws_something_through_the_real_systems() {
        let mut world = rig();
        let mut schedule = Schedule::default();
        schedule.add_systems((body, draw).chain());
        let look = |serial: u32, id: &str, t: f32| battle_director::Look { serial, side: 0, target: 1, move_id: id.into(), at_self: false, charging: false, t, length: 1., turn: 0, row_length: 1., hit_secs: 0., delay: 0. };
        let table = firered_native_prototype::battle::modern_table();
        assert!(table["added_moves"].as_object().unwrap().contains_key("MOVE_SEED_BOMB"));
        let mut blank = Vec::new();
        let mut serial = 0;
        for id in move_looks::looks().moves.keys() {
            serial += 1;
            let made = entities_of(&move_looks::looks().row(id).unwrap().parts, false);
            if made == 0 {
                continue; // a bare move (its script draws no picture): its screen tasks draw it, and the parts test lets no other row through
            }
            let mut shown = false;
            for t in [0.1_f32, 0.3, 0.5, 0.7, 0.9] {
                world.resource_mut::<battle_director::Director>().player.look = Some(look(serial, id, t));
                schedule.run(&mut world);
                schedule.run(&mut world);
                let seen = world.query::<(&LookPart, &Visibility)>().iter(&world).filter(|(_, v)| **v != Visibility::Hidden).count();
                shown |= seen > 0;
            }
            let pieces = world.query::<&LookPart>().iter(&world).count();
            if made == 0 || pieces != made || !shown {
                blank.push(format!("{id}: {made} pieces expected, {pieces} made, shown {shown}"));
            }
        }
        assert!(blank.is_empty(), "moves that draw nothing: {blank:?}");
    }

    /// After a battle's start made the warm-up's set, no move's look (its own turn or its charge turn) makes a material at any
    /// moment of any piece's life: every row, drawn by the game's own two piece drawers at moments that fall between the steps.
    #[test]
    fn no_moment_of_any_look_makes_a_material_the_battle_s_start_did_not() {
        const MOMENTS: u32 = 997;
        let (mut meshes, mut images, mut assets) = (Assets::<Mesh>::default(), Assets::<Image>::default(), Assets::<StandardMaterial>::default());
        let kit = Kit::new(&mut meshes, &mut images);
        let mut mats = Materials::new(&mut assets);
        for key in &warm_set().keys {
            mats.ensure(&mut assets, &kit, *key);
        }
        let warmed = mats.made;
        let origin = |_: f32| Vec3::ZERO;
        let looks = move_looks::looks();
        // (Many moves share a piece in the same type's colours: each such pair is walked once.)
        let mut walked = std::collections::HashSet::new();
        for id in looks.moves.keys() {
            for charging in [false, true] {
                let row = looks.row_for(id, charging).unwrap();
                let ramp = move_looks::type_ramp(&row.kind);
                for (i, piece) in row.parts.iter().enumerate() {
                    if !walked.insert(format!("{} {piece:?}", row.kind)) {
                        continue;
                    }
                    for n in 0..=MOMENTS {
                        let at = n as f32 / MOMENTS as f32;
                        match piece {
                            Piece::Emitter(e) => {
                                let scene = move_kit::Scene { origin: &origin, way: Vec3::X, height: 1., size_height: 1., secs: 1., dir: 1., serial: 1, piece: i as u32 };
                                if let Some(pt) = move_kit::particle(e, 0, e.t0 + at * e.life, &scene) {
                                    for core in [false, true] {
                                        draw_particle(e, &pt, &ramp, ramp[1], row.kind.as_str(), Quat::IDENTITY, 0., core, (&kit, &mut mats, &mut assets));
                                    }
                                }
                            }
                            Piece::Mesh(part) => {
                                for core in [false, true] {
                                    let lp = LookPart { piece: i, copy: 0, core };
                                    draw_mesh(part, &lp, at, &row, &|p| if p == Place::Start { Vec3::ZERO } else { Vec3::X }, (Vec3::ZERO, 1., 1., 0., Vec3::new(0., 1.5, 5.)), &|_, _| 0., ramp[1], Quat::IDENTITY, (&kit, &mut mats, &mut assets));
                                }
                            }
                        }
                        assert_eq!(mats.made, warmed, "{id} (charging {charging}), piece {i}, at {at} of its life");
                    }
                }
            }
        }
    }

    /// The warm-up's set is closed and small, and it is the rows' own: every picture a row's emitter wears, in the blend the row says,
    /// is in it for every sheet frame the emitter shows; a stepped colour or opacity a mesh part passes through is in it.
    #[test]
    fn the_warm_up_set_is_enumerated_from_the_rows_and_closed() {
        let set = warm_set();
        assert!(!set.keys.is_empty() && set.keys.len() < 6000, "{} keys", set.keys.len());
        for row in move_looks::looks().moves.values() {
            for piece in &row.parts {
                if let Piece::Emitter(e) = piece {
                    let frames = move_kit::PICTURES.iter().find(|(n, _)| *n == e.picture).map_or(1, |(_, f)| *f);
                    assert!(set.variants.contains(&(None, Some(e.picture.clone()), e.blend != "alpha")), "{}", e.picture);
                    for f in 0..frames.min(e.frames) {
                        assert!(set.keys.iter().any(|k| usize::from(k.0) < move_kit::PICTURES.len() && move_kit::PICTURES[usize::from(k.0)].0 == e.picture && u32::from(k.1) == f && k.2 == (e.blend != "alpha")), "{} frame {f}", e.picture);
                    }
                }
            }
        }
    }

    /// The real path of a look through `draw` (the one system that makes and takes off the pieces): a look's pieces are made, a new
    /// look (a new serial) replaces them, a cut (the look gone), and the screen going inactive each leave not one piece, and no
    /// look makes a material (they are shared).
    #[test]
    fn the_pieces_of_a_look_are_made_replaced_and_left_none_when_it_ends_is_cut_or_the_screen_goes() {
        let mut world = rig();
        let mut schedule = Schedule::default();
        schedule.add_systems((body, draw).chain());
        let pieces = |world: &mut bevy::ecs::world::World| world.query::<&LookPart>().iter(world).count();
        let look = |serial: u32, id: &str| battle_director::Look { serial, side: 0, target: 1, move_id: id.into(), at_self: false, charging: false, t: 0.2, length: 1., turn: 0, row_length: 1., hit_secs: 0., delay: 0. };
        let counts = |id: &str| entities_of(&move_looks::looks().row(id).unwrap().parts, false);
        let materials_before = world.resource::<Assets<StandardMaterial>>().len();
        // A look begins: its pieces are made (the frame after, they are drawn).
        world.resource_mut::<battle_director::Director>().player.look = Some(look(1, "MOVE_TACKLE"));
        schedule.run(&mut world);
        assert_eq!(pieces(&mut world), counts("MOVE_TACKLE"));
        schedule.run(&mut world);
        // A new serial: the old pieces are replaced, not added to.
        world.resource_mut::<battle_director::Director>().player.look = Some(look(2, "MOVE_EMBER"));
        schedule.run(&mut world);
        assert_eq!(pieces(&mut world), counts("MOVE_EMBER"));
        // The look is cut (the director's queue was reset): nothing is left, and no body offset.
        world.resource_mut::<battle_director::Director>().player.look = None;
        schedule.run(&mut world);
        assert_eq!((pieces(&mut world), world.resource::<battle_director::Director>().player.body), (0, [Vec3::ZERO; 4]));
        // A look whose screen goes inactive.
        world.resource_mut::<battle_director::Director>().player.look = Some(look(3, "MOVE_HYPER_BEAM"));
        schedule.run(&mut world);
        assert_eq!(pieces(&mut world), counts("MOVE_HYPER_BEAM"));
        world.resource_mut::<battle_screen::Screen>().active = false;
        schedule.run(&mut world);
        assert_eq!(pieces(&mut world), 0);
        // A look makes no material of its own: the same look again wears the shared materials the first one made.
        let shared = world.resource::<Assets<StandardMaterial>>().len();
        assert!(shared > materials_before, "the first looks made the shared ones");
        world.resource_mut::<battle_screen::Screen>().active = true;
        world.resource_mut::<battle_director::Director>().player.look = Some(look(5, "MOVE_TACKLE"));
        schedule.run(&mut world);
        schedule.run(&mut world);
        assert_eq!(world.resource::<Assets<StandardMaterial>>().len(), shared);
    }
}
