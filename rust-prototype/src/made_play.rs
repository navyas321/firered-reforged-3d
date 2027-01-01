//! Draws a move played as its game made it (made_move.rs) while the director's look of it runs: its camera over the battle's own,
//! its particles as flat pictures turned to the camera, each laid on as its emitter says. Our look's pieces, shots and camera path stand aside for it
//! (move_look.rs, battle_stage.rs).
use super::screen_layer::{layer_of, MadeScreen};
#[cfg(test)]
use super::screen_layer::SCREEN_LAYER;
use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::RenderLayers;
use super::made_light;
use super::presentation::SceneSun;
use super::letsgo_material::LgSeen;
use super::gpu_uploads::GpuUploads;
use super::made_material::{lit_way, program_part, sphere_place, Bend, Bending, Glow, Glowing, Held as ProgramHeld, Particle, ProgramPart, TwoColour};
use bevy::gltf::GltfMaterialName;
use super::move_kit::Kit;
use super::*;
use super::battle_sight::{self, Cut, Stand, Taken, View};
use super::{battle_director, battle_screen, battle_stage, battle_strip, models};
use bevy::asset::RenderAssetUsages;
use bevy::image::ImageLoaderSettings;
use bevy::math::Affine2;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::post_process::bloom::{Bloom, BloomCompositeMode};
use firered_native_prototype::made_move::{self, Anchor, Blend, Combine, Emitter, Look, Shot, Sprite};

/// The game's numbers for a Pokemon's points: each with the bone of the game's own name for it (Brilliant Diamond's
/// `SEQ_DEF_NODE`: 2 SHOOT, 3 WAIST, 4 HEAD, 5 FRONT, 6 FACE, 7 EYE, 8 MOUTH, 9 HORN, 10 TAIL, 11 and 12 the hands, 13 and 14 the
/// feet, 15 CENTER; Let's Go's files use the same numbers) and the bone it takes where the model holds none of that name ("": it
/// is taken by height). 0 (the ground under it) is by height alone: a floating model's `Origin` floats with it.
const POINTS: [(usize, &str, &str); 14] = [
    (2, "EffShoot01_01", "EffMouth01"), (3, "Waist", ""), (4, "Head", "EffOverHead01"), (5, "EffFront01", "EffCenter01"),
    (6, "", "EffHeadCenter01"), (7, "EffEye01", ""), (8, "EffMouth01", ""), (9, "EffHorn01", ""), (10, "EffTail01", ""),
    (11, "EffHand01", ""), (12, "EffHand02", ""), (13, "EffFoot01", ""), (14, "EffFoot02", ""), (15, "EffCenter01", ""),
];

/// The one switch of the table's names: off, each number takes only the bone it took before.
const GAMES_NAMES: bool = true;

/// BUG-c6de142b, D-2331: within one Diamond set an added part is drawn after all its laid-over parts of the same order, wherever they
/// stand (`under_added`; FLAME WHEEL's glow lies over its flames in the game's own frames). Off: their turn falls to the depth sort.
const ADDED_LAST: bool = true;

/// A model's node, `value` of it kept at each number it stands for: the game's name for the number goes ahead of the bone it took
/// before (`by_name` holds which numbers have theirs). The numbers it was taken for.
fn take<T: Copy>(at: &mut [Option<T>; 16], by_name: &mut [bool; 16], name: &str, value: T) -> Vec<usize> {
    let mut taken = Vec::new();
    for &(n, own, before) in &POINTS {
        let named = GAMES_NAMES && name == own;
        if named || (name == before && !by_name[n]) {
            (at[n], by_name[n]) = (Some(value), by_name[n] || named);
            taken.push(n);
        }
    }
    taken
}

/// Let's Go's and Brilliant Diamond's number 2 is the model's shoot locator, `EffShoot01_01` (`POINTS`): it hangs on the model's
/// `Origin`, stands still before the body and rides no head (BUG-5e1a7bb2). Never the mouth, by no test of height: a file that wants
/// the mouth names 8. While the clip the move's attack step asks of the user is its second special clip and the model names a
/// second locator (`second`, its place and its forward), number 2 is that one.
fn point_two(at: &mut [Option<Vec3>; 16], ways: &mut [Option<Vec3>; 16], lets_go: bool, user: bool, special: bool, second: Option<(Vec3, Vec3)>) {
    if let (true, true, true, Some((place, way))) = (lets_go, user, special, second) {
        (at[2], ways[2]) = (Some(place), Some(way));
    }
}

/// Let's Go's moves take number 4 at the point over the head where the model names one, Brilliant Diamond's at the head bone, its
/// own name for the number (a reading: no file of Let's Go gives the number a name; its powders and stones fall from over the head,
/// and on SNORLAX the head bone stands at the shoulders, inside the body).
fn over_head_for_4<T: Copy>(at: &mut [Option<T>; 16], lets_go: bool, over_head: Option<T>) {
    if lets_go && over_head.is_some() {
        at[4] = over_head;
    }
}

/// A Pokemon's point in the world: `spot` where it stands, `side` whose it is, `height` its model's, `own` where its model's own
/// point of that number is now (none: the model names no such point, or the caller wants a point that holds still).
pub(super) fn anchor_at(spot: Vec3, side: usize, height: f32, node: u32, own: Option<Vec3>) -> Anchor {
    let ahead = battle_stage::facing(side) * Vec3::Z;
    let yaw = ahead.x.atan2(ahead.z);
    if node & made_move::SIZE != 0 {
        return Anchor { pos: [0., body_measure(height), 0.], yaw };
    }
    let at = own.unwrap_or(spot + Vec3::Y * (height * node_height(node)));
    Anchor { pos: at.to_array(), yaw }
}

/// What a move asks of a Pokemon's size for its sized shot, set or model: all take the one measure (D-2347).
fn sized(node: u32, measure: f32) -> Option<Anchor> {
    (node & (made_move::SHOT | made_move::BATTLE) != 0).then_some(Anchor { pos: [0., measure, 0.], yaw: 0. })
}

/// Where a camera's shot takes a Pokemon's point to be: the place its own frame's record took where it has such a twin, else
/// `still`'s.
fn hung(placed: &made_move::Stood, shot: Option<Shot>, who: usize, node: u32, still: impl Fn() -> Anchor) -> Anchor {
    let sized = node & (made_move::SIZE | made_move::SHOT) != 0;
    shot.and_then(|s| s.twin).filter(|_| !sized).and_then(|frame| placed.held_at(frame, who, node)).unwrap_or_else(still)
}

/// How many times larger we draw a body than Let's Go's battle does (`battle_drawn`, none without it).
pub(super) fn body_beside(drawn: f32, battle_drawn: Option<f32>) -> f32 {
    battle_drawn.map_or(1., |m| drawn / m)
}

/// What a camera sized by a body is times: the body's height in metres (a reading that one picture of the real game fits).
fn body_measure(height: f32) -> f32 {
    height
}
use std::collections::HashMap;

/// Both Pokemon's points as their models name them, held where they stood at the look's first frame.
#[derive(Default)]
pub(super) struct HeldHead {
    look: Option<u32>,
    at: [[Option<Vec3>; 16]; 2],
    /// The points the move's place records took (`made_move::Stood`): a set stays where it was put when a body moves.
    placed: made_move::Stood,
}

impl HeldHead {
    /// `named`: the two models' points as they stand now; taken at a look's first frame only.
    fn hold(&mut self, serial: u32, named: [[Option<Vec3>; 16]; 2]) {
        if self.look != Some(serial) {
            (self.look, self.at) = (Some(serial), named);
        }
    }
    fn point(&self, who: usize, node: u32) -> Option<Vec3> {
        self.at[who.min(1)].get(node as usize).copied().flatten()
    }
}

/// Where a camera takes a point to be: the model's own point of that number where it names one, so that a camera and an effect
/// that name one Pokemon and number are measured from one point.
fn still_at(held: &HeldHead, who: usize, node: u32, spot: Vec3, side: usize, height: f32) -> Anchor {
    anchor_at(spot, side, height, node, held.point(who, node))
}

/// Where a Pokemon's points are counted from when the model names none.
fn hovering(spot: Vec3, float: f32, node: u32) -> Vec3 {
    // (the ground under it does not float with it)
    if on_ground(node) { spot } else { spot + Vec3::Y * float }
}

/// How far a push (in shares of the target's own size) has thrown the target's body, away from the user.
pub(super) fn pushed_by(user: Vec3, target: Vec3, push: f32, height: f32) -> Vec3 {
    let mut away = target - user;
    away.y = 0.;
    away.normalize_or_zero() * push * height
}

/// A model's own point with the push taken out: a piece put on the target stays where it was put.
pub(super) fn unpushed(own: Option<Vec3>, by: Vec3) -> Option<Vec3> {
    own.map(|p| p - by)
}

/// A Pokemon whose model says no height counts as this tall (metres).
const HEIGHT_M: f32 = 0.7;
/// Where a camera of the game's looks from the battle's own place, the point looked at is this far ahead.
const AHEAD_M: f32 = 4.;

/// Let's Go's own lens, the height of its view: what a record that says none means. Read from pictures of its field (one lens everywhere);
/// its battle's is taken to be the same (GLARE's frame: CLEFAIRY in such a shot at 34 to 35.3). What is hung on the camera has a
/// lens of its own (`SCREEN_LENS`).
const GAME_LENS_DEGREES: f32 = 34.5;

/// `view` as it stands and at every turn about `about` the camera's give-way may take (`battle_sight::taken`), each turn times `k`.
pub(super) fn give_way((eye, look, lens): (Vec3, Vec3, f32), about: Vec3, k: f32) -> Vec<(Vec3, Vec3, f32)> {
    let view = View { eye, look, lens };
    battle_sight::turns().map(|d| battle_sight::turned(&[view], about, d * k)[0]).map(|v| (v.eye, v.look, v.lens)).collect()
}

/// Every view a made move's camera cuts to (both of a near and a far pair, the quarters of the way there from the home view, and the
/// give-way turns of the file's own shot, which grow with the way there) with `user` acting, in the stage's own frame: (eye, what it looks at, lens in degrees). `heights`: the user's and the other's.
pub(super) fn camera_views(layout: battle_stage::Layout, made: &made_move::Made, user: usize, heights: [f32; 2], grown: [f32; 2], measures: [f32; 2]) -> Vec<(Vec3, Vec3, f32)> {
    let sides = [user, user ^ 1];
    let anchor = |who: usize, node: u32| {
        let who = who.min(1);
        if node & made_move::SHOT != 0 {
            return Anchor { pos: [0., measures[who], 0.], yaw: 0. };
        }
        let spot = layout.battler(sides[who]);
        let at = anchor_at(spot, sides[who], heights[who], node & !made_move::AHEAD, None);
        // (in the stage's own frame the foe faces +Z, the player's side -Z, whatever a strip is turned by)
        Anchor { yaw: if sides[who] & 1 == 1 { 0. } else { std::f32::consts::PI }, ..at }
    };
    let home = (layout.eye(), layout.aim(), layout.lens().to_radians());
    const WAY: [f32; 4] = [0.25, 0.5, 0.75, 1.];
    let way = |s: Shot| {
        let (eye, look, lens) = shot_pose_beside(Some(s), anchor, home, if made.lets_go() { grown } else { [1.; 2] });
        WAY.map(|k| (home.0.lerp(eye, k), home.1.lerp(look, k), (home.2 + (lens - home.2) * k).to_degrees()))
    };
    let (mut views, mut turned) = (Vec::new(), Vec::new());
    for (shot, other) in made.cuts() {
        let named = if shot.who < 2 { [shot.who; 2] } else { [0, 1] };
        let feet = (layout.battler(sides[named[0]]) + layout.battler(sides[named[1]])) / 2.;
        let about = feet + Vec3::Y * heights[named[0]].max(heights[named[1]]) / 2.;
        let own = way(shot);
        views.extend(own);
        turned.extend(own.into_iter().zip(WAY).flat_map(|(v, k)| give_way(v, about, k).into_iter().skip(1)));
        views.extend(other.map(&way).into_iter().flatten());
    }
    // What the camera draws on the way of each step, as `reckoned` draws it: a place beside the shot before, a pan, an orbit and a
    // look are views of their own, and those who watch yield to them as to a shot (BUG-5e1a7c0a).
    let pose = |shot| shot_pose_beside(shot, anchor, home, if made.lets_go() { grown } else { [1.; 2] });
    for (at, along) in made.camera_ways() {
        let (from, to) = (lifted(pose(at.from), at.lift[0]), lifted(pose(at.to), at.lift[1]));
        let mut kept = CameraKept { look: Some(1), last: Some(from), ..CameraKept::default() };
        let (eye, look, lens) = reckoned(&mut kept, 1, 0, &at, home, from, to, None, anchor(1, 0).pos, [anchor(0, 5).pos, anchor(1, 5).pos]);
        let view = (eye, look, lens.to_degrees());
        // (a step onto a shot walks the shot's own quarters: those are asked already, with their turns)
        if views.iter().any(|v: &(Vec3, Vec3, f32)| v.0.distance(view.0) < 0.02 && v.1.distance(view.1) < 0.02) {
            continue;
        }
        views.push(view);
        if let Some(shot) = at.to.filter(|s| !s.own) {
            let named = if shot.who < 2 { [shot.who; 2] } else { [0, 1] };
            let feet = (layout.battler(sides[named[0]]) + layout.battler(sides[named[1]])) / 2.;
            turned.extend(give_way(view, feet + Vec3::Y * heights[named[0]].max(heights[named[1]]) / 2., along).into_iter().skip(1));
        }
    }
    views.extend(turned);
    views
}

/// `camera_views` for every move the Pokemon of this battle know. `sides`: of the player's side and the foe's, each Pokemon's height,
/// its drawn height over Let's Go's (`body_beside`), what its sized shots are times (`shot_measure`) and its moves. A user's shots are asked with every such pair the other side has; views within 0.1 m of one another are asked once.
pub(super) fn made_cameras(layout: battle_stage::Layout, sides: &[Vec<(f32, f32, f32, Vec<String>)>; 2]) -> Vec<(Vec3, Vec3, f32)> {
    let mut views = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for user in 0..layout.count() {
        let mut others: Vec<(f32, f32, f32)> = sides[(user & 1) ^ 1].iter().map(|(h, grown, measure, _)| (*h, *grown, *measure)).collect();
        others.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.total_cmp(&b.2)));
        others.dedup();
        for (height, grown, measure, moves) in &sides[user & 1] {
            for id in moves {
                for charging in [false, true] {
                    let Some(made) = made_move::plays(id, charging) else { continue };
                    for &(other, other_grown, other_measure) in &others {
                        for view in camera_views(layout, made.seen_by(user), user, [*height, other], [*grown, other_grown], [*measure, other_measure]) {
                            let key = [view.0.x, view.0.y, view.0.z, view.1.x, view.1.y, view.1.z, view.2 / 10.].map(|v| (v * 10.).round() as i32);
                            if seen.insert(key) {
                                views.push(view);
                            }
                        }
                    }
                }
            }
        }
    }
    views
}

/// A box wider than this is a move's ground or dome about the field, not a thing that passes through somebody.
const PASSING_M: f32 = 8.;

/// A part of a model in the world: its mesh's box (a joint or an empty node: its own point).
fn world_box(at: &GlobalTransform, held: Option<&Aabb>) -> (Vec3, Vec3) {
    let Some(b) = held else { return (at.translation(), at.translation()) };
    let (centre, half) = (Vec3::from(b.center), Vec3::from(b.half_extents));
    (0..8).map(|i| at.transform_point(centre + half * Vec3::new(if i & 1 == 0 { -1. } else { 1. }, if i & 2 == 0 { -1. } else { 1. }, if i & 4 == 0 { -1. } else { 1. })))
        .fold((Vec3::MAX, Vec3::MIN), |(low, high), p| (low.min(p), high.max(p)))
}

/// Whether the box from `low` to `high` passes through the body of a person standing at `feet` (his ankles and the ground
/// under them are not it).
fn passes_through(low: Vec3, high: Vec3, feet: Vec3) -> bool {
    let across = Vec2::new(high.x - low.x, high.z - low.z);
    let nearest = Vec2::new(feet.x, feet.z).clamp(Vec2::new(low.x, low.z), Vec2::new(high.x, high.z));
    across.max_element() <= PASSING_M && nearest.distance(Vec2::new(feet.x, feet.z)) <= battle_stage::PERSON_RADIUS
        && high.y > feet.y + 0.15 && low.y < feet.y + battle_stage::trainer_height(None)
}

/// Those a move's model has passed through while its file has the trainers away: away until it gives them back.
#[derive(Default)]
pub(super) struct Passed(std::collections::HashSet<Entity>);

impl Passed {
    /// Whether `who` is away this picture; `trainers`: the file shows them; `struck`: a model is in him now.
    fn away(&mut self, who: Entity, trainers: bool, struck: impl FnOnce() -> bool) -> bool {
        if trainers {
            self.0.remove(&who);
            return false;
        }
        if !self.0.contains(&who) && struck() {
            self.0.insert(who);
        }
        self.0.contains(&who)
    }
}

/// Where the camera stands, what it looks at and its lens for a move's shot; the battle's own (`own`) with none.
fn shot_pose(shot: Option<Shot>, anchor: impl Fn(usize, u32) -> Anchor, own: (Vec3, Vec3, f32)) -> (Vec3, Vec3, f32) {
    shot_pose_beside(shot, anchor, own, [1.; 2])
}

/// `shot_pose` where the two bodies are drawn `grown` times as large as Let's Go's battle draws them (the user's, the target's): a shot
/// placed by one of them with no by-size word is that many times as far from where it is told, so the body keeps its share of the
/// picture (BUG-5e1a7bb2). A sized shot, one between the two and one of the battle's own camera keep their lengths.
fn shot_pose_beside(shot: Option<Shot>, anchor: impl Fn(usize, u32) -> Anchor, own: (Vec3, Vec3, f32), grown: [f32; 2]) -> (Vec3, Vec3, f32) {
    shot.map_or(own, |s| {
        // (a sized shot's place and look are times the body it is placed by)
        let s = if s.node & made_move::SIZE != 0 {
            let s = Shot { node: s.node & !made_move::SIZE, ..s };
            let size = made_move::shot_size(&anchor, s.who);
            Shot { eye: s.eye.map(|v| v * size), look: s.look.map(|v| v * size), ..s }
        } else {
            let k = if s.own || s.who > 1 { 1. } else { grown[s.who] };
            Shot { eye: s.eye.map(|v| v * k), look: s.look.map(|v| v * k), ..s }
        };
        // Who 2: between the two, facing as the user does (`camera_spot`).
        let a = if s.own {
            Anchor { pos: [0.; 3], yaw: 0. }
        } else if s.who == 2 {
            let (user, target) = (anchor(0, s.node), anchor(1, s.node));
            Anchor { pos: std::array::from_fn(|i| (user.pos[i] + target.pos[i]) * 0.5), yaw: user.yaw }
        } else {
            anchor(s.who, s.node)
        };
        // (a shot of the battle's own view moved: its offsets count in that view's axes, z away from what it looks at, and it keeps
        // the battle's lens where it names none. Read from the frames: RAGE's and BLIZZARD's camera draws back and rises)
        if s.own {
            let ahead = Vec3::new(own.1.x - own.0.x, 0., own.1.z - own.0.z).normalize_or_zero();
            let by = |[x, y, z]: [f32; 3]| (ahead.cross(Vec3::Y) * x + Vec3::Y * y - ahead * z) * made_move::UNIT;
            return (own.0 + by(s.eye), own.1 + by(s.look), if s.fov > 0. { s.fov.to_radians() } else { own.2 });
        }
        // A shot's x is one side of the row for both Pokemon, the target's own +x (a reading of Let's Go's files and one picture of
        // it): the two face each other, so the user's is turned over.
        let side = |[x, y, z]: [f32; 3]| [if s.who == 0 { -x } else { x }, y, z];
        (Vec3::from(a.place(side(s.eye))), Vec3::from(a.place(side(s.look))), if s.fov > 0. { s.fov.to_radians() } else { GAME_LENS_DEGREES.to_radians() })
    })
}

/// How far from an arena's middle a move's eye may stand, metres over the ground plan: the outdoor and cave arenas' rocks and walls
/// stand from 12.8 m out (read in their models).
const ARENA_ROOM: f32 = 12.;

/// A move's eye out among the arena's rim comes in along its own line of sight to `ARENA_ROOM`, and the lens (radians) widens so
/// that what it looks at keeps its size in the picture. EXPLOSION's eye, 14.6 m out, stood 2 cm from a rock that filled the
/// picture (BUG-5e1a7c36).
fn within_arena(eye: Vec3, look: Vec3, lens: f32) -> (Vec3, f32) {
    let flat = |v: Vec3| Vec2::new(v.x, v.z);
    let (out, way) = (flat(eye - battle_strip::STAGE), flat(look - eye));
    let (a, b, c) = (way.length_squared(), out.dot(way), out.length_squared() - ARENA_ROOM * ARENA_ROOM);
    if c <= 0. || a < 1e-6 || b * b < a * c {
        return (eye, lens);
    }
    let t = (-b - (b * b - a * c).sqrt()) / a;
    if !(0. ..0.9).contains(&t) {
        return (eye, lens);
    }
    (eye.lerp(look, t), 2. * ((lens / 2.).tan() / (1. - t)).atan())
}

/// A view of a move's camera: the eye, what it looks at, the lens in radians.
pub(super) type CameraView = (Vec3, Vec3, f32);

/// A view `high` metres up (`made_move::Camera::lift`).
fn lifted((eye, look, lens): CameraView, high: f32) -> CameraView {
    (eye + Vec3::Y * high, look + Vec3::Y * high, lens)
}

/// What one look's camera holds from picture to picture.
#[derive(Default)]
pub(super) struct CameraKept {
    look: Option<u32>,
    step: Option<(u32, f32)>,
    from: Option<CameraView>,
    last: Option<CameraView>,
}

impl CameraKept {
    /// The picture of look `serial` shows `view`, drawn by the battle and not by the move.
    fn saw(&mut self, serial: u32, view: CameraView) {
        if self.look != Some(serial) {
            *self = CameraKept { look: Some(serial), ..CameraKept::default() };
        }
        self.last = Some(view);
    }
}

/// The view of one picture of a move's camera, before its shake and its roll. `from`, `to`: the views of the step's two shots;
/// `give`: the degrees about a point a give-way turned it; `target` and `middle`: where the turns and the looks are told from.
#[allow(clippy::too_many_arguments)]
fn reckoned(kept: &mut CameraKept, serial: u32, turn: u32, at: &made_move::Camera, home: CameraView, from: CameraView, to: CameraView, give: Option<(f32, Vec3)>, target: [f32; 3], middle: [[f32; 3]; 2]) -> CameraView {
    if kept.look != Some(serial) {
        *kept = CameraKept { look: Some(serial), ..CameraKept::default() };
    }
    let k = made_move::eased(at.ease, at.k) * at.part;
    // A step that places the view starts from the view as it was drawn in the last picture (home at the look's first), taken at
    // the step's first picture; nothing that moves afterwards moves it, and a give-way changes its end alone.
    if !at.turns && (at.from.is_some() || at.to.is_some()) {
        if kept.step != Some((turn, at.since)) {
            (kept.step, kept.from) = (Some((turn, at.since)), Some(kept.last.unwrap_or(home)));
        }
        let aside = |view: CameraView| give.map_or(view, |(degrees, about)| {
            let v = battle_sight::turned(&[View { eye: view.0, look: view.1, lens: 0. }], about, degrees)[0];
            (v.eye, v.look, view.2)
        });
        // (a cut on the step's own first frame was never drawn: the glide starts from its view, turned aside as the end is)
        let from = if at.cut { aside(from) } else { kept.from.unwrap_or(home) };
        let to = aside(to);
        let view = (from.0.lerp(to.0, k), from.1.lerp(to.1, k), from.2 + (to.2 - from.2) * k);
        kept.last = Some(view);
        return view;
    }
    let (stood, sees) = made_move::turned_view(from.0.lerp(to.0, k).to_array(), from.1.lerp(to.1, k).to_array(), target, at.turn(k));
    let sees = made_move::aimed_look(sees, at.aim_from.map(|w| middle[w]), at.aim_to.map(|w| middle[w]), k);
    let (stood, sees) = match give {
        // (from the battle's own view the turn grows with the glide: its start stands)
        Some((degrees, about)) => {
            let degrees = if at.from.is_none() { degrees * k } else { degrees };
            let v = battle_sight::turned(&[View { eye: stood.into(), look: sees.into(), lens: 0. }], about, degrees)[0];
            (v.eye.into(), v.look.into())
        }
        None => (stood, sees),
    };
    let view = (Vec3::from(stood), Vec3::from(sees), from.2 + (to.2 - from.2) * k);
    kept.last = Some(view);
    view
}

/// What a camera's sized shot is times: our drawn height times the battle size over the height Let's Go's battle draws the kind at
/// (BUG-5e1a7c57: GEODUDE's 0.55 m stood for 1.2), the height alone where a kind has not both figures (a reading of one picture).
pub(super) fn shot_measure(height: f32, battle_m: Option<f32>, battle_drawn_m: Option<f32>) -> f32 {
    match (battle_m, battle_drawn_m) {
        (Some(battle), Some(drawn)) if drawn > 0. => height * battle / drawn,
        _ => height,
    }
}

/// The camera a move's own shot places: its eye keeps the arena's one floor (`battle_stage::over_lawn`, with what this camera sees
/// near, read from it as it was made); its aim is as the file says.
fn move_view(eye: Vec3, look: Vec3, near: f32, on_field: bool) -> Transform {
    Transform::from_translation(battle_stage::over_lawn(eye, near, on_field)).looking_at(look, Vec3::Y)
}

/// A shot told as an offset (SPORE's, ACID ARMOR's) is the battle's own camera moved by it: from the wide view, which a turn is told
/// from, both its eye and its aim keep their places beside that view and its lens.
/// A move's camera played half a frame at a time to `to`, as `draw` reckons it: the user (the player's, facing -z) at the origin,
/// the foe 4 m ahead, both 1 m, the battle's own view standing at `home`; `give`: what a give-way would take of the step in hand.
#[cfg(test)]
fn played(m: &made_move::Made, to: f32, home: CameraView, give: impl Fn(&made_move::Camera) -> Option<(f32, Vec3)>) -> Vec<(f32, CameraView)> {
    let anchor = |who: usize, node: u32| {
        let z = if who == 0 { 0. } else { -4. };
        let yaw = if who == 0 { std::f32::consts::PI } else { 0. };
        let pos = if node & made_move::SIZE != 0 { [0., 1., 0.] } else if node & 0xff == 5 { [0., 0.5, z] } else { [0., 0., z] };
        Anchor { pos, yaw }
    };
    let mut kept = CameraKept::default();
    (0..=(to * 2.) as u32).map(|i| {
        let frame = i as f32 / 2.;
        let at = m.camera(frame);
        if !m.holds_camera(frame) {
            kept.saw(1, home);
            return (frame, home);
        }
        let pose = |shot| shot_pose(shot, anchor, home);
        let (from, end) = (lifted(pose(at.from), at.lift[0]), lifted(pose(at.to), at.lift[1]));
        (frame, reckoned(&mut kept, 1, 0, &at, home, from, end, give(&at), anchor(1, 0).pos, [anchor(0, 5).pos, anchor(1, 5).pos]))
    }).collect()
}

/// BUG-5e1a7c0a: the ring of those who watch was laid under the shots a move names, not under what a place beside, a pan, an orbit
/// or a look makes of them.
#[cfg(test)]
#[test]
fn every_camera_step_s_view_is_among_those_the_watchers_yield_to() {
    let layout = battle_stage::Layout::SINGLE;
    let views = |step: &str| {
        let text = format!(r#"{{"format":1,"move":{{"rate":60,"end":120,"steps":[
            {{"at":0,"to":0,"do":"camera_to","who":1,"node":5,"pos":[150,30,440],"look":[0,20,50],"fov":38}}{step}]}},"files":{{}}}}"#);
        camera_views(layout, &made_move::Made::parse(&text).expect("reads"), 0, [1., 1.], [1.; 2], [1.; 2])
    };
    let base = views("");
    for step in [
        r#",{"at":20,"to":40,"do":"camera_pos","pos":[600,0,0],"look":[0,0,0],"relative":1}"#,
        r#",{"at":20,"to":40,"do":"camera_pan","angle":90}"#,
        r#",{"at":20,"to":40,"do":"camera_orbit","angle":90}"#,
        r#",{"at":20,"to":40,"do":"camera_look_at","who":0}"#,
    ] {
        let new = views(step).iter().filter(|v| base.iter().all(|b| v.0.distance(b.0) > 0.5 || v.1.distance(b.1) > 0.5)).count();
        assert!(new > 0, "{step}: no view of its own is laid");
    }
}

#[cfg(test)]
fn view_at(views: &[(f32, CameraView)], frame: f32) -> CameraView {
    views.iter().find(|(f, _)| *f == frame).expect("played").1
}

#[cfg(test)]
fn steps(steps: &str) -> made_move::Made {
    made_move::Made::parse(&format!(r#"{{"format":1,"move":{{"rate":60,"end":170,"steps":[{steps}]}},"files":{{}}}}"#)).expect("the made-up move reads")
}

/// BUG-5e1a7c4e (design/giga-impact-early-light-1231.md): a Diamond camera step goes `rate` in 100 of the way from the view that
/// stands. Made-up steps: the eye's metres from the user, `at` a frame.
#[test]
fn a_diamond_camera_step_goes_only_its_rate_of_the_way() {
    let home = (Vec3::new(1., 1.6, 5.), Vec3::new(0., 0.8, -2.), 0.6);
    let run = |game: &str, then: &str| {
        let cut = r#"{"at":0,"to":0,"do":"camera_to","who":0,"node":0,"pos":[0,0,100],"look":[0,0,0],"fov":40,"rate":50}"#;
        let m = made_move::Made::parse(&format!(r#"{{"format":1,"move":{{"game":"{game}","rate":60,"end":40,"steps":[{cut},{then}]}},"files":{{}}}}"#)).expect("the made-up move reads");
        played(&m, 30., home, |_| None)
    };
    let step = |at: u32, to: u32, z: u32, rate: u32| format!(r#"{{"at":{at},"to":{to},"do":"camera_to","who":0,"node":0,"pos":[0,0,{z}],"look":[0,0,0],"fov":50,"rate":{rate}}}"#);
    let far = |v: &[(f32, CameraView)], frame| view_at(v, frame).0.z.abs();
    let near = |a: f32, b: f32| assert!((a - b).abs() < 0.015, "{a} is not {b}");
    let one = run("bdsp", &step(0, 10, 200, 20));
    near(far(&one, 0.), 1.); // a cut stays whole whatever its rate
    near(far(&one, 5.), 1.1);
    near(far(&one, 10.), 1.2);
    near(far(&one, 15.), 1.2);
    let lens = |v: &[(f32, CameraView)], frame| view_at(v, frame).2;
    let whole = run("bdsp", &step(0, 10, 200, 0));
    near(far(&whole, 10.), 2.); // a rate not said: all the way
    near(lens(&one, 10.) - lens(&one, 0.), 0.2 * (lens(&whole, 10.) - lens(&whole, 0.)));
    near(far(&run("letsgo", &step(0, 10, 200, 20)), 10.), 2.);
    // the next step starts from the view that stands, also one it breaks into
    let two = run("bdsp", &format!("{},{}", step(0, 10, 200, 20), step(10, 20, 300, 100)));
    near(far(&two, 10.), 1.2);
    near(far(&two, 15.), 2.1);
    near(far(&two, 20.), 3.);
    let broken = run("bdsp", &format!("{},{}", step(0, 10, 200, 20), step(5, 15, 300, 100)));
    near(far(&broken, 5.), 1.1);
    near(far(&broken, 10.), 2.05);
}

/// BUG-5e1a7c58: WITHDRAW's shell left by the top as the view sank from its height to the ground's.
#[test]
fn the_shell_stays_in_the_middle_to_the_cut() {
    let m = steps(r#"{"at":1,"to":1,"do":"camera_to","who":0,"node":0,"pos":[120,100,500],"look":[0,80,0],"by_size":1},
        {"at":22,"to":22,"do":"float","who":0,"on":1},{"at":22,"to":44,"do":"move_to","who":0,"toward":0,"node":0,"offset":[0,150,0]},
        {"at":25,"to":43,"do":"camera_to","who":0,"node":0,"pos":[110,80,480],"look":[0,90,0],"by_size":1},
        {"at":44,"to":82,"do":"camera_to","who":0,"node":0,"pos":[50,0,450],"look":[0,-100,0],"by_size":1},
        {"at":45,"to":61,"do":"move_to","who":0,"toward":0,"node":0,"offset":[0,0,0]},
        {"at":71,"to":133,"do":"camera_pos","relative":1,"pos":[0,0,0],"look":[0,0,0],"fov":29.2,"ease":5}"#);
    let home = (Vec3::new(1., 1.6, 5.), Vec3::new(0., 0.8, -2.), 0.6);
    for (frame, (eye, look, lens)) in played(&m, 132.5, home, |_| None).into_iter().filter(|v| v.0 >= 71.) {
        // (the step at 71 takes the view up from inside the glide ahead of it, 1.29 m, and goes on to 1.5)
        assert!(eye.y >= 1.25, "frame {frame}: the eye at {}", eye.y);
        let ahead = (look - eye).normalize();
        let right = ahead.cross(Vec3::Y).normalize();
        let (up, to) = (right.cross(ahead), Vec3::new(0., 0.3, 0.) - eye);
        let half = (lens * 0.5).tan() * to.dot(ahead);
        let (x, y) = (to.dot(right) / (half * 16. / 9.), to.dot(up) / half);
        assert!(x.abs() < 1. / 3. && y.abs() < 1. / 3., "frame {frame}: the shell at {x} {y}");
    }
}

/// BUG-5e1a7c58, HYPER BEAM: the file cuts to the user's front at frame 0 and glides from there on the same frame; the glide started
/// from the view last drawn, and the cut had never been drawn: it swung round from the battle's view.
#[test]
fn a_glide_that_begins_with_a_cut_starts_from_the_cuts_view() {
    let home = (Vec3::new(1., 1.6, 5.), Vec3::new(0., 0.8, -2.), 0.6);
    let m = steps(r#"{"at":10,"to":10,"do":"camera_to","who":0,"node":0,"pos":[0,100,-400],"look":[0,50,0]},
        {"at":10,"to":50,"do":"camera_to","who":0,"node":0,"pos":[300,100,400],"look":[0,50,0]}"#);
    let anchor = |_: usize, node: u32| Anchor { pos: if node & made_move::SIZE != 0 { [0., 1., 0.] } else { [0.; 3] }, yaw: std::f32::consts::PI };
    let cut = shot_pose(m.camera(10.).from, anchor, home);
    let views = played(&m, 30., home, |_| None);
    assert!(view_at(&views, 10.).0.distance(cut.0) < 0.001, "{:?} not the cut's {:?}", view_at(&views, 10.).0, cut.0);
    // A give-way turns the cut's view aside as it does the end's.
    let turned = played(&m, 30., home, |at| at.to.is_some().then(|| (16., Vec3::Y)));
    let (first, plain) = (view_at(&turned, 10.), view_at(&views, 10.));
    let aside = Quat::from_rotation_y(16f32.to_radians());
    assert!(first.0.distance(Vec3::Y + aside * (plain.0 - Vec3::Y)) < 0.001 || first.0.distance(Vec3::Y + aside.inverse() * (plain.0 - Vec3::Y)) < 0.001, "{:?} {:?}", first.0, plain.0);
}

/// The same at a move's own frames: SOLAR BEAM (76) cuts at 190 from the sky to the foe from above and glides on from there, and a
/// Diamond move places its view at once and moves it beside from the same frame. Neither cut is ever drawn on its own.
#[test]
fn solar_beam_s_and_a_diamond_move_s_cut_and_glide_start_at_the_cut() {
    let home = (Vec3::new(1., 1.6, 5.), Vec3::new(0., 0.8, -2.), 0.6);
    let anchor = |who: usize, node: u32| {
        let z = if who == 0 { 0. } else { -4. };
        let pos = if node & made_move::SIZE != 0 { [0., 1., 0.] } else if node & 0xff == 5 { [0., 0.5, z] } else { [0., 0., z] };
        Anchor { pos, yaw: if who == 0 { std::f32::consts::PI } else { 0. } }
    };
    for (rate, at, to, rows) in [
        (60, 190., 277., r#"{"at":100,"to":100,"do":"camera_to","who":0,"node":0,"pos":[0,100,400],"look":[0,600,0]},
            {"at":190,"to":190,"do":"camera_to","who":1,"node":15,"pos":[200,200,350],"look":[0,0,0]},
            {"at":190,"to":277,"do":"camera_to","who":1,"node":15,"pos":[100,100,500],"look":[0,0,0]}"#),
        (30, 40., 60., r#"{"at":10,"to":10,"do":"camera_spot","spot":0,"node":0,"pos":[0,100,400],"look":[0,50,0]},
            {"at":40,"to":40,"do":"camera_spot","spot":1,"node":0,"pos":[200,200,300],"look":[0,0,0]},
            {"at":40,"to":60,"do":"camera_pos","relative":1,"pos":[150,0,0],"look":[0,0,0]}"#),
    ] {
        let m = made_move::Made::parse(&format!(r#"{{"format":1,"move":{{"rate":{rate},"end":400,"steps":[{rows}]}},"files":{{}}}}"#)).expect("the made-up move reads");
        let cut = shot_pose(m.camera(at).from, anchor, home);
        let views = played(&m, to, home, |_| None);
        let first = view_at(&views, at);
        assert!(first.0.distance(cut.0) < 0.001 && first.1.distance(cut.1) < 0.001, "rate {rate}: {:?} not the cut's {:?}", first.0, cut.0);
        assert!(view_at(&views, at - 0.5).0.distance(first.0) > 0.5, "rate {rate}: a cut, not the view before");
    }
}

#[test]
fn a_step_starts_from_where_the_view_is() {
    let home = (Vec3::new(1., 1.6, 5.), Vec3::new(0., 0.8, -2.), 0.6);
    let a = r#"{"at":0,"to":0,"do":"camera_to","who":0,"node":0,"pos":[0,100,400],"look":[0,50,0]},
        {"at":10,"to":50,"do":"camera_to","who":0,"node":0,"pos":[300,100,400],"look":[0,50,0]}"#;
    // A record beside, laid while the step ahead of it still glides.
    let m = steps(&format!(r#"{a},{{"at":30,"to":60,"do":"camera_pos","relative":1,"pos":[0,0,0],"look":[0,0,0]}}"#));
    let views = played(&m, 60., home, |_| None);
    let (before, now) = (view_at(&views, 29.5), view_at(&views, 30.));
    assert!(now.0.distance(before.0) < 0.05, "the eye jumps {}", now.0.distance(before.0));
    let b = shot_pose(m.camera(20.).to, |who, node| Anchor { pos: if node & made_move::SIZE != 0 { [0., 1., 0.] } else { [0., 0., if who == 0 { 0. } else { -4. }] }, yaw: std::f32::consts::PI }, home);
    assert!(view_at(&views, 60.).0.distance(b.0) < 0.001, "and ends at B: {:?} {b:?}", view_at(&views, 60.));
    // A step a give-way turned, then a reset.
    let m = steps(&format!(r#"{a},{{"at":60,"to":80,"do":"camera_reset"}}"#));
    let views = played(&m, 80., home, |at| (at.to.is_some() && at.from.is_some()).then(|| (16., Vec3::Y)));
    let (before, now) = (view_at(&views, 59.5), view_at(&views, 60.));
    assert!(now.0.distance(before.0) < 0.05 && now.1.distance(before.1) < 0.05, "the reset starts turned: {now:?} {before:?}");
    assert!(view_at(&views, 80.).0.distance(home.0) < 0.001, "and ends at home");
}

#[test]
fn an_offset_on_the_battle_s_view_draws_back_and_up() {
    let home = (Vec3::new(3., 1., 6.), Vec3::new(0.6, 1., 2.8), 30f32.to_radians());
    let blizzard = Shot { who: 0, node: 0, eye: [0., 50., 200.], look: [0.; 3], fov: 30., own: true, since: 0., twin: None };
    let (eye, look, lens) = shot_pose(Some(blizzard), |_, _| Anchor { pos: [0.; 3], yaw: std::f32::consts::PI }, home);
    assert!(eye.distance(Vec3::new(4.2, 1.5, 7.6)) < 0.001, "{eye}");
    assert!(look.distance(home.1) < 0.001 && (lens - home.2).abs() < 1e-5, "{look} {lens}");
}

/// BUG-5e1a7c58: RAGE's camera went into the user and jumped home.
#[test]
fn rage_s_view_draws_back_and_comes_home_with_no_jump() {
    let m = steps(r#"{"at":0,"to":0,"do":"camera_reset"},{"at":25,"to":74,"do":"camera_pos","relative":1,"pos":[0,50,80],"look":[0,0,0],"fov":30,"ease":6},
        {"at":96,"to":96,"do":"attack_motion","who":0},{"at":119,"to":160,"do":"camera_reset","ease":9}"#);
    let home = (Vec3::new(0.5, 1.8, 4.), Vec3::new(0., 0.6, -3.), 30f32.to_radians());
    let views = played(&m, 160., home, |_| None);
    let ahead = Vec3::new(home.1.x - home.0.x, 0., home.1.z - home.0.z).normalize();
    let back = home.0 - ahead * 0.8 + Vec3::Y * 0.5;
    for (frame, (eye, ..)) in views.iter().filter(|v| v.0 >= 74. && v.0 < 119.) {
        assert!(eye.distance(back) < 0.01, "frame {frame}: {eye} not {back}");
    }
    for pair in views.windows(2) {
        let (was, now) = (pair[0].1, pair[1].1);
        assert!(now.0.distance(was.0) < 0.05 && now.1.distance(was.1) < 0.05, "a jump at frame {}: {was:?} {now:?}", pair[1].0);
    }
    assert!(view_at(&views, 160.).0.distance(home.0) < 0.001);
}

#[test]
fn a_body_that_hops_moves_no_view() {
    let m = steps(r#"{"at":0,"to":0,"do":"camera_to","who":0,"node":0,"pos":[50,100,450],"look":[0,50,0]},
        {"at":10,"to":20,"do":"move_to","who":0,"toward":0,"node":0,"offset":[0,150,0]},{"at":21,"to":31,"do":"move_to","who":0,"toward":0,"node":0,"offset":[0,-150,0]}"#);
    let views = played(&m, 40., (Vec3::new(1., 1.6, 5.), Vec3::new(0., 0.8, -2.), 0.6), |_| None);
    for (frame, (eye, look, _)) in &views {
        assert!(eye.distance(views[0].1.0) < 1e-4 && look.distance(views[0].1.1) < 1e-4, "frame {frame}: {eye} {look}");
    }
}

/// BUG-5e1a7bb2 (D-2347): SWORDS DANCE's swords and the shot on them are times one figure; SCYTHER, CLEFABLE, GEODUDE, CUBONE.
#[test]
fn a_sized_effect_and_a_sized_shot_take_one_measure() {
    for measure in [1.50_f32, 1.30, shot_measure(0.55, Some(1.2), Some(0.377)), 0.53] {
        for node in [made_move::SIZE | made_move::BATTLE, made_move::SIZE | made_move::SHOT] {
            assert_eq!(sized(node, measure).map(|a| a.pos[1]), Some(measure), "{node:x}");
        }
    }
    assert!(sized(made_move::SIZE, 1.5).is_none() && sized(5, 1.5).is_none());
}

/// D-2347 (2): a shot and a set naming one Pokemon, point and frame hang on one place, taken once at that frame.
#[test]
fn a_shot_and_an_effect_of_one_point_and_frame_hang_on_one_place() {
    let m = steps(r#"{"at":10,"to":10,"do":"camera_to","who":0,"node":6,"pos":[200,0,200],"look":[60,40,0],"by_size":1},
        {"at":10,"to":10,"do":"particle_place","handle":1,"who":0,"node":6,"pos":[0,60,0],"by_size":1},
        {"at":20,"to":20,"do":"camera_to","who":0,"node":6,"pos":[50,0,450],"look":[0,0,0]}"#);
    let (at_ten, at_first) = (Anchor { pos: [0., 1., 1.2], yaw: 0. }, Anchor { pos: [0., 1., 0.], yaw: 0. });
    let mut placed = made_move::Stood::default();
    placed.take((1, 0), &m, 10., |_, _| at_ten);
    let shot = m.camera(10.).to;
    assert_eq!(hung(&placed, shot, 0, 6, || at_first).pos, at_ten.pos, "the swords' own place");
    // (moved on since: the same one place)
    placed.take((1, 0), &m, 15., |_, _| at_first);
    assert_eq!(hung(&placed, shot, 0, 6, || at_first).pos, at_ten.pos);
    assert_eq!(hung(&placed, m.camera(20.).to, 0, 6, || at_first).pos, at_first.pos, "a shot with no twin keeps the look's first point");
}

/// BUG-5e1a7c57: GEODUDE (0.55 m, a battle size of 1.2, drawn 0.377 by Let's Go) filled the picture in LEECH LIFE.
#[test]
fn a_sized_shot_stands_by_the_battle_size() {
    assert!((shot_measure(0.55, Some(1.2), Some(0.377)) - 1.751).abs() < 0.005);
    assert!((shot_measure(0.7, Some(0.62), Some(0.622)) - 0.7).abs() < 0.007, "BULBASAUR: no change");
    assert_eq!(shot_measure(0.4, None, None), 0.4);
    let row = Shot { who: 1, node: 5 | made_move::SIZE, eye: [100., 80., 250.], look: [0., 20., 0.], fov: 0., own: false, since: 0., twin: None };
    let anchor = |_: usize, node: u32| Anchor { pos: if node & made_move::SIZE != 0 { [0., shot_measure(0.55, Some(1.2), Some(0.377)), 0.] } else { [0., 0.275, 0.] }, yaw: 0. };
    let (eye, _, lens) = shot_pose(Some(row), anchor, (Vec3::ZERO, Vec3::Z, 0.6));
    let far = eye.distance(Vec3::new(0., 0.275, 0.));
    assert!((far - 4.92).abs() < 0.02, "the eye {far} m from node 5");
    assert!(0.55 / (2. * far * (lens * 0.5).tan()) < 0.2);
}

#[test]
fn a_move_camera_s_last_key_under_the_floor_is_drawn_over_it() {
    let (floor, near) = (super::battle_strip::STAGE.y, super::battle_stage::BATTLE_NEAR);
    // The eye the camera log showed after GIGA IMPACT: under the ground.
    let (low, look) = (super::battle_strip::STAGE + Vec3::new(-1.86, -0.024, 0.73), super::battle_strip::STAGE + Vec3::Y);
    let drawn = move_view(low, look, near, false);
    assert!(drawn.translation.y >= floor + super::battle_stage::LAWN_TOP + near, "the eye at {}", drawn.translation.y - floor);
    assert!(drawn.forward().dot((look - drawn.translation).normalize()) > 0.999, "still aimed where the file says");
    assert_eq!(move_view(low, look, near, true).translation, low, "out of doors the ground is the place's own");
}

/// The highest solid sheet a move has laid under the eye as its keys place it, of those the eye stands a near over.
fn sheets_under(sprites: &[made_move::Sprite], files: &std::collections::HashMap<String, Vec<made_move::Emitter>>, turned: Quat, eye: Vec3, near: f32) -> Option<f32> {
    sprites.iter().filter(|s| s.blend == Blend::Over && !s.screen && !s.view && !s.lens && !shows_nothing(s.rgba[3], s.erode, 1.)).filter_map(|s| {
        let emitter = files.get(&s.file)?.get(s.emitter).filter(|e| e.solid)?;
        let mesh = emitter.mesh.as_ref()?;
        let rotation = stood(&emitter.stands, turned, mesh_turn(&emitter.draw, s, turned, eye - Vec3::from(s.pos)), s.along);
        let place = mesh_place(Vec3::from(s.pos), rotation, mesh_scale(s), [0.; 3]);
        made_move::sheet_under(mesh, |p| place.transform_point(Vec3::from(p)).to_array(), eye.x, eye.z)
    }).filter(|h| eye.y >= h + near).reduce(f32::max)
}

/// The shaken eye, kept no nearer a sheet under it than the camera sees (as `over_lawn` does the arena's floor).
fn eye_over(shaken: Vec3, sheet: Option<f32>, near: f32) -> Vec3 {
    sheet.map_or(shaken, |h| Vec3::new(shaken.x, shaken.y.max(h + near), shaken.z))
}

/// SURF's shake at its wave met the eye where its rise had only begun: at the level sheet and under it, and the floor showed under
/// the water (design surf-foam-shot-design-1230.md, rule K).
#[cfg(test)]
fn shaken_over_a_sheet(mesh_y: Option<f32>, solid: bool, frame: f32) -> (Vec3, Vec3, f32, f32) {
    let sheet = mesh_y.map_or(String::new(), |y| format!(r#"{{"at":0,"to":0,"do":"particle_place","handle":1,"pos":[0,{y},0],"rate":100}},{{"at":0,"to":40,"do":"particle","handle":1,"file":"w"}},"#));
    let text = format!(r#"{{"format":1,"move":{{"rate":60,"end":40,"steps":[{sheet}{{"at":0,"to":22,"do":"camera_shake","srate":0,"erate":30,"dec":3,"axis":1}}]}},
        "files":{{"w":[{{"count":1,"life":100,"size":[1,1,1],"draw":"own","blend":"over","solid":{solid},"mesh":{{"pos":[[-1000,0,-1000],[1000,0,-1000],[1000,0,1000],[-1000,0,1000]],"uv":[[0,0],[1,0],[1,1],[0,1]],"tris":[0,1,2,0,2,3]}},"picture":{{"file":"mist.png","across":1,"down":1,"frames":1}}}}]}}}}"#);
    let m = made_move::Made::parse(&text).expect("the made-up move reads");
    let (eye, look, near) = (Vec3::new(2., 0.6, 8.), Vec3::new(0.5, 0.35, 0.), super::battle_stage::BATTLE_NEAR);
    let shake = Vec3::Y * m.shake(frame);
    let sprites = m.sprites(frame, |_, _| made_move::Anchor { pos: [0.; 3], yaw: 0. });
    let turned = Transform::from_translation(eye).looking_at(look, Vec3::Y).rotation;
    let under = sheets_under(&sprites, &m.files, turned, eye, near);
    (eye_over(eye + shake, under, near), look + shake, shake.y, near)
}

#[test]
fn a_shake_never_carries_the_eye_under_a_sheet_it_stands_over() {
    let (eye, look) = (Vec3::new(2., 0.6, 8.), Vec3::new(0.5, 0.35, 0.));
    let mut deepest = 0f32;
    for frame in 0..22 {
        let (from, to, by, near) = shaken_over_a_sheet(Some(50.), true, frame as f32);
        assert!(from.y >= 0.5 + near - 1e-5, "frame {frame}: the eye at {}", from.y);
        if by > 0. {
            assert!((from.y - eye.y - by).abs() < 1e-5, "frame {frame}: an up swing is the keys' eye and the shake");
        }
        assert!((to.y - look.y - by).abs() < 1e-5, "frame {frame}: the aim takes the shake whole");
        deepest = deepest.min(by);
    }
    assert!(deepest < -0.15, "the file's down swings are run: {deepest}");
}

#[test]
fn a_shake_over_bare_ground_or_under_a_sheet_moves_eye_and_aim_alike() {
    let (eye, look) = (Vec3::new(2., 0.6, 8.), Vec3::new(0.5, 0.35, 0.));
    for (mesh_y, solid) in [(None, true), (Some(200.), true), (Some(50.), false)] {
        for frame in 0..22 {
            let (from, to, by, _) = shaken_over_a_sheet(mesh_y, solid, frame as f32);
            assert!((from - eye - Vec3::Y * by).length() < 1e-5 && (to - look - Vec3::Y * by).length() < 1e-5, "{mesh_y:?} {solid} frame {frame}: {from}");
        }
    }
}

#[derive(Component)]
pub(super) struct MadeSprite;

/// A sprite of an effect that stands in the made world (`world_effects_draw`), which the battle's moves leave alone.
#[derive(Component, Clone, Copy)]
pub(super) struct InWorld;

/// A sprite that wears the two-colour material (beside `MadeSprite`, its own set of entities).
#[derive(Component)]
pub(super) struct MadeTwo;

/// What one bending material holds: the map and its cell, the particle's colour and alpha in 16ths, the strength now in 64ths,
/// where map and mask lie, the mask, how it is laid on, and
/// (1) whether the mask is read at the mesh's second places, (2) whether the mesh's points thin it.
type BendState = (String, u32, [u16; 4], u16, [i16; 8], Option<String>, bool, bool, Option<[u16; 3]>, Option<String>, u8);

/// A sprite that bends what is behind it (the same way).
#[derive(Component)]
pub(super) struct MadeBend;

/// An effect model of a made move's, by the step that holds it.
#[derive(Component)]
pub(super) struct MadeModel {
    handle: u32,
    file: String,
    /// The motion that plays (0: its own).
    motion: usize,
    /// That motion's animation, where the model has one, and where that stands (seconds).
    clip: Option<(Handle<AnimationGraph>, AnimationNodeIndex, Handle<AnimationClip>)>,
    secs: f32,
    /// Its materials that are drawn unshaded.
    looks: HashMap<String, Look>,
    /// Spawned ahead of its step: its scene comes into the world unseen (BUG-5e1a7c4a).
    ahead: bool,
}

/// How long ahead of its step a move's model is spawned: its scene is drawn a picture or two after it is spawned.
const MODELS_AHEAD_SECS: f32 = 0.2;

/// The effect models of the moves those in the battle can play, by file, with their looks (`move_look::hold_look_files`), and
/// those of them whose drawing is in hand (`warm_models`); third, the moves (and charges) whose particle parts are (`warm_particles`).
#[derive(Resource, Default)]
pub(super) struct HeldModels(pub HashMap<String, HashMap<String, Look>>, pub std::collections::HashSet<String>, pub std::collections::HashSet<(String, bool)>);

/// A held move model drawn once, unseen, when the battle opens; its count of pictures drawn.
#[derive(Component)]
pub(super) struct WarmModel(u32);

const WARM_MODEL_PICTURES: u32 = 90;
/// A warmed model's pipelines are asked in its first picture and seen as building from the next.
const WARM_PICTURES_TO_JUDGE: u32 = 4;

/// Whether a look waits for the model `file`: one that is held and neither in hand nor failed. A file nobody holds is never
/// warmed, so a wait for it would never end.
fn still_coming(held: &HeldModels, file: &str, failed: bool) -> bool {
    held.0.contains_key(file) && !held.1.contains(file) && !failed
}

/// Whether the particle parts of the look of `id` are still to be drawn ahead (`warm_particles`).
fn parts_wanting(held: &HeldModels, id: &str, charging: bool) -> bool {
    !held.2.contains(&(id.to_string(), charging))
}

/// The moves whose particle parts are still to be drawn ahead, in their turn: the one on now and those chosen first (they may
/// be ones neither Pokemon holds), then those the Pokemon on the field hold.
fn warm_order<'a>(looked: impl Iterator<Item = (&'a String, bool)> + 'a, theirs: impl Iterator<Item = (&'a String, bool)> + 'a, done: &'a std::collections::HashSet<(String, bool)>) -> impl Iterator<Item = (&'a String, bool)> + 'a {
    looked.chain(theirs).filter(|(id, charging)| !done.contains(&((*id).clone(), *charging)))
}

/// No move is begun with a part missing that is still coming (as a battle's ground, BUG-5e1a7c72): a made move's look waits at its
/// first moment until each of its models' drawing is in hand. A model whose file failed to load is not coming.
pub(super) fn hold_for_parts(held: Res<HeldModels>, server: Res<AssetServer>, mut director: ResMut<battle_director::Director>) {
    let coming = director.player.look.as_ref().filter(|l| l.t == 0.).and_then(|l| made_move::plays(&l.move_id, l.charging)).is_some_and(|made| {
        let (id, charging) = director.player.look.as_ref().map_or(("", false), |l| (l.move_id.as_str(), l.charging));
        parts_wanting(&held, id, charging) || made.files_drawn().1.iter().any(|file| {
            let scene: Option<Handle<Scene>> = server.get_handle(GltfAssetLabel::Scene(0).from_asset(format!("letsgo_effects/{file}")));
            still_coming(&held, file, scene.is_some_and(|s| server.load_state(&s).is_failed()))
        })
    });
    if director.player.parts_coming != coming {
        director.player.parts_coming = coming;
    }
}

/// BUG-5e1a7c4a: each held move model is drawn once, unseen (a thousandth of its size), with its own materials, so that its drawing is
/// in hand ahead of the move. VINE WHIP's vine was unseen for about five pictures of its first use (a reading: its pipeline was built
/// then; the particle pieces had theirs from `move_look::warm`, the models none).
pub(super) fn warm_models(mut c: Commands, mut held: ResMut<HeldModels>, server: Res<AssetServer>, mut warm: Query<(Entity, &mut WarmModel, &MadeModel)>, children: Query<&Children>, pipelines: Option<Res<super::title_gate::PipelinesIdle>>, mut drawn: Local<std::collections::HashSet<String>>) {
    if held.0.is_empty() {
        drawn.clear();
        if !held.1.is_empty() {
            held.1.clear();
        }
    }
    let idle = pipelines.is_none_or(|p| p.0);
    for (e, mut pictures, model) in &mut warm {
        // Counted from when its parts are in the world: asked is not drawn, and one taken away ahead of its scene warmed nothing.
        if children.iter_descendants(e).next().is_some() {
            pictures.0 += 1;
        }
        // In hand: a few pictures of it drawn and no pipeline of its parts still being built.
        if pictures.0 >= WARM_PICTURES_TO_JUDGE && idle && !held.1.contains(&model.file) {
            held.1.insert(model.file.clone());
        }
        if pictures.0 >= WARM_MODEL_PICTURES && idle || held.0.is_empty() {
            c.entity(e).despawn();
        }
    }
    for (file, looks) in &held.0 {
        if drawn.insert(file.clone()) {
            let scene: Handle<Scene> = server.load(GltfAssetLabel::Scene(0).from_asset(format!("letsgo_effects/{file}")));
            let at = Transform::from_translation(battle_stage::STAGE + Vec3::new(0., 0.6, 0.)).with_scale(Vec3::splat(0.001));
            let model = MadeModel { handle: u32::MAX, file: file.clone(), motion: 0, clip: None, secs: 0., looks: looks.clone(), ahead: false };
            c.spawn((model, WarmModel(0), SceneRoot(scene), at));
        }
    }
}

/// A particle part of a made move drawn once, unseen, ahead of it; its count of pictures drawn, and whose look it is.
#[derive(Component, Clone)]
pub(super) struct WarmPiece(u32, (String, bool));

/// One sprite of each particle part a made move lays, the first it bears, a thousandth of a metre at `spot`: enough for each
/// part's material and pipeline to be built.
fn warm_sprites(made: &made_move::Made, spot: Vec3) -> Vec<made_move::Sprite> {
    let anchor = |who: usize, _: u32| made_move::Anchor { pos: [spot.x, spot.y, spot.z + if who == 0 { 1. } else { -1. }], yaw: 0. };
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for frame in (0..=made.end as u32).step_by(4) {
        for mut s in made.sprites(frame as f32, anchor) {
            if seen.insert((s.file.clone(), s.emitter)) {
                (s.pos, s.size, s.deep) = (spot.to_array(), s.size.map(|v| v.signum() * 0.001), 0.001);
                s.rgba[3] = 1.;
                s.strip.clear();
                s.strip_wide.clear();
                out.push(s);
            }
        }
    }
    out
}

/// BUG-5e1a7ca1: each held made move's particle parts are drawn once, unseen, one move a picture, when the battle opens and its
/// pictures are in, and the move in hand ahead of the others (`hold_for_parts` waits for it). Nothing drew them ahead: SURF's sea came six pictures late on its first use (a reading: its mesh parts'
/// pipelines were built then).
#[allow(clippy::too_many_arguments)]
pub(super) fn warm_particles(mut c: Commands, screen: Res<battle_screen::Screen>, mut kit: ResMut<Kit>, server: Res<AssetServer>, mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>, mut twos: ResMut<Assets<TwoColour>>, mut bends: ResMut<Assets<Bend>>, mut pieces: Query<(Entity, &mut WarmPiece)>,
    pipelines: Option<Res<super::title_gate::PipelinesIdle>>, depth: Option<Res<super::scene_depth::SceneDepth>>, director: Res<battle_director::Director>, mut held: ResMut<HeldModels>, mut done: Local<std::collections::HashSet<(String, bool)>>, mut made: Local<Made>) {
    let idle = pipelines.is_none_or(|p| p.0);
    for (e, mut pictures) in &mut pieces {
        pictures.0 += 1;
        if pictures.0 >= WARM_PICTURES_TO_JUDGE && idle || pictures.0 >= WARM_MODEL_PICTURES || !screen.active {
            held.2.insert(pictures.1.clone());
            c.entity(e).despawn();
        }
    }
    if !screen.active {
        held.2.clear();
        done.clear();
        *made = Made::default();
        return;
    }
    let looked = director.player.look.as_ref().map(|l| (&l.move_id, l.charging)).into_iter().chain(director.player.moves_to_come());
    let theirs = screen.battle.mons.iter().flat_map(|m| &m.moves).flat_map(|id| [(id, false), (id, true)]);
    let next = warm_order(looked, theirs, &done).find_map(|(id, charging)| Some((id.clone(), charging, made_move::plays(id, charging)?)));
    let Some((id, charging, move_made)) = next else { return };
    // Once its pictures are in: a material whose picture is still coming is not drawn and builds nothing.
    let coming = move_made.files_drawn().0.into_iter().any(|picture| {
        let picture = image_of(&mut kit, &server, "letsgo_effects", picture);
        !server.is_loaded(&picture) && !server.load_state(&picture).is_failed()
    });
    if coming {
        return;
    }
    done.insert((id.clone(), charging));
    let sprites = warm_sprites(move_made, battle_stage::STAGE + Vec3::new(0., 0.6, 0.));
    // A look with no particle part has nothing to wait for.
    if sprites.is_empty() {
        held.2.insert((id.clone(), charging));
    }
    let depth = depth.map(|d| d.0.clone()).unwrap_or_default();
    lay(&mut c, &mut kit, &server, &mut meshes, &mut materials, (&mut *twos, &mut *bends), &mut made, "letsgo_effects", sprites.into_iter().map(|s| (s, &move_made.files)),
        &Transform::IDENTITY, std::iter::empty(), std::iter::empty(), std::iter::empty(), WarmPiece(0, (id, charging)), (&depth, MOVES_FADE, false));
}

/// Gives an effect model's unshaded materials their own drawing, ahead of the swap that would light them as a Pokemon's
/// (the model's parts come with its scene, a few frames after it).
/// A part whose alpha follows its look's keys, from the alpha its own material had.
#[derive(Component)]
pub(super) struct Faded(Look, f32);

/// A part lit by its own tables, and the model it is of: its light is that model's.
#[derive(Component)]
pub(super) struct ShoneOn(Entity);

pub(super) fn glow(
    mut c: Commands,
    models_up: Query<(Entity, &MadeModel)>,
    children: Query<&Children>,
    parts: Query<(&MeshMaterial3d<StandardMaterial>, &GltfMaterialName), Without<LgSeen>>,
    standard: Res<Assets<StandardMaterial>>,
    mut glows: ResMut<Assets<Glow>>,
    server: Res<AssetServer>,
    suns: Query<&Transform, With<SceneSun>>,
    lights: Query<&made_light::Lit>,
    shone: Query<(&MeshMaterial3d<Glow>, &ShoneOn)>,
) {
    let sun = suns.iter().next().map_or(Vec3::NEG_Y, |t| *t.forward());
    let way_of = |root: Entity| lit_way(lights.get(root).ok().and_then(|l| l.0), sun);
    for (worn, on) in &shone {
        let way = way_of(on.0).extend(1.);
        if glows.get(&worn.0).is_some_and(|g| g.glowing.light != way)
            && let Some(g) = glows.get_mut(&worn.0)
        {
            g.glowing.light = way;
        }
    }
    let table = |file: &str| server.load_with_settings(format!("letsgo_effects/{file}"), |s: &mut ImageLoaderSettings| picture_settings(true, s));
    for (root, model) in &models_up {
        if model.looks.is_empty() {
            continue;
        }
        for part in children.iter_descendants(root) {
            let Ok((worn, name)) = parts.get(part) else { continue };
            let (Some(look), Some(base)) = (made_move::look_in(&model.looks, &name.0), standard.get(&worn.0)) else { continue };
            if look.program.is_some() {
                continue; // drawn by its own program (`wear_programs`)
            }
            let cut = match base.alpha_mode {
                AlphaMode::Mask(cut) => cut,
                _ => 0.,
            };
            let mut colour = LinearRgba::from(base.base_color).to_vec4();
            let own = colour.w;
            colour.w *= look.alpha_at(model.secs);
            // A part that fades or lies over everything is drawn after what is solid.
            let alpha = match base.alpha_mode {
                AlphaMode::Opaque | AlphaMode::Mask(_) if look.through || !look.alpha.is_empty() => AlphaMode::Blend,
                mode => mode,
            };
            let mut glowing = Glowing {
                colour,
                rim: Vec3::from(look.rim).extend(look.power),
                mode: Vec4::new(cut, if look.inner { 1. } else { 0. }, 0., 0.),
                ..default()
            };
            let (mut shade_table, mut glint_table, mut gloss) = (None, None, None);
            if let Some(by) = &look.lit {
                glowing = glowing.lit_by(by, look.rim_gain.unwrap_or(1.), way_of(root));
                (shade_table, glint_table) = (by.shade_table.as_deref().map(table), Some(table(&by.glint_table)));
                // (a picture of colours, not a table: read as one)
                gloss = by.gloss.as_deref().map(|file| server.load_with_settings(format!("letsgo_effects/{file}"), |s: &mut ImageLoaderSettings| picture_settings(false, s)));
                c.entity(part).try_insert(ShoneOn(root));
            }
            let glow = glows.add(Glow { through: look.through, glowing, picture: base.base_color_texture.clone(), shade_table, glint_table, gloss, alpha });
            if !look.alpha.is_empty() {
                c.entity(part).try_insert(Faded(look, own));
            }
            c.entity(part).try_remove::<MeshMaterial3d<StandardMaterial>>().try_insert((MeshMaterial3d(glow), LgSeen, bevy::light::NotShadowCaster));
        }
    }
}

/// A part's program, kept to move its numbers by the model's clock.
#[derive(Component)]
pub(super) struct Programmed(made_move::Program);

/// Gives an effect model's parts whose material has a program of its own that program's drawing, in place of `glow`'s.
pub(super) fn wear_programs(
    mut c: Commands,
    models_up: Query<&MadeModel>,
    roots: Query<Entity, With<MadeModel>>,
    children: Query<&Children>,
    parts: Query<&GltfMaterialName, Without<LgSeen>>,
    mut shaders: ResMut<Assets<Shader>>,
    mut made: ResMut<Assets<ProgramPart>>,
    server: Res<AssetServer>,
    suns: Query<&Transform, With<SceneSun>>,
    lights: Query<&made_light::Lit>,
    cameras: Query<&Transform, With<SceneCamera>>,
) {
    let sun = suns.iter().next().map_or(Vec3::NEG_Y, |t| *t.forward());
    let way_of = |root: Entity| lit_way(lights.get(root).ok().and_then(|l| l.0), sun);
    let eye = cameras.iter().next().map_or(Vec3::ZERO, |t| t.translation);
    for root in &roots {
        let Ok(model) = models_up.get(root) else { continue };
        for part in children.iter_descendants(root) {
            let Ok(name) = parts.get(part) else { continue };
            let Some(program) = made_move::look_in(&model.looks, &name.0).and_then(|look| look.program) else { continue };
            let worn = program_part(&program, &mut shaders, |file, wrap, screen| program_picture(&server, file, wrap, screen));
            let mut worn = worn;
            worn.held = worn.held.fed(way_of(root), eye);
            let material = made.add(worn);
            c.entity(part).try_remove::<MeshMaterial3d<StandardMaterial>>().try_insert((MeshMaterial3d(material), Programmed(program), LgSeen, bevy::light::NotShadowCaster));
        }
    }
}

/// The numbers a model's animation moves in its parts' programs, and the light and the eye where a program reads them.
#[allow(clippy::too_many_arguments)]
pub(super) fn program_pose(models_up: Query<(Entity, &MadeModel)>, children: Query<&Children>, parts: Query<(&MeshMaterial3d<ProgramPart>, &Programmed)>, mut made: ResMut<Assets<ProgramPart>>, suns: Query<&Transform, With<SceneSun>>, lights: Query<&made_light::Lit>, cameras: Query<&Transform, With<SceneCamera>>) {
    let sun = suns.iter().next().map_or(Vec3::NEG_Y, |t| *t.forward());
    let eye = cameras.iter().next().map_or(Vec3::ZERO, |t| t.translation);
    for (root, model) in &models_up {
        for part in children.iter_descendants(root) {
            let Ok((worn, program)) = parts.get(part) else { continue };
            let feeds = program.0.shader.contains("feeds[");
            if program.0.tracks.is_empty() && program.0.colour_tracks.is_empty() && !feeds {
                continue;
            }
            let way = lit_way(lights.get(root).ok().and_then(|l| l.0), sun);
            let held = ProgramHeld::of(&program.0.numbers_at(model.secs), &program.0.colours_at(model.secs)).fed(way, eye);
            if made.get(&worn.0).is_some_and(|m| m.held.numbers != held.numbers || m.held.colours != held.colours || m.held.feeds != held.feeds)
                && let Some(mut material) = made.get_mut(&worn.0)
            {
                material.held = held;
            }
        }
    }
}

/// The parts of a model that still wait for their own material (`glow`).
type Awaiting<'w, 's> = Query<'w, 's, &'static GltfMaterialName, (With<MeshMaterial3d<StandardMaterial>>, Without<LgSeen>, Without<MadeSprite>)>;

/// Whether the drawing of every part of the model at `root` is in hand: none still waits for its own material, and each own one's pictures
/// are read. A material is not prepared, and so not drawn, until they are (BUG-5e1a7c13: at its first use a floor's meshes were in the world,
/// drawn by nothing, and the arena had already left).
fn dressed(root: Entity, looks: &HashMap<String, Look>, children: &Query<&Children>, awaiting: &Awaiting, own: &Query<&MeshMaterial3d<Glow>>, glows: &Assets<Glow>, images: &Assets<Image>, server: &AssetServer) -> bool {
    children.iter_descendants(root).all(|part| {
        let waits = awaiting.get(part).is_ok_and(|name| made_move::look_in(looks, &name.0).is_some());
        let read = |g: &Glow| [&g.picture, &g.shade_table, &g.glint_table, &g.gloss].into_iter().flatten().all(|h| {
            // (a .glb's picture is the render world's alone once it has landed: the extract takes it out of `images`; one that failed never comes)
            images.contains(h) || matches!(server.get_load_state(h.id().untyped()), Some(bevy::asset::LoadState::Loaded | bevy::asset::LoadState::Failed(_)))
        });
        !waits && own.get(part).ok().is_none_or(|worn| glows.get(&worn.0).is_some_and(read))
    })
}

/// A stage that is not whole this long after the hide, by the move's own clock, takes the arena off all the same (a choice, no file
/// says it: EARTHQUAKE's first hit sounds 1.25 s after its hide).
const STAGE_WAIT_SECS: f32 = 0.5;

/// Whether the arena has gone for a move's own stage.
fn arena_leaves(gone: bool, parts_in: bool, since_hide: f32, held: &mut Option<u32>, serial: u32) -> bool {
    // (the file hides it in the frame it names its stage's models, which are read from disk after that: BUG-c6de142b)
    let leaves = gone && (parts_in || *held == Some(serial) || since_hide >= STAGE_WAIT_SECS);
    *held = leaves.then_some(serial);
    leaves
}

/// Whether the models of a move's own stage are on the screen: in the world (`in_world`), every pipeline built, and on the card
/// since the picture they came in (`since`). In the world alone is not yet seen: EARTHQUAKE began with five pictures of blue.
fn stage_drawn(in_world: bool, pipelines_idle: bool, since: &mut Option<u64>, card: GpuUploads) -> bool {
    if !in_world {
        *since = None;
        return false;
    }
    pipelines_idle && card.done_since(*since.get_or_insert(card.extracts))
}

/// The views a move's cut is judged by: where it starts and where it ends; from the battle's own view (`from_home`) by its end
/// alone. That start is not the move's to choose, and the user large before it refused every step that goes to the foe past him
/// (SUPER FANG's bite seen from behind RATICATE, BUG-5e1a7c3c).
fn judged(from_home: bool, from: View, to: View) -> Vec<View> {
    if from_home { vec![to] } else { vec![from, to] }
}

/// Whether the file hides a body from the shot in this frame: a trainer by his side (`unseen`), the user or the target (`visible`, by
/// who), any other Pokemon (`others`). Never one the shot is placed by (`named`), hidden or not.
fn hidden_from_shot(battler: Option<usize>, trainer: Option<usize>, sides: [usize; 2], named: [usize; 2], unseen: [bool; 2], visible: [bool; 2], others: bool) -> bool {
    if let Some(side) = trainer {
        return unseen[side.min(1)];
    }
    battler.filter(|b| !named.contains(b)).is_some_and(|b| sides.iter().position(|&s| s == b).map_or(!others, |who| !visible[who]))
}

/// The stage's bodies as a move's shot meets them: the user's and the target's (`sides`) where the move's `offset` has carried them,
/// the others on their spots, those the file hides (`hidden_from_shot`) nobody.
fn carried_off(bodies: &[(Option<usize>, Stand)], own: &[battle_stage::Own], sides: [usize; 2], offset: [[f32; 3]; 2], hidden: impl Fn(Option<usize>, Option<usize>) -> bool) -> Vec<(Option<usize>, Stand)> {
    bodies.iter().zip(own).filter(|((battler, _), o)| !hidden(*battler, o.trainer)).map(|(&(battler, stand), o)| {
        let by = battler.and_then(|b| sides.iter().position(|&s| s == b)).map_or(Vec3::ZERO, |who| Vec3::from(offset[who]));
        // (as posed, a moved body's height and reach hold the move already: where it is, it is its own size)
        (battler, if by == Vec3::ZERO { stand } else { Stand { feet: stand.feet + by, height: o.height, radius: o.radius } })
    }).collect()
}

/// What a move's cut gets: asked once, when the cut is made. `clip`: the step's views (`judged`: one from the battle's own view, two
/// between two shots), `pair` the file's other camera's, `own` whom the shot is placed by and `named` the one or two it is placed by.
#[allow(clippy::too_many_arguments)]
fn cut_taken(clip: Vec<View>, pair: Option<Vec<View>>, own: Stand, named: [Stand; 2], others: &[Stand], bodies: &[Stand], sight: &battle_sight::Sight, floor: f32, about: Vec3, line: [Vec3; 2], frame: f32) -> Taken {
    // (whom the file's own view has whole, another view must have whole and unhidden too)
    let cast: Vec<Stand> = named.into_iter().filter(|one| clip.iter().all(|v| battle_sight::holds_whole(*v, *one))).collect();
    let clear = |clip: &[View]| clip.iter().all(|v| !battle_sight::crowded(*v, own, others, battle_sight::CROWD));
    // (whom the shot is placed by is counted against no view of it, held whole or not: design/own-shot-refused-design-1231.md)
    // A shot turned for room keeps to the side of the line between the two (`line`: the user's feet, the foe's) that its file puts its eye
    // on; across it the move came in from the other side (BUG-5e1a7ca0).
    let side = |v: &View| {
        let (along, from) = (line[1] - line[0], v.eye - line[0]);
        along.x * from.z - along.z * from.x
    };
    let across = |c: &[View]| clip.first().zip(c.first()).is_some_and(|(file, turned)| side(file) * side(turned) < 0.);
    let paired = |c: &[View]| pair.as_deref().is_some_and(|p| std::ptr::eq(p.as_ptr(), c.as_ptr()));
    let taken = battle_sight::taken(&clip, pair.as_deref(), about, clear,
        |c| (paired(c) || !across(c)) && clear(c) && sight.shot_with(c, &cast, &[], &named, bodies, floor));
    // (which view a cut got, and who refused the file's own: a film's picture alone does not say)
    let eye = clip.last().map_or(about, |v| v.eye);
    let by = others.iter().find(|o| clip.iter().any(|v| battle_sight::crowded(*v, own, std::slice::from_ref(*o), battle_sight::CROWD)));
    let by = by.map_or(String::new(), |o| format!(", crowded by the body at {:.1} {:.1}, {:.1} high", o.feet.x, o.feet.z, o.height));
    info!("move camera: {taken:?}{by}, eye {:.1} {:.1} {:.1} at frame {frame:.0}", eye.x, eye.y, eye.z);
    taken
}

#[cfg(test)]
mod moves_stage_tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    /// BUG-5e1a7c36: EXPLOSION's far shot put the eye in the grass arena's rock.
    #[test]
    fn a_moves_eye_stands_inside_the_arenas_rim_and_frames_the_same() {
        let stage = battle_strip::STAGE;
        let (eye, look, lens) = (stage + Vec3::new(4., 0.5, -14.6), stage + Vec3::new(0., 2., 0.), 20_f32.to_radians());
        let (near, wide) = within_arena(eye, look, lens);
        let out = near - stage;
        assert!((Vec2::new(out.x, out.z).length() - ARENA_ROOM).abs() < 0.01, "{out}");
        assert!((near - eye).normalize().dot((look - eye).normalize()) > 0.999, "on its own line of sight");
        let tall = |e: Vec3, l: f32| e.distance(look) * (l / 2.).tan();
        assert!((tall(near, wide) - tall(eye, lens)).abs() < 0.01, "what it looks at keeps its size");
        let close = stage + Vec3::new(1., 1., 6.);
        assert_eq!(within_arena(close, look, lens), (close, lens), "an eye inside the rim stands");
    }

    /// BUG-5e1a7c57 (design/move-shot-lens-design-1231.md): where `p`, a point of a model at size 1, stands in the picture of a
    /// camera of `lens` degrees, in half heights from the middle (across, up).
    fn seen(m: &made_move::Model, camera: &Transform, lens: f32, p: [f32; 3]) -> Vec2 {
        let at = model_place(m, camera, lens.to_radians()).transform_point(Vec3::from(p));
        let own = camera.rotation.inverse() * (at - camera.translation);
        Vec2::new(own.x, own.y) / (-own.z * (lens.to_radians() * 0.5).tan())
    }

    #[test]
    fn the_screen_lens_takes_the_shot_s_lens_out() {
        for (lens, k) in [(30_f32, 1.), (34.5, 1.159), (18.5, 0.608), (60., 2.155)] {
            let got = paste_measure(lens.to_radians());
            assert!((got - k).abs() < 0.001, "{lens}: {got}");
        }
    }

    #[test]
    fn a_model_hung_on_the_camera_keeps_its_share_at_any_lens() {
        let camera = Transform::from_xyz(3., 2., 5.).looking_at(Vec3::new(3., 2., 0.), Vec3::Y);
        let hung = made_move::Model { handle: 9, file: "t".into(), pos: [0.03, 0.02, 0.2], rot: [0., std::f32::consts::PI, 0.], scale: [0.1; 3], clip: 0, secs: None, light: None, lens: true };
        for p in [[0., 0., 0.], [1., 0.5, -0.4], [-0.6, -1., 0.3]] {
            let at_screen = seen(&hung, &camera, 30., p);
            for lens in [20., 34.5, 45.] {
                assert!(seen(&hung, &camera, lens, p).distance(at_screen) < 1e-4, "{lens} {p:?}: {} and {at_screen}", seen(&hung, &camera, lens, p));
            }
        }
        let stands = made_move::Model { lens: false, ..hung };
        assert_eq!(model_place(&stands, &camera, 20_f32.to_radians()), model_place(&stands, &camera, 45_f32.to_radians()));
    }

    /// BUG-5e1a7c36: the two orange lights 153 hangs on the camera (`glow_up`, `glow_under`) keep their shares of the picture under the
    /// blast's lens of 20 as under the screen lens of 30, and the band at the foot reaches across the whole width.
    #[test]
    fn explosion_s_screen_glows_keep_their_share_under_the_blast_s_lens() {
        let m = made_move::Made::parse(r#"{"format":1,"move":{"game":"letsgo","rate":60,"end":340,"steps":[{"at": 157, "to": 272, "do": "particle", "handle": 11, "file": "ew153_gamen_bom.ptcl", "draw_type": 1},{"at": 157, "to": 157, "do": "particle_scale", "handle": 11, "scale": [0.05, 0.05, 0.05], "relative": 1, "ease": 0},{"at": 157, "to": 157, "do": "particle_move", "handle": 11, "pos": [0.0, 0.0, 20.0], "relative": 0, "ease": 0}]},"files":{"ew153_gamen_bom.ptcl":[{"name": "glow_up", "delay": 0, "duration": 10, "count": 1.0, "every": 10, "life": 16, "life_random": 0.0, "size": [400.0, 400.0, 400.0], "size_random": [0.2, 0.2, 0.2], "speed": 0.0, "push": 2.5, "direction": [0.0, 1.0, 0.0], "radius": [400.0, 20.0, 60.0], "position_random": 0.0, "follows": true, "fall": [0.0, 7.5, 0.0], "blend": "add", "shape": "point", "fade_out": 12, "colour": [[0.2, 1.0, 0.512, 0.019], [0.47, 1.0, 0.078, 0.0], [0.75, 0.806, 0.003, 0.0]], "alpha": [[0.0, 1.0], [0.3, 0.457], [0.59, 0.457], [1.0, 0.0]], "alpha_2": [[0.0, 1.0]], "grow": [[0.0, 1.65, 0.94, 1.65], [0.24, 1.65, 1.39, 1.65], [0.41, 1.65, 1.39, 1.65], [1.0, 1.67, 1.67, 1.67]], "colour_2": [[0.0, 1.0, 0.068, 0.0]], "combine": "mix", "mix": true, "no_third": true, "places": [{"times_chance": [0.408, 0.0], "times": [5.0, 1.0]}, {"slide": [0.0, 0.5], "chance": [1.0, 0.0], "times_chance": [0.437, 0.0], "times": [5.0, 1.0]}], "loop": true, "path": [[0, 0.0, -120.0, 0.0]], "picture": {"file": "made/pictures/fxpt_0_mask004_m-r.png", "across": 1, "down": 1, "frames": 1, "wrap": [["mirror", "mirror"], ["mirror", "mirror"]], "second": {"file": "made/pictures/fxpt_3_cloud002_m-r.png", "across": 1, "down": 1, "frames": 1, "linear": true}, "linear": true}},{"name": "glow_under", "delay": 0, "duration": 12, "count": 1.0, "every": 12, "life": 20, "life_random": 0.0, "size": [550.0, 150.0, 550.0], "size_random": [0.0, 0.0, 0.0], "speed": 0.0, "push": 0.0, "direction": [0.0, 1.0, 0.0], "radius": [400.0, 20.0, 60.0], "position_random": 0.0, "follows": true, "blend": "add", "shape": "point", "pivot": [0.0, 0.5, 0.0], "fade_out": 12, "alpha": [[0.0, 0.0], [0.17, 1.0], [0.78, 1.0], [1.0, 0.0]], "alpha_2": [[0.0, 1.0]], "grow": [[0.0, 1.0, 1.0, 1.0], [1.0, 1.0, 1.2, 1.0]], "colour": [[0.0, 1.0, 0.228, 0.0]], "colour_2": [[0.0, 1.0, 0.059, 0.0]], "combine": "mix", "mix": true, "loop": true, "path": [[0, 0.0, -140.0, 0.0]], "picture": {"file": "made/pictures/fxpt_0_mask003_m-r.png", "across": 1, "down": 1, "frames": 1, "linear": true}}]}}"#).expect("153's lights read");
        let corners = |lens: f32| {
            let lens = lens.to_radians();
            let mut cards = m.sprites(200., |_, _| Anchor { pos: [0.; 3], yaw: 0. });
            cards.iter_mut().for_each(|s| paste(s, lens));
            cards.iter().map(|s| {
                assert!(s.lens && !s.view);
                let half = s.pos[2] * (lens * 0.5).tan();
                let at = |k: usize, side: f32| (s.pos[k] + side * s.size[k]) / half;
                (s.emitter, [at(0, -0.5), at(0, 0.5), at(1, -0.5), at(1, 0.5)])
            }).collect::<Vec<_>>()
        };
        let (at_screen, blast) = (corners(30.), corners(20.));
        assert!(blast.len() == at_screen.len() && blast.iter().any(|c| c.0 == 0) && blast.iter().any(|c| c.0 == 1), "{blast:?}");
        for (a, b) in at_screen.iter().zip(&blast) {
            assert!(a.1.iter().zip(b.1).all(|(a, b)| (a - b).abs() < 1e-3), "{a:?} and {b:?}");
        }
        for (_, [left, right, ..]) in blast.iter().filter(|c| c.0 == 1) {
            assert!(*left <= -16. / 9. && *right >= 16. / 9., "{left} {right}");
        }
    }

    /// BUG-5e1a7c38, point 2 (design/waterfall-black-design-1231.md section 2): WATERFALL's rock reaches past the picture's left edge in
    /// Let's Go; ours showed black there. 127's own rock and camera steps through the player, the foe 0.7 m (drawn 1.125 times Let's
    /// Go's): every corner line and edge middle of the picture meets the drawn rock's box.
    #[test]
    fn waterfall_s_rock_reaches_past_the_picture() {
        let m = made_move::Made::parse(r#"{"format":1,"move":{"game":"letsgo","rate":60,"end":221,"steps":[{"at": 25, "to": 25, "do": "camera_to", "who": 1, "node": 0, "pos": [200.0, -400.0, 400.0], "look": [0.0, -600.0, 0.0], "fov": 45.0, "rate": 100, "ease": 0},{"at": 25, "to": 25, "do": "camera_twist", "twist": 20.0},{"at": 25, "to": 160, "do": "particle", "handle": 13, "file": "ew127_waterfall.ptcl"},{"at": 25, "to": 25, "do": "particle_place", "handle": 13, "who": 1, "node": 0, "pos": [0.0, -100.0, 10.0], "rate": 100, "ease": 0},{"at": 25, "to": 25, "do": "particle_scale", "handle": 13, "scale": [1.5, 1.2, 1.2], "relative": 0, "ease": 0},{"at": 26, "to": 101, "do": "camera_to", "who": 1, "node": 5, "pos": [100.0, -150.0, 250.0], "look": [0.0, 0.0, 0.0], "fov": 50.0, "rate": 100, "ease": 7},{"at": 105, "to": 146, "do": "camera_shake", "srate": 4.0, "erate": 0.0, "dec": 6.0, "axis": 1, "who": 1},{"at": 154, "to": 154, "do": "camera_reset", "ease": 0}]},"files":{"ew127_waterfall.ptcl":[{"name": "wall", "delay": 0, "duration": 1, "count": 1.0, "every": 100, "life": 100, "life_random": 0.0, "size": [15.0, 15.0, 5.0], "size_random": [0.0, 0.0, 0.0], "speed": 0.0, "push": 0.0, "direction": [0.0, 1.0, 0.0], "radius": [1.0, 1.0, 1.0], "position_random": 0.0, "follows": true, "draw": "own", "blend": "over", "bright": 1.6, "shape": "point", "slide": [[3.0, 8.0, 0.0, 0.0], [2.0, 1.0, 0.0, 0.0]], "fade_out": 1, "alpha": [[0.0, 1.0]], "alpha_2": [[0.0, 1.0]], "grow": [[0.0, 1.0, 1.0, 1.0]], "colour": [[0.0, 0.5794, 0.8175, 1.0]], "mesh": {"pos": [[44.0961, -100.0, -1.0698], [44.0961, 100.0, -1.0698], [41.5735, -100.0, -5.2785], [41.5735, 100.0, -5.2785], [38.6505, -100.0, -9.2196], [38.6505, 100.0, -9.2196], [35.3553, -100.0, -12.8553], [35.3553, 100.0, -12.8553], [31.7197, -100.0, -16.1505], [31.7197, 100.0, -16.1505], [27.7785, -100.0, -19.0735], [27.7785, 100.0, -19.0735], [23.5698, -100.0, -21.596], [23.5698, 100.0, -21.596], [19.1342, -100.0, -23.694], [19.1342, 100.0, -23.694], [14.5142, -100.0, -25.347], [14.5142, 100.0, -25.347], [9.7545, -100.0, -26.5392], [9.7545, 100.0, -26.5392], [4.9009, -100.0, -27.2592], [4.9009, 100.0, -27.2592], [0.0, -100.0, -27.5], [0.0, 100.0, -27.5], [-4.9008, -100.0, -27.2592], [-4.9008, 100.0, -27.2592], [-9.7545, -100.0, -26.5393], [-9.7545, 100.0, -26.5393], [-14.5142, -100.0, -25.347], [-14.5142, 100.0, -25.347], [-19.1342, -100.0, -23.694], [-19.1342, 100.0, -23.694], [-23.5698, -100.0, -21.5961], [-23.5698, 100.0, -21.5961], [-27.7785, -100.0, -19.0735], [-27.7785, 100.0, -19.0735], [-31.7196, -100.0, -16.1505], [-31.7196, 100.0, -16.1505], [-35.3553, -100.0, -12.8553], [-35.3553, 100.0, -12.8553], [-38.6505, -100.0, -9.2197], [-38.6505, 100.0, -9.2197], [-41.5735, -100.0, -5.2785], [-41.5735, 100.0, -5.2785], [-44.0961, -100.0, -1.0698], [-44.0961, 100.0, -1.0698]], "uv": [[-0.01, 0.9997], [-0.01, 0.0], [0.0358, 0.9997], [0.0358, 0.0], [0.0817, 0.9997], [0.0817, 0.0], [0.1276, 0.9997], [0.1276, 0.0], [0.1734, 0.9997], [0.1734, 0.0], [0.2193, 0.9997], [0.2193, 0.0], [0.2652, 0.9997], [0.2652, 0.0], [0.3111, 0.9997], [0.3111, 0.0], [0.3569, 0.9997], [0.3569, 0.0], [0.4028, 0.9997], [0.4028, 0.0], [0.4487, 0.9997], [0.4487, 0.0], [0.4946, 0.9997], [0.4946, 0.0], [0.5404, 0.9997], [0.5404, 0.0], [0.5863, 0.9997], [0.5863, 0.0], [0.6322, 0.9997], [0.6322, 0.0], [0.678, 0.9997], [0.678, 0.0], [0.7239, 0.9997], [0.7239, 0.0], [0.7698, 0.9997], [0.7698, 0.0], [0.8156, 0.9997], [0.8156, 0.0], [0.8615, 0.9997], [0.8615, 0.0], [0.9074, 0.9997], [0.9074, 0.0], [0.9533, 0.9997], [0.9533, 0.0], [0.9991, 0.9997], [0.9991, 0.0]], "tris": [0, 1, 2, 1, 3, 2, 2, 3, 4, 3, 5, 4, 4, 5, 6, 5, 7, 6, 6, 7, 8, 7, 9, 8, 8, 9, 10, 9, 11, 10, 10, 11, 12, 11, 13, 12, 12, 13, 14, 13, 15, 14, 14, 15, 16, 15, 17, 16, 16, 17, 18, 17, 19, 18, 18, 19, 20, 19, 21, 20, 20, 21, 22, 21, 23, 22, 22, 23, 24, 23, 25, 24, 24, 25, 26, 25, 27, 26, 26, 27, 28, 27, 29, 28, 28, 29, 30, 29, 31, 30, 30, 31, 32, 31, 33, 32, 32, 33, 34, 33, 35, 34, 34, 35, 36, 35, 37, 36, 36, 37, 38, 37, 39, 38, 38, 39, 40, 39, 41, 40, 40, 41, 42, 41, 43, 42, 42, 43, 44, 43, 45, 44], "colour": [[0.702, 0.702, 0.702], [1.0, 1.0, 1.0], [0.702, 0.702, 0.702], [1.0, 1.0, 1.0], [0.702, 0.702, 0.702], [1.0, 1.0, 1.0], [0.702, 0.702, 0.702], [1.0, 1.0, 1.0], [0.702, 0.702, 0.702], [1.0, 1.0, 1.0], [0.702, 0.702, 0.702], [1.0, 1.0, 1.0], [0.702, 0.702, 0.702], [1.0, 1.0, 1.0], [0.702, 0.702, 0.702], [1.0, 1.0, 1.0], [0.702, 0.702, 0.702], [1.0, 1.0, 1.0], [0.702, 0.702, 0.702], [1.0, 1.0, 1.0], [0.702, 0.702, 0.702], [1.0, 1.0, 1.0], [0.702, 0.702, 0.702], [1.0, 1.0, 1.0], [0.702, 0.702, 0.702], [1.0, 1.0, 1.0], [0.702, 0.702, 0.702], [1.0, 1.0, 1.0], [0.702, 0.702, 0.702], [1.0, 1.0, 1.0], [0.702, 0.702, 0.702], [1.0, 1.0, 1.0], [0.702, 0.702, 0.702], [1.0, 1.0, 1.0], [0.702, 0.702, 0.702], [1.0, 1.0, 1.0], [0.702, 0.702, 0.702], [1.0, 1.0, 1.0], [0.702, 0.702, 0.702], [1.0, 1.0, 1.0], [0.702, 0.702, 0.702], [1.0, 1.0, 1.0], [0.702, 0.702, 0.702], [1.0, 1.0, 1.0], [0.702, 0.702, 0.702], [1.0, 1.0, 1.0]]}, "path": [[0, 0.0, 0.0, 50.0]], "picture": {"file": "made/pictures/fxpt_3_rock601_u-o.png", "across": 1, "down": 1, "frames": 2, "tiles": true, "second": {"file": "made/pictures/fxpt_cmn_lt001_m.png", "across": 1, "down": 1, "frames": 2, "linear": true}, "wrap": [["repeat", "repeat"], ["clamp", "clamp"]], "linear": true}, "slide_at": [[-1.0, -3.5], [-1.1, 0.0]], "light": {"file": "made/pictures/light-54a11a1a.png", "across": 1, "down": 1, "frames": 1, "linear": true}, "endless": true}]}}"#).expect("127's rock and camera read");
        let anchor = |who: usize, node: u32| {
            let (z, tall, yaw) = if who == 0 { (0., 1., std::f32::consts::PI) } else { (-4., 0.7, 0.) };
            let pos = if node & made_move::SIZE != 0 { [0., tall, 0.] } else if node & 0xff == 5 { [0., tall * 0.5, z] } else { [0., 0., z] };
            Anchor { pos, yaw }
        };
        let home: CameraView = (Vec3::new(3., 2., 3.), Vec3::new(0., 0.5, -2.), 0.6);
        let mut kept = CameraKept::default();
        for i in 0..=200_u32 {
            let frame = i as f32 / 2.;
            let at = m.camera(frame);
            if !m.holds_camera(frame) {
                kept.saw(1, home);
                continue;
            }
            let pose = |shot| shot_pose_beside(shot, anchor, home, [1., 1.125]);
            let (from, to) = (lifted(pose(at.from), at.lift[0]), lifted(pose(at.to), at.lift[1]));
            let (eye, look, lens) = reckoned(&mut kept, 1, 0, &at, home, from, to, None, anchor(1, 0).pos, [anchor(0, 5).pos, anchor(1, 5).pos]);
            if ![30., 38., 60., 86., 100.].contains(&frame) {
                continue;
            }
            let mut camera = Transform::from_translation(eye).looking_at(look, Vec3::Y);
            camera.rotate_local_z(m.roll(frame).to_radians());
            let rock = m.sprites(frame, anchor).into_iter().find(|s| s.emitter == 0).expect("the rock stands");
            let emitter = &m.files["ew127_waterfall.ptcl"][0];
            let turned = stood(&emitter.stands, camera.rotation, mesh_turn(&emitter.draw, &rock, camera.rotation, eye - Vec3::from(rock.pos)), rock.along);
            let place = mesh_place(Vec3::from(rock.pos), turned, mesh_scale(&rock), [0.; 3]);
            let (low, high) = emitter.mesh.as_ref().expect("the rock's mesh").pos.iter().map(|p| place.transform_point(Vec3::from(*p)))
                .fold((Vec3::MAX, Vec3::MIN), |(low, high), p| (low.min(p), high.max(p)));
            let tall = (lens * 0.5).tan();
            for (x, y) in [(-1., -1.), (-1., 1.), (1., -1.), (1., 1.), (-1., 0.), (1., 0.), (0., -1.), (0., 1.)] {
                let way = camera.rotation * Vec3::new(x * tall * 16. / 9., y * tall, -1.);
                let (mut near, mut far) = (0_f32, f32::MAX);
                for a in 0..3 {
                    let (one, two) = ((low[a] - eye[a]) / way[a], (high[a] - eye[a]) / way[a]);
                    (near, far) = (near.max(one.min(two)), far.min(one.max(two)));
                }
                assert!(near <= far, "step {frame}, the picture's ({x}, {y}): past the rock's box {low} to {high} ({} across), eye {eye} on {look}, lens {}", high - low, lens.to_degrees());
            }
        }
    }

    #[test]
    fn no_end_of_leech_life_s_fangs_lies_in_the_picture() {
        let text = r#"{"format":1,"move":{"rate":60,"end":214,"steps":[
            {"at":24,"to":24,"do":"camera_to","who":1,"node":5,"pos":[100,80,250],"look":[0,20,0],"by_size":1},
            {"at":30,"to":129,"do":"model","handle":9,"file":"tooth"},{"at":30,"to":30,"do":"model_move","handle":9,"pos":[0,0,10.6]},
            {"at":30,"to":30,"do":"model_scale","handle":9,"scale":[0.16,0.16,0.16]},{"at":30,"to":30,"do":"model_turn","handle":9,"rot":[0,180,0]},
            {"at":57,"to":106,"do":"particle","handle":1,"file":"f","draw_type":1},{"at":57,"to":57,"do":"particle_follow_model","handle":1,"model":9,"on_pos":1,"offset":[0,0,0]},
            {"at":108,"to":148,"do":"camera_reset","ease":3}]},"files":{},"models":{"tooth":"models/tooth.glb"}}"#;
        let m = made_move::Made::parse(text).expect("the made-up move reads");
        let anchor = |_: usize, _: u32| Anchor { pos: [0., 1., 0.], yaw: 0. };
        let fangs = m.models(100., anchor).remove(0);
        assert!(fangs.lens);
        let shot = shot_pose(m.camera(100.).to, anchor, (Vec3::ZERO, Vec3::Z, 0.524)).2.to_degrees();
        let camera = Transform::from_xyz(1., 1.5, 3.).looking_at(Vec3::new(0., 0.5, -2.), Vec3::Y);
        for lens in [shot, 30., 42., 45.] {
            for p in [[-0.742, 0.412, -0.82], [0.742, 0.412, -0.82], [-0.388, -0.412, -0.82], [0.388, -0.412, -0.82]] {
                let up = seen(&fangs, &camera, lens, p).y.abs();
                assert!(up > 1., "{lens}: an open end at {up} of the half height");
            }
            for p in [[-0.63, -0.408, -1.171], [0.63, -0.408, -1.171], [-0.5, 0.408, -1.171], [0.5, 0.408, -1.171]] {
                let up = seen(&fangs, &camera, lens, p).y.abs();
                assert!(up < 0.9, "{lens}: a tip at {up}");
            }
        }
    }

    #[test]
    fn a_screen_particle_keeps_its_share_at_any_lens() {
        let sprite = |x: f32| made_move::Sprite {
            water: None,
            file_place: None, turn_of: None,
            file: "f".into(), emitter: 0, pos: [x, 0., 0.3], size: [0.08, 0.08], deep: 0.08, rgba: [1.; 4], cell: 0, worn_cell: 0, turn: 0., blend: made_move::Blend::Over,
            second: None, combine: made_move::Combine::Product, screen: false, along: None, across: None, turn3: None, cut: false, erode: None, through: false, view_fade: None,
            lens: true, view: false, behind: false, strip: Vec::new(), strip_wide: Vec::new(), lie: None, apart: None, bend: 1., plus: [0.; 4], dissolve: None,
        };
        let apart = |lens: f32| {
            let mut two = [sprite(-0.04), sprite(0.04)];
            two.iter_mut().for_each(|s| paste(s, lens.to_radians()));
            ((two[1].pos[0] - two[0].pos[0]) / (2. * 0.3 * (lens.to_radians() * 0.5).tan() * 16. / 9.), two[0].size[0])
        };
        let (wide, size) = apart(34.5);
        assert!((wide - 0.28).abs() < 0.002, "{wide} of the picture apart");
        assert!((size - 0.08 * 1.159).abs() < 1e-4, "{size}");
        let mut at_screen = sprite(0.04);
        paste(&mut at_screen, 30_f32.to_radians());
        assert!(at_screen.pos[0] - 0.04 < 1e-6 && (at_screen.size[0] - 0.08).abs() < 1e-6);
        let mut card = made_move::Sprite { view: true, ..sprite(0.04) };
        paste(&mut card, 45_f32.to_radians());
        assert_eq!(card, made_move::Sprite { view: true, ..sprite(0.04) });
    }

    #[test]
    fn a_held_move_model_is_drawn_once_unseen_when_the_battle_opens() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()));
        app.init_asset::<Scene>().init_resource::<HeldModels>().add_systems(Update, warm_models);
        app.world_mut().resource_mut::<HeldModels>().0.insert("models/vine.glb".into(), HashMap::from([("vine".to_string(), Look::default())]));
        app.update();
        app.update();
        let mut warm = app.world_mut().query_filtered::<(&MadeModel, &Transform), With<WarmModel>>();
        app.insert_resource(super::super::title_gate::PipelinesIdle(false));
        // Its scene comes later than it is asked for: until then nothing of it is drawn, and it is not taken away.
        for _ in 0..2 * WARM_MODEL_PICTURES {
            app.update();
        }
        assert_eq!(warm.iter(app.world()).count(), 1, "taken away ahead of its parts");
        let mut roots = app.world_mut().query_filtered::<Entity, With<WarmModel>>();
        let root = roots.single(app.world()).expect("one");
        app.world_mut().spawn((Mesh3d::default(), ChildOf(root)));
        for _ in 0..WARM_MODEL_PICTURES {
            app.update();
        }
        assert!(warm.iter(app.world()).count() == 1 && app.world().resource::<HeldModels>().1.is_empty(), "a pipeline is still being built: not in hand");
        app.world_mut().resource_mut::<super::super::title_gate::PipelinesIdle>().0 = true;
        app.update();
        app.update();
        assert!(app.world().resource::<HeldModels>().1.contains("models/vine.glb"), "in hand");
        assert_eq!(warm.iter(app.world()).count(), 0, "taken away again");
    }

    /// BUG-5e1a7c64: JUMP KICK's foot was unseen for its whole life at its first use (a reading of the film's log: two views short
    /// of a pipeline through the hit, none ahead of the move or after it). The move's model is among those warmed.
    #[test]
    fn a_file_nobody_holds_holds_no_look() {
        let mut held = HeldModels::default();
        assert!(!still_coming(&held, "models/wing.glb", false), "nobody holds it");
        held.0.insert("models/wing.glb".into(), HashMap::new());
        assert!(still_coming(&held, "models/wing.glb", false));
        assert!(!still_coming(&held, "models/wing.glb", true), "failed: not coming");
        held.1.insert("models/wing.glb".into());
        assert!(!still_coming(&held, "models/wing.glb", false), "in hand");
    }

    #[test]
    fn each_particle_part_of_a_move_is_warmed_once_and_unseen() {
        let made = made_move::Made::parse(r#"{"format":1,"move":{"rate":60,"end":60,"steps":[{"at":0,"to":50,"do":"particle","handle":1,"file":"f"}]},
            "files":{"f":[{"count":3,"every":5,"duration":20,"life":20,"size":[100,100,100]},{"count":1,"delay":30,"duration":1,"life":10,"size":[50,50,50]}]}}"#).expect("a made-up move");
        let warm = warm_sprites(&made, Vec3::new(1., 2., 3.));
        let mut parts: Vec<usize> = warm.iter().map(|s| s.emitter).collect();
        parts.sort_unstable();
        assert_eq!(parts, [0, 1], "one of each, the later one too");
        assert!(warm.iter().all(|s| s.pos == [1., 2., 3.] && s.size.iter().all(|v| v.abs() <= 0.001) && s.rgba[3] == 1.));
    }

    #[test]
    fn jump_kick_s_foot_is_among_the_models_warmed() {
        let made = made_move::Made::parse(r#"{"format":1,"move":{"rate":60,"end":133,"steps":[{"at":25,"to":84,"do":"model","handle":11,"file":"ew026_foot_u.gfbmdl"}]},
            "files":{},"models":{"ew026_foot_u.gfbmdl":"models/ew026_foot_u.glb"}}"#).expect("a made-up move");
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()));
        app.init_asset::<Scene>().init_resource::<HeldModels>().add_systems(Update, warm_models);
        // (as `move_look::hold_look_files` fills it from the moves of those in the battle)
        for file in made.files_drawn().1 {
            app.world_mut().resource_mut::<HeldModels>().0.insert(file.to_string(), made.looks(file));
        }
        app.update();
        app.update();
        let mut warm = app.world_mut().query_filtered::<&MadeModel, With<WarmModel>>();
        assert!(warm.iter(app.world()).any(|m| m.file == "models/ew026_foot_u.glb"), "the foot is warmed");
    }

    #[test]
    fn a_model_before_the_lens_stands_ahead_of_the_camera() {
        let camera = Transform::from_xyz(3., 2., 5.).looking_at(Vec3::new(3., 2., 0.), Vec3::Y);
        let fang = || made_move::Model { handle: 9, file: "t".into(), pos: [0., 0., 0.1], rot: [0., std::f32::consts::PI, 0.], scale: [1.; 3], clip: 0, secs: None, light: None, lens: true };
        assert!(model_place(&fang(), &camera, SCREEN_LENS).translation.distance(Vec3::new(3., 2., 4.9)) < 1e-4);
        assert_eq!(model_place(&made_move::Model { lens: false, ..fang() }, &camera, SCREEN_LENS).translation, Vec3::new(0., 0., 0.1));
    }

    use bevy::ecs::world::World;

    /// BUG-5e1a7c62: PSYBEAM's view cut from the battle's own view and the line that says which view it got read a second one: the
    /// game ended. The lines of the log are on here, as in a player's game.
    #[test]
    fn a_cut_from_the_battle_s_own_view_is_taken_to_its_end_as_one_between_two_shots_is() {
        let own = Stand { feet: Vec3::ZERO, height: 1., radius: 0.4 };
        let view = |x: f32| View { eye: Vec3::new(x, 1., 4.), look: Vec3::new(0., 0.5, 0.), lens: 30. };
        for from_home in [true, false] {
            let clip = judged(from_home, view(1.), view(0.));
            let taken = bevy::log::tracing::subscriber::with_default(bevy::log::tracing_subscriber::registry(), || {
                cut_taken(clip, None, own, [own, own], &[], &[own], &battle_sight::Sight::default(), 0., Vec3::Y * 0.5, [Vec3::ZERO; 2], 0.)
            });
            assert_eq!(taken, Taken::Stands, "from home: {from_home}");
        }
    }

    #[test]
    fn a_step_to_the_foe_from_the_battles_own_view_is_judged_by_where_it_ends() {
        let stand = |z: f32, height: f32, radius: f32| Stand { feet: Vec3::new(0., 0., z), height, radius };
        let (user, foe) = (stand(2., 1.8, 1.), stand(-2., 0.9, 0.4));
        // Home behind the user; the file's shot past him, on the foe.
        let home = View { eye: Vec3::new(1.2, 1.6, 6.), look: Vec3::new(0., 0.6, -1.), lens: 42. };
        let shot = View { eye: Vec3::new(1., 1., 0.3), look: Vec3::new(0., 0.4, -2.), lens: 34.5 };
        let open = battle_sight::Sight::new(Vec::new(), Vec3::ZERO);
        let clear = |clip: &[View]| clip.iter().all(|v| !battle_sight::crowded(*v, foe, &[user], battle_sight::CROWD)) && open.shot(clip, &[foe], &[user, foe], 0.);
        let take = |clip: &[View]| battle_sight::taken(clip, None, foe.feet + Vec3::Y * 0.45, clear, clear);
        assert_ne!(take(&[home, shot]), Taken::Stands, "the user fills the view the step starts from");
        assert_eq!(take(&judged(true, home, shot)), Taken::Stands);
        assert_eq!(judged(false, home, shot).len(), 2, "a cut between two of the file's own is judged whole");
    }

    #[test]
    fn a_step_whose_end_sees_nothing_is_refused_from_the_battles_own_view_too() {
        let foe = Stand { feet: Vec3::new(0., 0., -2.), height: 0.9, radius: 0.4 };
        let shot = View { eye: Vec3::new(1., 1., 0.3), look: Vec3::new(0., 0.4, -2.), lens: 34.5 };
        let home = View { eye: Vec3::new(1.2, 1.6, 6.), look: Vec3::new(0., 0.6, -1.), lens: 42. };
        // A wall between the file's eye and the foe.
        let at = |x: f32, y: f32| [x, y, -0.8];
        let wall = [[at(-4., 0.), at(4., 0.), at(4., 3.)], [at(-4., 0.), at(4., 3.), at(-4., 3.)]];
        let sight = battle_sight::Sight::new(wall, Vec3::ZERO);
        let clear = |clip: &[View]| sight.shot(clip, &[foe], &[foe], 0.);
        assert_ne!(battle_sight::taken(&judged(true, home, shot), None, foe.feet + Vec3::Y * 0.45, clear, clear), Taken::Stands);
    }

    #[test]
    fn a_moves_model_is_not_drawn_ahead_of_its_own_movement() {
        let mut world = World::new();
        world.init_resource::<Assets<Glow>>();
        world.init_resource::<Assets<AnimationClip>>();
        let handle = world.resource_mut::<Assets<AnimationClip>>().reserve_handle();
        let (graph, node) = AnimationGraph::from_clip(handle.clone());
        let mut graphs = Assets::<AnimationGraph>::default();
        let clip = Some((graphs.add(graph), node, handle.clone()));
        let root = world.spawn(MadeModel { handle: 0, file: String::new(), motion: 0, clip, secs: 0., looks: HashMap::new(), ahead: false }).id();
        world.run_system_once(pose).expect("it runs");
        assert_eq!(world.get::<Visibility>(root), Some(&Visibility::Hidden), "its movement is not read yet");
        world.resource_mut::<Assets<AnimationClip>>().insert(&handle, AnimationClip::default()).expect("the clip");
        world.spawn(ChildOf(root));
        world.run_system_once(pose).expect("it runs");
        assert_eq!(world.get::<Visibility>(root), Some(&Visibility::Inherited));
    }

    /// BUG-5e1a7c13: at its first use EARTHQUAKE's floor was in the world and drawn by nothing, its own material not yet prepared (its
    /// pictures still being read), and the arena had already left: blue sky for the whole move. A made-up model of one part.
    #[test]
    fn a_stages_part_counts_once_its_own_drawing_and_pictures_are_in_hand() {
        let mut world = World::new();
        world.init_resource::<Assets<Glow>>();
        world.init_resource::<Assets<Image>>();
        let mut with_server = App::new();
        with_server.add_plugins((MinimalPlugins, AssetPlugin::default()));
        world.insert_resource(with_server.world().resource::<AssetServer>().clone());      // nothing was asked of it: it knows no picture
        let looks = HashMap::from([("top".to_string(), Look::default())]);
        let root = world.spawn_empty().id();
        let part = world.spawn((ChildOf(root), GltfMaterialName("top".into()), MeshMaterial3d::<StandardMaterial>(Handle::default()))).id();
        let ask = |world: &mut World| {
            let looks = looks.clone();
            world.run_system_once(move |children: Query<&Children>, awaiting: Awaiting, own: Query<&MeshMaterial3d<Glow>>, glows: Res<Assets<Glow>>, images: Res<Assets<Image>>, server: Res<AssetServer>| {
                dressed(root, &looks, &children, &awaiting, &own, &glows, &images, &server)
            })
            .expect("it runs")
        };
        assert!(!ask(&mut world), "it still waits for its own material");
        let picture = world.resource::<Assets<Image>>().reserve_handle();
        let glow = world.resource_mut::<Assets<Glow>>().add(Glow { through: false, glowing: Glowing::default(), picture: Some(picture.clone()), shade_table: None, glint_table: None, gloss: None, alpha: AlphaMode::Opaque });
        world.entity_mut(part).remove::<MeshMaterial3d<StandardMaterial>>().insert((MeshMaterial3d(glow), LgSeen));
        assert!(!ask(&mut world), "its picture is not read");
        world.resource_mut::<Assets<Image>>().insert(&picture, Image::default()).expect("the picture comes");
        assert!(ask(&mut world));
    }

    /// BUG-5e1a7c4a: SUPERPOWER's ground ring was missing at its first use and there at the second: the parts were drawn ahead
    /// only for the moves the two on the field hold. The move in hand goes first, and its look waits for its parts.
    #[test]
    fn the_move_in_hand_has_its_parts_drawn_first_and_is_waited_for() {
        let (tackle, power) = ("MOVE_TACKLE".to_string(), "MOVE_SUPERPOWER".to_string());
        let mut done = std::collections::HashSet::new();
        assert_eq!(warm_order([(&power, false)].into_iter(), [(&tackle, false)].into_iter(), &done).next(), Some((&power, false)), "the move in hand, though neither holds it");
        done.insert((power.clone(), false));
        assert_eq!(warm_order([(&power, false)].into_iter(), [(&tackle, false)].into_iter(), &done).next(), Some((&tackle, false)), "then theirs");
        let mut held = HeldModels::default();
        assert!(parts_wanting(&held, "MOVE_SUPERPOWER", false), "not yet drawn: the look waits");
        held.2.insert((power.clone(), false));
        assert!(!parts_wanting(&held, "MOVE_SUPERPOWER", false));
        assert!(parts_wanting(&held, "MOVE_SUPERPOWER", true), "its charge is a look of its own");
    }

    /// BUG-5e1a7c13, seen wrong on #2159: a picture of a .glb is made the render world's alone as it lands, and the extract takes it out of
    /// `Assets<Image>` (gpu_uploads.rs): asked whether it is "in" there, it never is, and the arena stayed for the whole of EARTHQUAKE.
    #[test]
    fn a_picture_the_render_world_has_taken_is_in_hand() {
        let dir = std::env::temp_dir().join(format!("fr3d-stage-picture-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a folder");
        // a PNG of one white pixel
        std::fs::write(dir.join("one.png"), [137u8, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0, 31, 21, 196, 137, 0, 0, 0, 13, 73, 68, 65, 84, 120, 156, 99, 248, 255, 255, 255, 127, 0, 9, 251, 3, 253, 42, 134, 227, 138, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130]).expect("the picture");
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin { file_path: dir.to_string_lossy().into_owned(), ..default() }, bevy::image::ImagePlugin::default()));
        app.init_asset::<Glow>();
        app.register_asset_loader(bevy::image::ImageLoader::new(bevy::image::CompressedImageFormats::NONE));      // the renderer's to add, and none runs here: without it the picture stays Loading
        app.finish();
        app.cleanup();
        let picture: Handle<Image> = app.world().resource::<AssetServer>().load("one.png");
        for _ in 0..30000 {
            if app.world().resource::<Assets<Image>>().contains(&picture) { break; }
            app.update();
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let state = format!("{:?}", app.world().resource::<AssetServer>().get_load_state(picture.id().untyped()));
        assert!(app.world_mut().resource_mut::<Assets<Image>>().remove(&picture).is_some(), "what the extract does to it: {state}");
        let looks = HashMap::from([("top".to_string(), Look::default())]);
        let glow = app.world_mut().resource_mut::<Assets<Glow>>().add(Glow { through: false, glowing: Glowing::default(), picture: Some(picture), shade_table: None, glint_table: None, gloss: None, alpha: AlphaMode::Opaque });
        let root = app.world_mut().spawn_empty().id();
        app.world_mut().spawn((ChildOf(root), GltfMaterialName("top".into()), MeshMaterial3d(glow), LgSeen));
        let in_hand = app.world_mut().run_system_once(move |children: Query<&Children>, awaiting: Awaiting, own: Query<&MeshMaterial3d<Glow>>, glows: Res<Assets<Glow>>, images: Res<Assets<Image>>, server: Res<AssetServer>| {
            dressed(root, &looks, &children, &awaiting, &own, &glows, &images, &server)
        })
        .expect("it runs");
        let _ = std::fs::remove_dir_all(&dir);
        assert!(in_hand);
    }

    /// BUG-5e1a7c13, EARTHQUAKE: the floor model's black dome stood over the lawn, trees and trainer for the pictures the stage
    /// waited to be drawn. Until the arena has left, its models are drawn too small to be seen, ahead of the eye, so their drawing
    /// is made ready; then both change in one picture.
    #[test]
    fn a_moves_own_stage_is_not_seen_until_the_arena_has_left() {
        let camera = Transform::from_xyz(3., 2., 5.).looking_at(Vec3::new(0., 1., 0.), Vec3::Y);
        let place = Transform::from_xyz(1., 0., 2.).with_scale(Vec3::splat(1.3));
        assert_eq!(until_the_arena_leaves(place, true, true, &camera), place);
        assert_eq!(until_the_arena_leaves(place, false, false, &camera), place, "no ground of its own: seen as ever");
        let unseen = until_the_arena_leaves(place, true, false, &camera);
        assert!((unseen.scale * 1000.).max_element() < 0.1, "{:?}", unseen.scale);
        assert!((unseen.translation - camera.translation).normalize().dot(*camera.forward()) > 0.999, "in the view, where it is made ready");
    }

    /// design/earthquake-dark-hold-1231.md C: a stage that cannot be made whole lets the arena go 0.5 s of the move's own clock after
    /// the hide, however many pictures that is (EARTHQUAKE hid at step 20 of 60 a second; BULLDOZE at 6 of 30).
    #[test]
    fn a_stage_that_never_stands_lets_the_arena_go_after_half_a_second_of_the_move() {
        for (rate, hide, stays, goes) in [(60, 20, 49., 50.), (30, 6, 20., 21.)] {
            let m = made_move::Made::parse(&format!(r#"{{"format":1,"move":{{"rate":{rate},"end":90,"steps":[{{"at":{hide},"to":{hide},"do":"background","visible":0}}]}},"files":{{}}}}"#)).expect("the made-up move reads");
            let mut held = None;
            assert!(!arena_leaves(true, false, m.secs_since_the_hide(stays), &mut held, 1), "{rate}");
            assert!(arena_leaves(true, false, m.secs_since_the_hide(goes), &mut held, 1), "{rate}");
            assert!(!arena_leaves(false, false, m.secs_since_the_hide(goes), &mut held, 1), "the file brings the arena back");
            assert!(!arena_leaves(true, false, 0., &mut held, 2), "the next look waits again");
        }
    }

    /// BUG-c6de142b: the arena left as soon as the file hid it, some pictures ahead of the move's own floor, and the bare blue sky
    /// showed with both Pokemon in it. It stays until the stage's models are in the world; once gone, a part that comes later does
    /// not bring it back, and the next look begins again.
    /// BUG-5e1a7c35: Unity turns a mesh aligned to its velocity so that its own forward lies along the flight, its start turn inside.
    #[test]
    fn a_mesh_of_a_way_is_turned_along_it() {
        let turned = |stands: &str, way: Option<[f32; 3]>| stood(stands, Quat::IDENTITY, Quat::IDENTITY, way) * Vec3::Z;
        for way in [Vec3::X, -Vec3::X, Vec3::Z, -Vec3::Z] {
            assert!(turned("way", Some(way.to_array())).distance(way) < 1e-4, "{way}");
            assert!((stood("way", Quat::IDENTITY, Quat::IDENTITY, Some(way.to_array())) * Vec3::Y).distance(Vec3::Y) < 1e-4, "upright: {way}");
        }
        assert_eq!(turned("", Some([1., 0., 0.])), Vec3::Z);
        assert_eq!(turned("way", None), Vec3::Z, "no way known: as its turn says");
    }

    #[test]
    fn the_arena_stays_until_the_moves_stage_can_stand() {
        let mut held = None;
        assert!(!arena_leaves(true, false, 0., &mut held, 1), "the floor is not there yet");
        assert!(arena_leaves(true, true, 0., &mut held, 1), "it is");
        assert!(arena_leaves(true, false, 0., &mut held, 1), "a part that comes later");
        assert!(!arena_leaves(false, true, 0., &mut held, 1), "the file brings the arena back");
        assert!(!arena_leaves(true, false, 0., &mut held, 2), "the next look waits again");
    }

    /// EARTHQUAKE still began with five pictures of bare blue: the floor's meshes were in the world and not yet on the screen (its
    /// pipeline and pictures on their way to the card). The stage counts as standing once the render side has them.
    #[test]
    fn a_moves_stage_stands_once_it_is_drawn_and_not_merely_in() {
        let mut since = None;
        let mut card = GpuUploads { render_side: true, extracts: 10, ..Default::default() };
        assert!(!stage_drawn(false, true, &mut since, card), "not in the world");
        assert!(!stage_drawn(true, true, &mut since, card), "in this picture: not on the card yet");
        card.extracts = 12;
        assert!(!stage_drawn(true, false, &mut since, card), "a pipeline is still being built");
        card.unprepared = 1;
        assert!(!stage_drawn(true, true, &mut since, card), "a picture of its own is still on its way");
        card.unprepared = 0;
        assert!(stage_drawn(true, true, &mut since, card), "drawn");
        assert!(!stage_drawn(false, true, &mut since, card), "gone: the next look counts again");
        assert_eq!(since, None);
    }

    /// BUG-5e1a7ca0: HYPER BEAM's shot of the foe stands 1.7 degrees off the line between the two, and the turn for room put the eye
    /// across it: the beam came in from the other side. A turned shot stays on the side its file puts it on.
    #[test]
    fn a_shot_turned_for_room_stays_on_its_side() {
        let own = Stand { feet: Vec3::ZERO, height: 1.9, radius: 1.3 };
        let view = View { eye: Vec3::new(-0.15, 2.5, 5.), look: Vec3::new(0., 1.9, 0.), lens: 34.5 };
        let about = Vec3::Y * 0.95;
        let between = Stand { feet: Vec3::new(-0.075, 0., 2.5), height: 1.9, radius: 0.15 };
        let take = |line: [Vec3; 2]| cut_taken(vec![view], None, own, [own, own], &[between], &[own, between], &battle_sight::Sight::default(), 0., about, line, 0.);
        assert_eq!(take([Vec3::new(0., 0., 6.), Vec3::ZERO]), Taken::Turned(-8.));
        assert_eq!(take([Vec3::ZERO; 2]), Taken::Turned(8.), "no line: the smallest turn, either way");
    }

    /// BUG-5e1a7cb3 (design/fire-blast-cross-1231.md): FIRE BLAST's file hides its user at 90 and puts the eye where he stands. Counted
    /// there, he turned the shots of the burst (90) and of the cross (94) 48 and 40 degrees aside, and both looked half as wide.
    #[test]
    fn fire_blast_s_shots_stand_where_its_hidden_user_stood() {
        use super::super::battle_stage::Own;
        let (user, foe) = (Stand { feet: Vec3::new(0., 0., 1.6), height: 3.1, radius: 1.1 }, Stand { feet: Vec3::new(0., 0., -3.8), height: 2.2, radius: 1.1 });
        let bodies = [(Some(0), user), (Some(1), foe)];
        let owns = [Own { radius: 1.1, height: 3.1, trainer: None }, Own { radius: 1.1, height: 2.2, trainer: None }];
        for eye in [Vec3::new(1.1, 1.6, 1.5), Vec3::new(2.2, 1.6, 3.7)] {
            let view = View { eye, look: Vec3::new(0., 1.3, -2.9), lens: 34.5 };
            let take = |user_seen: bool| {
                let here = carried_off(&bodies, &owns, [0, 1], [[0.; 3]; 2], |b, t| hidden_from_shot(b, t, [0, 1], [1, 1], [false; 2], [user_seen, true], true));
                let others: Vec<Stand> = here.iter().filter(|(n, _)| *n != Some(1)).map(|(_, s)| *s).collect();
                let all: Vec<Stand> = here.iter().map(|(_, s)| *s).collect();
                cut_taken(vec![view], None, foe, [foe, foe], &others, &all, &battle_sight::Sight::default(), 0., foe.feet + Vec3::Y * 1.1, [user.feet, foe.feet], 90.)
            };
            assert_eq!(take(false), Taken::Stands, "hidden by the file, nobody: eye {eye}");
            assert_ne!(take(true), Taken::Stands, "in view he refuses it: eye {eye}");
        }
    }

    /// BUG-5e1a7bb2 (design/own-shot-refused-design-1231.md): a close-up does not hold its subject whole, and every turned view then
    /// counted the subject against itself: SKY ATTACK's charge fell to the home view. It takes the smallest turn that clears the
    /// other body; a body across every turn still sends it home.
    #[test]
    fn a_close_up_refused_as_it_stands_is_turned_not_sent_home() {
        let own = Stand { feet: Vec3::ZERO, height: 1.9, radius: 1.3 };
        let view = View { eye: Vec3::new(0., 2.5, 5.), look: Vec3::new(0., 1.9, 0.), lens: 34.5 };
        let about = Vec3::Y * 0.95;
        assert!(!battle_sight::holds_whole(view, own) && battle_sight::share(view, own.feet, own.radius, own.height) > battle_sight::CROWD, "a close-up");
        let take = |others: &[Stand]| cut_taken(vec![view], None, own, [own, own], others, &[&[own], others].concat(), &battle_sight::Sight::default(), 0., about, [Vec3::ZERO; 2], 0.);
        let between = Stand { feet: Vec3::new(0., 0., 2.5), height: 1.9, radius: 0.15 };
        assert_eq!(take(&[between]), Taken::Turned(8.));
        let every: Vec<Stand> = battle_sight::turns().map(|d| Stand { feet: battle_sight::turned(&[view], about, d)[0].eye * Vec3::new(0.5, 0., 0.5), ..between }).collect();
        assert_eq!(take(&every), Taken::Home, "another body still refuses it");
    }

    /// BUG-5e1a7c38: WATERFALL carries its user under the foe, and GYARADOS was still counted on its battle spot: the file's shot was
    /// refused and the eye glided home. A body as posed already holds the move's lift in its height (PIDGEOT, 8.1 m high in FLY), so
    /// a carried one is its own size where it is. A person the file hides is nobody to the shot.
    #[test]
    fn a_body_the_move_has_carried_off_is_counted_where_it_is() {
        use super::super::battle_stage::Own;
        let stand = |x: f32, z: f32, height: f32, radius: f32| Stand { feet: Vec3::new(x, 0., z), height, radius };
        let own = |radius: f32, height: f32, trainer: Option<usize>| Own { radius, height, trainer };
        let (user, foe, person, watcher) = (stand(0., 2.5, 8.1, 3.), stand(0., -2., 0.9, 0.4), stand(0., -4., 1.7, 0.3), stand(6., 6., 1.7, 0.3));
        let bodies = [(Some(1), user), (Some(0), foe), (None, person), (None, watcher)];
        let owns = [own(1.2, 2.1, None), own(0.4, 0.9, None), own(0.3, 1.7, Some(1)), own(0.3, 1.7, None)];
        let got = carried_off(&bodies, &owns, [1, 0], [[0., 6., 0.], [0.; 3]], |_, t| t == Some(1));
        assert_eq!(got.iter().map(|(n, s)| (*n, s.feet, s.height, s.radius)).collect::<Vec<_>>(),
            [(Some(1), Vec3::new(0., 6., 2.5), 2.1, 1.2), (Some(0), foe.feet, 0.9, 0.4), (None, watcher.feet, 1.7, 0.3)]);
        assert_eq!(carried_off(&bodies, &owns, [1, 0], [[0.; 3]; 2], |_, _| false).len(), 4, "a person in view is somebody");
        // BUG-5e1a7bb2: a hidden foe is nobody to a shot by the user; a hidden user stays for a shot by himself; a foe in view counts.
        let out = |b: usize, named: [usize; 2], visible: [bool; 2], others: bool| hidden_from_shot(Some(b), None, [1, 0], named, [false; 2], visible, others);
        assert!(out(0, [1, 1], [true, false], true));
        assert!(!out(1, [1, 1], [false, true], true));
        assert!(!out(0, [1, 1], [true, true], true));
        assert!(out(2, [1, 1], [true, true], false) && !out(2, [1, 1], [true, true], true), "a third Pokemon, by the file's word on the others");
    }
}

/// A mesh particle's mesh for the renderer; it is lit by nothing, its normals serve the fade by the view angle.
/// Every made part's mesh holds the same things by point (place, normal, picture point and colour), so all of them are drawn by
/// the pipelines a move's first cards have built: Bevy draws nothing of a part until its pipeline stands.
fn card_mesh() -> Mesh {
    let mut card = Mesh::from(Rectangle::new(1., 1.)).with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1.0_f32; 4]; 4]);
    if let Some(at) = card.attribute(Mesh::ATTRIBUTE_UV_0).cloned() {
        card.insert_attribute(Mesh::ATTRIBUTE_UV_1, at);
    }
    card
}

fn particle_mesh(data: &made_move::MeshData) -> Mesh {
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, data.pos.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, data.uv.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, if data.uv2.len() == data.pos.len() { data.uv2.clone() } else { data.uv.clone() })
        .with_inserted_indices(Indices::U32(data.tris.clone()));
    mesh.compute_smooth_normals();
    // (a file that gives no alpha by point, or not one for every point: whole)
    let own = data.alpha.len() == data.pos.len();
    let coloured = data.colour.len() == data.pos.len();
    let colours: Vec<[f32; 4]> = (0..data.pos.len()).map(|i| {
        let [r, g, b] = if coloured { data.colour[i] } else { [1.; 3] };
        [r, g, b, if own { data.alpha[i] } else { 1. }]
    }).collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colours);
    mesh
}

/// Which way a ribbon's cross-piece runs, for the way it flies and the way the eye looks.
fn ribbon_side(way: Vec3, eye: Vec3) -> Vec3 {
    // Let's Go's stripe program: n the vector each point carries (up: a reading, the file does not say it), and two angles to the eye.
    let (d, e, n) = (way.normalize_or_zero(), eye.normalize_or_zero(), Vec3::Y);
    let (p, q) = (d.cross(n), d.cross(e));
    let turns = |dot: f32| dot.abs().min(1.).acos() * std::f32::consts::FRAC_2_PI;
    let (a, b) = (turns(p.dot(q)), turns(d.dot(e)));
    (n * (a + b) + p * (2. - a - b)).normalize_or_zero()
}

/// A strip's picture coordinates scaled about the picture's middle (`scale`: of its u and of its v).
fn scale_picture(mesh: &mut Mesh, scale: [f32; 2]) {
    if let Some(bevy::mesh::VertexAttributeValues::Float32x2(uv)) = mesh.attribute_mut(Mesh::ATTRIBUTE_UV_0) {
        uv.iter_mut().for_each(|at| *at = std::array::from_fn(|k| 0.5 + (at[k] - 0.5) * scale[k]));
    }
}

/// A trail's strip about its first point, each cross-piece its width wide: a ribbon by its own formula, any other turned to the eye
/// (`back`: toward it). `across`: the picture's u runs from side to side and its v from head to tail; `from_tail`: the picture's
/// long way starts at the tail.
fn strip_mesh(s: &made_move::Sprite, back: Vec3, across: bool, ribbon: bool, from_tail: bool) -> Mesh {
    let head = Vec3::from(s.pos);
    let points: Vec<Vec3> = s.strip.iter().map(|p| Vec3::from(p.0) - head).collect();
    let (mut at, mut uv, mut colours, mut tris) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (i, point) in points.iter().enumerate() {
        let way = points[(i + 1).min(points.len() - 1)] - points[i.saturating_sub(1)];
        // `way` runs head to tail; a ribbon's formula takes the way it flies, and the way the eye looks.
        let side = if ribbon { ribbon_side(-way, -back) } else { way.cross(back).normalize_or_zero() } * (s.strip_wide.get(i).copied().unwrap_or(s.size[0]) / 2.);
        let along = i as f32 / (points.len().max(2) - 1) as f32;
        let [r, g, b, a] = s.strip[i].1;
        let lit = |v: f32| if s.screen { v.powf(2.2) } else { v };
        for (edge, v) in [(*point + side, 0.), (*point - side, 1.)] {
            at.push(edge.to_array());
            let laid = if from_tail { 1. - along } else { along };
            uv.push(if across { [v, laid] } else { [laid, v] });
            colours.push([lit(r), lit(g), lit(b), a.min(1.)]);
        }
        if i + 1 < points.len() {
            let base = 2 * i as u32;
            tris.extend([base, base + 1, base + 2, base + 2, base + 1, base + 3]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
        .with_inserted_indices(Indices::U32(tris))
}

/// Holds each effect model's own animation at its step's moment: the players come with the scene, a few frames after it.
pub(super) fn pose(
    mut c: Commands,
    models_up: Query<(Entity, &MadeModel)>,
    children: Query<&Children>,
    culled: Query<(), (With<Mesh3d>, Without<bevy::camera::visibility::NoFrustumCulling>)>,
    mut players: Query<(&mut AnimationPlayer, Option<&AnimationGraphHandle>)>,
    faded: Query<(&MeshMaterial3d<Glow>, &Faded)>,
    mut glows: ResMut<Assets<Glow>>,
    clips: Res<Assets<AnimationClip>>,
) {
    for (root, model) in &models_up {
        // Bevy drops a mesh by the box of its stored points, and a skinned one's are where it rests, not where its bones carry it:
        // CELEBRATE's box, written 3 m over its place, fell to the ground and was never drawn (BUG-b2c8d680).
        for part in children.iter_descendants(root).filter(|part| culled.contains(*part)) {
            c.entity(part).try_insert(bevy::camera::visibility::NoFrustumCulling);
        }
        for part in children.iter_descendants(root) {
            let Ok((worn, fade)) = faded.get(part) else { continue };
            if let Some(mut glow) = glows.get_mut(&worn.0) {
                glow.glowing.colour.w = fade.1 * fade.0.alpha_at(model.secs);
            }
        }
        if model.ahead {
            c.entity(root).try_insert(Visibility::Hidden);
        }
        let Some((graph, node, clip)) = &model.clip else { continue };
        // Never drawn without its movement: unposed, VINE WHIP's vine was a stiff stick (BUG-5e1a7b7e).
        // Nor ahead of its nodes, which the scene brings after the pass that spawned it: this pass poses them as it shows them.
        let posed = clips.contains(clip) && children.iter_descendants(root).next().is_some();
        c.entity(root).try_insert(if posed && !model.ahead { Visibility::Inherited } else { Visibility::Hidden });
        let secs = within(model.secs, clips.get(clip).map(|c| c.duration()));
        for part in children.iter_descendants(root) {
            let Ok((mut player, worn)) = players.get_mut(part) else { continue };
            if worn.is_none_or(|w| w.0 != *graph) {
                c.entity(part).try_insert(AnimationGraphHandle(graph.clone()));
                player.stop_all();
            }
            // Past its end it holds its last pose.
            let active = player.play(*node);
            active.set_speed(0.);
            active.seek_to(secs);
        }
    }
}

/// A moment of a clip that does not run past it: a player held at speed 0 is wrapped by Bevy to the start when it is sought beyond the
/// end (CELEBRATE's box stood closed again after it had opened), so the last moment is just short of it.
fn within(secs: f32, duration: Option<f32>) -> f32 {
    duration.map_or(secs, |d| secs.min(d - 1e-4))
}

/// A colour's step, by which a material is keyed: even steps of its value ON THE SCREEN, 64 to the unit. Let's Go's colours are
/// light and go through the screen's curve; Diamond's are screen values already. Sixteenths of light turned a dark warm brown
/// (0.048, 0.038, 0.021) into an olive with no blue (BUG-b2c8d680).
fn keyed(v: f32, screen: bool) -> u16 {
    let v = v.clamp(0., 15.);
    let seen = if screen { v } else { Srgba::from(LinearRgba::rgb(v, 0., 0.)).red };
    (seen * 64.).round() as u16
}

/// The colour a step holds, in the value it was given in.
fn unkeyed(step: u16, screen: bool) -> f32 {
    let seen = f32::from(step) / 64.;
    if screen { seen } else { LinearRgba::from(Srgba::rgb(seen, 0., 0.)).red }
}

/// A step's colour and its alpha (sixteenths).
fn held_colour([r, g, b, a]: [u16; 4], screen: bool) -> [f32; 4] {
    [unkeyed(r, screen), unkeyed(g, screen), unkeyed(b, screen), f32::from(a) / 16.]
}

/// What one of the own materials is made from.
type TwoState = (String, [u32; 2], [u16; 4], [u16; 3], Blend, Combine, bool, u8, [u8; 2], [i16; 15], u8, (u16, Option<[u32; 2]>, Option<[[u32; 4]; 3]>, Option<(String, Option<String>)>, [i16; 2], bool, bool, u32, Option<[u32; 5]>, (bool, bool)));

/// The materials made so far in this battle, by picture, cell, colour in sixteenths and how it is laid on.
#[derive(Default)]
pub(super) struct Made {
    quad: Option<Handle<Mesh>>,
    /// The meshes of mesh particles, by particle file and emitter.
    meshes: HashMap<(String, usize), Handle<Mesh>>,
    materials: HashMap<(String, u32, [u16; 4], Blend), Handle<StandardMaterial>>,
    two: HashMap<TwoState, Handle<TwoColour>>,
    /// The materials of the parts ordered from their file's place: one for each particle, rewritten as it moves.
    ordered: HashMap<(String, usize, usize), (TwoState, i32, Handle<TwoColour>)>,
    bends: HashMap<BendState, Handle<Bend>>,
}

/// How a made move's picture is read from its file (`linear`: its stored values as they are).
pub(super) fn picture_settings(linear: bool, s: &mut ImageLoaderSettings) {
    s.is_srgb = !linear;
    // The game's loader reads a picture without a sampler of its own as nearest (its pixel art): these are smooth pictures.
    s.sampler = bevy::image::ImageSampler::linear();
}

/// A picture a model's program samples, lying past its edge as `wrap` says; its values as stored: the program does its own sums on them.
pub(super) fn program_picture(server: &AssetServer, file: &str, wrap: [u8; 2], screen: bool) -> Handle<Image> {
    server.load_with_settings(format!("letsgo_effects/{file}"), move |s: &mut ImageLoaderSettings| program_settings(wrap, screen, s))
}

/// As stored, or, for one stored as screen values (`screen`), read as light.
fn program_settings(wrap: [u8; 2], screen: bool, s: &mut ImageLoaderSettings) {
    picture_settings(!screen, s);
    let mode = |w: u8| match w {
        0 => bevy::image::ImageAddressMode::Repeat,
        1 => bevy::image::ImageAddressMode::ClampToEdge,
        _ => bevy::image::ImageAddressMode::MirrorRepeat,
    };
    s.sampler = bevy::image::ImageSampler::Descriptor(bevy::image::ImageSamplerDescriptor { address_mode_u: mode(wrap[0]), address_mode_v: mode(wrap[1]), ..bevy::image::ImageSamplerDescriptor::linear() });
}

/// The mark of a light's table in the kit's list: let go with the battle's others, and never widened as a grey picture.
pub(super) const TABLE_MARK: &str = "table:";

/// A made move's picture, in the kit's own list, so a grey picture is widened and it is let go with the battle's others.
pub(super) fn image_of(kit: &mut Kit, server: &AssetServer, root: &str, picture: &made_move::Picture) -> Handle<Image> {
    held_as(kit, server, root, picture, "made:")
}

fn held_as(kit: &mut Kit, server: &AssetServer, root: &str, picture: &made_move::Picture, mark: &str) -> Handle<Image> {
    // Its stored values as they are: a mask's, and every picture whose colours are screen values.
    let linear = picture.linear || picture.screen;
    let path = format!("{root}/{}", picture.file);
    kit.external
        .entry(format!("{mark}{path}"))
        .or_insert_with(|| server.load_with_settings(path, move |s: &mut ImageLoaderSettings| picture_settings(linear, s)))
        .clone()
}

/// How far ahead of the lens Brilliant Diamond's screen cards stand: nearer than any Pokemon.
const SCREEN_DEPTH: f32 = 0.3;

/// A card of the screen view (200 cm tall, x right, y up, the middle at 0) as one `depth` metres ahead of a lens of `fov` radians:
/// it fills the same share of the picture at any lens. On a window wider than 16:9 (`aspect`) it grows with the window, so the
/// 16:9 box always covers it.
fn in_view(s: &mut made_move::Sprite, fov: f32, aspect: f32, depth: f32) {
    let by = depth * (fov * 0.5).tan() * (aspect * 9. / 16.).max(1.);
    let place = |p: [f32; 3]| [p[0] * by, p[1] * by, depth];
    s.pos = place(s.pos);
    s.size = s.size.map(|v| v * by);
    s.strip_wide.iter_mut().for_each(|w| *w *= by);
    s.deep *= by;
    s.strip.iter_mut().for_each(|point| point.0 = place(point.0));
}

/// How a particle's quad stands: facing the eye (`eye`: the camera's turn) and turned by its own turn; `flat` in the ground
/// plane; `upright` facing the eye and staying upright; `stretched` with its long side along its flight, rolled about it to the eye (still: up).
/// `pivot` moves it by shares of its size; `quarter` turns the picture's across to run along its length.
/// What is said in the lens's own space (x right, y up, z ahead) put into the world as the camera stands.
fn through_lens(pos: &mut [f32; 3], along: &mut Option<[f32; 3]>, strip: &mut [([f32; 3], [f32; 4])], camera: &Transform) {
    let way = |[x, y, z]: [f32; 3]| camera.rotation * Vec3::new(x, y, -z);
    let place = |p: [f32; 3]| (camera.translation + way(p)).to_array();
    *pos = place(*pos);
    *along = along.map(|a| way(a).to_array());
    strip.iter_mut().for_each(|point| point.0 = place(point.0));
}

/// Let's Go's stand byte 6 (`along`): y the way it flies, x across it (the way crossed with the emitter's upright; flying along
/// that, with its z), z the third. The eye has no say (read from the emitters' own vertex programs). `axes`: the upright and the z
/// (none: the world's y and z).
fn laid_along(way: Vec3, axes: Option<[[f32; 3]; 2]>) -> Quat {
    let [upright, ahead] = axes.map_or([Vec3::Y, Vec3::Z], |a| a.map(Vec3::from));
    let crossed = |with: Vec3| Some(way.cross(with)).filter(|v| v.length() > 1e-3).map(Vec3::normalize);
    let side = crossed(upright).or_else(|| crossed(ahead)).unwrap_or(Vec3::X);
    Quat::from_mat3(&Mat3::from_cols(side, way, side.cross(way)))
}

/// The lens Let's Go draws what a move hangs on the camera through, whatever lens the shot has (radians: 30 degrees, its
/// `Cmn_ScreenPasteCAM.gfbcama`; BUG-5e1a7c57).
const SCREEN_LENS: f32 = 0.523599;

/// What a thing hung on the camera is times across and up under a shot of `lens` (radians).
fn paste_measure(lens: f32) -> f32 {
    (lens * 0.5).tan() / (SCREEN_LENS * 0.5).tan()
}

/// A screen particle's place and size in the lens's own space under a shot of `lens`; a screen card (`view`) keeps its share already.
fn paste(s: &mut made_move::Sprite, lens: f32) {
    if !s.lens || s.view {
        return;
    }
    let k = paste_measure(lens);
    let across = |p: &mut [f32; 3]| (p[0], p[1]) = (p[0] * k, p[1] * k);
    across(&mut s.pos);
    s.along.iter_mut().for_each(across);
    s.strip.iter_mut().for_each(|point| across(&mut point.0));
    s.size = s.size.map(|v| v * k);
    s.strip_wide.iter_mut().for_each(|w| *w *= k);
    s.deep *= k;
}

/// Where an effect model stands: in the world, or before the lens (as `through_lens` puts a screen particle), turned with the camera.
/// A move's own stage (`own_stage`) until the arena has left: too small to be seen, a little ahead of the eye. It is in the view,
/// so its meshes go to the card and its drawing is built (`stage_drawn` waits on both), and its dome does not stand over the arena.
fn until_the_arena_leaves(place: Transform, own_stage: bool, left: bool, camera: &Transform) -> Transform {
    if !own_stage || left {
        return place;
    }
    Transform { translation: camera.translation + camera.forward() * 2., scale: place.scale * 1e-5, ..place }
}

fn model_place(m: &made_move::Model, camera: &Transform, lens: f32) -> Transform {
    let turn = Quat::from_euler(EulerRot::YXZ, m.rot[1], m.rot[0], m.rot[2]);
    let [x, y, z] = m.pos;
    // (one hung on the camera is seen through the screen lens; the scale's two sides are the picture's for a model with no tilt on
    // the lens, only a turn about the view or about its own up by half turns: none of the 566 moves tilts one)
    let k = if m.lens { paste_measure(lens) } else { 1. };
    let (translation, rotation) = match m.lens {
        true => (camera.translation + camera.rotation * Vec3::new(x * k, y * k, -z), camera.rotation * Quat::from_rotation_y(std::f32::consts::PI) * turn),
        false => (Vec3::from(m.pos), turn),
    };
    Transform { translation, rotation, scale: Vec3::from(m.scale) * Vec3::new(k, k, 1.) }
}

fn drawn(draw: &str, pivot: [f32; 3], quarter: bool, s: &made_move::Sprite, eye: Quat) -> Transform {
    let [wide, long] = s.size;
    let back = eye * Vec3::Z;
    // A card told which way it reaches (`particle_length`) lies along that way.
    let draw = if draw == "flat" && s.along.is_some() { "stretched" } else { draw };
    let rotation = match draw {
        "flat" => s.turn3.map_or_else(|| Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2) * Quat::from_rotation_z(s.turn), |[x, y, z]| Quat::from_rotation_y(y) * Quat::from_rotation_x(x) * Quat::from_rotation_z(z)),
        "upright" => Quat::from_rotation_y(back.x.atan2(back.z)) * Quat::from_rotation_z(s.turn),
        "stretched" => {
            // Its long side is its way, and it is rolled about that to face the eye as nearly as it can (the stretched mesh's
            // rule): one flying toward the eye is seen short. Flying straight at the eye, any roll is as good; a still one stands up.
            let (up, front) = match s.along.and_then(|way| Vec3::from(way).try_normalize()) {
                Some(way) => (way, (back - way * way.dot(back)).try_normalize().unwrap_or_else(|| way.any_orthonormal_vector())),
                None => ((Vec3::Y - back * back.y).try_normalize().unwrap_or(eye * Vec3::Y), back),
            };
            Quat::from_mat3(&Mat3::from_cols(up.cross(front), up, front)) * Quat::from_rotation_z(s.turn)
        }
        "along" => match s.along.and_then(|way| Vec3::from(way).try_normalize()) {
            Some(way) => laid_along(way, s.across) * Quat::from_rotation_z(s.turn),
            None => eye * Quat::from_rotation_z(s.turn),
        },
        // In its emitter's own plane: the emitter's turn, not the eye's.
        "own" => emitters_turn(s),
        // Its flight's plane: its normal lies along the way it flies (up kept up), and its turn at birth is laid on that. One that does
        // not move keeps its emitter's plane.
        "heading" => {
            let way = s.along.and_then(|way| Vec3::from(way).try_normalize());
            way.map_or(Quat::IDENTITY, |way| {
                let right = Vec3::Y.cross(way).try_normalize().unwrap_or(Vec3::X);
                Quat::from_mat3(&Mat3::from_cols(right, way.cross(right), way))
            }) * emitters_turn(s)
        }
        _ => eye * Quat::from_rotation_z(s.turn),
    };
    let translation = Vec3::from(s.pos) + rotation * (Vec3::from(pivot) * Vec3::new(wide, long, wide));
    if quarter {
        Transform { translation, rotation: rotation * Quat::from_rotation_z(std::f32::consts::FRAC_PI_2), scale: Vec3::new(long, wide, 1.) }
    } else {
        Transform { translation, rotation, scale: Vec3::new(wide, long, 1.) }
    }
}

/// A card's own turn in the plane it is given: the whole turn at birth, or its roll alone.
fn emitters_turn(s: &made_move::Sprite) -> Quat {
    s.turn3.map_or_else(|| Quat::from_rotation_z(s.turn), |[x, y, z]| Quat::from_rotation_y(y) * Quat::from_rotation_x(x) * Quat::from_rotation_z(z))
}

/// A colour join as the shader takes it: Let's Go's added pictures are not held at 1 before the two colours meet them (3).
fn past_one(join: f32, brilliant: bool) -> f32 {
    if !brilliant && join == 1. { 3. } else { join }
}

/// How a second picture joins the first, as the shader reads it (`Particle::join`): x its alpha, y its colour.
fn joins(second: Option<&made_move::Picture>) -> Vec4 {
    second.map_or(Vec4::ZERO, |p| Vec4::new(p.joined(), p.joined_colour(), 0., 0.))
}

/// Which pictures are read at a mesh's second places, as the shader reads it (`Particle::places`): x the first, y the second.
fn at_second(places: &[u32]) -> Vec4 {
    let read = |slot| f32::from(u8::from(places.contains(&slot)));
    Vec4::new(read(0), read(1), 0., 0.)
}

/// The size and corner of a cell of a picture's sheet, in shares of the picture.
fn cell_of(picture: &made_move::Picture, cell: u32) -> (Vec2, Vec2) {
    let (across, down) = (picture.across.max(1), picture.down.max(1));
    let size = Vec2::new(1. / across as f32, 1. / down as f32);
    (size, Vec2::new((cell % across) as f32, (cell / across % down) as f32) * size)
}

/// The points on the ground under a Pokemon: 0, and Let's Go's 16 (no name of either game's; its moves lay earth and landing
/// dust there and stand a mover on it: DIG's heap, BUG-5e1a7c27).
fn on_ground(node: u32) -> bool {
    node == 0 || node == 16
}

/// The game's numbers for a Pokemon's points are not named: 0 and 16 are taken for the ground under it, 2 for its mouth, any
/// other for its middle.
fn node_height(node: u32) -> f32 {
    match node {
        _ if on_ground(node) => 0.,
        2 => 0.65,
        _ => 0.5,
    }
}

/// The sprite drawn `units` nearer the eye of a camera turned as `camera` is, along its line of view.
fn toward_eye(s: &mut made_move::Sprite, units: f32, camera: Quat) {
    if units == 0. {
        return;
    }
    let by = camera * Vec3::Z * (units * made_move::UNIT);
    let moved = |p: [f32; 3]| (Vec3::from(p) + by).to_array();
    s.pos = moved(s.pos);
    for point in &mut s.strip {
        point.0 = moved(point.0);
    }
}

/// A move's soft card thins where it meets the scene, as a field effect's does.
const MOVES_FADE: bool = true;

/// The particles of a file that stands on one battler's points beside the move's look, or alone: a double's second ball light, the
/// hit's burst.
fn beside(look: Option<&battle_director::Look>, director: &battle_director::Director, screen: &battle_screen::Screen, catalog: &models::Catalog) -> Vec<(Sprite, &'static HashMap<String, Vec<Emitter>>)> {
    let Some((side, made, at)) = look.and_then(|l| made_move::plays(&l.move_id, false).map(|m| (l.side, m, m.frame(0, l.t)))) else { return Vec::new() };
    let key = director.player.kind_on(side, director.directing(), &screen.battle);
    let (height, float) = if catalog.has(&key) { (catalog.height(&key), catalog.float_height(&key)) } else { (HEIGHT_M, 0.) };
    let spot = battle_stage::Layout::of(screen).battler(side);
    let (grown, measure) = (body_beside(height, catalog.battle_drawn(&key)), shot_measure(height, catalog.battle_size(&key), catalog.battle_drawn(&key)));
    made.sprites_stood(at, &made_move::Stood::default().beside([grown; 2]), move |_, node| sized(node, measure).unwrap_or_else(|| anchor_at(hovering(spot, float, node), side, height, node, None))).into_iter().map(|s| (s, &made.files)).collect()
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    mut c: Commands,
    screen: Res<battle_screen::Screen>,
    director: Res<battle_director::Director>,
    catalog: Option<Res<models::Catalog>>,
    mut kit: ResMut<Kit>,
    server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    (mut made, scene_depth, mut held, standing, mut cut, mut move_stage, mut moved): (Local<Made>, Option<Res<super::scene_depth::SceneDepth>>, Local<HeldHead>, Option<Res<battle_stage::StageState>>, Local<Cut<([usize; 2], Option<Shot>, Option<Shot>)>>, ResMut<battle_stage::MoveStage>, Local<CameraKept>),
    mut camera: Single<(&mut Transform, &mut Projection), (With<SceneCamera>, Without<MadeSprite>, Without<MadeTwo>, Without<MadeBend>, Without<MadeModel>)>,
    mut live: Query<(Entity, &mut Transform, &mut MeshMaterial3d<StandardMaterial>, &mut Visibility, &mut Mesh3d), (With<MadeSprite>, Without<MadeTwo>, Without<MadeBend>, Without<InWorld>, Without<WarmPiece>)>,
    // In pairs: a system takes sixteen at most.
    (mut twos, mut bends): (ResMut<Assets<TwoColour>>, ResMut<Assets<Bend>>),
    (mut live_two, mut live_bend): (
        Query<(Entity, &mut Transform, &mut MeshMaterial3d<TwoColour>, &mut Visibility, &mut Mesh3d), (With<MadeTwo>, Without<MadeBend>, Without<InWorld>, Without<WarmPiece>)>,
        Query<(Entity, &mut Transform, &mut MeshMaterial3d<Bend>, &mut Visibility, &mut Mesh3d), (With<MadeBend>, Without<InWorld>, Without<WarmPiece>)>,
    ),
    mut models_up: Query<(Entity, &mut MadeModel, &mut Transform), (Without<MadeSprite>, Without<MadeTwo>, Without<MadeBend>, Without<WarmModel>)>,
    // The models' motions; where things stand and how large their meshes are; those watching whom a move's model has passed through.
    (mut graphs, solid, mut passed): (ResMut<Assets<AnimationGraph>>, Query<(&GlobalTransform, Option<&Aabb>)>, Local<Passed>),
    // The Pokemon, and their models' own points by name.
    (mut pokemon, parts, bones, meshes_up, mut left, pipelines, card, mut in_since, awaiting, own, glows, images): (Query<(Entity, &mut models::Character)>, Query<&Children>, Query<(&Name, &GlobalTransform)>, Query<(), With<Mesh3d>>, Local<Option<u32>>, Option<Res<super::title_gate::PipelinesIdle>>, Option<Res<GpuUploads>>, Local<Option<u64>>, Awaiting, Query<&MeshMaterial3d<Glow>>, Res<Assets<Glow>>, Res<Assets<Image>>),
) {
    move_stage.0 = false;
    if !screen.active {
        made.materials.clear();
        made.two.clear();
        made.ordered.clear();
        made.bends.clear();
        made.meshes.clear();
    }
    let playing = director.player.look.as_ref().filter(|l| screen.active && l.delay <= 0.);
    let playing = playing.and_then(|l| made_move::plays(&l.move_id, l.charging).map(|m| (l, m.seen_by(l.side))));
    let (Some((look, m)), Some(catalog)) = (playing, catalog.as_ref()) else {
        cut.clear();
        passed.0.clear();
        for (_, mut ch) in &mut pokemon {
            if ch.pace != 1. || ch.lean != 0. || ch.veiled {
                (ch.pace, ch.lean, ch.veiled) = (1., 0., false);
            }
        }
        // (the hit's burst goes on where the move's look is over, or is none of that game's)
        let burst = catalog.as_ref().map(|catalog| beside(director.player.burst.as_ref(), &director, &screen, catalog)).unwrap_or_default();
        if burst.is_empty() {
            for e in live.iter().map(|q| q.0).chain(live_two.iter().map(|q| q.0)).chain(live_bend.iter().map(|q| q.0)) {
                c.entity(e).despawn();
            }
        } else {
            lay(&mut c, &mut kit, &server, &mut meshes, &mut materials, (&mut *twos, &mut *bends), &mut made, "letsgo_effects", burst.into_iter(), &camera.0, live.iter_mut(), live_two.iter_mut(), live_bend.iter_mut(), (), (&scene_depth.map(|d| d.0.clone()).unwrap_or_default(), MOVES_FADE, false));
        }
        for e in models_up.iter().map(|q| q.0) {
            c.entity(e).despawn();
        }
        return;
    };
    let layout = battle_stage::Layout::of(&screen);
    let sides = [look.side, if look.at_self { look.side } else { look.target }];
    let heights = sides.map(|b| {
        let key = director.player.kind_on(b, director.directing(), &screen.battle);
        if catalog.has(&key) { catalog.height(&key) } else { HEIGHT_M }
    });
    let floats = sides.map(|b| {
        let key = director.player.kind_on(b, director.directing(), &screen.battle);
        if catalog.has(&key) { catalog.float_height(&key) } else { 0. }
    });
    let battle_sizes = sides.map(|b| catalog.battle_size(&director.player.kind_on(b, director.directing(), &screen.battle)));
    let drawn_over = sides.map(|b| catalog.battle_drawn(&director.player.kind_on(b, director.directing(), &screen.battle)));
    // Beside each point the way its node faces (its own forward in the model's file).
    let mut ways = [[None; 16]; 2];
    let mut who = 0;
    // (the user's own clip for the attack step says which of its shoot locators number 2 is)
    let special = catalog.asks_second_special(&director.player.kind_on(sides[0], director.directing(), &screen.battle), m.attack_number());
    let points = sides.map(|b| {
        let (mut at, mut by_name) = ([None; 16], [false; 16]);
        let mut over = [None; 2];
        let mut second = None;
        if let Some((root, _)) = pokemon.iter().find(|(_, ch)| ch.battle_side() == Some(b) && !ch.is_trainer()) {
            for (name, place) in parts.iter_descendants(root).filter_map(|e| bones.get(e).ok()) {
                for n in take(&mut at, &mut by_name, name.as_str(), place.translation()) {
                    ways[who][n] = Some(place.rotation() * Vec3::Z);
                }
                if name.as_str() == "EffOverHead01" {
                    over = [Some(place.translation()), Some(place.rotation() * Vec3::Z)];
                }
                if name.as_str() == "EffShoot02_01" {
                    second = Some((place.translation(), place.rotation() * Vec3::Z));
                }
            }
        }
        point_two(&mut at, &mut ways[who], m.lets_go(), b == sides[0], special, second);
        over_head_for_4(&mut at, m.lets_go(), over[0]);
        over_head_for_4(&mut ways[who], m.lets_go(), over[1]);
        who += 1;
        at
    });
    let frame = m.frame(look.turn, look.t);
    // A pushed target's body is thrown back from what was put on it (`move_screen` moves it by the same).
    let by = if look.at_self { Vec3::ZERO } else { pushed_by(layout.battler(sides[0]), layout.battler(sides[1]), m.push(&look.move_id, look.turn, frame), heights[1]) };
    let measures: [f32; 2] = std::array::from_fn(|who| shot_measure(heights[who], battle_sizes[who], drawn_over[who]));
    let anchor = |who: usize, node: u32| {
        let who = who.min(1);
        let (ahead, node) = (node & made_move::AHEAD != 0, node & !made_move::AHEAD);
        if let Some(size) = sized(node, measures[who]) {
            return size;
        }
        let own = points[who].get(node as usize).copied().flatten();
        let own = if who == 1 { unpushed(own, by) } else { own };
        let mut at = anchor_at(hovering(layout.battler(sides[who]), floats[who], node), sides[who], heights[who], node, own);
        if let Some(way) = ways[who].get(node as usize).copied().flatten().filter(|_| ahead) {
            at.pos = (Vec3::from(at.pos) + way).to_array();
        }
        at
    };
    // A camera is placed by the points that hold still: one that rode a head's idle motion would sway. A model's own points
    // are taken as they stood at the look's first frame.
    let grown: [f32; 2] = std::array::from_fn(|who| body_beside(heights[who], drawn_over[who]));
    held.placed.grow(grown);
    held.placed.take((look.serial, look.turn), m, frame, anchor);
    held.placed.thrown_for(look.serial, look.turn.into());
    held.hold(look.serial, [points[0], points[1].map(|own| unpushed(own, by))]);
    let still = |who: usize, node: u32| {
        let who = who.min(1);
        let node = node & !made_move::AHEAD;
        if node & made_move::SHOT != 0 {
            return Anchor { pos: [0., measures[who], 0.], yaw: 0. };
        }
        still_at(&held, who, node, hovering(layout.battler(sides[who]), floats[who], node), sides[who], heights[who])
    };
    // The pace and lean of the two Pokemon (the others keep their own), and the trainers out of sight.
    let stage = m.stage(frame, anchor);
    for (entity, mut ch) in &mut pokemon {
        let who = ch.battle_side().and_then(|b| sides.iter().position(|&s| s == b));
        let mut wanted = (who.map_or(1., |w| stage.speed[w]), who.map_or(0., |w| stage.turn[w][0]), ch.trainer_side().is_some_and(|side| (!stage.trainers || !stage.trainer_seen[usize::from(side != sides[0] & 1)]) && !battle_stage::light_refused()));
        // One of those watching whom the move's model passes through (BUG-5e1a7c9a): by what of its models is drawn.
        if ch.stands_by() || ch.stood_for().0 == "person" {
            wanted.2 = passed.away(entity, stage.trainers, || {
                let Ok((stands, _)) = solid.get(entity) else { return false };
                let feet = stands.translation();
                models_up.iter().any(|(model, _, _)| parts.iter_descendants(model).filter_map(|e| solid.get(e).ok()).any(|(at, held)| {
                    let (low, high) = world_box(at, held);
                    passes_through(low, high, feet)
                }))
            });
        }
        if (ch.pace, ch.lean, ch.veiled) != wanted {
            (ch.pace, ch.lean, ch.veiled) = wanted;
        }
    }

    // The camera: the game's own where the move has it, the battle's own (as it stands this frame) where it does not.
    let at = m.camera(frame);
    let (eye, forward) = (camera.0.translation, *camera.0.forward());
    let lens = match &*camera.1 {
        Projection::Perspective(p) => p.fov,
        _ => 42_f32.to_radians(),
    };
    let grown = if m.lets_go() { grown } else { [1.; 2] };
    let moved_by = stage.offset;
    let unseen: [bool; 2] = std::array::from_fn(|side| (!stage.trainers || !stage.trainer_seen[usize::from(side != sides[0] & 1)]) && !battle_stage::light_refused());
    let (visible, others_seen) = (stage.visible, stage.others);
    // (a shot by a body the move has put elsewhere goes from there along the ground: `carried_along`)
    let stood = |shot: Option<Shot>, who: usize, node: u32| {
        let mut at = still(who, node);
        let by = m.carried_along(shot, who, node, anchor);
        at.pos = std::array::from_fn(|i| at.pos[i] + by[i]);
        at
    };
    let pose = |shot: Option<Shot>| shot_pose_beside(shot, |who, node| hung(&held.placed, shot, who, node, || stood(shot, who, node)), (eye, eye + forward * AHEAD_M, lens), grown);
    // With no shot of its own, a shake moves the battle's camera (both ends of the lerp are that one).
    if m.holds_camera(frame) {
        let (mut from, mut to) = (lifted(pose(at.from), at.lift[0]), lifted(pose(at.to), at.lift[1]));
        // A shot with a nearer body across it gives way: the file's other camera, the shot turned about whom it is placed by,
        // the battle's own view; each of the first two is also asked of the faces about the battle. Chosen once, at the cut.
        let mut turn = None;
        if let (Some(stage), Some(shot)) = (standing.as_deref(), at.to.filter(|s| !s.own)) {
            let named = if shot.who < 2 { [sides[shot.who]; 2] } else { sides };
            // (a body the move has carried off counts where it is, never at its empty spot: BUG-5e1a7c38)
            let here = carried_off(&stage.bodies, &stage.own, sides, moved_by, |b, t| hidden_from_shot(b, t, sides, named, unseen, visible, others_seen));
            let of = |b: usize| here.iter().find(|(n, _)| *n == Some(b)).map(|(_, s)| *s);
            if let (Some(a), Some(b)) = (of(named[0]), of(named[1])) {
                let own = Stand { feet: (a.feet + b.feet) / 2., height: a.height.max(b.height), radius: a.radius.max(b.radius) };
                let about = own.feet + Vec3::Y * own.height / 2.;
                let view = |(eye, look, lens): (Vec3, Vec3, f32)| View { eye, look, lens: lens.to_degrees() };
                let other = |s: Option<Shot>| s.and_then(|s| m.cuts().into_iter().find(|(c, _)| *c == s).and_then(|(_, o)| o));
                let taken = cut.hold((sides, at.from, at.to), || {
                    let others: Vec<Stand> = here.iter().filter(|(n, _)| n.is_none_or(|n| !named.contains(&n))).map(|(_, s)| *s).collect();
                    let bodies: Vec<Stand> = here.iter().map(|(_, s)| *s).collect();
                    let pair = other(at.to).map(|o| judged(at.from.is_none(), view(lifted(pose(other(at.from).or(Some(o))), at.lift[0])), view(lifted(pose(Some(o)), at.lift[1]))));
                    let open = battle_sight::Sight::default();
                    let (sight, floor) = stage.faces().unwrap_or((&open, own.feet.y));
                    // (by their feet where the move has them, hidden or not)
                    let all = carried_off(&stage.bodies, &stage.own, sides, moved_by, |_, _| false);
                    let line = [0, 1].map(|who| all.iter().find(|(n, _)| *n == Some(sides[who])).map_or(a.feet, |(_, s)| s.feet));
                    cut_taken(judged(at.from.is_none(), view(from), view(to)), pair, own, [a, b], &others, &bodies, sight, floor, about, line, frame)
                });
                match taken {
                    Taken::Stands => {}
                    Taken::Pair => {
                        if let Some(o) = other(at.to) {
                            (from, to) = (lifted(pose(other(at.from).or(Some(o))), at.lift[0]), lifted(pose(Some(o)), at.lift[1]));
                        }
                    }
                    Taken::Turned(degrees) => turn = Some((degrees, about)),
                    Taken::Home => (from, to) = (pose(None), pose(None)),
                }
            }
        }
        let (stood, sees, lens_now) = reckoned(&mut moved, look.serial, look.turn.into(), &at, pose(None), from, to, turn, still(1, 0).pos, [still(0, 5).pos, still(1, 5).pos]);
        // Sideways and along as the camera stands (axis bits: 1 up and down, 2 sideways, 4 along; none said: up and down).
        let size = m.shake(frame);
        let axis = m.shake_axis(frame);
        let ahead = (to.1 - to.0).normalize_or_zero();
        let along = |bit: u32, way: Vec3| if axis & bit != 0 { way * size } else { Vec3::ZERO };
        let shake = if axis & 7 == 0 { Vec3::Y * size } else { along(1, Vec3::Y) + along(2, ahead.cross(Vec3::Y).normalize_or_zero()) + along(4, ahead) };
        // (this is written over the battle's own camera of the frame: it keeps the arena's floor as that one does)
        let near = match &*camera.1 {
            Projection::Perspective(p) => p.near,
            _ => battle_stage::BATTLE_NEAR,
        };
        // (an arena's rim: the eye comes in along its sight, the lens widens)
        let (stood, lens_now) = if battle_strip::in_world() { (stood, lens_now) } else { within_arena(stood, sees, lens_now) };
        // (a move's own solid sheet under the eye: a shake does not take the eye down into it)
        let under = (size != 0.).then(|| sheets_under(&m.sprites_stood(frame, &held.placed, anchor), &m.files, Transform::from_translation(stood).looking_at(sees, Vec3::Y).rotation, stood, near)).flatten();
        *camera.0 = move_view(eye_over(stood + shake, under, near), sees + shake, near, battle_strip::in_world());
        if let Projection::Perspective(p) = &mut *camera.1 {
            p.fov = lens_now;
        }
        // The move's roll, about the view axis of the camera just placed.
        camera.0.rotate_local_z(m.roll(frame).to_radians());
    } else {
        moved.saw(look.serial, pose(None));
    }

    // The lens and shape of this picture, as the camera above was written.
    let (fov, aspect) = match &*camera.1 {
        Projection::Perspective(p) => (p.fov, p.aspect_ratio),
        _ => (42_f32.to_radians(), 16. / 9.),
    };
    // The effect models: one entity each while its step holds it, its own animation held by `pose`.
    let mut up_now = m.models_stood(frame, &held.placed, anchor);
    // The move's own ground, ahead of its step: waited for with the rest, and drawn too small to see until its step comes.
    let early: Vec<made_move::Model> = m.stage_ahead(frame, &held.placed, anchor).into_iter().filter(|s| !up_now.iter().any(|n| n.handle == s.handle && n.file == s.file)).collect();
    let early_handles: Vec<u32> = early.iter().map(|s| s.handle).collect();
    up_now.extend(early);
    // Those whose step is about to begin, as they will stand then: spawned unseen (BUG-5e1a7c4a).
    let mut coming: Vec<made_move::Model> = m.model_begins(frame, MODELS_AHEAD_SECS).into_iter().flat_map(|at| m.models_stood(at, &held.placed, anchor)).collect();
    coming.retain(|s| !up_now.iter().any(|n| n.handle == s.handle && n.file == s.file));
    for (e, was, _) in &models_up {
        if !up_now.iter().chain(&coming).any(|s| s.handle == was.handle && s.file == was.file) {
            c.entity(e).despawn();
        }
    }
    // The animation of a model's motion, held at the moment `pose` seeks to.
    let mut motion = |file: &str, clip: usize| {
        let clip: Handle<AnimationClip> = server.load(GltfAssetLabel::Animation(clip).from_asset(format!("letsgo_effects/{file}")));
        let (graph, node) = AnimationGraph::from_clip(clip.clone());
        (graphs.add(graph), node, clip)
    };
    let in_the_world = up_now.iter().all(|s| models_up.iter().any(|(e, was, _)| was.handle == s.handle && was.file == s.file && parts.iter_descendants(e).any(|d| meshes_up.contains(d)) && dressed(e, &was.looks, &parts, &awaiting, &own, &glows, &images, &server)));
    let on_screen = stage_drawn(in_the_world, pipelines.is_none_or(|p| p.0), &mut in_since, card.as_deref().copied().unwrap_or_default());
    move_stage.0 = arena_leaves(stage.arena_gone, on_screen, m.secs_since_the_hide(frame), &mut left, look.serial);
    for (ahead, s) in up_now.into_iter().map(|s| (false, s)).chain(coming.into_iter().map(|s| (true, s))) {
        let unseen = !ahead && early_handles.contains(&s.handle);
        let place = until_the_arena_leaves(model_place(&s, &camera.0, fov), stage.own_stage || unseen, move_stage.0 && !unseen, &camera.0);
        match models_up.iter_mut().find(|(_, was, _)| was.handle == s.handle && was.file == s.file) {
            Some((entity, mut was, mut transform)) => {
                c.entity(entity).try_insert(made_light::Lit(s.light));
                // Its step has come: one with no clip is shown here, one with a clip by `pose`.
                if was.ahead && !ahead {
                    was.ahead = false;
                    if was.clip.is_none() {
                        c.entity(entity).try_insert(Visibility::Inherited);
                    }
                }
                was.secs = s.secs.unwrap_or(0.);
                if was.motion != s.clip && was.clip.is_some() {
                    was.motion = s.clip;
                    was.clip = Some(motion(&s.file, s.clip));
                }
                *transform = place;
            }
            None => {
                let path = format!("letsgo_effects/{}", s.file);
                let clip = s.secs.map(|_| motion(&s.file, s.clip));
                let scene: Handle<Scene> = server.load(GltfAssetLabel::Scene(0).from_asset(path));
                let looks = m.looks(&s.file);
                c.spawn((MadeModel { handle: s.handle, file: s.file, motion: s.clip, clip, secs: s.secs.unwrap_or(0.), looks, ahead }, SceneRoot(scene), place, made_light::Lit(s.light), if ahead { Visibility::Hidden } else { Visibility::Inherited }));
            }
        }
    }

    // The particles, on the entities of the frame before as far as they go.
    // Behind the Pokemon: just before the plane the back colour lies on.
    let behind = {
        let (eye, forward) = (camera.0.translation, *camera.0.forward());
        let battlers = [0, 1].map(|who| ((layout.battler(sides[who]) - eye).dot(forward), heights[who]));
        super::move_screen::tint_distance(true, &battlers, super::battle_strip::back_room()) - 0.01
    };
    let drawn = m.sprites_stood(frame, &held.placed, anchor).into_iter().map(|mut s| {
        if s.view {
            let depth = if s.behind { behind } else { SCREEN_DEPTH };
            in_view(&mut s, fov, aspect, depth);
        }
        if s.lens {
            paste(&mut s, fov);
            through_lens(&mut s.pos, &mut s.along, &mut s.strip, &camera.0);
            s.across = s.across.map(|axes| axes.map(|[x, y, z]| (camera.0.rotation * Vec3::new(x, y, -z)).to_array()));
        }
        (s, &m.files)
    });
    // A second light at once (a double's send-out) and the hit's burst: their particles, at their own Pokemon.
    let drawn = drawn.chain([director.player.second_look.as_ref(), director.player.burst.as_ref()].into_iter().flat_map(|l| beside(l, &director, &screen, &catalog)));
    lay(&mut c, &mut kit, &server, &mut meshes, &mut materials, (&mut *twos, &mut *bends), &mut made, "letsgo_effects", drawn, &camera.0, live.iter_mut(), live_two.iter_mut(), live_bend.iter_mut(), (), (&scene_depth.map(|d| d.0.clone()).unwrap_or_default(), MOVES_FADE, false));
    // A Let's Go move's soft parts thin by the scenery, not by the Pokemon; Diamond's by everything solid.
    let stood: Vec<(Vec3, f32, f32)> = standing.as_deref().filter(|_| m.lets_go()).map_or_else(Vec::new, |stage| {
        stage.bodies.iter().filter(|(n, _)| n.is_some()).map(|(_, s)| (s.feet, s.height, s.radius)).collect()
    });
    super::made_material::keep_bodies_out(&mut twos, super::made_material::bodies_of(&stood), battle_stage::sea_level());
}

/// What a particle's entity is asked for by the query that moves it again.
type Held<'w, M> = (Entity, Mut<'w, Transform>, Mut<'w, MeshMaterial3d<M>>, Mut<'w, Visibility>, Mut<'w, Mesh3d>);

/// Nothing of a sprite would be seen: a wearing one (`erode`: which way and how much is left) with nothing left, any other with
/// no alpha. A wearing one's own alpha is how far it is worn, and 0 is its picture whole.
pub(super) fn shows_nothing(alpha: f32, erode: Option<[f32; 2]>, near: f32) -> bool {
    match erode {
        Some([way, left]) if way > 0. => left * near <= 0.,
        _ => ((alpha * near).clamp(0., 15.) * 16.).round() == 0.,
    }
}

/// Whether a sprite has nothing to draw, told by the picture it wears.
pub(super) fn sprite_shows_nothing(alpha: f32, erode: Option<[f32; 2]>, near: f32, cut: bool, second: Option<&made_move::Picture>) -> bool {
    // Under the cut two added pictures pass one together, so a particle of no alpha still draws where they do (made_material's shader).
    if cut && erode.is_none() && second.is_some_and(|s| s.joined() == 1.) {
        return near <= 0.;
    }
    shows_nothing(alpha, erode, near)
}

/// Lays `sprites`, each with the emitters of its file, on the entities of the frame before (`live`) as far as they go; new ones are
/// spawned with `mark` beside them and those left over are hidden. `root`: the asset folder their pictures' paths start from.
#[allow(clippy::too_many_arguments)]
pub(super) fn lay<'w, 'a, T: Bundle + Clone>(c: &mut Commands, kit: &mut Kit, server: &AssetServer, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>,
    (twos, bends): (&mut Assets<TwoColour>, &mut Assets<Bend>), made: &mut Made, root: &str,
    sprites: impl Iterator<Item = (made_move::Sprite, &'a std::collections::HashMap<String, Vec<made_move::Emitter>>)>, camera: &Transform,
    mut entities: impl Iterator<Item = Held<'w, StandardMaterial>>, mut entities_two: impl Iterator<Item = Held<'w, TwoColour>>,
    mut entities_bend: impl Iterator<Item = Held<'w, Bend>>, mark: T,
    // The scene's depth, whether these sprites thin by it, and whether they are the made world's.
    (depth, fades, world): (&Handle<Image>, bool, bool)) {
    let turned = camera.rotation;
    let quad = made.quad.get_or_insert_with(|| meshes.add(card_mesh())).clone();
    // How many particles of each emitter have been ordered from their file's place.
    let mut ordered: HashMap<(String, usize), usize> = HashMap::new();
    // Let's Go lays a file's parts in the order it lists them: where the covering cards of each file stand, for the lights listed
    // after them.
    let mut covers: HashMap<String, Vec<(usize, f32)>> = HashMap::new();
    let mut sprites: Vec<_> = sprites.collect();
    for (s, files) in &mut sprites {
        let Some(emitter) = files.get(&s.file).and_then(|f| f.get(s.emitter)) else { continue };
        toward_eye(s, emitter.toward_eye, turned);
        if !s.screen && s.blend == Blend::Over && emitter.picture.is_some() {
            let depth = (turned.inverse() * (Vec3::from(s.pos) - camera.translation)).z;
            covers.entry(s.file.clone()).or_default().push((s.emitter, depth));
        }
    }
    let tied = tied_order(&sprites);
    let lifted = if world { vec![None; sprites.len()] } else { lifts(&sprites, &tied, &covers, camera) };
    let last = under_added(&sprites, &tied, &covers, camera);
    for ((((mut s, files), tied), lifted), last) in sprites.into_iter().zip(tied).zip(lifted).zip(last) {
        let Some(emitter) = files.get(&s.file).and_then(|f| f.get(s.emitter)) else { continue };
        let Some(picture) = emitter.picture.as_ref() else { continue };
        let strip = !s.strip.is_empty();
        let cover = cover_of(&s, files, emitter, tied, &covers);
        // A card at the lens melts, where its emitter says how near (BILL's scene).
        let near = emitter.near_fade.map_or(1., |fade| made_move::near_fade_at(fade, camera.translation.distance(Vec3::from(s.pos))));
        if sprite_shows_nothing(s.rgba[3], s.erode, near, s.cut, picture.second.as_deref()) {
            continue;
        }
        // (a wearing part's alpha is how far its picture is worn, not how much of it is seen: what the lens melts is what is left)
        let wears = s.erode.is_some_and(|[times, _]| times > 0.);
        let [r, g, b] = [s.rgba[0], s.rgba[1], s.rgba[2]].map(|v| keyed(v, s.screen));
        let alpha = if wears { s.rgba[3] } else { s.rgba[3] * near };
        let step = [r, g, b, (alpha.clamp(0., 15.) * 16.).round() as u16];
        // A mesh lies as it was made and turns about the upright, or as its whole start turn says; a sprite stands as its
        // emitter says (`drawn`).
        let (shape, place) = match &emitter.mesh {
            _ if strip => ({ let mut laid = strip_mesh(&s, turned * Vec3::Z, emitter.trail.as_ref().is_some_and(|t| t.lay == "across"), emitter.trail.as_ref().is_some_and(|t| t.facing == "ribbon"), emitter.trail.as_ref().is_some_and(|t| t.first == "tail")); if let Some(scale) = emitter.trail.as_ref().and_then(|t| t.scale) { scale_picture(&mut laid, scale); } meshes.add(laid) }, Transform::from_translation(Vec3::from(s.pos))),
            Some(data) => {
                let rotation = stood(&emitter.stands, turned, mesh_turn(&emitter.draw, &s, turned, camera.translation - Vec3::from(s.pos)), s.along);
                (
                    made.meshes.entry((s.file.clone(), s.emitter)).or_insert_with(|| meshes.add(particle_mesh(data))).clone(),
                    mesh_place(Vec3::from(s.pos), rotation, mesh_scale(&s), if s.screen { emitter.pivot } else { [0.; 3] }),
                )
            }
            None => (quad.clone(), drawn(&emitter.draw, emitter.pivot, picture.quarter, &s, turned)),
        };
        // What bends the scene behind it shows no colour of its own, and is never painted (nor is a trail of it drawn).
        if let Some([x, y]) = emitter.bend {
            if strip {
                continue;
            }
            // Let's Go's (`bend_reach`): its own strength over its life, its colour on what it reads, its second picture as the mask.
            let game = emitter.bend_reach > 0.;
            let now = (s.bend.clamp(0., 15.) * 64.).round() as u16;
            let lie = s.lie.unwrap_or([[1., 1., 0., 0.]; 2]);
            let stands: [i16; 8] = std::array::from_fn(|i| (lie[i / 4][i % 4] * 64.).round() as i16);
            let mask = picture.second.as_deref().filter(|_| game);
            let added = game && s.blend == Blend::Add;
            // Two colours: the second in 16ths, as the own material's; what scales the shift is the maker's `scale`, else the mask.
            let dark = s.second.filter(|_| game && s.combine == Combine::Mix).map(|v| v.map(|v| keyed(v, s.screen)));
            let scale = picture.scale.as_deref().filter(|_| game);
            let seconds = emitter.mesh.is_some() && made_move::bend_mask_place([0.; 2], [1.; 2], &emitter.second_places) == [1.; 2];
            let thinned = emitter.mesh.as_ref().is_some_and(|m| m.alpha.len() == m.pos.len());
            let state: BendState = (picture.file.clone(), s.cell, step, now, stands, mask.map(|m| m.file.clone()), added, s.through, dark, scale.map(|m| m.file.clone()), u8::from(seconds) | u8::from(thinned) << 1);
            let material = made
                .bends
                .entry(state)
                .or_insert_with(|| {
                    let map = image_of(kit, server, root, picture);
                    let mask_image = mask.map(|m| image_of(kit, server, root, m));
                    let scale_image = scale.map(|m| image_of(kit, server, root, m)).or_else(|| mask_image.clone());
                    let [dr, dg, db] = dark.unwrap_or_default().map(|v| unkeyed(v, s.screen));
                    let (size, corner) = cell_of(picture, s.cell);
                    let [r, g, b, a] = held_colour(step, s.screen);
                    let [one, over] = std::array::from_fn(|k| Vec4::from_array(std::array::from_fn(|i| f32::from(stands[4 * k + i]) / 64.)));
                    // (the map's wraps, then those of its second picture, the mask)
                    let [across, down, mask_across, mask_down] = picture.wraps();
                    let bending = Bending {
                        // Brilliant Diamond's strength is its alpha's; Let's Go's its own over its life.
                        strength: Vec4::new(x, y, if game { f32::from(now) / 64. } else { a.min(1.) }, emitter.bend_reach),
                        cell: Vec4::new(corner.x, corner.y, size.x, size.y),
                        colour: Vec4::new(r, g, b, a),
                        lie: one,
                        over: Vec4::from_array(made_move::about_middle(over.to_array(), [mask.is_some() && mask_across == 3., mask.is_some() && mask_down == 3.])),
                        wrap: Vec4::new(across, down, if mask.is_some() { mask_across } else { 0. }, if mask.is_some() { mask_down } else { 0. }),
                        mode: Vec4::new(f32::from(u8::from(emitter.bend_masked)), f32::from(u8::from(added)), f32::from(u8::from(dark.is_some())), f32::from(u8::from(seconds))),
                        dark: Vec4::new(dr, dg, db, f32::from(u8::from(thinned))),
                    };
                    bends.add(Bend { bending, map, mask: mask_image, scale: scale_image, scene: super::bend_layer::SCENE_COLOUR, through: s.through })
                })
                .clone();
            match entities_bend.next() {
                Some((entity, mut transform, mut worn, mut seen, mut drawn)) => {
                    *transform = place;
                    worn.0 = material;
                    drawn.0 = shape;
                    *seen = Visibility::Visible;
                    // The bounds are still the first shape's (see the plain material's below).
                    c.entity(entity).try_insert_if_new(bevy::camera::visibility::NoFrustumCulling);
                }
                None => {
                    c.spawn((mark.clone(), MadeSprite, MadeBend, bevy::camera::visibility::RenderLayers::layer(super::bend_layer::BENT_LAYER), Mesh3d(shape), MeshMaterial3d(material), place, bevy::light::NotShadowCaster, bevy::light::NotShadowReceiver));
                }
            }
            continue;
        }
        // Two colours are laid on by the own material, as is every particle whose colours are screen values (the picture and
        // the colours meet there before they are made linear); subtracting and multiplying ones keep their one colour. A
        // subtracting part is always the own material's: the plain one cannot take light away.
        let stated = crate::made_material::file_blend(s.blend, s.screen).is_some();
        let second = s.second.filter(|_| stated || matches!(s.blend, Blend::Over | Blend::Add | Blend::Screen));
        // (a soft particle's thinning is the own material's work too, whatever its blend: a plain one is cut hard by the floor)
        // (a dissolve's program is the same with and without the soft word: it takes none)
        let soft = emitter.soft.filter(|d| fades && *d > 0. && s.combine != Combine::Dissolve).unwrap_or(0.);
        // (a part whose program reads a picture at its second places is the own material's work)
        let places: &[u32] = emitter.mesh.as_ref().map_or(&[][..], |_| &emitter.second_places[..]);
        let coloured = emitter.mesh.as_ref().is_some_and(|m| !m.colour.is_empty());
        let light = emitter.light.as_ref().filter(|_| emitter.mesh.is_some());
        // The shift now, in shares of the picture, where the worn picture only shifts it.
        let push: [f32; 2] = emitter.shift.map_or([0., 0.], |own| own.map(|v| v * s.bend));
        // (every part of screen values: it is drawn onto a picture of screen values, screen_layer.rs)
        // (a part whose game draws it with blending off is solid: the own material's solid lay writes its depth)
        let solid = emitter.solid && s.blend == Blend::Over;
        // A part's number among its file's and emitter's: its own ordered material keeps it, whether or not the others are ordered.
        let count = ordered.entry((s.file.clone(), s.emitter)).or_default();
        let part = *count;
        *count += 1;
        let own = s.screen || solid || strip && (second.is_some() || emitter.picture.as_ref().is_some_and(|p| p.second.is_some())) || !strip && (emitter.shift.is_some() || second.is_some() || light.is_some() || !emitter.sphere.is_empty() || emitter.mesh.is_some() && !emitter.ice.is_empty() || (!places.is_empty() || coloured) && matches!(s.blend, Blend::Over | Blend::Add | Blend::Screen) || s.blend == Blend::Subtract || emitter.cover || emitter.points_added || emitter.tone > 0. || emitter.signed || s.plus != [0.; 4] || emitter.alpha_ref.is_some() || stated || soft > 0. || s.water.is_some() || (s.screen || s.cut || emitter.alpha_test > 0. || s.erode.is_some() || s.through || s.lie.is_some() || s.view_fade.is_some() || s.file_place.is_some() || cover.is_some() || lifted.is_some() || emitter.order != 0 || emitter.picture_power > 0.) && matches!(s.blend, Blend::Over | Blend::Add | Blend::Screen)) || tied.is_some();
        if own {
            // With no second colour there is the first times the picture.
            let combine = if second.is_some() { s.combine } else { Combine::Product };
            let second = second.unwrap_or(if light.is_some() { [s.rgba[0], s.rgba[1], s.rgba[2]] } else { Default::default() });
            // How it is laid on (`made_material`): added, solid where it lies over with its alpha taken for 1, premultiplied.
            let lay = laid_with(s.blend, emitter.premultiplied, emitter.solid);
            let dark = second.map(|v| keyed(v, s.screen));
            // A wearing picture: which way (2 once, 3 four times over; 4 and 5 the same after the point's own alpha; 0 none) and the alpha that
            // multiplies what is left, in 64ths.
            let worn_as: [u8; 2] = s.erode.map_or([0, 0], |[times, fade]| {
                let way = if times > 1. { 3 } else if times > 0. { 2 } else { 0 };
                [way + if emitter.erode_points && way > 0 { 2 } else { 0 }, ((if way > 0 { fade * near } else { fade }).clamp(0., 3.9) * 64.).round() as u8]
            });
            // A sliding picture's place, in steps of a 64th of it: one material for each step it stands at.
            let mut lie = s.lie.unwrap_or([[1., 1., 0., 0.]; 2]);
            if picture.second.is_some() && s.lie.is_some() && light.is_none() && emitter.places.is_empty() {
                lie[1] = made_move::second_lie(lie[1], picture.wraps(), emitter.mesh.is_some(), &emitter.slide_at);
            }
            let (third, turns) = s.apart.unwrap_or(([1., 1., 0., 0.], [0.; 3]));
            let stands: [i16; 15] = std::array::from_fn(|i| {
                let v = match i {
                    0..=7 => lie[i / 4][i % 4],
                    8..=11 => third[i - 8],
                    _ => turns[i - 12],
                };
                (v * 64.).round() as i16
            });
            let card = !strip && emitter.mesh.is_none();
            let state: TwoState = (picture.file.clone(), [s.cell, s.worn_cell], step, dark, s.blend, combine, s.screen, lay + 4 * u8::from(s.cut) + 8 * u8::from(s.through) + 16 * u8::from(world) + 32 * u8::from(card) + 64 * u8::from(emitter.alpha_ref.is_some()) + 128 * u8::from(emitter.alpha_test > 0.), worn_as, stands, picture.second.as_ref().map_or(0, |p| p.joined() as u8 + 4 * p.joined_colour() as u8) + 16 * (at_second(places).x as u8 + 2 * at_second(places).y as u8) + 64 * u8::from(emitter.places_on_sheet), ((soft * 100.).round() as u16, s.view_fade.map(|f| f.map(f32::to_bits)), s.water.map(|w| w.map(|r| r.map(f32::to_bits))), light.map(|l| (l.file.clone(), emitter.shine.as_ref().map(|s| s.file.clone()))), push.map(|v| (v * 256.).round() as i16), emitter.points_added, emitter.cover, emitter.tone.to_bits(), s.dissolve.map(|([j, k, m], second, own)| [j, k, m, second, own].map(f32::to_bits)), (emitter.inside, emitter.near)));
            let mut build = || {
                    let image = image_of(kit, server, root, picture);
                    let (size, corner) = cell_of(picture, s.cell);
                    let [r, g, b, a] = held_colour(step, s.screen);
                    let [x, y, z] = dark.map(|v| unkeyed(v, s.screen));
                    // A lit mesh wears its light tables (it has no second sliding picture).
                    let worn = light.or(picture.second.as_deref().filter(|_| s.lie.is_some() || !(emitter.sphere.is_empty() && emitter.ice.is_empty()))).map(|second| held_as(kit, server, root, second, if light.is_some() { TABLE_MARK } else { "made:" }));
                    // (a lit mesh's tables and a map that shifts are read whole)
                    let over_cell = picture.second.as_deref().filter(|_| light.is_none() && emitter.shift.is_none()).map_or(Vec4::new(0., 0., 1., 1.), |second| {
                        let (size, corner) = cell_of(second, s.worn_cell);
                        Vec4::new(corner.x, corner.y, size.x, size.y)
                    });
                    let shine = emitter.shine.as_ref().filter(|_| light.is_some()).map(|own| image_of(kit, server, root, own));
                    let [one, over] = std::array::from_fn(|k| Vec4::from_array(std::array::from_fn(|i| f32::from(stands[4 * k + i]) / 64.)));
                    let wrap = if s.lie.is_some() { Vec4::from_array(picture.wraps()) } else { Vec4::ZERO };
                    let under = picture.third.as_deref().filter(|_| s.apart.is_some() || emitter.sphere.len() > 1);
                    let last = under.map(|third| image_of(kit, server, root, third));
                    let third = Vec4::from_array(std::array::from_fn(|i| f32::from(stands[8 + i]) / 64.));
                    // (w 1: a card, whose places the shader holds inside it; a strip or a mesh lays its pictures past 0 to 1 on purpose)
                    let turn = Vec4::new(f32::from(stands[12]) / 64., f32::from(stands[13]) / 64., f32::from(stands[14]) / 64., f32::from(u8::from(card)));
                    let [across, down] = picture.third_wraps();
                    let third_wrap = under.map_or(Vec4::ZERO, |t| Vec4::new(across, down, t.joined(), past_one(t.joined_colour(), s.screen)));
                    let particle = Particle { first: Vec4::new(r, g, b, a), second: Vec4::new(x, y, z, s.dissolve.map_or_else(|| if worn_as[0] > 0 || emitter.ice.len() == 4 { f32::from(worn_as[1]) / 64. } else { 1. }, |d| d.1)), cell: Vec4::new(corner.x, corner.y, size.x, size.y), added: Vec4::new(f32::from(lay), if s.dissolve.is_some() { 5. } else if emitter.ice.len() == 4 { 4. } else if light.is_some_and(|l| l.coloured) { 3.25 } else if light.is_some() { 3. } else { f32::from(combine as u8) }, if s.screen { 2. } else { 0. }, emitter.alpha_ref.map_or_else(|| f32::from(worn_as[0].max(u8::from(s.cut))), |r| -r)), lie: one, over, wrap, join: Some(joins(picture.second.as_deref().filter(|_| (s.lie.is_some() || !emitter.sphere.is_empty()) && emitter.shift.is_none()))).map(|j| Vec4::new(j.x, past_one(j.y, s.screen), j.z, j.w)).unwrap_or_default() + Vec4::new(0., 0., f32::from(u8::from(shine.is_some())), f32::from(u8::from(emitter.signed))), soft: Vec4::new(soft, f32::from(u8::from(world && soft > 0.)), s.view_fade.map_or(0., |f| f[0]), s.view_fade.map_or(0., |f| f[1])), shift: Vec4::new(push[0], push[1], f32::from(u8::from(emitter.shift.is_some())), emitter.picture_power), places: at_second(places) + Vec4::new(0., 0., sphere_place(&emitter.sphere), f32::from(u8::from(emitter.places_on_sheet))), third: if emitter.ice.len() == 4 { Vec4::new(emitter.ice[0], emitter.ice[1], emitter.ice[2], emitter.ice[3]) } else { third }, turn, third_wrap, plus: Vec4::from(s.plus), bodies: [Vec4::ZERO; 4], floors: Vec4::ZERO, sea: Vec4::ZERO, kill: Vec4::new(emitter.alpha_test, f32::from(u8::from(emitter.points_added)), if emitter.whole { -1. } else { f32::from(u8::from(emitter.cover)) }, emitter.tone), norml: Vec4::new(emitter.rim[0], emitter.rim[1], f32::from(u8::from(emitter.normal)), 0.), dis: s.dissolve.map_or(Vec4::ZERO, |([j, k, m], _, own)| Vec4::new(j, k, m, own)), water_x: s.water.map_or(Vec4::ZERO, |w| w[0].into()), water_z: s.water.map_or(Vec4::ZERO, |w| w[1].into()), water_y: s.water.map_or(Vec4::ZERO, |w| w[2].into()), over_cell, lit_rim: emitter.lit_rim.map_or(Vec4::ZERO, Vec4::from) };
                    TwoColour { particle, picture: image, worn, shine, last, through: s.through, inside: emitter.inside && emitter.mesh.is_some(), near: emitter.near && emitter.mesh.is_some(), turned: emitter.mesh.is_some() && !s.screen, blend: s.blend, depth: depth.clone(), order: 0. }
            };
            let over_its_set = last.is_some();
            let material = if s.file_place.is_none() && cover.is_none() && lifted.is_none() && tied.is_none() && emitter.order == 0 && !over_its_set {
                made.two.entry(state.clone()).or_insert_with(|| twos.add(build())).clone()
            } else {
                let order = order_bias(camera, s.file_place, cover, s.emitter, place.translation) + tied.unwrap_or(0.) + said_bias(emitter.order);
                // (never under what its set's turn lays it over)
                let order = lifted.or(last).map_or(order, |to| order.max(to - view_depth(camera, place.translation)));
                // (to the millimetre: a material is rewritten only where it changes)
                let at = (order * 1000.).round() as i32;
                let key = (s.file.clone(), s.emitter, part);
                match made.ordered.get_mut(&key) {
                    Some((was, stood, handle)) => {
                        if *was != state || *stood != at {
                            if let Some(worn) = twos.get_mut(handle.id()) {
                                *worn = TwoColour { order, ..build() };
                            }
                            (*was, *stood) = (state.clone(), at);
                        }
                        handle.clone()
                    }
                    None => {
                        let handle = twos.add(TwoColour { order, ..build() });
                        made.ordered.insert(key, (state.clone(), at, handle.clone()));
                        handle
                    }
                }
            };
            // What a part takes away may not go below zero: its shape is drawn once more, holding the picture there.
            let floor = (s.blend == Blend::Subtract || emitter.signed).then(|| {
                let mut at = state;
                at.7 |= 128;
                let mut own = twos.get(&material).cloned().expect("the material just made");
                own.particle.added.x = 6.;
                if s.file_place.is_none() && lifted.is_none() && tied.is_none() && emitter.order == 0 {
                    return made.two.entry(at).or_insert_with(|| twos.add(own)).clone();
                }
                // An ordered part's floor holds that part's order: its own entry, rewritten as the part's is.
                let stood = (own.order * 1000.).round() as i32;
                match made.ordered.entry((s.file.clone(), s.emitter, usize::MAX - part)) {
                    std::collections::hash_map::Entry::Occupied(mut held) => {
                        let (was, then, handle) = held.get_mut();
                        if *was != at || *then != stood {
                            if let Some(worn) = twos.get_mut(handle.id()) {
                                *worn = own;
                            }
                            (*was, *then) = (at, stood);
                        }
                        handle.clone()
                    }
                    std::collections::hash_map::Entry::Vacant(new) => new.insert((at, stood, twos.add(own))).2.clone(),
                }
            });
            for own in [Some(material), floor].into_iter().flatten() {
                match entities_two.next() {
                    Some((entity, mut transform, mut worn, mut seen, mut drawn)) => {
                        *transform = place;
                        worn.0 = own;
                        drawn.0 = shape.clone();
                        *seen = Visibility::Visible;
                        c.entity(entity).try_insert_if_new(bevy::camera::visibility::NoFrustumCulling);
                        // (an entity kept from the frame before may have been the other kind's)
                        if s.screen {
                            c.entity(entity).try_insert((MadeScreen, RenderLayers::layer(layer_of(s.view, s.behind))));
                        } else {
                            c.entity(entity).try_remove::<(MadeScreen, RenderLayers)>();
                        }
                    }
                    None => {
                        let mut new = c.spawn((mark.clone(), MadeSprite, MadeTwo, Mesh3d(shape.clone()), MeshMaterial3d(own), place, bevy::light::NotShadowCaster, bevy::light::NotShadowReceiver));
                        if s.screen {
                            new.insert((MadeScreen, RenderLayers::layer(layer_of(s.view, s.behind))));
                        }
                    }
                }
            }
            continue;
        }
        let material = made
            .materials
            .entry((picture.file.clone(), s.cell, step, s.blend))
            .or_insert_with(|| {
                let image = image_of(kit, server, root, picture);
                let (size, corner) = cell_of(picture, s.cell);
                let [r, g, b, a] = held_colour(step, s.screen);
                // The material cannot take light away: a subtracting picture darkens by its shape instead.
                let ([r, g, b], alpha_mode) = match s.blend {
                    // (the two blends of the file's own are the own material's always: never here)
                    Blend::Over | Blend::Squared | Blend::Reverse => ([r, g, b], AlphaMode::Blend),
                    Blend::Add | Blend::Screen => ([r, g, b], AlphaMode::Add),
                    Blend::Subtract => ([0.; 3], AlphaMode::Blend),
                    Blend::Multiply => ([r, g, b], AlphaMode::Multiply),
                };
                materials.add(StandardMaterial {
                    base_color: Color::linear_rgba(r, g, b, a.min(1.)),
                    base_color_texture: Some(image),
                    uv_transform: Affine2::from_scale_angle_translation(size, 0., corner),
                    unlit: true,
                    alpha_mode,
                    double_sided: true,
                    cull_mode: None,
                    ..default()
                })
            })
            .clone();
        match entities.next() {
            Some((entity, mut transform, mut worn, mut seen, mut drawn)) => {
                *transform = place;
                worn.0 = material;
                drawn.0 = shape;
                *seen = Visibility::Visible;
                // A strip's bounds are its own each frame, and the entity may have been a quad's.
                c.entity(entity).try_insert_if_new(bevy::camera::visibility::NoFrustumCulling);
            }
            None => {
                c.spawn((mark.clone(), MadeSprite, Mesh3d(shape), MeshMaterial3d(material), place, bevy::light::NotShadowCaster, bevy::light::NotShadowReceiver));
            }
        }
    }
    for (_, _, _, mut seen, _) in entities {
        *seen = Visibility::Hidden;
    }
    for (_, _, _, mut seen, _) in entities_two {
        *seen = Visibility::Hidden;
    }
    for (_, _, _, mut seen, _) in entities_bend {
        *seen = Visibility::Hidden;
    }
}

/// The added light a glare's luminance gives the bloom, how much more each wider octave of it weighs than the one before, the part
/// of the octaves past which Bevy cuts them, and by how much light over a threshold is raised: what passes glows whole, as a white
/// thing on a lit field (1.5) would, and nothing is read past a threshold of 0.8. Readings from SOLAR BEAM's strike and HYDRO PUMP's
/// ball in Let's Go: the game's own glow program is not in its files.
const GLOW_PER_LUMINANCE: f32 = 0.00126;
const GLOW_OCTAVE: f32 = 3.0;
const GLOW_CUT: f32 = 0.40;
const GLOW_WHITE: f32 = 1.5;
const GLOW_THRESHOLD_SEEN: f32 = 0.8;

/// BUG-5e1a7bfd (design/hit-covering-order-design-1231, rule 2; D-2293): while a Let's Go move plays with no glow word of its own on the
/// frame, light past white glows, so a small dark shape inside summed light is taken by it, as PSYBEAM's stars are in Let's Go. The
/// threshold is white, which one covering part never passes. The strength is a reading, in no file of the game: the least that takes a
/// star 30 pixels wide in PSYBEAM's white heart, 90 wide, in a picture 720 high.
const STANDING: f32 = 6.0;
const STANDING_THRESHOLD: f32 = 1.0;
/// Over how many of the look's frames the standing glow comes and goes.
const STANDING_GLIDE: f32 = 12.0;

/// The screen's glow while a move sets it: the camera's own bloom is changed and given back. With bloom switched off in the
/// settings there is none to change.
pub(super) fn glare(director: Res<super::battle_director::Director>, screen: Res<super::battle_screen::Screen>, mut cameras: Query<&mut Bloom>, mut own: Local<Option<Bloom>>) {
    let playing = director.player.look.as_ref().filter(|l| screen.active && l.delay <= 0.);
    let set = playing.and_then(|l| made_move::plays(&l.move_id, l.charging).and_then(|m| glow_of(m.seen_by(l.side), l.turn, l.t)));
    for mut bloom in &mut cameras {
        let Some((share, luminance, threshold)) = set else {
            if let Some(was) = own.take() {
                *bloom = was;
            }
            continue;
        };
        let was = own.get_or_insert_with(|| bloom.clone()).clone();
        *bloom = glow_set(&was, share, luminance, threshold);
    }
}

/// The glow of the Let's Go move `made`, `t` seconds into hit `turn`'s look: its own word where one stands on the frame, else the
/// standing glow, glided in and out over the look's ends. None for a Diamond move: the camera's own.
fn glow_of(made: &made_move::Made, turn: u8, t: f32) -> Option<(f32, f32, f32)> {
    let frame = made.frame(turn, t);
    // (a Diamond move's `glare` step is never read by its game, D-2335)
    made.glare(frame).filter(|_| made.lets_go()).or_else(|| {
        let ends = (frame - made.frame(turn, 0.)).min(made.frame(turn, made.secs(turn)) - frame);
        let share = (ends / STANDING_GLIDE).clamp(0., 1.);
        (made.lets_go() && share > 0.).then_some((share, STANDING, STANDING_THRESHOLD))
    })
}

/// The camera's own glow `was`, as a move's glare sets it over it.
fn glow_set(was: &Bloom, share: f32, luminance: f32, threshold: f32) -> Bloom {
    let mut bloom = was.clone();
    // (the share glides the strength alone: a threshold glided from nought lit the whole arena as the glide began)
    bloom.intensity = share * luminance * GLOW_PER_LUMINANCE / (1. - threshold.min(GLOW_THRESHOLD_SEEN) / GLOW_WHITE);
    bloom.prefilter.threshold = threshold;
    bloom.prefilter.threshold_softness = 0.;
    bloom.low_frequency_boost = GLOW_OCTAVE - bloom.intensity;
    bloom.high_pass_frequency = GLOW_CUT;
    bloom.composite_mode = BloomCompositeMode::Additive;
    bloom
}

/// Mesh parts and flat cards of one file that stand at one and the same place (to the millimetre) are painted in the order their file lists them, the
/// later over the earlier (BUG-5e1a7bfd: PSYBEAM's three tubes drew in no order, by turns streaked and flat magenta): for each sprite, what
/// is added to its view depth, 0.01 m toward the lens for each emitter number; none for a card facing the eye or stretched, a part alone at its place, and a part of a
/// file that holds a stretched mesh (ordered as a whole already).
fn tied_order<'a>(sprites: &[(made_move::Sprite, &'a std::collections::HashMap<String, Vec<made_move::Emitter>>)]) -> Vec<Option<f32>> {
    let shared: Vec<Option<(&str, [i64; 3])>> = sprites.iter().map(|(s, files)| {
        // (a flat card lies at its place as a mesh does: one not stretched along its flight)
        let laid = s.file_place.is_none() && files.get(&s.file).and_then(|f| f.get(s.emitter)).is_some_and(|e| e.mesh.is_some() || e.draw == "flat" && s.along.is_none());
        laid.then(|| (s.file.as_str(), s.pos.map(|v| (v * 1000.).round() as i64)))
    }).collect();
    let mut at: HashMap<(&str, [i64; 3]), usize> = HashMap::new();
    for place in shared.iter().flatten() {
        *at.entry(*place).or_default() += 1;
    }
    sprites.iter().zip(&shared).map(|((s, _), place)| place.filter(|p| at[p] > 1).map(|_| 0.01 * s.emitter as f32)).collect()
}

/// For each added part of a Diamond move, the view depth it is drawn at or past: 0.005 over the nearest drawn of its set's
/// covering parts of the same order number; none where its set has none (D-2331). A trail has no one place and counts for none.
fn under_added(sprites: &[(made_move::Sprite, &HashMap<String, Vec<made_move::Emitter>>)], tied: &[Option<f32>], covers: &HashMap<String, Vec<(usize, f32)>>, camera: &Transform) -> Vec<Option<f32>> {
    let of = |s: &made_move::Sprite, files: &HashMap<String, Vec<made_move::Emitter>>| files.get(&s.file).and_then(|f| f.get(s.emitter)).filter(|_| ADDED_LAST && s.screen).map(|e| e.order);
    let mut nearest: HashMap<(&str, i32, Option<(usize, u32, u32)>), f32> = HashMap::new();
    for ((s, files), tied) in sprites.iter().zip(tied) {
        let Some(order) = of(s, files) else { continue };
        let Some(emitter) = files[&s.file].get(s.emitter).filter(|e| e.picture.is_some()) else { continue };
        if s.blend != Blend::Over || s.lens || !s.strip.is_empty() || shows_nothing(s.rgba[3], s.erode, 1.) {
            continue;
        }
        let place = if emitter.mesh.is_none() { drawn(&emitter.draw, emitter.pivot, false, s, camera.rotation).translation } else { Vec3::from(s.pos) };
        let cover = cover_of(s, files, emitter, *tied, covers);
        let at = view_depth(camera, place) + order_bias(camera, s.file_place, cover, s.emitter, place) + tied.unwrap_or(0.) + said_bias(order);
        nearest.entry((s.file.as_str(), order, s.turn_of)).and_modify(|n| *n = n.max(at)).or_insert(at);
    }
    sprites.iter().map(|(s, files)| {
        let order = of(s, files).filter(|_| matches!(s.blend, Blend::Add | Blend::Screen))?;
        nearest.get(&(s.file.as_str(), order, s.turn_of)).map(|at| at + 0.005)
    }).collect()
}

fn view_depth(camera: &Transform, p: Vec3) -> f32 {
    (camera.rotation.inverse() * (p - camera.translation)).z
}

/// The view depth of the covering part a light of its own file is drawn over (`order_bias`): the nearest listed ahead of a card of
/// added light (not a mesh, not flat on the ground, not a trail), or, for an added mesh, of the covering meshes of the very same
/// shape, whose glow it is and lies over wherever it stands (PSYBEAM's hit: `top_add` on `top`, BUG-5e1a7bfd).
fn cover_of(s: &made_move::Sprite, files: &HashMap<String, Vec<made_move::Emitter>>, emitter: &made_move::Emitter, tied: Option<f32>, covers: &HashMap<String, Vec<(usize, f32)>>) -> Option<f32> {
    let glow = !s.screen && matches!(s.blend, Blend::Add | Blend::Screen) && s.strip.is_empty();
    match emitter.mesh.as_ref() {
        Some(mesh) if glow && tied.is_none() => {
            let doubled = |n: usize| files.get(&s.file).and_then(|f| f.get(n)).and_then(|e| e.mesh.as_ref()).is_some_and(|m| m.pos == mesh.pos && m.uv == mesh.uv);
            covers.get(&s.file).into_iter().flatten().filter(|(n, _)| *n < s.emitter && doubled(*n)).map(|(_, depth)| *depth).reduce(f32::max)
        }
        None if glow && emitter.draw != "flat" => nearest_cover(covers, &s.file, s.emitter),
        _ => None,
    }
}

/// Whether a part is painted over one of the same body laid before it, whatever the distance between them; `covers`: it covers
/// what is behind it (not added, not screened). No see-through part writes depth, so of two parts one of which covers, Let's Go's
/// turn alone says which shows, whether they test depth or not (PSYBEAM's hit lights under its beam's head, BUG-5e1a7bfd;
/// WATERFALL's water under its rock, BUG-5e1a7c38). The format holds no draw priority that could order set against set (D-2126).
fn lies_over(covers: bool, ahead_covers: bool) -> bool {
    covers || ahead_covers
}

/// Let's Go lays the sets in the order the move's steps start them and a set's parts in the order its file lists them. Among the
/// sets of one move placed on one body, a part is painted over every part laid ahead of it that `lies_over` says; a solid part is
/// left to the depth test. For each sprite, the view depth it is raised to, 0.01 m over what it must lie over and in the turn's
/// order; none where it lies there already.
fn lifts(sprites: &[(made_move::Sprite, &HashMap<String, Vec<made_move::Emitter>>)], tied: &[Option<f32>], covers: &HashMap<String, Vec<(usize, f32)>>, camera: &Transform) -> Vec<Option<f32>> {
    struct Part {
        at: usize,
        /// Its move's files and its body; its set and its number in the file.
        body: (usize, usize),
        number: usize,
        /// Its set: the step's start frame and its place in the file.
        set: (u32, u32),
        covering: bool,
        stands: f32,
        drawn: f32,
    }
    let mut parts: Vec<Part> = sprites.iter().zip(tied).enumerate().filter_map(|(at, ((s, files), tied))| {
        let emitter = files.get(&s.file)?.get(s.emitter)?;
        let (who, start, step) = s.turn_of?;
        if s.screen || s.lens || !s.strip.is_empty() || emitter.solid || emitter.picture.is_none() || shows_nothing(s.rgba[3], s.erode, 1.) {
            return None;
        }
        // (a card's mesh is sorted where it stands, its pivot with it)
        let place = if emitter.mesh.is_none() { drawn(&emitter.draw, emitter.pivot, false, s, camera.rotation).translation } else { Vec3::from(s.pos) };
        let stands = view_depth(camera, place);
        let cover = cover_of(s, files, emitter, *tied, covers);
        let drawn = stands + order_bias(camera, s.file_place, cover, s.emitter, place) + tied.unwrap_or(0.) + said_bias(emitter.order);
        let covering = !matches!(s.blend, Blend::Add | Blend::Screen);
        Some(Part { at, body: (std::ptr::from_ref(*files) as usize, who), number: s.emitter, set: (start, step), covering, stands, drawn })
    }).collect();
    parts.sort_by_key(|p| (p.body, p.set, p.number));
    let mut out = vec![None; sprites.len()];
    for body in parts.chunk_by_mut(|a, b| a.body == b.body) {
        // The nearest drawn of each kind of part laid so far, and of the raised ones.
        // (by whether they cover)
        let (mut laid, mut raised) = ([None::<f32>; 2], None::<f32>);
        for one in body.chunk_by_mut(|a, b| (a.set, a.number) == (b.set, b.number)) {
            let farthest = one.iter().map(|p| p.stands).fold(f32::MAX, f32::min);
            for p in one.iter_mut() {
                let under = [false, true].into_iter().filter(|&ahead| lies_over(p.covering, ahead)).filter_map(|ahead| laid[usize::from(ahead)]).reduce(f32::max);
                if let Some(under) = under.filter(|u| p.drawn <= *u) {
                    // (two particles of one emitter keep their own distance order)
                    p.drawn = raised.map_or(under, |r| r.max(under)) + 0.01 + ((p.stands - farthest) * 0.001).min(0.005);
                    out[p.at] = Some(p.drawn);
                }
            }
            // (the parts of one emitter are laid at once: none lies over another for this)
            for p in one.iter() {
                let nearest = &mut laid[usize::from(p.covering)];
                *nearest = Some(nearest.map_or(p.drawn, |n| n.max(p.drawn)));
                if out[p.at].is_some() {
                    raised = Some(raised.map_or(p.drawn, |r| r.max(p.drawn)));
                }
            }
        }
    }
    out
}

/// What is added to a part's view depth for the order number its renderer says: the lower number is drawn later, whatever
/// the distance between the two (Unity's sorting fudge).
fn said_bias(order: i32) -> f32 {
    -(order as f32) * 100.
}

/// What is added to a part's view depth so that it is drawn in its file's turn. A card of added light listed after a part that
/// covers (`cover`, `nearest_cover`) is drawn over that part's nearest card, the later listed the nearer. A file that holds a stretched mesh is ordered as a whole, at the
/// view depth of the place it stands at, 0.01 m toward the lens for each emitter number (lower numbers first). The tubes' own places
/// stand far up the beam, behind the lens in a shot at the target, and would draw them over the glow laid on it.
fn order_bias(camera: &Transform, file_place: Option<[f32; 3]>, cover: Option<f32>, emitter: usize, own: Vec3) -> f32 {
    let depth = |p: Vec3| (camera.rotation.inverse() * (p - camera.translation)).z;
    let Some(place) = file_place else { return cover.map_or(0., |c| (c - depth(own)).max(0.) + 0.01 * emitter as f32) };
    depth(Vec3::from(place)) + 0.01 * emitter as f32 - depth(own)
}

/// The nearest view depth of the parts a file lists ahead of `emitter` that cover what is behind them; none where it lists none.
fn nearest_cover(covers: &HashMap<String, Vec<(usize, f32)>>, file: &str, emitter: usize) -> Option<f32> {
    covers.get(file)?.iter().filter(|(n, _)| *n < emitter).map(|(_, depth)| *depth).reduce(f32::max)
}

/// How large a particle's mesh is made: each of Let's Go's three sizes its own way (a beam grows ten times as long as it grows wide); a file of
/// Brilliant Diamond's (`screen`) keeps the one size it was looked at with.
/// A mesh particle's place: Brilliant Diamond's pivot, in shares of its size, moves it in its own frame as it does a card (its x
/// the other way round: the mesh is mirrored from Unity's hand, `bdsp_reader.convert_vertex`).
fn mesh_place(pos: Vec3, rotation: Quat, scale: Vec3, [x, y, z]: [f32; 3]) -> Transform {
    Transform { translation: pos + rotation * (Vec3::new(-x, y, z) * scale), rotation, scale }
}

fn mesh_scale(s: &made_move::Sprite) -> Vec3 {
    // (every mesh, Diamond's as Let's Go's, D-2337)
    Vec3::new(s.size[0], s.size[1], s.deep)
}

/// How a particle's mesh is turned: about the upright, or as its whole start turn says; a stretched one is made along +y and
/// lies along its flight (which the camera has already turned, where it flies before the lens).
fn mesh_turn(draw: &str, s: &made_move::Sprite, eye: Quat, to_eye: Vec3) -> Quat {
    let rotation = s.turn3.map_or_else(|| Quat::from_rotation_y(s.turn), |[x, y, z]| Quat::from_rotation_y(y) * Quat::from_rotation_x(x) * Quat::from_rotation_z(z));
    if let Some(way) = s.along.filter(|_| draw == "along") {
        let [end, about] = s.turn3.map_or([0.; 2], |[x, y, _]| [x, y]);
        return laid_along(Vec3::from(way).normalize_or_zero(), s.across) * Quat::from_rotation_y(s.turn + about) * Quat::from_rotation_x(end);
    }
    if let Some(way) = s.along.filter(|_| draw == "stretched") {
        // Laid along its way, rolled about it until its own z axis points at the eye (which face shows is a reading), then the
        // particle's own turns: about its length, and end for end (`made_move` leaves only those in a stretched mesh's turn).
        let way = Vec3::from(way).normalize_or_zero();
        let lay = Quat::from_rotation_arc(Vec3::Y, way);
        let (front, wanted) = (lay * Vec3::Z, (to_eye - way * way.dot(to_eye)).normalize_or_zero());
        let roll = if wanted == Vec3::ZERO { 0. } else { way.dot(front.cross(wanted)).atan2(front.dot(wanted)) };
        let [end, about] = s.turn3.map_or([0.; 2], |[x, y, _]| [x, y]);
        return Quat::from_axis_angle(way, roll) * lay * Quat::from_rotation_y(s.turn + about) * Quat::from_rotation_x(end);
    }
    // Before the lens a mesh turns with the camera.
    if s.lens { eye * rotation } else { rotation }
}

/// A mesh that faces the view (`view`) is turned with the camera, its own up the camera's; one that stands along its flight (`way`,
/// Unity's velocity alignment) has its own forward there, up kept up; any other stands in the world.
fn stood(stands: &str, eye: Quat, turn: Quat, way: Option<[f32; 3]>) -> Quat {
    match (stands, way.and_then(|w| Vec3::from(w).try_normalize())) {
        ("view", _) => eye * turn,
        ("way", Some(way)) => {
            let right = Vec3::Y.cross(way).try_normalize().unwrap_or(Vec3::X);
            Quat::from_mat3(&Mat3::from_cols(right, way.cross(right), way)) * turn
        }
        _ => turn,
    }
}

/// How the own material lays a particle on (`made_material`): 0 over, 1 added, 2 solid, 3 premultiplied, 4 multiplied,
/// 5 taken away.
fn laid_with(blend: Blend, premultiplied: bool, solid: bool) -> u8 {
    match blend {
        Blend::Over if premultiplied => 3,
        Blend::Over if solid => 2,
        // (the last two take their blend from `made_material::file_blend`)
        Blend::Over | Blend::Squared | Blend::Reverse => 0,
        // What is behind, less its colour (`made_material::takes_away`).
        Blend::Subtract => 5,
        Blend::Add | Blend::Screen => 1,
        Blend::Multiply => 4,
    }
}

#[cfg(test)]
mod tests {
    /// BUG-b2c8d680: CELEBRATE's box stands 3 m from where its points were written; Bevy drops a mesh by the box of those points.
    #[test]
    fn a_moves_model_is_seen_wherever_its_motion_carries_it() {
        use bevy::prelude::*;
        use bevy::camera::visibility::NoFrustumCulling;
        use bevy::ecs::system::RunSystemOnce;
        let mut world = bevy::ecs::world::World::new();
        world.init_resource::<Assets<AnimationClip>>();
        world.init_resource::<Assets<super::Glow>>();
        let model = world.spawn(super::MadeModel { handle: 0, file: "box.glb".into(), motion: 0, clip: None, secs: 0., looks: Default::default(), ahead: false }).id();
        let part = world.spawn((Mesh3d(Handle::default()), ChildOf(model))).id();
        let elsewhere = world.spawn(Mesh3d(Handle::default())).id();
        world.run_system_once(super::pose).expect("the system runs");
        assert!(world.get::<NoFrustumCulling>(part).is_some(), "a piece is never thrown out by the box of its rest points");
        assert!(world.get::<NoFrustumCulling>(elsewhere).is_none(), "and only a move's model is so");
        let later = world.spawn((Mesh3d(Handle::default()), ChildOf(model))).id();
        world.run_system_once(super::pose).expect("the system runs");
        assert!(world.get::<NoFrustumCulling>(later).is_some(), "a mesh that comes with its scene a frame later too");
    }

    /// The made sprites as `lay` puts them on the stage, one emitter each: the materials are read from the app.
    fn laid_made(emitter: made_move::Emitter, rgbas: &[[f32; 4]], screen: bool) -> App {
        use bevy::ecs::system::RunSystemOnce;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()));
        app.init_asset::<Image>().init_asset::<Mesh>().init_asset::<StandardMaterial>().init_asset::<TwoColour>().init_asset::<Bend>();
        let world = app.world_mut();
        let kit = world.resource_scope(|world, mut meshes: Mut<Assets<Mesh>>| world.resource_scope(|_, mut images: Mut<Assets<Image>>| Kit::new(&mut meshes, &mut images)));
        world.insert_resource(kit);
        let depth = world.resource_mut::<Assets<Image>>().add(Image::default());
        let rgbas = rgbas.to_vec();
        world.run_system_once(move |mut c: Commands, mut kit: ResMut<Kit>, server: Res<AssetServer>, mut meshes: ResMut<Assets<Mesh>>,
            mut materials: ResMut<Assets<StandardMaterial>>, mut twos: ResMut<Assets<TwoColour>>, mut bends: ResMut<Assets<Bend>>| {
            let files = std::collections::HashMap::from([("mist".to_string(), vec![emitter.clone()])]);
            let sprites = rgbas.iter().map(|rgba| made_move::Sprite { strip_wide: Vec::new(), dissolve: None, water: None, file_place: None, turn_of: None, file: "mist".into(), emitter: 0, pos: [0.; 3], size: [1.; 2], deep: 1., rgba: *rgba, cell: 0, worn_cell: 0, turn: 0., blend: Blend::Over,
                second: None, combine: Combine::Product, screen, along: None, across: None, turn3: None, cut: emitter.alpha_cut, erode: None, through: false, view_fade: None, lens: false, view: false, behind: false, strip: Vec::new(), lie: None, apart: None, bend: 1., plus: [0.; 4] });
            let mut made = Made::default();
            lay(&mut c, &mut kit, &server, &mut meshes, &mut materials, (&mut *twos, &mut *bends), &mut made, "effects", sprites.map(|s| (s, &files)), &Transform::IDENTITY,
                std::iter::empty(), std::iter::empty(), std::iter::empty(), (), (&depth, false, false));
        }).unwrap();
        app
    }

    fn pictured() -> made_move::Emitter {
        made_move::Emitter { picture: Some(serde_json::from_str(r#"{"file":"mist.png","across":1,"down":1,"frames":1}"#).unwrap()), ..Default::default() }
    }

    /// BUG-b2c8d680: a part whose game draws it with blending off (CELEBRATE's ground, stones, coins) is solid and writes depth.
    #[test]
    fn a_solid_part_of_lets_go_wears_the_solid_lay() {
        let app = laid_made(made_move::Emitter { solid: true, ..pictured() }, &[[0.5, 0.4, 0.3, 1.]], false);
        let twos = app.world().resource::<Assets<TwoColour>>();
        let worn: Vec<_> = twos.iter().map(|(_, m)| (m.particle.added.x, bevy::pbr::Material::alpha_mode(m))).collect();
        assert_eq!(worn.len(), 1, "the sprite wears the own material: {worn:?}");
        assert_eq!(worn[0], (2., AlphaMode::Opaque));
        assert!(app.world().resource::<Assets<StandardMaterial>>().is_empty(), "not the plain blended one");
    }

    /// DARK PULSE's comb band is a solid mesh with a second picture, cut at its test.
    #[test]
    fn a_solid_part_keeps_its_cut_and_its_test() {
        let emitter: made_move::Emitter = serde_json::from_str(r#"{"count":1,"life":100,"size":[1,1,1],"draw":"own","solid":true,"alpha_cut":true,"alpha_test":0.5,
            "mesh":{"pos":[[0,0,0],[1,0,0],[0,1,0]],"uv":[[0,0],[1,0],[0,1]],"tris":[0,1,2]},
            "picture":{"file":"mist.png","across":1,"down":1,"frames":1,"second":{"file":"mist.png","across":1,"down":1,"frames":1}}}"#).unwrap();
        let app = laid_made(emitter, &[[0.5, 0.4, 0.3, 1.]], false);
        let twos = app.world().resource::<Assets<TwoColour>>();
        let worn: Vec<_> = twos.iter().map(|(_, m)| (bevy::pbr::Material::alpha_mode(m), m.particle.kill.x, m.particle.added.w)).collect();
        assert_eq!(worn, [(AlphaMode::Opaque, 0.5, 1.)]);
    }

    /// BUG-b2c8d680: a colour rounded in sixteenths of light turned a dark warm brown (0.048, 0.038, 0.021) olive.
    #[test]
    fn a_dark_colour_keeps_its_tint() {
        let app = laid_made(pictured(), &[[0.0476, 0.0379, 0.0212, 1.]], false);
        let materials = app.world().resource::<Assets<StandardMaterial>>();
        let held = materials.iter().map(|(_, m)| Srgba::from(m.base_color)).next().expect("the plain material");
        let screen = [held.red, held.green, held.blue].map(|v| v * 255.);
        assert!(screen.iter().zip([61., 55., 40.]).all(|(at, want)| (at - want).abs() <= 2.), "Let's Go's colour is light: {screen:?} on the screen");

        let app = laid_made(pictured(), &[[0.03, 0.4, 0.8, 1.]], true);
        let twos = app.world().resource::<Assets<TwoColour>>();
        let held = twos.iter().map(|(_, m)| m.particle.first).next().expect("Diamond's wears the own material");
        let screen = [held.x, held.y, held.z].map(|v| v * 255.);
        assert!(screen.iter().zip([0.03, 0.4, 0.8]).all(|(at, want): (&f32, f32)| (at - want * 255.).abs() <= 2.), "Diamond's are screen values: {screen:?}");

        let fade: Vec<[f32; 4]> = (0..60).map(|i| { let v = i as f32 / 59.; [v, v, v, 1.] }).collect();
        let app = laid_made(pictured(), &fade, false);
        let kept = app.world().resource::<Assets<StandardMaterial>>().len();
        assert!((20..=65).contains(&kept), "a fade from black to white keeps no more than a material a step: {kept}");
    }

    #[test]
    fn a_strip_with_its_own_widths_is_that_wide_at_each_point() {
        let mut s = strip_of([0., 0., 2.]);
        s.strip = vec![([0., 0., 0.], [1.; 4]), ([0., 0., 1.], [1.; 4]), ([0., 0., 2.], [1.; 4])];
        s.strip_wide = vec![1., 2., 4.];
        let mesh = super::strip_mesh(&s, bevy::prelude::Vec3::Y, false, false, false);
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(at)) = mesh.attribute(bevy::prelude::Mesh::ATTRIBUTE_POSITION) else { panic!("places") };
        let wide: Vec<f32> = at.chunks(2).map(|c| (c[0][0] - c[1][0]).abs()).collect();
        assert_eq!(wide, [1., 2., 4.]);
    }

    /// BUG-5e1a7c4a: VINE WHIP's first two pictures were lost: a model spawned as its step begins is drawn a picture or two later.
    /// It is spawned a little ahead, and stays unseen until its step.
    #[test]
    fn a_model_spawned_ahead_of_its_step_is_not_seen() {
        use bevy::prelude::*;
        use bevy::ecs::system::RunSystemOnce;
        let mut world = bevy::ecs::world::World::new();
        world.insert_resource(Assets::<AnimationClip>::default());
        world.init_resource::<Assets<super::Glow>>();
        let model = world.spawn((super::MadeModel { handle: 0, file: "box.glb".into(), motion: 0, clip: None, secs: 0., looks: Default::default(), ahead: true }, Visibility::default())).id();
        world.run_system_once(super::pose).expect("the system runs");
        assert_eq!(world.get::<Visibility>(model), Some(&Visibility::Hidden));
    }

    /// BUG-5e1a7b7e: the scene's nodes come after the pass that spawns the model, and the model showed one picture at its rest
    /// pose (VINE WHIP's vine a stiff stick). It shows in the pass that first poses it, never ahead of it.
    #[test]
    fn a_models_first_picture_is_its_clips_pose_never_its_rest() {
        use bevy::prelude::*;
        use bevy::ecs::system::RunSystemOnce;
        let mut world = bevy::ecs::world::World::new();
        let mut clips = Assets::<AnimationClip>::default();
        let mut clip = AnimationClip::default();
        clip.set_duration(1.5);
        let clip = clips.add(clip);
        world.insert_resource(clips);
        world.init_resource::<Assets<super::Glow>>();
        let (graph, node) = AnimationGraph::from_clip(clip.clone());
        let graph = Assets::<AnimationGraph>::default().add(graph);
        let model = world.spawn(super::MadeModel { handle: 0, file: "vine.glb".into(), motion: 0, clip: Some((graph, node, clip)), secs: 0.25, looks: Default::default(), ahead: false }).id();
        world.run_system_once(super::pose).expect("the system runs");
        assert_eq!(world.get::<Visibility>(model), Some(&Visibility::Hidden), "its nodes are not in yet");
        let part = world.spawn((AnimationPlayer::default(), ChildOf(model))).id();
        world.run_system_once(super::pose).expect("the system runs");
        assert_eq!(world.get::<Visibility>(model), Some(&Visibility::Inherited));
        assert_eq!(world.get::<AnimationPlayer>(part).expect("its player").animation(node).expect("posed as it shows").seek_time(), 0.25);
    }

    /// The guard of the test above: a model with no clip waits for nothing and is shown at once.
    #[test]
    fn a_model_with_no_clip_is_shown_at_once() {
        use bevy::prelude::*;
        use bevy::ecs::system::RunSystemOnce;
        let mut world = bevy::ecs::world::World::new();
        world.insert_resource(Assets::<AnimationClip>::default());
        world.init_resource::<Assets<super::Glow>>();
        let model = world.spawn((super::MadeModel { handle: 0, file: "box.glb".into(), motion: 0, clip: None, secs: 0., looks: Default::default(), ahead: false }, Visibility::default())).id();
        world.run_system_once(super::pose).expect("the system runs");
        assert_eq!(world.get::<Visibility>(model), Some(&Visibility::Inherited));
    }

    #[test]
    fn a_models_clip_holds_its_last_pose_past_its_end() {
        use bevy::prelude::*;
        use bevy::ecs::system::RunSystemOnce;
        let mut world = bevy::ecs::world::World::new();
        let mut clips = Assets::<AnimationClip>::default();
        let mut clip = AnimationClip::default();
        clip.set_duration(1.5);
        let clip = clips.add(clip);
        world.insert_resource(clips);
        world.init_resource::<Assets<super::Glow>>();
        let (graph, node) = AnimationGraph::from_clip(clip.clone());
        let graph = Assets::<AnimationGraph>::default().add(graph);
        let model = world.spawn(super::MadeModel { handle: 0, file: "box.glb".into(), motion: 0, clip: Some((graph, node, clip)), secs: 2., looks: Default::default(), ahead: false }).id();
        let part = world.spawn((AnimationPlayer::default(), ChildOf(model))).id();
        world.run_system_once(super::pose).expect("the system runs");
        let at = world.get::<AnimationPlayer>(part).expect("its player").animation(node).expect("playing").seek_time();
        assert!(at < 1.5 && at > 1.49, "sought beyond its end a held clip is wrapped to its start: {at}");
    }

    /// HYPER BEAM's hit shot: the tubes' own places are behind the lens, the glow's on the target; the file's place orders both.
    /// HYPER BEAM's burst: its file lists the light (`flash`, added) after the smoke that covers, and Let's Go lays it over the
    /// clouds. By distance alone the clouds nearer the lens hid it.
    /// FLAME WHEEL's black band (-5) is laid over its gold one (-1): the lower number the renderer says is drawn later.
    #[test]
    fn of_two_parts_at_one_place_the_lower_order_number_is_drawn_over() {
        assert!(super::said_bias(-5) > super::said_bias(-1) && super::said_bias(-1) > super::said_bias(0));
        assert_eq!(super::said_bias(0), 0., "a part that says none stands where its distance puts it");
    }

    #[test]
    fn an_added_card_listed_after_a_covering_part_is_drawn_over_it() {
        let camera = Transform::from_xyz(0., 1., 6.).looking_at(Vec3::new(0., 1., 0.), Vec3::Y);
        let depth = |p: Vec3| (camera.rotation.inverse() * (p - camera.translation)).z;
        let (smoke, light) = (Vec3::new(0., 1., 2.), Vec3::new(0., 1., -0.5));
        let covers = std::collections::HashMap::from([("f".to_string(), vec![(3, depth(smoke)), (1, depth(light) - 1.)])]);
        let drawn = |n, own: Vec3| depth(own) + super::order_bias(&camera, None, super::nearest_cover(&covers, "f", n), n, own);
        assert!(drawn(6, light) > depth(smoke), "over the smoke listed ahead of it: {} under {}", drawn(6, light), depth(smoke));
        // A card listed ahead of every covering part, or of another file, keeps its own depth.
        assert_eq!(drawn(0, light), depth(light));
        assert_eq!(super::nearest_cover(&covers, "other", 6), None);
        // One already nearer than the cover stays where it is but for its place in the list.
        let near = Vec3::new(0., 1., 4.);
        assert!((drawn(6, near) - depth(near) - 0.06).abs() < 1e-4, "{}", drawn(6, near));
    }

    /// CRABHAMMER's claw is stored as screen values: its program reads it as light, every other picture as stored.
    #[test]
    fn a_programs_screen_picture_is_read_as_light_and_another_as_stored() {
        let srgb = |screen| {
            let mut s = bevy::image::ImageLoaderSettings::default();
            super::program_settings([0, 0], screen, &mut s);
            s.is_srgb
        };
        assert!(srgb(true) && !srgb(false));
    }

    #[test]
    fn the_parts_of_a_stretched_mesh_file_are_drawn_in_the_files_turn() {
        let camera = Transform::from_xyz(1.2, 0.2, 3.4).looking_at(Vec3::new(0., 0.1, 0.4), Vec3::Y);
        let depth = |p: Vec3| (camera.rotation.inverse() * (p - camera.translation)).z;
        let file = Some([0.; 3]);
        let drawn = |file, n, own: Vec3| depth(own) + super::order_bias(&camera, file, None, n, own);
        let (tail, target) = (Vec3::new(0., 0., 9.75), Vec3::ZERO);
        assert!((drawn(file, 8, tail) + 3.53).abs() < 0.005, "{}", drawn(file, 8, tail));
        assert!((drawn(file, 12, target) + 3.49).abs() < 0.005, "{}", drawn(file, 12, target));
        for n in [8, 9] {
            assert!((drawn(file, n + 1, tail) - drawn(file, n, tail) - 0.01).abs() < 1e-4);
        }
        // A file with no stretched mesh keeps each part's own depth.
        let card = Vec3::new(0., 0., -1.05);
        assert!((drawn(None, 3, card) + 4.58).abs() < 0.005, "{}", drawn(None, 3, card));
    }
    /// THUNDERBOLT's bolt is a mesh in its emitter's own plane, running from the root 6 m along the effect's +z. PIKACHU on the
    /// player's side faces half a turn from the foe: the bolt runs the way PIKACHU faces, not away behind it.
    #[test]
    fn an_own_plane_mesh_turns_with_the_pokemon_it_hangs_on() {
        use super::{made_move, mesh_scale, mesh_turn};
        use bevy::prelude::{Quat, Vec3};
        let text = r#"{"format":1,"move":{"rate":60,"end":60,"steps":[{"at":0,"to":60,"do":"particle","handle":1,"file":"f"}]},"files":{"f":[
            {"count":1,"life":60,"size":[0.6,0.6,0.6],"draw":"own","mesh":{"pos":[[0,0,0],[100,0,0],[0,0,1000]],"uv":[[0,0],[1,0],[0,1]],"tris":[0,1,2]}}]}}"#;
        let made = made_move::Made::parse(text).expect("the made-up move reads");
        for (yaw, end) in [(std::f32::consts::PI, Vec3::new(0., 0., -6.)), (std::f32::consts::FRAC_PI_2, Vec3::new(6., 0., 0.))] {
            let s = made.sprites(10., |_, _| made_move::Anchor { pos: [0.; 3], yaw }).remove(0);
            let far = Vec3::from(s.pos) + mesh_turn("own", &s, Quat::IDENTITY, Vec3::Z) * (mesh_scale(&s) * Vec3::new(0., 0., 1000.));
            assert!(far.abs_diff_eq(end, 1e-3), "turned {yaw}: {far}");
        }
    }

    /// THUNDERBOLT's camera pans from the user's shot to the target's, both written to one side. The two face each other: the camera
    /// stays on that side of the row the whole way and does not fly across it through the bolt.
    #[test]
    fn a_camera_keeps_to_one_side_of_the_row_from_the_user_to_the_target() {
        use super::{made_move::{Anchor, Shot}, shot_pose};
        use bevy::prelude::Vec3;
        // The user at the origin facing +z, the target 6 m off facing it.
        let anchor = |who: usize, _: u32| if who == 0 { Anchor { pos: [0.; 3], yaw: 0. } } else { Anchor { pos: [0., 0., 6.], yaw: std::f32::consts::PI } };
        let own = (Vec3::new(1., 2., 3.), Vec3::ZERO, 0.7);
        let of = |who, eye, look| shot_pose(Some(Shot { who, node: 5, eye, look, fov: 30., own: false, since: 0., twin: None }), anchor, own);
        let (user, target) = (of(0, [300., 30., 350.], [50., 10., 0.]), of(1, [250., 40., 350.], [0., 20., 0.]));
        for (share, side) in [(0., -3.0), (0.5, -2.75), (1., -2.5)] {
            let eye = user.0.lerp(target.0, share);
            assert!((eye.x - side).abs() < 1e-3, "at {share} of the way: {eye}");
        }
        assert!((user.0.z - 3.5).abs() < 1e-3 && (user.0.y - 0.3).abs() < 1e-3, "forward and height stay the user's own: {}", user.0);
        assert!((user.1.x + 0.5).abs() < 1e-3, "the point looked at is on that side too: {}", user.1);
    }

    /// HYPER BEAM's camera of frames 119 to 174 stands (150, 90, 700) from the mouth and looks at (-120, -40, 0) through a lens of
    /// 30. On its one side of the row the beam's root, the mouth, shows a third of the half-width left of the middle and a sixth
    /// of the half-height above it.
    #[test]
    fn the_beams_root_shows_left_of_the_middle_from_the_users_shot() {
        use super::{made_move::{Anchor, Shot}, shot_pose};
        use bevy::prelude::Vec3;
        let mouth = |_: usize, _: u32| Anchor { pos: [0.; 3], yaw: 0. };
        let shot = Shot { who: 0, node: 2, eye: [150., 90., 700.], look: [-120., -40., 0.], fov: 30., own: false, since: 0., twin: None };
        let (eye, look, lens) = shot_pose(Some(shot), mouth, (Vec3::ONE, Vec3::ZERO, 0.7));
        let ahead = (look - eye).normalize();
        let right = ahead.cross(Vec3::Y).normalize();
        let half = (Vec3::ZERO - eye).dot(ahead) * (lens / 2.).tan();
        let at = [(Vec3::ZERO - eye).dot(right) / (half * 16. / 9.), (Vec3::ZERO - eye).dot(right.cross(ahead)) / half];
        assert!((at[0] + 0.33).abs() < 0.01 && (at[1] - 0.17).abs() < 0.01, "{at:?}");
    }

    /// SOLAR BEAM's sky shot (track 110) with its ball at the unseen point and the beam's set going with it: (points 1, 2 and 3 m
    /// along the set's way and a ring about the ball, the camera's eye, where a point shows in the picture's half sizes).
    fn sky_shot() -> (Vec<super::made_move::Sprite>, super::made_move::Sprite, bevy::prelude::Vec3, impl Fn(bevy::prelude::Vec3) -> [f32; 2]) {
        use super::{made_move::{Anchor, Made, Shot}, shot_pose};
        use bevy::prelude::Vec3;
        let user = |_: usize, _: u32| Anchor { pos: [0.; 3], yaw: 0. };
        let m = Made::parse(
            r#"{"format":1,"move":{"rate":60,"end":100,"steps":[
                {"at":0,"to":100,"do":"model","handle":20,"file":"m"},
                {"at":0,"to":0,"do":"model_place","handle":20,"who":0,"node":5,"pos":[0,400,-50]},
                {"at":0,"to":100,"do":"particle","handle":8,"file":"f"},
                {"at":0,"to":100,"do":"particle_follow_model","handle":8,"model":20,"on_pos":1,"on_turn":1,"offset":[0,0,0],"turn":[40,-10,0]}]},
              "files":{"f":[{"count":1,"every":100,"duration":1,"life":60,"size":[10,10,10],"follows":true,"path":[[0,0,0,100]]},
                {"count":1,"every":100,"duration":1,"life":60,"size":[10,10,10],"follows":true,"path":[[0,0,0,200]]},
                {"count":1,"every":100,"duration":1,"life":60,"size":[10,10,10],"follows":true,"path":[[0,0,0,300]]},
                {"count":1,"every":100,"duration":1,"life":60,"size":[200,200,200],"draw":"own","follows":true,"turn3":[[-1.5708,0],[0,0],[0,0]],
                 "mesh":{"pos":[[100,0,0],[0,0,100],[-100,0,0]],"uv":[[0,0],[1,0],[1,1]],"tris":[0,1,2]}}]},"models":{"m":"m.glb"}}"#,
        )
        .expect("the made-up move reads");
        let mut all = m.sprites(2., user);
        let ring = all.iter().position(|s| s.emitter == 3).map(|n| all.remove(n)).expect("the ring");
        all.sort_by_key(|s| s.emitter);
        let shot = Shot { who: 0, node: 5, eye: [200., 20., 450.], look: [0., 280., 50.], fov: 34.5, own: false, since: 0., twin: None };
        let (eye, look, lens) = shot_pose(Some(shot), user, (Vec3::ONE, Vec3::ZERO, 0.7));
        let ahead = (look - eye).normalize();
        let right = ahead.cross(Vec3::Y).normalize();
        let seen = move |p: Vec3| {
            let half = (p - eye).dot(ahead) * (lens / 2.).tan();
            [(p - eye).dot(right) / (half * 16. / 9.), (p - eye).dot(right.cross(ahead)) / half]
        };
        (all, ring, eye, seen)
    }

    /// The beam leaves the ball down across the sky shot's picture toward the eye (BUG-5e1a7bf7): level, it climbed past the top.
    #[test]
    fn the_beam_runs_down_and_across_the_sky_shots_picture() {
        use bevy::prelude::Vec3;
        let (along, ring, eye, seen) = sky_shot();
        let points: Vec<Vec3> = std::iter::once(Vec3::from(ring.pos)).chain(along.iter().map(|s| Vec3::from(s.pos))).collect();
        for pair in points.windows(2) {
            let (a, b) = (seen(pair[0]), seen(pair[1]));
            assert!(b[1] < a[1] && b[0] > a[0] && pair[1].distance(eye) < pair[0].distance(eye), "{a:?} then {b:?}");
        }
        let last = seen(points[3]);
        assert!(last[0].abs() < 1. && last[1].abs() < 1., "{last:?}");
    }

    /// The ball stands inside its rings in the sky shot, each ring's own axis the beam's way (BUG-5e1a7bf7).
    #[test]
    fn the_ball_stands_inside_its_rings_in_the_sky_shot() {
        use bevy::prelude::{Quat, Vec3};
        let (along, ring, _, seen) = sky_shot();
        let [x, y, z] = ring.turn3.expect("a mesh turned as its set is");
        let turned = Quat::from_rotation_y(y) * Quat::from_rotation_x(x) * Quat::from_rotation_z(z);
        let way = (Vec3::from(along[0].pos) - Vec3::from(ring.pos)).normalize();
        assert!((turned * Vec3::Y).dot(way).abs() > 0.999, "{:?} along {way:?}", turned * Vec3::Y);
        for k in 0..12 {
            let a = k as f32 * std::f32::consts::TAU / 12.;
            // (1.57 m: the row's own ring at its size key, 49 cm times 4 times the set's 0.8)
            let at = seen(Vec3::from(ring.pos) + turned * Vec3::new(1.57 * a.cos(), 0., 1.57 * a.sin()));
            // (the outer ring is as high as the picture in Let's Go, design line 55: at this size its top passes the edge by 8 in 100)
            assert!(at[0].abs() < 1. && at[1].abs() < 1.1, "{at:?}");
        }
        let ball = seen(Vec3::from(ring.pos));
        assert!(ball[0].abs() < 1. && ball[1].abs() < 1., "{ball:?}");
    }

    /// HYPER BEAM's and HYDRO PUMP's beam is a half shell: laid along its flight and no more, its hollow faced the ground and the
    /// camera saw a level plate edge on. Rolled about its way, its own z axis points at the eye.
    /// A camera measured from a standing place (`camera_spot`): 5 m before the user at 1 m, looking back level; the same from the
    /// target's and from between them.
    #[test]
    fn a_spot_camera_is_measured_from_the_standing_place() {
        let anchor = |who: usize, _: u32| Anchor { pos: [0., 0., if who == 0 { 0. } else { 6. }], yaw: 0. };
        let own = (Vec3::ZERO, Vec3::Z, 1.);
        let of = |who| shot_pose(Some(Shot { who, node: 0, eye: [0., 100., 500.], look: [0., 100., 0.], fov: 40., own: false, since: 0., twin: None }), anchor, own);
        // Computed places: compared within a hundredth of a millimetre, never to the last digit.
        let near = |a: Vec3, b: Vec3| assert!(a.abs_diff_eq(b, 1e-5), "{a} {b}");
        near(of(0).0, Vec3::new(0., 1., 5.));
        near(of(0).1, Vec3::new(0., 1., 0.));
        near(of(1).0, Vec3::new(0., 1., 11.));
        near(of(2).0, Vec3::new(0., 1., 8.));
    }

    #[test]
    fn a_stretched_mesh_rolls_to_the_eye_and_a_reaching_card_lies_along_its_way() {
        use super::{drawn, made_move};
        use bevy::prelude::{Quat, Vec3};
        // A flat card that was told which way it reaches (the ball's beam) lies along it, not on the floor.
        let m = made_move::Made::parse(r#"{"format":1,"move":{"rate":60,"end":20,"steps":[{"at":0,"to":20,"do":"particle","handle":1,"file":"f"}]},
            "files":{"f":[{"count":1,"every":100,"duration":1,"life":100,"size":[40,50,70],"draw":"flat","follows":true}]}}"#).expect("reads");
        let mut one = m.sprites(0., |_, _| made_move::Anchor { pos: [0.; 3], yaw: 0. }).remove(0);
        one.along = Some([1., 0., 0.]);
        let t = drawn("flat", [0.; 3], false, &one, Quat::IDENTITY);
        assert!((t.rotation * Vec3::Y - Vec3::X).length() < 1e-4, "{:?}", t.rotation * Vec3::Y);
    }

    /// BUG-5e1a7c35: eight slabs spread evenly lean in over the middle and stand so once their curve has ended.
    #[test]
    fn eight_slabs_spread_evenly_lean_in_over_the_middle() {
        use super::{made_move, mesh_turn, stood};
        use bevy::prelude::{Quat, Vec3};
        let text = r#"{"format":1,"move":{"game":"bdsp","rate":30,"end":60,"steps":[{"at":0,"to":60,"do":"particle","handle":1,"file":"f"}]},"files":{"f":[
            {"count":8,"parts":8,"duration":1,"life":60,"speed":10,"drag":0.8,"shape":"circle","radius":[100,100,100],"size":[1,1,1],"draw":"mesh","stands":"way",
             "turn3":[[-2.9671,0],[0,0],[0,0]],"spin_across":[[0.0582,0],[0,0]],"spin_across_keys":[[[0,1],[0.25,0]],[]],
             "mesh":{"pos":[[0,0,0],[1,0,0],[0,0,10]],"uv":[[0,0],[1,0],[0,1]],"tris":[0,1,2]}}]}}"#;
        let made = made_move::Made::parse(text).expect("the made-up move reads");
        for frame in [40., 55.] {
            let slabs = made.sprites(frame, |_, _| made_move::Anchor { pos: [0.; 3], yaw: 0. });
            assert_eq!(slabs.len(), 8);
            let mut round = slabs.iter().map(|s| s.pos[2].atan2(s.pos[0])).collect::<Vec<_>>();
            round.sort_by(f32::total_cmp);
            assert!(round.windows(2).all(|w| (w[1] - w[0] - std::f32::consts::FRAC_PI_4).abs() < 1e-3), "{round:?}");
            for s in &slabs {
                let long = stood("way", Quat::IDENTITY, mesh_turn("mesh", s, Quat::IDENTITY, Vec3::Z), s.along) * Vec3::Z;
                let out = Vec3::new(s.pos[0], 0., s.pos[2]).normalize();
                assert!(long.dot(out) < -0.5 && (0.565..0.644).contains(&long.y), "at {frame}: {long} {out}");
            }
        }
    }

    /// EARTH POWER's two slab rows as the made file holds them (414.json, design/earth-power-rocks-design-1231.md rule 1), the set at
    /// its step's 1.5 round a target who faces the user: eight large slabs stand about 2.2 m out and lean in, sixteen small ones steeper.
    #[test]
    fn earth_powers_own_slabs_close_in() {
        use super::{made_move, mesh_turn, stood};
        use bevy::prelude::{Quat, Vec3};
        let mesh = r#""draw":"mesh","stands":"way","follows":true,"shape":"circle","radius":[100,100,100],"drag":0.65,"damps_all":true,"duration":2,"every":0,
            "rotation":2.8798,"rotation_random":2.0,"turn3":[[-2.9671,0],[0,0],[2.8798,2.0]],
            "mesh":{"pos":[[0,0,0],[1,0,0],[0,0,10]],"uv":[[0,0],[1,0],[0,1]],"tris":[0,1,2]}"#;
        let large = mesh.replace("\"drag\":0.65", "\"drag\":0.8");
        let text = format!(
            r#"{{"format":1,"move":{{"game":"bdsp","rate":30,"end":120,"steps":[{{"at":42,"to":96,"do":"particle","handle":1,"file":"f"}},
              {{"at":42,"to":42,"do":"particle_place","handle":1,"who":1,"node":0,"pos":[0,0,0]}},
              {{"at":42,"to":42,"do":"particle_scale","handle":1,"scale":[1.5,1.5,1.5],"relative":1}},
              {{"at":42,"to":53,"do":"move_to","who":1,"toward":1,"node":0,"offset":[0,50,0]}}]}},"files":{{"f":[
            {{"delay":1,"count":8,"parts":8,"life":60,"speed":10,"size":[30,40,50],"size_random":[0.3,0.3,0.3],"spin_across":[[0.0582,0],[0,0]],
              "spin_across_keys":[[[0,1],[0.0625,0.8906],[0.125,0.625],[0.1875,0.2969],[0.25,0]],[]],{large}}},
            {{"delay":3,"count":16,"parts":16,"life":50,"speed":40,"speed_share":0.5,"scatter":[20,20,20],"size":[20,20,30],"size_random":[0.5,0.5,0.5],
              "spin_across":[[0.1745,0],[0,0]],"spin_across_keys":[[[0,1],[0.0625,0.8906],[0.125,0.625],[0.1875,0.2969],[0.25,0]],[]],
              "spin_across_keys_low":[[[0,0.5],[0.0625,0.4219],[0.125,0.25],[0.1875,0.0781],[0.25,0]],[]],{mesh}}}]}}}}"#
        );
        let made = made_move::Made::parse(&text).expect("the made-up move reads");
        let way = |s: &made_move::Sprite| stood("way", Quat::IDENTITY, mesh_turn("mesh", s, Quat::IDENTITY, Vec3::Z), s.along) * Vec3::Z;
        // Section 9.4: the figures that tell the player from the rows. The place is held at 42, the foe then on the ground, and drawn with
        // the foe where it stands or lifted 0.5 m by the row's own `move_to` (the game's anchor is the live body's).
        for (frame, lift) in [(58., 0.), (85., 0.), (58., 0.5), (85., 0.5)] {
            let foe = |y: f32| move |_: usize, _: u32| made_move::Anchor { pos: [0., y, 0.], yaw: std::f32::consts::PI };
            let mut held = made_move::Stood::default();
            held.take((1, 0), &made, 42., foe(0.));
            let slabs = made.sprites_stood(frame, &held, foe(lift));
            for (emitter, count) in [(0, 8), (1, 16)] {
                let of: Vec<_> = slabs.iter().filter(|s| s.emitter == emitter).collect();
                assert_eq!(of.len(), count, "at {frame} lifted {lift}");
                for s in of {
                    let long = way(s);
                    let foot = Vec3::new(s.pos[0], 0., s.pos[2]);
                    let inward = Vec3::new(long.x, 0., long.z).normalize().dot(-foot.normalize());
                    assert!(s.pos[1] > -0.3, "at {frame} lifted {lift}: {:?}", s.pos);
                    if emitter == 0 {
                        assert!((2.10..2.30).contains(&foot.length()), "at {frame} lifted {lift}: foot {}", foot.length());
                        assert!(s.pos[1] < 0.02, "at {frame} lifted {lift}: point {}", s.pos[1]);
                        assert!((0.565..0.644).contains(&long.y), "at {frame} lifted {lift}: up {long}");
                        assert!(inward > 0.866, "at {frame} lifted {lift}: inward {inward} {long} {foot}");
                        // (the made row's mesh is 3.0 long and 1.171 wide)
                        assert!((1.57..2.26).contains(&(3.0 * s.deep)), "at {frame} lifted {lift}: long {}", 3.0 * s.deep);
                        assert!((0.26..0.53).contains(&(1.171 * s.size[0])), "at {frame} lifted {lift}: wide {}", 1.171 * s.size[0]);
                    } else {
                        assert!(inward > 0. && (0.655..0.995).contains(&long.y), "at {frame} lifted {lift}: {long} {foot}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_stretched_mesh_rolls_to_the_eye() {
        use super::{made_move, mesh_turn};
        use bevy::prelude::{Quat, Vec3};
        let text = r#"{"format":1,"move":{"rate":60,"end":60,"steps":[{"at":0,"to":60,"do":"particle","handle":1,"file":"f"}]},"files":{"f":[
            {"count":1,"life":60,"size":[1,1,1],"draw":"stretched","speed":0.005,"direction":[0,0,1]}]}}"#;
        let made = made_move::Made::parse(text).expect("the made-up move reads");
        let mut s = made.sprites(10., |_, _| made_move::Anchor { pos: [0.; 3], yaw: 0. }).remove(0);
        s.along = Some([0., 0., -1.]);
        for (eye, wanted) in [(Vec3::new(1., 0.25, 2.8), Vec3::new(0.97, 0.24, 0.)), (Vec3::new(-1., 0.25, 2.8), Vec3::new(-0.97, 0.24, 0.))] {
            let turn = mesh_turn("stretched", &s, Quat::IDENTITY, eye);
            assert!((turn * Vec3::Z).abs_diff_eq(wanted, 0.01), "{eye:?}: {:?}", turn * Vec3::Z);
            assert!((turn * Vec3::Y).abs_diff_eq(-Vec3::Z, 1e-4), "it still lies along its way");
        }
    }

    /// The bolts about HYPER BEAM's beam are stretched meshes with a chance turn about their length: each shows its own face. A
    /// beam layer's turn is a fixed half turn, part of how the emitter lies: it keeps its front to the eye.
    #[test]
    fn a_stretched_bolt_keeps_its_chance_turn_and_a_beam_layer_its_front() {
        use super::{made_move, mesh_turn};
        use bevy::prelude::{Quat, Vec3};
        let faces = |turn3: &str| {
            let text = r#"{"format":1,"move":{"rate":60,"end":60,"steps":[{"at":0,"to":60,"do":"particle","handle":1,"file":"f"}]},"files":{"f":[
                {"count":1,"every":6,"duration":30,"life":60,"size":[1,1,1],"draw":"stretched","speed":0.005,"direction":[0,0,1],"turn3":TURN,
                "mesh":{"pos":[[0,0,0],[1,0,0],[0,1,0]],"uv":[[0,0],[1,0],[0,1]],"tris":[0,1,2]}}]}}"#;
            let made = made_move::Made::parse(&text.replace("TURN", turn3)).expect("the made-up move reads");
            made.sprites(20., |_, _| made_move::Anchor { pos: [0.; 3], yaw: 0. }).into_iter().map(|mut s| {
                s.along = Some([0., 0., -1.]);
                mesh_turn("stretched", &s, Quat::IDENTITY, Vec3::new(1., 0., 2.8)) * Vec3::Z
            }).collect::<Vec<_>>()
        };
        let bolts = faces("[[0,0],[6.2832,1],[0,0]]");
        assert!(bolts.len() > 1 && !bolts[0].abs_diff_eq(bolts[1], 0.05), "{bolts:?}");
        for front in faces("[[0,0],[3.1416,0],[0,0]]") {
            assert!(front.abs_diff_eq(Vec3::X, 0.01), "{front:?}");
        }
    }

    /// Let's Go's stand byte 6: its program builds the particle from its flight and the emitter's upright alone (the long side the
    /// flight, the width level across it), so the eye's place turns neither a card nor a mesh of it.
    #[test]
    fn a_particle_laid_along_its_flight_is_never_turned_to_the_eye() {
        use super::{drawn, made_move, mesh_turn};
        use bevy::prelude::{Quat, Vec3};
        let text = r#"{"format":1,"move":{"rate":60,"end":60,"steps":[{"at":0,"to":60,"do":"particle","handle":1,"file":"f"}]},"files":{"f":[
            {"count":1,"life":60,"size":[1,4,1],"draw":"along","push":0.005,"direction":[0,0,1]}]}}"#;
        let made = made_move::Made::parse(text).expect("the made-up move reads");
        let s = made.sprites(10., |_, _| made_move::Anchor { pos: [0.; 3], yaw: 0. }).remove(0);
        let way = Vec3::from(s.along.expect("it is told the way it flies"));
        assert!(way.abs_diff_eq(Vec3::Z, 1e-3), "{way:?}");
        for eye in [Quat::IDENTITY, Quat::from_rotation_y(1.2), Quat::from_rotation_x(-0.8)] {
            let card = drawn("along", [0.; 3], false, &s, eye).rotation;
            assert!((card * Vec3::Y).abs_diff_eq(way, 1e-4), "{:?}", card * Vec3::Y);
            assert!((card * Vec3::Z).abs_diff_eq(Vec3::Y, 1e-4), "it lies level: {:?}", card * Vec3::Z);
            let mesh = mesh_turn("along", &s, Quat::IDENTITY, eye * Vec3::Z);
            assert!((mesh * Vec3::Y).abs_diff_eq(way, 1e-4) && (mesh * Vec3::Z).abs_diff_eq(Vec3::Y, 1e-4), "{mesh:?}");
        }
    }

    /// One along particle of a made-up row, at frame 10: the card's and the mesh's turns.
    fn along_turns(row: &str, steps: &str) -> (super::made_move::Sprite, [bevy::prelude::Quat; 2]) {
        use super::{drawn, made_move, mesh_turn};
        use bevy::prelude::{Quat, Vec3};
        let text = format!(r#"{{"format":1,"move":{{"rate":60,"end":60,"steps":[{{"at":0,"to":60,"do":"particle","handle":1,"file":"f"}}{steps}]}},"files":{{"f":[{{"count":1,"life":60,"size":[1,4,1],"draw":"along","push":0.005{row}}}]}}}}"#);
        let made = made_move::Made::parse(&text).expect("the made-up move reads");
        let s = made.sprites(10., |_, _| made_move::Anchor { pos: [0.; 3], yaw: 0. }).remove(0);
        let card = drawn("along", [0.; 3], false, &s, Quat::IDENTITY).rotation;
        let mesh = mesh_turn("along", &s, Quat::IDENTITY, Vec3::Z);
        (s, [card, mesh])
    }

    /// BUG-5e1a7bfd: Let's Go's vertex program crosses the flight with the emitter's own upright (column y of its matrix), not the
    /// world's: an emitter turned a quarter about x lays a card flying sideways with its face along the set's forward line.
    #[test]
    fn a_card_along_its_flight_lies_across_its_emitters_own_upright() {
        use super::drawn;
        use bevy::prelude::{Quat, Vec3};
        let (s, [card, _]) = along_turns(r#","direction":[1,0,0],"tilt":[1.5708,0,0]"#, "");
        assert!((card * Vec3::Y).abs_diff_eq(Vec3::X, 1e-3), "{:?}", card * Vec3::Y);
        assert!((card * Vec3::Z).cross(Vec3::Z).length() < 1e-3, "its face along the emitter's upright: {:?}", card * Vec3::Z);
        for eye in [Quat::from_rotation_y(1.2), Quat::from_rotation_x(-0.8)] {
            assert!(drawn("along", [0.; 3], false, &s, eye).rotation.abs_diff_eq(card, 1e-4), "the eye has no say");
        }
    }

    #[test]
    fn a_mesh_along_its_flight_lies_across_its_emitters_own_upright() {
        use bevy::prelude::Vec3;
        let (_, [_, mesh]) = along_turns(r#","direction":[1,0,0],"tilt":[1.5708,0,0]"#, "");
        assert!((mesh * Vec3::Y).abs_diff_eq(Vec3::X, 1e-3) && (mesh * Vec3::Z).cross(Vec3::Z).length() < 1e-3, "{:?}", mesh * Vec3::Z);
    }

    #[test]
    fn a_part_flying_straight_along_its_emitters_upright_is_crossed_with_the_emitters_z() {
        use bevy::prelude::Vec3;
        let (_, [card, _]) = along_turns(r#","direction":[0,1,0]"#, "");
        assert!((card * Vec3::X).abs_diff_eq(Vec3::X, 1e-3), "no turn: as before, {:?}", card * Vec3::X);
        // (a quarter about z: the upright lies along -x, the flight along it, the emitter's z stays)
        let (_, [card, _]) = along_turns(r#","direction":[-1,0,0],"tilt":[0,0,1.5708]"#, "");
        let want = Vec3::NEG_X.cross(Vec3::Z);
        assert!((card * Vec3::X).abs_diff_eq(want, 1e-3), "{:?} not {want:?}", card * Vec3::X);
    }

    #[test]
    fn a_set_turned_about_x_turns_such_a_card_with_it() {
        use bevy::prelude::Vec3;
        let turn = |rot: &str| format!(r#",{{"at":0,"to":0,"do":"particle_turn","handle":1,"rot":[{rot}]}}"#);
        let (s, [card, _]) = along_turns(r#","direction":[1,0,0]"#, &turn("90,0,0"));
        let way = Vec3::from(s.along.expect("the way"));
        assert!((card * Vec3::Z).dot(Vec3::Y).abs() < 1e-3 && (card * Vec3::Z).dot(way).abs() < 1e-3, "the set's upright lies level: {:?}", card * Vec3::Z);
        let (_, [card, _]) = along_turns(r#","direction":[1,0,0]"#, &turn("0,90,0"));
        assert!((card * Vec3::Z).abs_diff_eq(Vec3::Y, 1e-3), "a turn about y alone leaves the world's upright: {:?}", card * Vec3::Z);
    }

    /// PSYBEAM's shard row (row 2 of ew060_df_hit01.ptcl) with its set placed on the one hit and turned at the user, who stands
    /// along -z of him: the shards at frame 96, each with its card's turn.
    fn psybeam_shards(spread: &str) -> Vec<(super::made_move::Sprite, bevy::prelude::Quat)> {
        use super::{drawn, made_move};
        use bevy::prelude::Quat;
        let row = r#"{"name":"wind_bashi01","delay":6,"duration":24,"count":5.0,"every":4,"life":16,"size":[16.0,16.0,16.0],"size_random":[0.25,0.25,0.25],"speed":0.0,"push":0.5,"direction":[0.0,0.0,0.001],"radius":[0.0,0.0,0.0],"follows":true,"draw":"along","shape":"circle","pivot":[0.0,0.45,0.0],"grow":[[0.0,0.98,0.98,0.98],[0.33,2.62,4.96,2.62],[1.0,3.46,5.74,3.46]],"tilt":[1.5708,0.0,0.0]SPREAD}"#.replace("SPREAD", spread);
        let text = format!(r#"{{"format":1,"move":{{"rate":60,"end":200,"steps":[
            {{"at":84,"to":144,"do":"particle","handle":5,"file":"f"}},
            {{"at":84,"to":84,"do":"particle_place","handle":5,"who":1,"node":5,"pos":[0.0,0.0,0.0],"rate":100,"by_size":1,"ease":0}},
            {{"at":84,"to":84,"do":"particle_turn_to","handle":5,"toward":0}},
            {{"at":84,"to":84,"do":"particle_scale","handle":5,"scale":[0.9,0.9,0.9],"relative":1,"ease":0}}]}},"files":{{"f":[{row}]}}}}"#);
        let made = made_move::Made::parse(&text).expect("the made-up move reads");
        let stand = |who: usize, _| match who {
            0 => made_move::Anchor { pos: [0., 0., -3.], yaw: 0. },
            _ => made_move::Anchor { pos: [0.; 3], yaw: std::f32::consts::PI },
        };
        made.sprites(96., stand).into_iter().map(|s| { let card = drawn("along", [0.; 3], false, &s, Quat::IDENTITY).rotation; (s, card) }).collect()
    }

    #[test]
    fn psybeams_hit_shards_show_their_faces_to_the_users_side() {
        use bevy::prelude::Vec3;
        let shards = psybeam_shards(r#","spread":70"#);
        assert!(shards.len() >= 10, "{}", shards.len());
        let user = Vec3::NEG_Z;
        let ways: Vec<Vec3> = shards.iter().map(|(s, _)| Vec3::from(s.along.expect("it flies"))).collect();
        for (i, a) in ways.iter().enumerate() {
            assert!(ways[..i].iter().all(|b| a.distance(*b) > 1e-4), "two shards share a way: {a:?}");
            assert!(a.angle_between(user) < 78_f32.to_radians(), "{a:?}");
        }
        let off = ways.iter().filter(|a| a.angle_between(user) > 20_f32.to_radians()).count();
        assert!(off * 5 >= ways.len() * 4, "{off} of {}", ways.len());
        for (_, card) in &shards {
            let side = *card * Vec3::X;
            assert!(side.dot(user).abs() < 1e-3, "an eye on the line to the user sees its whole width: {side:?}");
        }
    }

    /// The vertex program's fallback (its lines 124 to 128 and 178 to 182): a flight along the upright is crossed with the
    /// emitter's z, and the card lies level.
    #[test]
    fn a_shard_flying_exactly_along_its_upright_lies_level_as_lets_gos_program_lays_it() {
        use bevy::prelude::Vec3;
        for (_, card) in psybeam_shards("") {
            assert!((card * Vec3::Y).dot(Vec3::NEG_Z) > 0.999, "{:?}", card * Vec3::Y);
            assert!((card * Vec3::X).dot(Vec3::X).abs() > 0.999 && (card * Vec3::Z).dot(Vec3::Y).abs() > 0.999, "{:?}", card * Vec3::Z);
        }
    }

    #[test]
    fn a_mesh_is_made_as_large_as_its_file_says_each_way() {
        use super::{made_move, mesh_scale};
        use bevy::prelude::Vec3;
        let text = r#"{"format":1,"move":{"rate":60,"end":60,"steps":[{"at":0,"to":60,"do":"particle","handle":1,"file":"f"}]},"files":{"f":[
            {"count":1,"life":60,"size":[100,300,200],"draw":"stretched"}]}}"#;
        let mut s = made_move::Made::parse(text).expect("the made-up move reads").sprites(10., |_, _| made_move::Anchor { pos: [0.; 3], yaw: 0. }).remove(0);
        s.screen = false;
        assert!(mesh_scale(&s).abs_diff_eq(Vec3::new(1., 3., 2.), 1e-4), "{:?}", mesh_scale(&s));
        // (Diamond's too: D-2337; its air, 600 by 5000 by 600, became a ball under the ground)
        s.screen = true;
        assert!(mesh_scale(&s).abs_diff_eq(Vec3::new(1., 3., 2.), 1e-4), "{:?}", mesh_scale(&s));
    }

    #[test]
    fn a_stretched_mesh_lies_along_its_flight() {
        use super::{made_move, mesh_turn};
        use bevy::prelude::{Quat, Vec3};
        // HYPER BEAM's and HYDRO PUMP's beams: made along +y, "stretched", flying along z: they stood upright on the target.
        let text = r#"{"format":1,"move":{"rate":60,"end":60,"steps":[{"at":0,"to":60,"do":"particle","handle":1,"file":"f"}]},"files":{"f":[
            {"count":1,"life":60,"size":[1,1,1],"draw":"stretched","speed":0.005,"direction":[0,0,1]}]}}"#;
        let made = made_move::Made::parse(text).expect("the made-up move reads");
        let mut s = made.sprites(10., |_, _| made_move::Anchor { pos: [0.; 3], yaw: 0. }).remove(0);
        s.along = Some([0., 0., 1.]);
        let end = mesh_turn("stretched", &s, Quat::IDENTITY, Vec3::X) * Vec3::Y;
        assert!(end.abs_diff_eq(Vec3::Z, 1e-4), "{end:?}");
        assert!((mesh_turn("mesh", &s, Quat::IDENTITY, Vec3::X) * Vec3::Y).abs_diff_eq(Vec3::Y, 1e-4), "one that is not stretched stands as made");
    }
    /// A model that stands 2.2 m tall and idles 0.6 m up: a camera placed by its mouth with no named point counts from where it
    /// floats, so its head is inside the lens (30 degrees) of HYPER BEAM's first shot.
    #[test]
    fn a_body_beside_lets_gos_is_its_drawn_height_over_its_battle_height() {
        use super::{body_beside, body_measure};
        assert!((body_beside(2.02, Some(1.496)) - 1.35).abs() < 1e-3);
        assert!((body_beside(0.60, Some(0.642)) - 0.935).abs() < 1e-3);
        assert_eq!(body_beside(0.63, None), 1.);
        // the camera's measure stays the drawn height
        assert_eq!((body_measure(0.63), body_measure(1.37)), (0.63, 1.37));
    }

    #[test]
    fn a_hovering_models_points_are_counted_from_where_it_floats() {
        use super::{anchor_at, hovering};
        use bevy::prelude::Vec3;
        assert_eq!(hovering(Vec3::ZERO, 0.6, 0), Vec3::ZERO, "the ground under it stays on the ground");
        let point = Vec3::from(anchor_at(hovering(Vec3::ZERO, 0.6, 2), 0, 2.2, 2, None).pos);
        assert!((point.y - (0.6 + 2.2 * 0.65)).abs() < 1e-4, "{point}");
        let (eye, head) = (point + Vec3::new(1.2, 0.6, 3.0), Vec3::new(0., 0.6 + 2.2, 0.));
        let pitch = |to: Vec3| (to - eye).y.atan2(Vec3::new((to - eye).x, 0., (to - eye).z).length()).to_degrees();
        assert!((pitch(head) - pitch(point)).abs() < 15., "{}", pitch(head) - pitch(point));
    }

    /// DRAGONITE hovering: its mouth as its model names it, not a share of its height, and it does not sway with the idle.
    #[test]
    fn a_camera_on_the_users_head_holds_the_models_own_mouth_from_the_first_frame() {
        use super::HeldHead;
        use bevy::prelude::Vec3;
        let (mouth, head) = (Vec3::new(0., 2.06, 0.33), Vec3::new(0., 2.4, 0.2));
        let mut named = [None; 16];
        (named[2], named[6], named[5]) = (Some(mouth), Some(head), Some(Vec3::ONE));
        let mut held = HeldHead::default();
        held.hold(1, [named, [None; 16]]);
        assert_eq!((held.point(0, 2), held.point(0, 6)), (Some(mouth), Some(head)));
        assert_eq!(held.point(0, 5), Some(Vec3::ONE), "every number the model names is held, as the effects stand on it");
        named[2] = Some(mouth + Vec3::Y * 0.2);
        held.hold(1, [named, [None; 16]]);
        assert_eq!(held.point(0, 2), Some(mouth), "the same look: it rode the idle");
        held.hold(2, [named, [None; 16]]);
        assert_eq!(held.point(0, 2), Some(mouth + Vec3::Y * 0.2), "a new look takes the point anew");
        held.hold(3, [[None; 16]; 2]);
        assert_eq!(held.point(0, 2), None, "a model that names none keeps the share and its hover");
    }

    /// SNORLAX's front point is 0.79 ahead of where it stands and 0.9 up, half its height is 1.01 up and 0 ahead.
    #[test]
    fn a_camera_placed_by_the_targets_front_is_measured_from_the_models_own_front_point() {
        use super::HeldHead;
        use bevy::prelude::Vec3;
        let front = Vec3::new(0., 0.897, 0.79);
        let mut named = [None; 16];
        named[5] = Some(front);
        let mut held = HeldHead::default();
        held.hold(1, [[None; 16], named]);
        assert_eq!((held.point(1, 5), held.point(0, 5)), (Some(front), None));
    }

    #[test]
    fn a_camera_and_an_effect_on_one_node_stand_on_one_point() {
        use super::{anchor_at, still_at, HeldHead};
        use bevy::prelude::Vec3;
        let (spot, front) = (Vec3::new(1., 0., 4.), Vec3::new(1., 0.897, 3.21));
        let mut named = [None; 16];
        named[5] = Some(front);
        let mut held = HeldHead::default();
        held.hold(1, [[None; 16], named]);
        let effect = anchor_at(spot, 1, 2.03, 5, Some(front));
        assert_eq!(still_at(&held, 1, 5, spot, 1, 2.03).pos, effect.pos);
        assert_eq!(still_at(&held, 1, 0, spot, 1, 2.03).pos, spot.to_array(), "the ground stays where the Pokemon stands");
    }

    #[test]
    fn a_held_point_keeps_still_while_its_bone_moves() {
        use super::HeldHead;
        use bevy::prelude::Vec3;
        let mut named = [None; 16];
        named[5] = Some(Vec3::ONE);
        let mut held = HeldHead::default();
        held.hold(1, [[None; 16], named]);
        named[5] = Some(Vec3::ONE * 2.);
        held.hold(1, [[None; 16], named]);
        assert_eq!(held.point(1, 5), Some(Vec3::ONE));
    }

    /// A particle's picture is drawn far larger than its pixels: read with the loader's own default (nearest) its edges are steps.
    #[test]
    fn a_made_moves_picture_is_read_smoothed() {
        for linear in [false, true] {
            let mut settings = bevy::image::ImageLoaderSettings::default();
            super::picture_settings(linear, &mut settings);
            let bevy::image::ImageSampler::Descriptor(d) = &settings.sampler else { panic!("the picture names its own sampler") };
            assert_eq!((d.mag_filter, d.min_filter), (bevy::image::ImageFilterMode::Linear, bevy::image::ImageFilterMode::Linear));
            assert_eq!(settings.is_srgb, !linear);
        }
    }

    use super::*;

    /// D-1668 step 4: a card that stands in its emitter's own plane keeps that turn whatever the eye does.
    #[test]
    fn a_card_in_its_emitters_plane_does_not_turn_with_the_eye() {
        let s = made_move::Sprite {
            water: None,
            file_place: None, turn_of: None,
            file: "f".into(), emitter: 0, pos: [0.; 3], size: [1., 1.], deep: 1., rgba: [1.; 4], cell: 0, worn_cell: 0, turn: 0.5, blend: made_move::Blend::Over,
            second: None, combine: made_move::Combine::Product, screen: false, along: None, across: None, turn3: None, cut: false, erode: None, through: false, view_fade: None,
            lens: false, view: false, behind: false, strip: Vec::new(), strip_wide: Vec::new(), lie: None, apart: None, bend: 1., plus: [0.; 4], dissolve: None,
        };
        let eyes = [Quat::IDENTITY, Quat::from_rotation_y(1.2)];
        let [a, b] = eyes.map(|eye| drawn("own", [0.; 3], false, &s, eye).rotation);
        assert!(a.angle_between(b) < 1e-4, "it turned with the eye: {a:?} {b:?}");
        // With no whole turn of the emitter's it lies in the emitter's frame, turned about its own normal.
        assert!(a.angle_between(Quat::from_rotation_z(0.5)) < 1e-4, "{a:?}");
    }

    /// A card aligned to its flight (Unity's Velocity) takes its plane from the way it flies: turned a quarter about x at birth,
    /// its long side follows the flight, whatever the eye does.
    #[test]
    fn lets_gos_added_pictures_are_not_held_at_one() {
        assert_eq!((super::past_one(1., false), super::past_one(1., true), super::past_one(2., false)), (3., 1., 2.));
        assert!(crate::made_material::WGSL.contains("if (p.join.y > 2.5) {\n        t = vec4<f32>(one.rgb + two.rgb, t.a);"));
        assert!(crate::made_material::WGSL.contains("if (p.third_wrap.w > 2.5) {\n        t = vec4<f32>(joined.rgb + three.rgb, t.a);"));
    }

    #[test]
    fn a_velocity_cards_long_side_follows_its_flight() {
        let mut s = strip_of([0.; 3]);
        s.strip = Vec::new();
        (s.along, s.turn3) = (Some([1., 0., 0.]), Some([std::f32::consts::FRAC_PI_2, 0., 0.]));
        let [a, b] = [Quat::IDENTITY, Quat::from_rotation_y(1.2)].map(|eye| drawn("heading", [0.; 3], false, &s, eye).rotation);
        assert_eq!(a, b, "it turned with the eye");
        assert!((a * Vec3::Y - Vec3::X).length() < 1e-4, "{:?}", a * Vec3::Y);
        // With no turn at birth it faces along its flight: its normal is the way.
        s.turn3 = None;
        let t = drawn("heading", [0.; 3], false, &s, Quat::IDENTITY).rotation;
        assert!((t * Vec3::Z - Vec3::X).length() < 1e-4 && (t * Vec3::Y - Vec3::Y).length() < 1e-4, "{t:?}");
        // One that does not move keeps its emitter's plane.
        s.along = None;
        assert!(drawn("heading", [0.; 3], false, &s, Quat::IDENTITY).rotation.angle_between(Quat::IDENTITY) < 1e-4);
    }

    #[test]
    fn a_velocity_card_is_given_the_way_it_flies() {
        let m = super::made_move::Made::parse(r#"{"format":1,"move":{"game":"bdsp","rate":30,"end":20,"steps":[{"at":0,"to":20,"do":"particle","handle":1,"file":"f"}]},
            "files":{"f":[{"count":1,"every":100,"duration":1,"life":100,"size":[40,50,70],"draw":"heading","velocity":[10,0,0],"follows":true}]}}"#).expect("reads");
        let one = m.sprites(5., |_, _| super::made_move::Anchor { pos: [0.; 3], yaw: 0. }).remove(0);
        let way = one.along.expect("the way it flies");
        assert!(way[0].abs() > 0.99, "{way:?}");
    }

    fn strip_of(tail: [f32; 3]) -> super::made_move::Sprite {
        use super::made_move;
        made_move::Sprite {
            water: None,
            file: "f".into(), emitter: 0, pos: [0.; 3], size: [1., 1.], deep: 1., rgba: [1.; 4], cell: 0, worn_cell: 0, turn: 0., blend: made_move::Blend::Over,
            second: None, combine: made_move::Combine::Product, screen: false, along: None, across: None, turn3: None, cut: false, erode: None, through: false, view_fade: None,
            lens: false, view: false, behind: false, strip: vec![([0.; 3], [1.; 4]), (tail, [1.; 4])], lie: None, apart: None, bend: 1., plus: [0.; 4], file_place: None, turn_of: None, dissolve: None, strip_wide: Vec::new(),
        }
    }

    fn points(mesh: &bevy::prelude::Mesh) -> (Vec<[f32; 2]>, Vec<bevy::prelude::Vec3>) {
        use bevy::mesh::VertexAttributeValues as V;
        use bevy::prelude::{Mesh, Vec3};
        let Some(V::Float32x2(uv)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0) else { panic!("uv") };
        let Some(V::Float32x3(at)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!("positions") };
        (uv.clone(), at.iter().map(|p| Vec3::from(*p)).collect())
    }

    /// A trail said to lie across has its picture's u from side to side and v from head to tail (Let's Go's own program); with no
    /// word it lies as it did.
    #[test]
    fn a_trail_said_to_lie_across_has_the_pictures_long_way_along_it() {
        use bevy::prelude::Vec3;
        let s = strip_of([-1., 0., 0.]);
        assert_eq!(points(&super::strip_mesh(&s, Vec3::Z, true, false, false)).0, [[0., 0.], [1., 0.], [0., 1.], [1., 1.]]);
        assert_eq!(points(&super::strip_mesh(&s, Vec3::Z, false, false, false)).0, [[0., 0.], [0., 1.], [1., 0.], [1., 1.]]);
    }

    /// A trail whose picture starts at its tail has the picture's top row there.
    #[test]
    fn a_trail_that_starts_at_its_tail_has_the_pictures_top_row_there() {
        use bevy::prelude::Vec3;
        let s = strip_of([-1., 0., 0.]);
        assert_eq!(points(&super::strip_mesh(&s, Vec3::Z, true, false, true)).0, [[0., 1.], [1., 1.], [0., 0.], [1., 0.]]);
    }

    /// A trail whose file scales its picture shows that much of it, about its middle: 0.94 down leaves 0.03 at either end.
    #[test]
    fn a_trail_with_a_scaled_picture_shows_that_share_of_it() {
        use bevy::prelude::Vec3;
        let mut mesh = super::strip_mesh(&strip_of([-1., 0., 0.]), Vec3::Z, true, false, false);
        super::scale_picture(&mut mesh, [1., 0.94]);
        for (got, want) in points(&mesh).0.iter().zip([[0., 0.03], [1., 0.03], [0., 0.97], [1., 0.97]]) {
            assert!((got[0] - want[0]).abs() < 1e-5 && (got[1] - want[1]).abs() < 1e-5, "{got:?} {want:?}");
        }
    }

    /// A ribbon turns by its program's formula (up for the vector the file does not say): flying east, seen 48 degrees down, its
    /// cross-piece stands nearly upright and shows 0.38 of its width.
    #[test]
    fn a_ribbon_turns_by_its_programs_formula_not_flat_to_the_eye() {
        use bevy::prelude::Vec3;
        let s = strip_of([-1.8, 0., 0.]);
        let at = points(&super::strip_mesh(&s, Vec3::new(0., 0.743, 0.669), true, true, false)).1;
        for pair in at.chunks(2) {
            let cross = (pair[0] - pair[1]).normalize();
            assert!(cross.dot(Vec3::new(0., 0.940, 0.342)).abs() > 0.999, "{cross}");
        }
    }

    #[test]
    fn a_part_that_is_drawn_nearer_the_eye_moves_along_the_view_by_its_own_number() {
        // VINE WHIP's hit spark, 30 units nearer the eye than the foe's middle where it is placed.
        let mut s = made_move::Sprite {
            water: None,
            file_place: None, turn_of: None,
            file: "f".into(), emitter: 0, pos: [0., 1., -3.], size: [1.; 2], deep: 1., rgba: [1.; 4], cell: 0, worn_cell: 0, turn: 0., blend: made_move::Blend::Over,
            second: None, combine: made_move::Combine::Product, screen: false, along: None, across: None, turn3: None, cut: false, erode: None, through: false, view_fade: None,
            lens: false, view: false, behind: false, strip: vec![([0., 0., 0.], [1.; 4])], strip_wide: Vec::new(), lie: None, apart: None, bend: 1., plus: [0.; 4], dissolve: None,
        };
        super::toward_eye(&mut s, 30., Quat::IDENTITY);
        assert!((s.pos[2] + 2.7).abs() < 1e-5 && (s.strip[0].0[2] - 0.3).abs() < 1e-5, "{:?}", s.pos);
        // an eye that looks the other way
        super::toward_eye(&mut s, 30., Quat::from_rotation_y(std::f32::consts::PI));
        assert!((s.pos[2] + 3.).abs() < 1e-5, "{:?}", s.pos);
        super::toward_eye(&mut s, 0., Quat::IDENTITY);
        assert!((s.pos[2] + 3.).abs() < 1e-5);
    }

    /// A stretched card's long side is its way, rolled about it to the eye: HYPER BEAM's streaks, flown along nearly toward the
    /// eye, were laid level across the picture as plates 5 metres wide.
    #[test]
    fn a_stretched_card_lies_along_its_flight() {
        let mut s = made_move::Sprite {
            water: None,
            file_place: None, turn_of: None,
            file: "f".into(), emitter: 0, pos: [0.; 3], size: [1., 5.], deep: 1., rgba: [1.; 4], cell: 0, worn_cell: 0, turn: 0., blend: made_move::Blend::Over,
            second: None, combine: made_move::Combine::Product, screen: false, along: Some([0., 0., -1.]), across: None, turn3: None, cut: false, erode: None, through: false, view_fade: None,
            lens: false, view: false, behind: false, strip: Vec::new(), strip_wide: Vec::new(), lie: None, apart: None, bend: 1., plus: [0.; 4], dissolve: None,
        };
        let back = Vec3::new(0.335, 0.084, 0.938).normalize();
        let eye = Quat::from_rotation_arc(Vec3::Z, back);
        let turn = drawn("stretched", [0.; 3], false, &s, eye).rotation;
        assert!((turn * Vec3::Y).abs_diff_eq(-Vec3::Z, 0.01), "long side {:?}", turn * Vec3::Y);
        assert!((turn * Vec3::Z).abs_diff_eq(Vec3::new(0.97, 0.24, 0.), 0.01), "face {:?}", turn * Vec3::Z);
        // One that flies square to the sight faces the eye whole, as it did.
        s.along = Some([0., 1., 0.]);
        let turn = drawn("stretched", [0.; 3], false, &s, Quat::IDENTITY).rotation;
        assert!(turn.angle_between(Quat::IDENTITY) < 1e-4, "{turn:?}");
    }

    /// An entity laid again with another shape still holds the bounds of the shape it first wore: HYPER BEAM's beam, laid on a
    /// card's entity, was taken as out of view. Every reused one is free of that test, whatever its material.
    #[test]
    fn a_reused_entity_of_any_material_is_free_of_the_bounds_test() {
        use bevy::camera::visibility::NoFrustumCulling;
        use bevy::ecs::system::RunSystemOnce;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()));
        app.init_asset::<Image>().init_asset::<Mesh>().init_asset::<StandardMaterial>().init_asset::<TwoColour>().init_asset::<Bend>();
        let world = app.world_mut();
        let kit = world.resource_scope(|world, mut meshes: Mut<Assets<Mesh>>| world.resource_scope(|_, mut images: Mut<Assets<Image>>| Kit::new(&mut meshes, &mut images)));
        world.insert_resource(kit);
        let depth = world.resource_mut::<Assets<Image>>().add(Image::default());
        let two = world.spawn((MadeSprite, MadeTwo, Mesh3d(Handle::default()), MeshMaterial3d(Handle::<TwoColour>::default()), Transform::default(), Visibility::default())).id();
        let bent = world.spawn((MadeSprite, MadeBend, Mesh3d(Handle::default()), MeshMaterial3d(Handle::<Bend>::default()), Transform::default(), Visibility::default())).id();
        world.run_system_once(move |mut c: Commands, mut kit: ResMut<Kit>, server: Res<AssetServer>, mut meshes: ResMut<Assets<Mesh>>,
            mut materials: ResMut<Assets<StandardMaterial>>, mut twos: ResMut<Assets<TwoColour>>, mut bends: ResMut<Assets<Bend>>,
            mut held_two: Query<(Entity, &mut Transform, &mut MeshMaterial3d<TwoColour>, &mut Visibility, &mut Mesh3d), (With<MadeTwo>, Without<MadeBend>)>,
            mut held_bend: Query<(Entity, &mut Transform, &mut MeshMaterial3d<Bend>, &mut Visibility, &mut Mesh3d), (With<MadeBend>, Without<MadeTwo>)>| {
            let picture = || serde_json::from_str::<made_move::Picture>(r#"{"file":"mist.png","across":1,"down":1,"frames":1}"#).unwrap();
            let files = std::collections::HashMap::from([("f".to_string(), vec![
                made_move::Emitter { picture: Some(picture()), ..Default::default() },
                made_move::Emitter { picture: Some(picture()), bend: Some([0.1, 0.1]), ..Default::default() }])]);
            let sprite = |emitter| made_move::Sprite { strip_wide: Vec::new(), dissolve: None, water: None, file_place: None, turn_of: None, file: "f".into(), emitter, pos: [0.; 3], size: [1.; 2], deep: 1., rgba: [1.; 4], cell: 0, worn_cell: 0, turn: 0., blend: Blend::Over,
                second: None, combine: Combine::Product, screen: false, along: None, across: None, turn3: None, cut: false, erode: None, through: true, view_fade: None, lens: false, view: false, behind: false, strip: Vec::new(), lie: None, apart: None, bend: 1., plus: [0.; 4] };
            let mut made = Made::default();
            lay(&mut c, &mut kit, &server, &mut meshes, &mut materials, (&mut *twos, &mut *bends), &mut made, "effects", [(sprite(0), &files), (sprite(1), &files)].into_iter(), &Transform::IDENTITY,
                std::iter::empty(), held_two.iter_mut(), held_bend.iter_mut(), (), (&depth, false, false));
        }).unwrap();
        assert!(app.world().get::<NoFrustumCulling>(two).is_some(), "the two-colour material's");
        assert!(app.world().get::<NoFrustumCulling>(bent).is_some(), "the bending one's");
    }

    /// One mist sprite of an emitter that says `soft`, laid as the made world's effects are (`fades`) or as a move's.
    fn laid_soft(soft: Option<f32>, fades: bool, world_s: bool) -> (f32, f32, bool) {
        laid_soft_as(Blend::Over, soft, fades, world_s)
    }

    fn laid_soft_as(blend: Blend, soft: Option<f32>, fades: bool, world_s: bool) -> (f32, f32, bool) {
        let (_, x, y, depth) = laid_materials(blend, soft, fades, world_s)[0];
        (x, y, depth)
    }

    /// The own materials one such sprite wears, by the way each is laid (`added.x`): (that, soft distance, world, the scene's depth).
    fn laid_materials(blend: Blend, soft: Option<f32>, fades: bool, world_s: bool) -> Vec<(f32, f32, f32, bool)> {
        laid_signed(blend, soft, fades, world_s, false).0
    }

    /// `laid_materials` of an emitter whose picture is `signed`, and each material's `join.w` beside them.
    fn laid_signed(blend: Blend, soft: Option<f32>, fades: bool, world_s: bool, signed: bool) -> (Vec<(f32, f32, f32, bool)>, Vec<f32>) {
        let (worn, told, _) = laid_sprite(blend, soft, fades, world_s, signed, 1., None);
        (worn, told)
    }

    /// `laid_signed` of one sprite with this first alpha and wear, and each material's (`first.w`, `added.w`) beside them.
    fn laid_sprite(blend: Blend, soft: Option<f32>, fades: bool, world_s: bool, signed: bool, alpha: f32, erode: Option<[f32; 2]>) -> (Vec<(f32, f32, f32, bool)>, Vec<f32>, Vec<(f32, f32)>) {
        use bevy::ecs::system::RunSystemOnce;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()));
        app.init_asset::<Image>().init_asset::<Mesh>().init_asset::<StandardMaterial>().init_asset::<TwoColour>().init_asset::<Bend>();
        let world = app.world_mut();
        let kit = world.resource_scope(|world, mut meshes: Mut<Assets<Mesh>>| world.resource_scope(|_, mut images: Mut<Assets<Image>>| Kit::new(&mut meshes, &mut images)));
        world.insert_resource(kit);
        let depth = world.resource_mut::<Assets<Image>>().add(Image::default());
        let lent = depth.clone();
        world.run_system_once(move |mut c: Commands, mut kit: ResMut<Kit>, server: Res<AssetServer>, mut meshes: ResMut<Assets<Mesh>>,
            mut materials: ResMut<Assets<StandardMaterial>>, mut twos: ResMut<Assets<TwoColour>>, mut bends: ResMut<Assets<Bend>>| {
            let picture: made_move::Picture = serde_json::from_str(r#"{"file":"mist.png","across":1,"down":1,"frames":1}"#).unwrap();
            let files = std::collections::HashMap::from([("mist".to_string(), vec![made_move::Emitter { picture: Some(picture), soft, signed, ..Default::default() }])]);
            let sprite = made_move::Sprite { strip_wide: Vec::new(), dissolve: None, water: None, file_place: None, turn_of: None, file: "mist".into(), emitter: 0, pos: [0.; 3], size: [1.; 2], deep: 1., rgba: [1., 1., 1., alpha], cell: 0, worn_cell: 0, turn: 0., blend,
                second: None, combine: Combine::Product, screen: true, along: None, across: None, turn3: None, cut: false, erode, through: false, view_fade: None, lens: false, view: false, behind: false, strip: Vec::new(), lie: None, apart: None, bend: 1., plus: [0.; 4] };
            let mut made = Made::default();
            lay(&mut c, &mut kit, &server, &mut meshes, &mut materials, (&mut *twos, &mut *bends), &mut made, "effects", [(sprite, &files)].into_iter(), &Transform::IDENTITY,
                std::iter::empty(), std::iter::empty(), std::iter::empty(), (), (&lent, fades, world_s));
        }).unwrap();
        let twos = app.world().resource::<Assets<TwoColour>>();
        let mut worn: Vec<_> = twos.iter().map(|(_, m)| (m.particle.added.x, m.particle.soft.x, m.particle.soft.y, m.depth == depth)).collect();
        assert!(!worn.is_empty(), "the sprite wears the own material");
        worn.sort_by(|a, b| a.0.total_cmp(&b.0));
        (worn, twos.iter().map(|(_, m)| m.particle.join.w).collect(), twos.iter().map(|(_, m)| (m.particle.first.w, m.particle.added.w)).collect())
    }

    /// The stat rise's tongues: a wearing part whose wear is nothing has its picture whole, and is laid.
    #[test]
    fn a_wearing_part_that_is_whole_is_laid() {
        let (_, _, told) = laid_sprite(Blend::Add, None, false, false, false, 0., Some([1., 1.]));
        assert_eq!(told, [(0., 2.)]);
    }

    #[test]
    fn a_cut_sprite_of_no_alpha_still_draws_what_its_two_pictures_add_up_to() {
        // HYPER BEAM's `tubu` (ew063_hit_under): the particle's alpha is one value, nothing; the shape is its two pictures.
        let second: made_move::Picture = serde_json::from_str(r#"{"file":"cloud","across":1,"down":1,"frames":1,"join":"add"}"#).unwrap();
        let multiplied: made_move::Picture = serde_json::from_str(r#"{"file":"cloud","across":1,"down":1,"frames":1}"#).unwrap();
        assert!(!sprite_shows_nothing(0., None, 1., true, Some(&second)));
        assert!(sprite_shows_nothing(0., None, 0., true, Some(&second)), "melted at the lens");
        assert!(sprite_shows_nothing(0., None, 1., true, Some(&multiplied)), "one picture times another never passes one");
        assert!(sprite_shows_nothing(0., None, 1., true, None));
        assert!(sprite_shows_nothing(0., None, 1., false, Some(&second)));
    }

    #[test]
    fn what_shows_nothing() {
        assert!(!shows_nothing(0., Some([1., 1.]), 1.), "a whole wearing picture");
        assert!(shows_nothing(0., Some([1., 0.]), 1.), "all of it worn away");
        assert!(shows_nothing(0.5, Some([1., 1.]), 0.), "melted at the lens");
        assert!(shows_nothing(0., None, 1.));
        assert!(!shows_nothing(0.5, None, 1.));
        assert!(shows_nothing(0., Some([0., 0.7]), 1.), "no way of wearing: the alpha is the part's own");
    }

    /// JUMP KICK's crown wears a sheet of eight as its second picture: it is read in one cell, not whole.
    /// BUG-5e1a7bf6: a strip's and a card's second sheet is read at its own cell, not baked or whole.
    #[test]
    fn a_strip_wears_its_second_picture_at_its_own_cell() {
        use bevy::ecs::system::RunSystemOnce;
        for strip in [true, false] {
            let (mut app, depth) = lay_app();
            app.world_mut().run_system_once(move |mut c: Commands, mut kit: ResMut<Kit>, server: Res<AssetServer>, mut meshes: ResMut<Assets<Mesh>>,
                mut materials: ResMut<Assets<StandardMaterial>>, mut twos: ResMut<Assets<TwoColour>>, mut bends: ResMut<Assets<Bend>>| {
                let picture: made_move::Picture = serde_json::from_str(r#"{"file":"p.png","across":8,"down":1,"frames":8,"second":{"file":"q.png","across":8,"down":1,"frames":8}}"#).unwrap();
                let files = std::collections::HashMap::from([("bolt".to_string(), vec![made_move::Emitter { picture: Some(picture), ..Default::default() }])]);
                let strip = if strip { vec![([0.; 3], [1.; 4]), ([0., -1., 0.], [1.; 4])] } else { Vec::new() };
                let sprite = made_move::Sprite { strip_wide: Vec::new(), dissolve: None, water: None, file_place: None, turn_of: None, file: "bolt".into(), emitter: 0, pos: [0.; 3], size: [1.; 2], deep: 1., rgba: [1.; 4], cell: 2, worn_cell: 5, turn: 0., blend: Blend::Over,
                    second: None, combine: Combine::Product, screen: false, along: None, across: None, turn3: None, cut: false, erode: None, through: false, view_fade: None, lens: false, view: false, behind: false, strip, lie: Some([[1., 1., 0., 0.]; 2]), apart: None, bend: 1., plus: [0.; 4] };
                let mut made = Made::default();
                lay(&mut c, &mut kit, &server, &mut meshes, &mut materials, (&mut *twos, &mut *bends), &mut made, "effects", [(sprite, &files)].into_iter(), &Transform::IDENTITY,
                    std::iter::empty(), std::iter::empty(), std::iter::empty(), (), (&depth, false, false));
            }).unwrap();
            let twos = app.world().resource::<Assets<TwoColour>>();
            let worn: Vec<_> = twos.iter().map(|(_, m)| m.particle.over_cell).collect();
            assert_eq!(worn, [Vec4::new(0.625, 0., 0.125, 1.)], "strip {strip}");
        }
    }

    #[test]
    fn a_worn_sheet_is_read_by_its_cell() {
        use bevy::ecs::system::RunSystemOnce;
        let (mut app, depth) = lay_app();
        app.world_mut().run_system_once(move |mut c: Commands, mut kit: ResMut<Kit>, server: Res<AssetServer>, mut meshes: ResMut<Assets<Mesh>>,
            mut materials: ResMut<Assets<StandardMaterial>>, mut twos: ResMut<Assets<TwoColour>>, mut bends: ResMut<Assets<Bend>>| {
            let picture: made_move::Picture = serde_json::from_str(r#"{"file":"p.png","across":1,"down":8,"frames":8,"second":{"file":"q.png","across":1,"down":8,"frames":6}}"#).unwrap();
            let files = std::collections::HashMap::from([("crown".to_string(), vec![made_move::Emitter { picture: Some(picture), ..Default::default() }])]);
            let sprite = made_move::Sprite { strip_wide: Vec::new(), dissolve: None, water: None, file_place: None, turn_of: None, file: "crown".into(), emitter: 0, pos: [0.; 3], size: [1.; 2], deep: 1., rgba: [1.; 4], cell: 3, worn_cell: 5, turn: 0., blend: Blend::Over,
                second: None, combine: Combine::Product, screen: true, along: None, across: None, turn3: None, cut: false, erode: None, through: false, view_fade: None, lens: false, view: false, behind: false, strip: Vec::new(), lie: Some([[1., 1., 0., 0.]; 2]), apart: None, bend: 1., plus: [0.; 4] };
            let mut made = Made::default();
            lay(&mut c, &mut kit, &server, &mut meshes, &mut materials, (&mut *twos, &mut *bends), &mut made, "effects", [(sprite, &files)].into_iter(), &Transform::IDENTITY,
                std::iter::empty(), std::iter::empty(), std::iter::empty(), (), (&depth, false, false));
        }).unwrap();
        let twos = app.world().resource::<Assets<TwoColour>>();
        let worn: Vec<_> = twos.iter().map(|(_, m)| m.particle.over_cell).collect();
        assert_eq!(worn, [Vec4::new(0., 0.625, 1., 0.125)]);
    }

    /// PSYCHIC's ring: an added card whose picture goes below nothing wears the own material, told so, and stands twice, the
    /// second holding the picture at nothing where it took more than was there.
    #[test]
    fn an_added_part_below_nothing_is_told_so_and_floored() {
        let (worn, told) = laid_signed(Blend::Add, None, false, false, true);
        assert_eq!(worn.iter().map(|w| w.0).collect::<Vec<_>>(), [1., 6.]);
        assert_eq!(told, [1.; 2]);
        assert!(crate::made_material::WGSL.contains("if (p.join.w > 0.5) {\n        t = vec4<f32>((t.rgb * 510.0 - 256.0) / 255.0, t.a);"));
    }

    /// One sprite of `screen` or not, laid on the entities the lay before it left: each entity's (`added.z`, stands on the screen
    /// layer, is marked for the third camera).
    fn laid_of(app: &mut App, depth: &Handle<Image>, made: Made, screen: bool, blend: Blend) -> (Made, Vec<(f32, bool, bool)>) {
        use bevy::ecs::system::RunSystemOnce;
        let lent = depth.clone();
        let made = app.world_mut().run_system_once_with(move |In(mut made): In<Made>, mut c: Commands, mut kit: ResMut<Kit>, server: Res<AssetServer>, mut meshes: ResMut<Assets<Mesh>>,
            mut materials: ResMut<Assets<StandardMaterial>>, mut twos: ResMut<Assets<TwoColour>>, mut bends: ResMut<Assets<Bend>>,
            mut held_two: Query<(Entity, &mut Transform, &mut MeshMaterial3d<TwoColour>, &mut Visibility, &mut Mesh3d), (With<MadeTwo>, Without<MadeBend>)>| {
            let picture: made_move::Picture = serde_json::from_str(r#"{"file":"mist.png","across":1,"down":1,"frames":1}"#).unwrap();
            let files = std::collections::HashMap::from([("mist".to_string(), vec![made_move::Emitter { picture: Some(picture), ..Default::default() }])]);
            let sprite = made_move::Sprite { strip_wide: Vec::new(), dissolve: None, water: None, file_place: None, turn_of: None, file: "mist".into(), emitter: 0, pos: [0.; 3], size: [1.; 2], deep: 1., rgba: [1.; 4], cell: 0, worn_cell: 0, turn: 0., blend,
                second: None, combine: Combine::Product, screen, along: None, across: None, turn3: None, cut: false, erode: None, through: false, view_fade: None, lens: false, view: false, behind: false, strip: Vec::new(), lie: None, apart: None, bend: 1., plus: [0.; 4] };
            lay(&mut c, &mut kit, &server, &mut meshes, &mut materials, (&mut *twos, &mut *bends), &mut made, "effects", [(sprite, &files)].into_iter(), &Transform::IDENTITY,
                std::iter::empty(), held_two.iter_mut(), std::iter::empty(), (), (&lent, false, false));
            made
        }, made).unwrap();
        app.world_mut().flush();
        let world = app.world_mut();
        let found: Vec<_> = world.query_filtered::<(&MeshMaterial3d<TwoColour>, Option<&RenderLayers>, Has<MadeScreen>, &Visibility), With<MadeTwo>>().iter(world)
            .filter(|(.., seen)| **seen != Visibility::Hidden)
            .map(|(m, on, marked, _)| (m.0.clone(), on == Some(&RenderLayers::layer(SCREEN_LAYER)), marked)).collect();
        let twos = world.resource::<Assets<TwoColour>>();
        let found = found.into_iter().map(|(m, on, marked)| (twos.get(&m).expect("its material").particle.added.z, on, marked)).collect();
        (made, found)
    }

    /// PSYBEAM's beam as made97 holds it: the skin, the core and the core's streaks, a three-point mesh in place of the 84 points.
    fn beam_files() -> std::collections::HashMap<String, Vec<made_move::Emitter>> {
        let mesh = r#""mesh":{"pos":[[0,0,0],[1,0,0],[0,1,0]],"uv":[[0,0],[1,0],[0,1]],"tris":[0,1,2]},"picture":{"file":"a.png","across":1,"down":1,"frames":1}"#;
        let rows = [format!(r#"{{"count":1,"life":120,"size":[1,1,1],"draw":"own","shift":[0.6,0.6],{mesh}}}"#),
            format!(r#"{{"count":1,"life":120,"size":[0.5,1,0.5],"draw":"own",{mesh}}}"#),
            format!(r#"{{"count":1,"life":120,"size":[0.5,1,0.5],"draw":"own","blend":"add",{mesh}}}"#),
            r#"{"count":1,"life":120,"size":[1,1,1],"picture":{"file":"a.png","across":1,"down":1,"frames":1}}"#.to_string()];
        std::collections::HashMap::from([("f".to_string(), rows.iter().map(|r| serde_json::from_str(r).unwrap()).collect()),
            ("g".to_string(), vec![serde_json::from_str(&rows[1]).unwrap()])])
    }

    fn part(file: &str, emitter: usize, pos: [f32; 3]) -> made_move::Sprite {
        made_move::Sprite { strip_wide: Vec::new(), dissolve: None, water: None, file_place: None, turn_of: None, file: file.into(), emitter, pos, size: [1.; 2], deep: 1., rgba: [1.; 4], cell: 0, worn_cell: 0, turn: 0., blend: if emitter == 2 { Blend::Add } else { Blend::Over },
            second: None, combine: Combine::Product, screen: false, along: None, across: None, turn3: None, cut: false, erode: None, through: false, view_fade: None, lens: false, view: false, behind: false, strip: Vec::new(), plus: [0.; 4], apart: None, lie: None, bend: 0. }
    }

    #[test]
    fn mesh_parts_of_one_file_at_one_place_are_painted_in_the_files_order() {
        let files = beam_files();
        let here = [1., 2., 3.];
        let sprites = [part("f", 2, here), part("f", 0, here), part("f", 1, here), part("f", 3, here), part("g", 0, here), part("f", 1, [2., 2., 3.])].map(|s| (s, &files));
        let got = super::tied_order(&sprites);
        assert_eq!(got, [Some(0.02), Some(0.), Some(0.01), None, None, None], "a card, another file and a part alone are left");
        for camera in [Transform::from_xyz(0., 0., 9.), Transform::from_xyz(5., 6., 7.).looking_at(Vec3::ZERO, Vec3::Y)] {
            let depth = (camera.rotation.inverse() * (Vec3::from(here) - camera.translation)).z;
            assert!(depth + got[1].unwrap() < depth + got[2].unwrap() && depth + got[2].unwrap() < depth + got[0].unwrap());
        }
    }

    /// DARK PULSE's pool and ring are flat cards laid at one place with its mesh band: painted by the file's order, not by chance.
    #[test]
    fn flat_cards_of_one_file_at_one_place_are_painted_in_the_files_order() {
        let mesh = r#""mesh":{"pos":[[0,0,0],[1,0,0],[0,1,0]],"uv":[[0,0],[1,0],[0,1]],"tris":[0,1,2]},"picture":{"file":"a.png","across":1,"down":1,"frames":1}"#;
        let flat = r#"{"count":1,"life":120,"size":[1,1,1],"draw":"flat","picture":{"file":"a.png","across":1,"down":1,"frames":1}}"#;
        let rows = [flat.to_string(), flat.to_string(), format!(r#"{{"count":1,"life":120,"size":[1,1,1],"draw":"own",{mesh}}}"#), flat.to_string(),
            r#"{"count":1,"life":120,"size":[1,1,1],"picture":{"file":"a.png","across":1,"down":1,"frames":1}}"#.to_string()];
        let files = std::collections::HashMap::from([("f".to_string(), rows.iter().map(|r| serde_json::from_str(r).unwrap()).collect::<Vec<made_move::Emitter>>()),
            ("g".to_string(), vec![serde_json::from_str(flat).unwrap()])]);
        let here = [1., 2., 3.];
        let sprites = [part("f", 0, here), part("f", 1, here), part("f", 3, here), part("f", 2, here), part("f", 4, here), part("g", 0, here), part("f", 1, [2., 2., 3.])].map(|s| (s, &files));
        assert_eq!(super::tied_order(&sprites), [Some(0.), Some(0.01), Some(0.03), Some(0.02), None, None, None], "a card facing the eye, another file and a card alone are left");
    }

    #[test]
    fn tubes_at_one_place_wear_their_order_in_their_materials() {
        use bevy::ecs::system::RunSystemOnce;
        let (mut app, depth) = lay_app();
        app.world_mut().run_system_once(move |mut c: Commands, mut kit: ResMut<Kit>, server: Res<AssetServer>, mut meshes: ResMut<Assets<Mesh>>,
            mut materials: ResMut<Assets<StandardMaterial>>, mut twos: ResMut<Assets<TwoColour>>, mut bends: ResMut<Assets<Bend>>| {
            let files = beam_files();
            let sprites = [part("f", 0, [0.; 3]), part("f", 1, [0.; 3]), part("f", 2, [0.; 3])];
            let mut made = Made::default();
            lay(&mut c, &mut kit, &server, &mut meshes, &mut materials, (&mut *twos, &mut *bends), &mut made, "effects", sprites.into_iter().map(|s| (s, &files)), &Transform::IDENTITY,
                std::iter::empty(), std::iter::empty(), std::iter::empty(), (), (&depth, false, false));
        }).unwrap();
        let mut orders: Vec<f32> = app.world().resource::<Assets<TwoColour>>().iter().map(|(_, m)| m.order).collect();
        orders.sort_by(f32::total_cmp);
        assert_eq!(orders, [0., 0.01, 0.02]);
    }

    /// SUPERPOWER's ball, listed after its shards, lies over them though a shard stands nearer the lens (BUG-5e1a7bf6).
    #[test]
    fn superpowers_ball_lies_over_its_shards() {
        use bevy::ecs::system::RunSystemOnce;
        let card = |name: &str, z: f32| format!(r#"{{"count":1,"life":60,"size":[50,50,50],"through":true,"push":{z},"direction":[0,0,1],"follows":true,"picture":{{"file":"{name}.png","across":1,"down":1,"frames":1}}}}"#);
        let text = format!(r#"{{"format":1,"move":{{"rate":30,"end":100,"steps":[{{"at":0,"to":50,"do":"particle","handle":1,"file":"f"}},
            {{"at":0,"to":0,"do":"particle_place","handle":1,"who":0,"node":2,"pos":[0,0,0]}}]}},"files":{{"f":[{},{}]}}}}"#, card("shard", 4.), card("ball", -4.));
        let (mut app, depth) = lay_app();
        let camera = Transform::from_xyz(0., 0., 9.);
        let drawn = app.world_mut().run_system_once(move |mut c: Commands, mut kit: ResMut<Kit>, server: Res<AssetServer>, mut meshes: ResMut<Assets<Mesh>>,
            mut materials: ResMut<Assets<StandardMaterial>>, mut twos: ResMut<Assets<TwoColour>>, mut bends: ResMut<Assets<Bend>>| {
            let parsed = made_move::Made::parse(&text).expect("the made-up move reads");
            let sprites = parsed.sprites(10., |_, _| made_move::Anchor { pos: [0.; 3], yaw: 0. });
            let stood: Vec<(usize, f32)> = sprites.iter().map(|s| (s.emitter, s.pos[2])).collect();
            let mut made = Made::default();
            lay(&mut c, &mut kit, &server, &mut meshes, &mut materials, (&mut *twos, &mut *bends), &mut made, "effects", sprites.into_iter().map(|s| (s, &parsed.files)), &camera,
                std::iter::empty(), std::iter::empty(), std::iter::empty(), (), (&depth, false, false));
            stood.into_iter().map(|(n, z)| {
                let order = made.ordered.get(&("f".to_string(), n, 0)).and_then(|(_, _, h)| twos.get(h)).map(|m| m.order);
                (n, z, order)
            }).collect::<Vec<_>>()
        }).unwrap();
        let at = |n: usize| drawn.iter().find(|d| d.0 == n).map(|d| (d.1, d.2.expect("ordered"))).unwrap();
        let ((near, over), (far, under)) = (at(0), at(1));
        assert!(near > far, "the shard stands nearer the lens: {near} {far}");
        assert!(far - 9. + under > near - 9. + over, "and the ball is drawn over it: {drawn:?}");
    }

    /// The sprites of a made-up or cut-down move as `lay` paints them from a lens 9 m off: (file, row, where it stands in view depth,
    /// that plus its material's order: the greater is painted later).
    fn painted(text: &str, frame: f32, anchor: impl Fn(usize, u32) -> made_move::Anchor + Send + Sync + 'static) -> Vec<(String, usize, f32, f32)> {
        painted_from(9., text, frame, anchor)
    }

    /// `painted` from a lens `off` metres off.
    fn painted_from(off: f32, text: &str, frame: f32, anchor: impl Fn(usize, u32) -> made_move::Anchor + Send + Sync + 'static) -> Vec<(String, usize, f32, f32)> {
        use bevy::ecs::system::RunSystemOnce;
        let (mut app, depth) = lay_app();
        let camera = Transform::from_xyz(0., 0., off);
        let parsed = made_move::Made::parse(text).expect("the move reads");
        app.world_mut().run_system_once(move |mut c: Commands, mut kit: ResMut<Kit>, server: Res<AssetServer>, mut meshes: ResMut<Assets<Mesh>>,
            mut materials: ResMut<Assets<StandardMaterial>>, mut twos: ResMut<Assets<TwoColour>>, mut bends: ResMut<Assets<Bend>>| {
            let sprites: Vec<_> = parsed.sprites(frame, &anchor).into_iter().filter(|s| !super::shows_nothing(s.rgba[3], s.erode, 1.)).collect();
            let stood: Vec<(String, usize, f32)> = sprites.iter().map(|s| {
                let e = &parsed.files[&s.file][s.emitter];
                let place = if e.mesh.is_none() && s.strip.is_empty() { super::drawn(&e.draw, e.pivot, false, s, camera.rotation).translation } else { Vec3::from(s.pos) };
                (s.file.clone(), s.emitter, place.z - off)
            }).collect();
            let mut made = Made::default();
            lay(&mut c, &mut kit, &server, &mut meshes, &mut materials, (&mut *twos, &mut *bends), &mut made, "effects", sprites.into_iter().map(|s| (s, &parsed.files)), &camera,
                std::iter::empty(), std::iter::empty(), std::iter::empty(), (), (&depth, false, false));
            let mut counted: std::collections::HashMap<(String, usize), usize> = Default::default();
            stood.into_iter().map(|(file, row, z)| {
                let nth = counted.entry((file.clone(), row)).or_default();
                let order = made.ordered.get(&(file.clone(), row, *nth)).and_then(|(_, _, h)| twos.get(h)).map_or(0., |m| m.order);
                *nth += 1;
                (file, row, z, z + order)
            }).collect::<Vec<_>>()
        }).unwrap()
    }

    /// (lowest, highest) of the painted values of one row of one file.
    fn span(drawn: &[(String, usize, f32, f32)], file: &str, row: usize) -> (f32, f32) {
        let of = drawn.iter().filter(|d| d.0 == file && d.1 == row).map(|d| d.3);
        let (low, high) = of.fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(v), h.max(v)));
        assert!(low <= high, "{file} {row} is not drawn: {drawn:?}");
        (low, high)
    }

    const ADDED_CARD: &str = r#"{"count":1,"life":60,"size":[50,50,50],"blend":"add","through":true,"follows":true,"picture":{"file":"c.png","across":1,"down":1,"frames":1}}"#;
    const COVERING_CARD: &str = r#"{"blend":"over","count":1,"life":60,"size":[50,50,50],"through":true,"follows":true,"picture":{"file":"c.png","across":1,"down":1,"frames":1}}"#;
    const HEAD: &str = r#"{"blend":"over","count":1,"life":60,"size":[1,1,1],"draw":"own","follows":true,"mesh":{"pos":[[0,0,0],[10,0,0],[0,10,0]],"uv":[[0,0],[1,0],[0,1]],"tris":[0,1,2]},"picture":{"file":"h.png","across":1,"down":1,"frames":1}}"#;

    /// Sets as (file, start, body, how far toward the lens in cm).
    fn sets(sets: &[(&str, u32, u32, f32)], files: &[(&str, Vec<&str>)]) -> String {
        let steps: Vec<String> = sets.iter().enumerate().map(|(n, (file, at, who, near))| {
            format!(r#"{{"at":{at},"to":60,"do":"particle","handle":{n},"file":"{file}"}},{{"at":{at},"to":{at},"do":"particle_place","handle":{n},"who":{who},"node":5,"pos":[0,0,{near}]}}"#)
        }).collect();
        let files: Vec<String> = files.iter().map(|(name, rows)| format!(r#""{name}":[{}]"#, rows.join(","))).collect();
        format!(r#"{{"format":1,"move":{{"game":"letsgo","rate":30,"end":100,"steps":[{}]}},"files":{{{}}}}}"#, steps.join(","), files.join(","))
    }

    fn middle(_: usize, _: u32) -> made_move::Anchor {
        made_move::Anchor { pos: [0.; 3], yaw: 0. }
    }

    #[test]
    fn a_no_depth_part_lies_over_a_covering_part_of_a_set_started_ahead_on_its_body() {
        let files = [("head", vec![HEAD]), ("hit", vec![ADDED_CARD, ADDED_CARD])];
        let drawn = painted(&sets(&[("head", 0, 1, 20.), ("hit", 7, 1, 0.)], &files), 20., middle);
        assert!(span(&drawn, "hit", 0).0 > span(&drawn, "head", 0).1 && span(&drawn, "hit", 1).0 > span(&drawn, "head", 0).1, "over the head: {drawn:?}");
        // The same cards on the other body, and with the head's set started later, lie where their distance has them.
        for moved in [[("head", 0, 1, 20.), ("hit", 7, 0, 0.)], [("head", 7, 1, 20.), ("hit", 0, 1, 0.)]] {
            let drawn = painted(&sets(&moved, &files), 20., middle);
            assert!(span(&drawn, "hit", 1).1 < span(&drawn, "head", 0).0, "not raised: {drawn:?}");
        }
    }

    #[test]
    fn a_covering_part_lies_over_a_no_depth_part_laid_ahead_of_it() {
        let near = r#"{"count":1,"life":60,"size":[50,50,50],"through":true,"follows":true,"radius":[100,100,100],"shape":"points","points":[[0,0,0.3,0,0,0]],"picture":{"file":"c.png","across":1,"down":1,"frames":1}}"#;
        let covering = r#"{"blend":"over","count":1,"life":60,"size":[50,50,50],"follows":true,"picture":{"file":"c.png","across":1,"down":1,"frames":1}}"#;
        let drawn = painted(&sets(&[("f", 0, 1, 0.)], &[("f", vec![near, covering])]), 20., middle);
        let (first, second) = (drawn.iter().find(|d| d.1 == 0).unwrap(), drawn.iter().find(|d| d.1 == 1).unwrap());
        assert!(first.2 > second.2 + 0.2, "the first stands nearer the lens: {drawn:?}");
        assert!(second.3 > first.3, "and the covering card listed after it lies over it: {drawn:?}");
        // Two added lights keep the places their distance gives them.
        let light = near.replace(r#""through":true"#, r#""through":true,"blend":"add""#);
        let added = HEAD.replace(r#""blend":"over""#, r#""blend":"add""#);
        let drawn = painted(&sets(&[("f", 0, 1, 0.)], &[("f", vec![&light, &added])]), 20., middle);
        assert!(drawn.iter().all(|d| (d.3 - d.2).abs() < 1e-4), "nothing is raised: {drawn:?}");
    }

    /// HYPER BEAM's black bolt lies on its young white ball in Let's Go: a covering card with no depth test stays over the white and the
    /// light listed ahead of it, though it stands farther from the lens (BUG-5e1a7bfd).
    #[test]
    fn a_covering_card_with_no_depth_test_lies_over_the_white_and_the_light_listed_ahead_of_it() {
        let white = r#"{"blend":"over","count":1,"life":60,"size":[50,50,50],"through":true,"follows":true,"picture":{"file":"c.png","across":1,"down":1,"frames":1}}"#;
        let light = r#"{"blend":"add","count":1,"life":60,"size":[50,50,50],"through":true,"follows":true,"picture":{"file":"c.png","across":1,"down":1,"frames":1}}"#;
        let black = r#"{"blend":"over","count":1,"life":60,"size":[50,50,50],"through":true,"follows":true,"radius":[100,100,100],"shape":"points","points":[[0,0,-0.3,0,0,0]],"picture":{"file":"c.png","across":1,"down":1,"frames":1}}"#;
        let drawn = painted(&sets(&[("f", 0, 1, 0.)], &[("f", vec![white, light, black])]), 20., middle);
        let of = |row| drawn.iter().find(|d| d.1 == row).unwrap().clone();
        assert!(of(2).2 < of(0).2 - 0.2, "it stands farther from the lens: {drawn:?}");
        assert!(of(2).3 > of(0).3 && of(2).3 > of(1).3, "and is painted over both: {drawn:?}");
    }

    /// Both parts test depth: neither writes it, so the set started later lies over (D-2126).
    #[test]
    fn a_later_sets_covering_card_lies_over_an_earlier_sets_covering_mesh_that_stands_nearer() {
        let card = r#"{"blend":"over","count":1,"life":60,"size":[50,50,50],"follows":true,"picture":{"file":"c.png","across":1,"down":1,"frames":1}}"#;
        let drawn = painted(&sets(&[("head", 0, 1, 20.), ("card", 7, 1, 0.)], &[("head", vec![HEAD]), ("card", vec![card])]), 20., middle);
        assert!(span(&drawn, "card", 0).0 > span(&drawn, "head", 0).1, "over the mesh: {drawn:?}");
    }

    #[test]
    fn no_depth_parts_of_two_sets_at_one_place_are_painted_in_the_order_the_sets_start() {
        let files = [("a", vec![ADDED_CARD, ADDED_CARD]), ("b", vec![COVERING_CARD, ADDED_CARD])];
        let drawn = painted(&sets(&[("a", 0, 1, 0.), ("b", 7, 1, 0.)], &files), 20., middle);
        assert!(span(&drawn, "b", 0).0 > span(&drawn, "a", 1).1, "the later set over the earlier one's last card: {drawn:?}");
        assert!(span(&drawn, "b", 1).0 > span(&drawn, "b", 0).1, "and its own light over that: {drawn:?}");
    }

    #[test]
    fn parts_raised_together_keep_the_turn_and_their_own_distance() {
        // Two particles of one emitter, the older one nearer the lens (10 cm a frame toward it), and one of the next emitter.
        let two = r#"{"count":1,"every":5,"duration":6,"life":60,"size":[50,50,50],"through":true,"speed":10,"direction":[0,0,1],"picture":{"file":"c.png","across":1,"down":1,"frames":1}}"#;
        let files = [("head", vec![HEAD]), ("f", vec![two, COVERING_CARD])];
        let drawn = painted(&sets(&[("head", 0, 1, 200.), ("f", 1, 1, 0.)], &files), 8., middle);
        let mut of_two: Vec<_> = drawn.iter().filter(|d| d.0 == "f" && d.1 == 0).map(|d| (d.2, d.3)).collect();
        of_two.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert!(of_two.len() == 2 && of_two[1].0 > of_two[0].0 + 0.1, "two particles at two distances: {drawn:?}");
        assert!(of_two[0].1 > span(&drawn, "head", 0).1, "both over the head: {drawn:?}");
        assert!(of_two[1].1 > of_two[0].1, "the nearer stays over the farther: {drawn:?}");
        assert!(span(&drawn, "f", 1).0 > of_two[1].1, "the next emitter over both: {drawn:?}");
    }

    /// PSYBEAM's made rows (the head and its glow of `ew060_df_beam`, all of `ew060_df_hit01`, a three-point mesh for the head's) and
    /// the move's own steps at 77 and 84.
    const PSYBEAM: &str = r#"{"format":1,"move":{"game":"letsgo","rate":60,"end":195,"steps":[{"at":77,"to":178,"do":"particle","handle":4,"file":"ew060_df_beam.ptcl"},{"at":77,"to":77,"do":"particle_place","handle":4,"who":1,"node":5,"pos":[0.0,0.0,0.0],"rate":100,"ease":1},{"at":77,"to":77,"do":"particle_turn","handle":4,"rot":[0.0,180.0,0.0],"relative":1,"ease":0},{"at":77,"to":77,"do":"particle_scale","handle":4,"scale":[0.9,0.9,0.9],"relative":1,"ease":0},{"at":84,"to":144,"do":"particle","handle":5,"file":"ew060_df_hit01.ptcl"},{"at":84,"to":84,"do":"particle_place","handle":5,"who":1,"node":5,"pos":[0.0,0.0,0.0],"rate":100,"ease":0},{"at":84,"to":84,"do":"particle_turn_to","handle":5,"toward":0},{"at":84,"to":84,"do":"particle_scale","handle":5,"scale":[0.9,0.9,0.9],"relative":1,"ease":0}]},"files":{"ew060_df_beam.ptcl":[{"name":"top","delay":0,"duration":65,"count":1.0,"every":2,"life":2,"life_random":0.0,"size":[1.0,2.0,1.0],"size_random":[0.0,0.0,0.0],"speed":0.0,"push":0.0,"direction":[0.0,1.0,0.0],"radius":[1.0,1.0,1.0],"position_random":0.0,"follows":true,"draw":"own","blend":"over","shape":"point","slide":[[1.0,1.0,0.0,0.1],[1.0,1.0,0.0,0.0]],"alpha":[[0.0,1.0]],"grow":[[0.0,1.0,1.0,1.0]],"colour":[[0.0,1.0,0.0,0.79]],"combine":"colour","path":[[0.0,0.0,0.0,-380.0],[12.0,0.0,0.0,-21.4]],"mesh":{"pos":[[0,0,0],[10,0,0],[0,10,0]],"uv":[[0,0],[1,0],[0,1]],"tris":[0,1,2]},"turn3":[[1.5708,0.0],[0.0,0.0],[3.1416,0.0]],"picture":{"file":"made/pictures/fxpt_0_mask002_m-w.png","across":1,"down":1,"frames":2,"tiles":true,"second":{"file":"made/pictures/fxpt_3_shock001_m.png","across":1,"down":1,"frames":2,"linear":true,"colour_join":"add"},"wrap":[["repeat","repeat"],["repeat","repeat"]],"linear":true},"slide_chance":[[0.0,0.0],[1.0,0.0]]},{"name":"top_add","delay":0,"duration":2,"count":1.0,"every":20,"life":60,"life_random":0.0,"size":[0.5,0.8,0.5],"size_random":[0.0,0.0,0.0],"speed":0.0,"push":0.0,"direction":[0.0,1.0,0.0],"radius":[1.0,1.0,1.0],"position_random":0.0,"follows":true,"draw":"own","blend":"add","shape":"point","slide":[[1.0,1.0,0.0,0.1],[1.0,1.0,0.0,0.1]],"alpha":[[0.0,0.4762],[0.8,0.4921],[1.0,0.0]],"grow":[[0.0,1.0,1.0,1.0]],"colour":[[0.0,1.0,1.0,1.0]],"combine":"colour","path":[[0.0,0.0,0.0,-382.2],[12.0,0.0,0.0,0.0]],"mesh":{"pos":[[0,0,0],[10,0,0],[0,10,0]],"uv":[[0,0],[1,0],[0,1]],"tris":[0,1,2]},"turn3":[[1.5708,0.0],[0.0,0.0],[0.0,0.0]],"picture":{"file":"made/pictures/fxpt_0_mask002_m-w.png","across":1,"down":1,"frames":2,"tiles":true,"second":{"file":"made/pictures/fxpt_0_mask002_m.png","across":1,"down":1,"frames":2,"linear":true,"colour_join":"add","join":"add"},"wrap":[["repeat","repeat"],["repeat","repeat"]],"linear":true}}],"ew060_df_hit01.ptcl":[{"name":"flash","delay":0,"duration":2,"count":1.0,"every":4,"life":60,"life_random":0.0,"size":[130.0,130.0,130.0],"size_random":[0.0,0.0,0.0],"speed":0.0,"push":0.5,"direction":[0.0,1.0,0.0],"radius":[1.0,1.0,1.0],"position_random":0.0,"follows":true,"drag":0.9,"blend":"over","shape":"point","through":true,"turn_random":6.2832,"alpha":[[0.0,1.0],[0.36,1.0],[1.0,0.0]],"alpha_2":[[0.0,1.0]],"grow":[[0.0,0.7,0.7,0.7],[0.24,1.47,1.47,1.47],[1.0,2.18,2.18,2.18]],"colour":[[0.0,1.0,0.0,1.0]],"colour_2":[[0.0,0.218,0.0,1.0]],"combine":"mix","mix":true,"picture":{"file":"made/pictures/fxpt_1_circle004_m-mm-r.png","across":1,"down":1,"frames":1,"linear":true}},{"name":"wave01_ring","delay":0,"duration":24,"count":1.0,"every":10,"life":35,"life_random":0.0,"size":[180.0,180.0,180.0],"size_random":[0.0,0.0,0.0],"speed":0.0,"push":0.0,"direction":[0.0,1.0,0.0],"radius":[1.0,1.0,1.0],"position_random":0.0,"follows":true,"blend":"over","bright":2.0,"shape":"point","turn_random":6.2832,"colour":[[0.1,1.0,1.0,0.0],[0.3,1.0,0.218,0.0],[0.6,0.9606,0.0,1.0]],"alpha":[[0.0,0.0],[0.05,0.6587],[0.35,0.5556],[0.83,0.0]],"alpha_2":[[0.0,1.0]],"grow":[[0.0,0.1939,0.1939,0.1939],[0.13,0.3455,0.3455,0.3455],[0.35,0.5273,0.5273,0.5273],[0.61,0.6576,0.6576,0.6576],[0.82,0.7636,0.7636,0.7636],[1.0,0.8758,0.8758,0.8758]],"colour_2":[[0.0,0.9603,0.3431,0.0381]],"shift":[0.2,0.2],"bend_over":[[0.0,0.0],[0.34,1.0],[0.61,1.0],[1.0,0.0]],"combine":"add","picture":{"file":"made/pictures/fxpt_0_ring005_m.png","across":1,"down":1,"frames":1,"second":{"file":"made/pictures/fxpt_3_flow701_o.png","across":1,"down":1,"frames":1,"linear":true},"wrap":[["clamp","clamp"],["clamp","clamp"]],"linear":true},"slide":[[1.0,1.0,0.0,0.0],[1.0,1.0,0.0,0.0]]},{"name":"wind_bashi01","delay":6,"duration":24,"count":5.0,"every":4,"life":16,"life_random":0.0,"size":[16.0,16.0,16.0],"size_random":[0.25,0.25,0.25],"speed":0.0,"push":0.5,"direction":[0.0,0.0,0.001],"radius":[0.0,0.0,0.0],"position_random":0.0,"follows":true,"draw":"along","blend":"add","shape":"circle","pivot":[0.0,0.45,0.0],"through":true,"colour":[[0.12,1.0,0.218,0.218],[0.4,1.0,1.0,0.0],[0.6,1.0,0.218,0.0]],"alpha":[[0.0,0.0],[0.2,1.0],[0.61,1.0],[1.0,0.0]],"alpha_2":[[0.0,1.0]],"grow":[[0.0,0.98,0.98,0.98],[0.33,2.62,4.96,2.62],[1.0,3.46,5.74,3.46]],"colour_2":[[0.0,1.0,0.0,0.218]],"combine":"mix","mix":true,"tilt":[1.5708,0.0,0.0],"picture":{"file":"made/pictures/fxpt_2_hit010_m-r.png","across":8,"down":1,"frames":8,"linear":true}},{"name":"ball1_add","delay":0,"duration":40,"count":1.0,"every":8,"life":14,"life_random":0.0,"size":[90.0,90.0,90.0],"size_random":[0.0,0.0,0.0],"speed":0.0,"push":0.0,"direction":[0.0,0.0,1.0],"radius":[20.0,20.0,20.0],"position_random":0.0,"follows":true,"blend":"add","shape":"point","fade_out":12,"through":true,"turn_random":4.7719,"alpha":[[0.0,0.0],[0.12,1.0],[1.0,0.0]],"alpha_2":[[0.0,1.0]],"grow":[[0.0,0.4,0.4,0.4],[0.55,1.0,1.0,1.0],[1.0,1.6,1.6,1.6]],"colour":[[0.0,1.0,0.793,1.0]],"colour_2":[[0.0,1.0,0.0,0.218]],"combine":"mix","mix":true,"tilt":[1.5708,0.0,0.0],"picture":{"file":"made/pictures/fxpt_1_circle005_m-mm-r.png","across":1,"down":1,"frames":1,"linear":true}},{"name":"hit01_add","delay":0,"duration":40,"count":1.0,"every":4,"life":12,"life_random":0.2,"size":[130.0,130.0,130.0],"size_random":[0.3,0.3,0.3],"speed":0.0,"push":0.0,"direction":[0.0,0.0,0.0],"radius":[1.0,1.0,1.0],"position_random":0.0,"follows":true,"blend":"add","shape":"point","through":true,"turn_random":6.2832,"colour":[[0.4,1.0,1.0,1.0],[0.7,1.0,0.0,0.218],[0.9,0.218,0.0,0.029]],"alpha":[[0.0,0.0],[0.17,1.0],[0.82,1.0],[1.0,0.0]],"alpha_2":[[0.0,1.0]],"grow":[[0.0,0.0,0.0,0.0],[0.2,1.0,1.0,1.0],[1.0,0.0,0.0,0.0]],"colour_2":[[0.0,0.218,0.0,1.0]],"combine":"mix","mix":true,"picture":{"file":"made/pictures/fxpt_0_ring004_m-r.png","across":1,"down":1,"frames":1,"linear":true}},{"name":"light03_add","delay":0,"duration":30,"count":1.0,"every":12,"life":32,"life_random":0.0,"size":[80.0,80.0,80.0],"size_random":[0.0,0.0,0.0],"speed":0.0,"push":0.0,"direction":[0.0,0.0,0.0],"radius":[1.0,1.0,1.0],"position_random":0.0,"follows":true,"blend":"add","shape":"point","through":true,"turn_random":6.2832,"colour":[[0.4,1.0,1.0,1.0],[0.7,1.0,0.0,0.218],[0.9,0.218,0.0,0.029]],"alpha":[[0.0,0.0],[0.17,1.0],[0.82,1.0],[1.0,0.0]],"alpha_2":[[0.0,1.0]],"grow":[[0.0,0.0,0.0,0.0],[0.2,1.0,1.0,1.0],[0.8,1.0,1.0,1.0],[1.0,0.0,0.0,0.0]],"colour_2":[[0.0,0.218,0.0,1.0]],"combine":"mix","mix":true,"picture":{"file":"made/pictures/fxpt_1_circle005_m-mm-r.png","across":1,"down":1,"frames":1,"linear":true}},{"name":"hit_many_alp","delay":0,"duration":40,"count":2.0,"every":6,"life":16,"life_random":0.1,"size":[25.0,25.0,25.0],"size_random":[0.4,0.4,0.4],"speed":0.0,"push":0.0,"direction":[0.0,1.0,0.0],"radius":[20.0,20.0,20.0],"position_random":0.0,"follows":true,"blend":"over","shape":"ball","through":true,"turn_random":6.2832,"colour":[[0.0,1.0,0.0,0.218],[0.3333,1.0,0.0,0.218],[0.3333,1.0,0.0,1.0],[0.6667,1.0,0.0,1.0],[0.6667,0.218,0.0,1.0],[1.0,0.218,0.0,1.0]],"alpha":[[0.0,1.0],[0.68,1.0],[1.0,0.0]],"alpha_2":[[0.0,1.0]],"grow":[[0.0,0.5,0.5,0.5],[0.34,0.91,0.91,0.91],[1.0,1.69,1.69,1.69]],"colour_2":[[0.0,0.218,0.0,1.0]],"combine":"mix","mix":true,"colour_pick":true,"picture":{"file":"made/pictures/fxpt_2_hit008_m-r.png","across":4,"down":1,"frames":4,"linear":true}},{"name":"hit_many_add","delay":0,"duration":40,"count":2.0,"every":6,"life":16,"life_random":0.1,"size":[25.0,25.0,25.0],"size_random":[0.4,0.4,0.4],"speed":0.0,"push":0.0,"direction":[0.0,1.0,0.0],"radius":[20.0,20.0,20.0],"position_random":0.0,"follows":true,"blend":"add","shape":"ball","through":true,"turn_random":6.2832,"colour":[[0.0,1.0,0.0,0.218],[0.3333,1.0,0.0,0.218],[0.3333,1.0,0.0,1.0],[0.6667,1.0,0.0,1.0],[0.6667,0.218,0.0,1.0],[1.0,0.218,0.0,1.0]],"alpha":[[0.0,0.5],[0.68,0.5],[1.0,0.0]],"alpha_2":[[0.0,1.0]],"grow":[[0.0,0.5,0.5,0.5],[0.34,0.91,0.91,0.91],[1.0,1.69,1.69,1.69]],"colour_2":[[0.0,0.218,0.0,1.0]],"combine":"mix","mix":true,"colour_pick":true,"picture":{"file":"made/pictures/fxpt_2_hit008_m-r.png","across":4,"down":1,"frames":4,"linear":true}}]}}"#;

    /// The user on the lens's side of the foe.
    fn across(who: usize, _: u32) -> made_move::Anchor {
        made_move::Anchor { pos: [0., 0., if who == 0 { 4. } else { 0. }], yaw: 0. }
    }

    #[test]
    fn psybeams_hit_lights_lie_over_its_beams_head() {
        let drawn = painted(PSYBEAM, 96., across);
        let (beam, hit) = ("ew060_df_beam.ptcl", "ew060_df_hit01.ptcl");
        let top = span(&drawn, beam, 0);
        let under = span(&drawn, hit, 0);
        assert!(under.0 > top.1, "flash over the head: {drawn:?}");
        for light in [2, 3, 4, 5] {
            assert!(span(&drawn, hit, light).0 > under.1, "row {light} over flash and the head: {drawn:?}");
            assert!(span(&drawn, hit, 6).0 > span(&drawn, hit, light).1, "hit_many_alp over row {light}: {drawn:?}");
        }
        assert!(span(&drawn, hit, 1).0 > under.1, "wave01_ring over flash: {drawn:?}");
        // Ahead of the hit the head lies where it stands.
        let drawn = painted(PSYBEAM, 80., across);
        assert!(drawn.iter().filter(|d| d.0 == beam && d.1 == 0).all(|d| d.3 == d.2), "{drawn:?}");
    }

    /// WATERFALL's water and drops over its rock (BUG-5e1a7c38), by the move's own five rows (ew127_waterfall; the rock's mesh cut to
    /// its three outmost points) and its step at 25: the rock's path stands it half a metre nearer the lens, no part of the file
    /// writes depth, and Let's Go paints them as listed.
    #[test]
    fn waterfalls_water_and_drops_lie_over_its_rock() {
        let row = |more: &str| format!(r#"{{"follows":true,"alpha":[[0,1]],{more},"picture":{{"file":"a.png","across":1,"down":1,"frames":1}}}}"#);
        let sheet = |more: &str| row(&format!(r#""count":1,"every":100,"life":100,"duration":1,"draw":"own","fade_out":1,{more}"#));
        let rows = [sheet(r#""blend":"over","size":[15,15,5],"bright":1.6,"path":[[0,0,0,50]],"colour":[[0,0.5794,0.8175,1]],"mesh":{"pos":[[-44.0961,-100,-1.0698],[44.0961,-100,-1.0698],[0,100,-27.5]],"uv":[[0,0],[1,0],[0,1]],"tris":[0,1,2]}"#),
            sheet(r#""blend":"over","size":[600,2000,500],"bright":1.5,"colour":[[0,0.0714,0.7143,1]]"#),
            sheet(r#""blend":"over","size":[700,2000,500],"colour":[[0,0.6111,1,1]]"#),
            sheet(r#""size":[600,2000,500],"blend":"add","colour":[[0,0.6111,1,1]]"#),
            row(r#""blend":"over","count":10,"every":1,"life":16,"life_random":0.5,"duration":1,"loop":true,"shape":"box","radius":[150,1,800],"size":[50,50,50],"size_random":[0.9,0.9,0.9],"speed":5,"push":10,"direction":[0,-1,1],"fall":[0,-2,0],"fall_whole":true,"path":[[0,0,200,0]],"colour":[[0,1,1,1]]"#)];
        let text = format!(r#"{{"format":1,"move":{{"game":"letsgo","rate":60,"end":174,"steps":[{{"at":25,"to":160,"do":"particle","handle":13,"file":"f"}},
            {{"at":25,"to":25,"do":"particle_place","handle":13,"who":1,"node":0,"pos":[0,-100,10]}},
            {{"at":25,"to":25,"do":"particle_scale","handle":13,"scale":[1.5,1.2,1.2],"relative":0,"ease":0}}]}},"files":{{"f":[{}]}}}}"#, rows.join(","));
        let drawn = painted_from(30., &text, 40., middle);
        for part in 1..4 {
            assert!(span(&drawn, "f", part).0 > span(&drawn, "f", part - 1).1, "part {part} over the one listed ahead of it: {drawn:?}");
        }
        assert!(span(&drawn, "f", 4).0 > span(&drawn, "f", 3).1, "every drop over the highlight: {drawn:?}");
    }

    #[test]
    fn psybeams_head_wears_its_glow() {
        let drawn = painted(PSYBEAM, 96., across);
        let beam = "ew060_df_beam.ptcl";
        assert!(span(&drawn, beam, 1).0 > span(&drawn, beam, 0).1, "top_add over top: {drawn:?}");
        assert!(drawn.iter().filter(|d| d.0 == beam && d.1 == 0).all(|d| d.3 == d.2), "and the head is not moved: {drawn:?}");
    }

    #[test]
    fn an_added_mesh_is_drawn_over_the_covering_mesh_it_doubles() {
        use bevy::ecs::system::RunSystemOnce;
        let (mut app, depth) = lay_app();
        app.world_mut().run_system_once(move |mut c: Commands, mut kit: ResMut<Kit>, server: Res<AssetServer>, mut meshes: ResMut<Assets<Mesh>>,
            mut materials: ResMut<Assets<StandardMaterial>>, mut twos: ResMut<Assets<TwoColour>>, mut bends: ResMut<Assets<Bend>>| {
            let row = |blend: &str, far: u8| format!(r#"{{"count":1,"life":60,"size":[1,1,1],"draw":"own","blend":"{blend}","mesh":{{"pos":[[0,0,0],[{far},0,0],[0,1,0]],"uv":[[0,0],[1,0],[0,1]],"tris":[0,1,2]}},"picture":{{"file":"a.png","across":1,"down":1,"frames":1}}}}"#);
            // PSYBEAM's `top`, its glow `top_add`, and an added mesh of another shape.
            let rows = [row("over", 1), row("add", 1), row("add", 2)];
            let files = std::collections::HashMap::from([("h".to_string(), rows.iter().map(|r| serde_json::from_str(r).unwrap()).collect::<Vec<made_move::Emitter>>())]);
            // The covering head stands 0.21 m nearer the lens than its glow.
            let mut glow = part("h", 1, [0., 0., -4.21]);
            glow.blend = Blend::Add;
            let sprites = [part("h", 0, [0., 0., -4.]), glow, part("h", 2, [0., 0., -4.5])];
            let mut made = Made::default();
            lay(&mut c, &mut kit, &server, &mut meshes, &mut materials, (&mut *twos, &mut *bends), &mut made, "effects", sprites.into_iter().map(|s| (s, &files)), &Transform::IDENTITY,
                std::iter::empty(), std::iter::empty(), std::iter::empty(), (), (&depth, false, false));
        }).unwrap();
        let orders: Vec<f32> = app.world().resource::<Assets<TwoColour>>().iter().map(|(_, m)| m.order).filter(|o| *o != 0.).collect();
        assert_eq!(orders.len(), 1, "the glow alone is moved: {orders:?}");
        assert!((orders[0] - 0.22).abs() < 1e-3, "over the head it doubles: {orders:?}");
    }

    fn lay_app() -> (App, Handle<Image>) {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()));
        app.init_asset::<Image>().init_asset::<Mesh>().init_asset::<StandardMaterial>().init_asset::<TwoColour>().init_asset::<Bend>();
        // (as the game's visibility plugin does: the parts are looked for by what is seen of them)
        app.register_required_components::<Mesh3d, Visibility>();
        let world = app.world_mut();
        let kit = world.resource_scope(|world, mut meshes: Mut<Assets<Mesh>>| world.resource_scope(|_, mut images: Mut<Assets<Image>>| Kit::new(&mut meshes, &mut images)));
        world.insert_resource(kit);
        let depth = world.resource_mut::<Assets<Image>>().add(Image::default());
        (app, depth)
    }

    /// BUG-c6de142b: a dissolving card wears its three pictures, and the shader is told the game's sum.
    #[test]
    fn a_dissolve_sprite_wears_three_pictures_and_the_dissolve_arm() {
        use bevy::ecs::system::RunSystemOnce;
        let (mut app, depth) = lay_app();
        app.world_mut().run_system_once(move |mut c: Commands, mut kit: ResMut<Kit>, server: Res<AssetServer>, mut meshes: ResMut<Assets<Mesh>>,
            mut materials: ResMut<Assets<StandardMaterial>>, mut twos: ResMut<Assets<TwoColour>>, mut bends: ResMut<Assets<Bend>>| {
            let picture: made_move::Picture = serde_json::from_str(r#"{"file":"fire.png","across":1,"down":1,"frames":1,
                "second":{"file":"noise.png","across":1,"down":1,"frames":1},"third":{"file":"wave.png","across":1,"down":1,"frames":1}}"#).unwrap();
            let files = std::collections::HashMap::from([("f".to_string(), vec![made_move::Emitter { picture: Some(picture), ..Default::default() }])]);
            let sprite = made_move::Sprite { worn_cell: 0, turn_of: None, water: None, file_place: None, file: "f".into(), emitter: 0, pos: [0.; 3], size: [1.; 2], deep: 1., rgba: [1., 0.5, 0.2, 0.42], cell: 0, turn: 0., blend: Blend::Over,
                second: Some([0.29, 0.2, 0.14]), combine: Combine::Dissolve, screen: true, along: None, across: None, turn3: None, cut: false, erode: None, through: false, view_fade: None, lens: false, view: false, behind: false, strip: Vec::new(), strip_wide: Vec::new(), lie: Some([[1., 1., 0., 0.]; 2]), apart: Some(([1., 1., 0., 0.], [0.; 3])), bend: 1., plus: [0.; 4], dissolve: Some(([0.9, 1.84, 1.], 10., 0.75)) };
            let mut made = Made::default();
            lay(&mut c, &mut kit, &server, &mut meshes, &mut materials, (&mut *twos, &mut *bends), &mut made, "effects", [(sprite, &files)].into_iter(), &Transform::IDENTITY,
                std::iter::empty(), std::iter::empty(), std::iter::empty(), (), (&depth, false, false));
        }).unwrap();
        let twos = app.world().resource::<Assets<TwoColour>>();
        let (_, worn) = twos.iter().next().expect("the own material");
        assert!(worn.worn.is_some() && worn.last.is_some());
        assert_eq!((worn.particle.added.y, worn.particle.second.w, worn.particle.dis), (5., 10., Vec4::new(0.9, 1.84, 1., 0.75)));
    }

    /// BUG-5e1a7bf7 (D-2349): a Let's Go mesh's normal is turned only; a Brilliant Diamond one (`screen`) keeps Bevy's own.
    #[test]
    fn a_lets_go_mesh_alone_has_its_normal_turned_only() {
        use bevy::ecs::system::RunSystemOnce;
        let turned_of = |screen: bool| {
            let (mut app, depth) = lay_app();
            app.world_mut().run_system_once(move |mut c: Commands, mut kit: ResMut<Kit>, server: Res<AssetServer>, mut meshes: ResMut<Assets<Mesh>>,
                mut materials: ResMut<Assets<StandardMaterial>>, mut twos: ResMut<Assets<TwoColour>>, mut bends: ResMut<Assets<Bend>>| {
                let picture: made_move::Picture = serde_json::from_str(r#"{"file":"ring.png","across":1,"down":1,"frames":1}"#).unwrap();
                let mesh: made_move::MeshData = serde_json::from_str(r#"{"pos":[[0,0,0],[1,0,0],[0,1,0]],"uv":[[0,0],[1,0],[0,1]],"tris":[0,1,2],"alpha":[1,0.5,1]}"#).unwrap();
                let files = std::collections::HashMap::from([("f".to_string(), vec![made_move::Emitter { picture: Some(picture), mesh: Some(mesh), view_fade: Some([1., 0.1]), ..Default::default() }])]);
                let sprite = made_move::Sprite { worn_cell: 0, turn_of: None, water: None, file_place: None, file: "f".into(), emitter: 0, pos: [0.; 3], size: [1.; 2], deep: 1., rgba: [1., 0.5, 0.2, 0.6], cell: 0, turn: 0., blend: Blend::Over,
                    second: Some([0.29, 0.2, 0.14]), combine: Combine::Mix, screen, along: None, across: None, turn3: None, cut: false, erode: None, through: false, view_fade: Some([1., 0.1]), lens: false, view: false, behind: false, strip: Vec::new(), strip_wide: Vec::new(), lie: None, apart: None, bend: 1., plus: [0.; 4], dissolve: None };
                let mut made = Made::default();
                lay(&mut c, &mut kit, &server, &mut meshes, &mut materials, (&mut *twos, &mut *bends), &mut made, "effects", [(sprite, &files)].into_iter(), &Transform::IDENTITY,
                    std::iter::empty(), std::iter::empty(), std::iter::empty(), (), (&depth, false, false));
            }).unwrap();
            let twos = app.world().resource::<Assets<TwoColour>>();
            let turned = twos.iter().next().expect("the own material").1.turned;
            turned
        };
        assert!(turned_of(false) && !turned_of(true));
    }

    /// BUG-5e1a7c4e (D-2348): the game's dissolve program is the same with and without the material's soft word, so a dissolving
    /// part is not thinned where something solid is close behind it; a plain soft part still is.
    #[test]
    fn a_dissolve_part_is_given_no_soft_edge() {
        use bevy::ecs::system::RunSystemOnce;
        let soft_of = |combine: Combine| {
            let (mut app, depth) = lay_app();
            app.world_mut().run_system_once(move |mut c: Commands, mut kit: ResMut<Kit>, server: Res<AssetServer>, mut meshes: ResMut<Assets<Mesh>>,
                mut materials: ResMut<Assets<StandardMaterial>>, mut twos: ResMut<Assets<TwoColour>>, mut bends: ResMut<Assets<Bend>>| {
                let picture: made_move::Picture = serde_json::from_str(r#"{"file":"fire.png","across":1,"down":1,"frames":1,
                    "second":{"file":"noise.png","across":1,"down":1,"frames":1},"third":{"file":"wave.png","across":1,"down":1,"frames":1}}"#).unwrap();
                let files = std::collections::HashMap::from([("f".to_string(), vec![made_move::Emitter { picture: Some(picture), soft: Some(40.), ..Default::default() }])]);
                let sprite = made_move::Sprite { worn_cell: 0, turn_of: None, water: None, file_place: None, file: "f".into(), emitter: 0, pos: [0.; 3], size: [1.; 2], deep: 1., rgba: [1., 0.5, 0.2, 0.42], cell: 0, turn: 0., blend: Blend::Over,
                    second: Some([0.29, 0.2, 0.14]), combine, screen: true, along: None, across: None, turn3: None, cut: false, erode: None, through: false, view_fade: None, lens: false, view: false, behind: false, strip: Vec::new(), strip_wide: Vec::new(), lie: Some([[1., 1., 0., 0.]; 2]), apart: Some(([1., 1., 0., 0.], [0.; 3])), bend: 1., plus: [0.; 4], dissolve: (combine == Combine::Dissolve).then_some(([0.9, 1.84, 1.], 10., 0.75)) };
                let mut made = Made::default();
                lay(&mut c, &mut kit, &server, &mut meshes, &mut materials, (&mut *twos, &mut *bends), &mut made, "effects", [(sprite, &files)].into_iter(), &Transform::IDENTITY,
                    std::iter::empty(), std::iter::empty(), std::iter::empty(), (), (&depth, true, false));
            }).unwrap();
            let twos = app.world().resource::<Assets<TwoColour>>();
            let soft = twos.iter().next().expect("the own material").1.particle.soft.x;
            soft
        };
        assert!(soft_of(Combine::Product) > 0., "a plain soft part keeps its soft edge");
        assert_eq!(soft_of(Combine::Dissolve), 0.);
    }

    /// BUG-c6de142b (step 11): a dissolving mesh that adds its light (FLAME WHEEL's hit rings) is laid on arm five as light.
    #[test]
    fn an_added_dissolving_mesh_is_laid_on_arm_five_as_light() {
        use bevy::ecs::system::RunSystemOnce;
        let (mut app, depth) = lay_app();
        app.world_mut().run_system_once(move |mut c: Commands, mut kit: ResMut<Kit>, server: Res<AssetServer>, mut meshes: ResMut<Assets<Mesh>>,
            mut materials: ResMut<Assets<StandardMaterial>>, mut twos: ResMut<Assets<TwoColour>>, mut bends: ResMut<Assets<Bend>>| {
            let picture: made_move::Picture = serde_json::from_str(r#"{"file":"ring.png","across":1,"down":1,"frames":1,
                "second":{"file":"noise.png","across":1,"down":1,"frames":1},"third":{"file":"wave.png","across":1,"down":1,"frames":1}}"#).unwrap();
            let mesh: made_move::MeshData = serde_json::from_str(r#"{"pos":[[0,0,0],[1,0,0],[0,1,0]],"uv":[[0,0],[1,0],[0,1]],"tris":[0,1,2],"alpha":[1,0.5,1]}"#).unwrap();
            let files = std::collections::HashMap::from([("f".to_string(), vec![made_move::Emitter { picture: Some(picture), mesh: Some(mesh), ..Default::default() }])]);
            let sprite = made_move::Sprite { worn_cell: 0, turn_of: None, water: None, file_place: None, file: "f".into(), emitter: 0, pos: [0.; 3], size: [1.; 2], deep: 1., rgba: [1., 0.5, 0.2, 0.6], cell: 0, turn: 0., blend: Blend::Add,
                second: Some([0.29, 0.2, 0.14]), combine: Combine::Dissolve, screen: true, along: None, across: None, turn3: None, cut: false, erode: None, through: true, view_fade: None, lens: false, view: false, behind: false, strip: Vec::new(), strip_wide: Vec::new(), lie: Some([[1., 1., 0., 0.]; 2]), apart: Some(([1., 1., 0., 0.], [0.; 3])), bend: 1., plus: [0.; 4], dissolve: Some(([0.9, 1.84, 1.], 1., 1.)) };
            let mut made = Made::default();
            lay(&mut c, &mut kit, &server, &mut meshes, &mut materials, (&mut *twos, &mut *bends), &mut made, "effects", [(sprite, &files)].into_iter(), &Transform::IDENTITY,
                std::iter::empty(), std::iter::empty(), std::iter::empty(), (), (&depth, false, false));
        }).unwrap();
        let on_layer = app.world_mut().query_filtered::<Option<&RenderLayers>, With<MadeTwo>>().iter(app.world()).all(|on| on == Some(&RenderLayers::layer(SCREEN_LAYER)));
        assert!(on_layer, "on the screen layer");
        let twos = app.world().resource::<Assets<TwoColour>>();
        let (_, worn) = twos.iter().next().expect("the mesh's material");
        assert_eq!((worn.particle.added.x, worn.particle.added.y, worn.through), (1., 5., true));
    }

    /// The maker's made-up dissolve part (`test_move_particles.py`, DISSOLVE_PART) with its three pictures, as a whole move.
    const DISSOLVE_MOVE: &str = r#"{"format":1,"move":{"game":"bdsp","rate":30,"end":60,"steps":[{"at":0,"to":60,"do":"particle","handle":1,"file":"f"}]},
        "files":{"f":[{"name":"made","delay":15,"duration":30,"life":12,"life_random":0.5,"size":[120.0,100.0,80.0],"size_random":[0.0,0.0,0.0],"speed":2.0,
        "follows":true,"count":5.0,"every":3,"blend":"over","colour":[[0.0,1,0,0],[1.0,1,0,0]],"alpha":[[0.0,1.0]],"combine":"dissolve",
        "combiner":"dissolve_tex01_col_multi","colour_2":[[0.0,0.29,0.2,0.14]],"alpha_2":[[0.0,10.0]],"dissolve":[[0.0,0.9,1.84,1.0],[1.0,0.85,0.42,1.0]],
        "places":[{},{"times":[8.0,1.0]},{"times":[8.0,1.0],"slide":[0.0,-1.0]}],"places_by_life":true,
        "picture":{"file":"fire.png","across":8,"down":1,"frames":8,"second":{"file":"cloud.png","across":1,"down":1,"frames":1},"third":{"file":"flow.png","across":1,"down":1,"frames":1}}}]}}"#;

    #[test]
    fn a_made_up_dissolve_move_is_laid_at_every_frame_on_the_dissolve_arm() {
        use bevy::ecs::system::RunSystemOnce;
        let made_up = made_move::Made::parse(DISSOLVE_MOVE).expect("the made-up move reads");
        let (mut app, depth) = lay_app();
        let parts = app.world_mut().run_system_once(move |mut c: Commands, mut kit: ResMut<Kit>, server: Res<AssetServer>, mut meshes: ResMut<Assets<Mesh>>,
            mut materials: ResMut<Assets<StandardMaterial>>, mut twos: ResMut<Assets<TwoColour>>, mut bends: ResMut<Assets<Bend>>| {
            let mut made = Made::default();
            let mut parts = 0;
            for frame in 0..=60 {
                let sprites = made_up.sprites(frame as f32, |_, _| made_move::Anchor { pos: [0.; 3], yaw: 0. });
                parts += sprites.len();
                let of = sprites.into_iter().map(|s| (s, &made_up.files));
                lay(&mut c, &mut kit, &server, &mut meshes, &mut materials, (&mut *twos, &mut *bends), &mut made, "effects", of, &Transform::IDENTITY,
                    std::iter::empty(), std::iter::empty(), std::iter::empty(), (), (&depth, false, false));
            }
            parts
        }).unwrap();
        assert!(parts > 0);
        let twos = app.world().resource::<Assets<TwoColour>>();
        assert!(twos.iter().count() > 0 && twos.iter().all(|(_, m)| m.particle.added.y == 5. && m.worn.is_some() && m.last.is_some()));
    }

    /// The orders of the two materials a made-up set of a laid-over and an added card is laid with, over first.
    fn orders_of(screen: bool, added_order: i32) -> (f32, f32) {
        orders_at(screen, added_order, [0., 0.])
    }

    /// The same two cards, each `depth` along the eye's line (a larger number is nearer the eye).
    fn orders_at(screen: bool, added_order: i32, [flame, glow]: [f32; 2]) -> (f32, f32) {
        use bevy::ecs::system::RunSystemOnce;
        let (mut app, depth) = lay_app();
        app.world_mut().run_system_once(move |mut c: Commands, mut kit: ResMut<Kit>, server: Res<AssetServer>, mut meshes: ResMut<Assets<Mesh>>,
            mut materials: ResMut<Assets<StandardMaterial>>, mut twos: ResMut<Assets<TwoColour>>, mut bends: ResMut<Assets<Bend>>| {
            let picture: made_move::Picture = serde_json::from_str(r#"{"file":"wing.png","across":1,"down":1,"frames":1,"second":{"file":"noise.png","across":1,"down":1,"frames":1}}"#).unwrap();
            let emitter = |blend, order| made_move::Emitter { picture: Some(picture.clone()), blend, order, ..Default::default() };
            let files = std::collections::HashMap::from([("f".to_string(), vec![emitter(Blend::Over, 0), emitter(Blend::Add, added_order)])]);
            let sprite = |n: usize, blend| made_move::Sprite { worn_cell: 0, turn_of: None, water: None, file_place: None, file: "f".into(), emitter: n, pos: [0., 0., [flame, glow][n]], size: [1.; 2], deep: 1., rgba: [1.; 4], cell: 0, turn: 0., blend,
                second: Some([0.; 3]), combine: Combine::Product, screen, along: None, across: None, turn3: None, cut: false, erode: None, through: false, view_fade: None, lens: false, view: false, behind: false, strip: Vec::new(), strip_wide: Vec::new(), lie: None, apart: None, bend: 1., plus: [0.; 4], dissolve: None };
            let mut made = Made::default();
            lay(&mut c, &mut kit, &server, &mut meshes, &mut materials, (&mut *twos, &mut *bends), &mut made, "effects", [(sprite(0, Blend::Over), &files), (sprite(1, Blend::Add), &files)].into_iter(),
                &Transform::IDENTITY, std::iter::empty(), std::iter::empty(), std::iter::empty(), (), (&depth, false, false));
        }).unwrap();
        let twos = app.world().resource::<Assets<TwoColour>>();
        let of = |added: f32| twos.iter().find(|(_, m)| m.particle.added.x == added).expect("a material").1.order;
        (of(0.), of(1.))
    }

    /// BUG-c6de142b (step 12): the glow's light lands on the wings: within one Diamond set an added part is drawn over its laid-over
    /// parts of the same order.
    #[test]
    fn a_sets_added_card_is_drawn_over_its_laid_over_cards_of_the_same_order() {
        let (over, added) = orders_of(true, 0);
        assert!((added - over - 0.005).abs() < 1e-6, "{over} {added}");
        assert_eq!(orders_of(true, -5), (0., 500.), "a part with its own order keeps it");
        assert_eq!(orders_of(false, 0), (0., 0.01), "Let's Go's sets are as they were: the line's cover order alone, no half step added");
    }

    /// D-2331 (FLAME WHEEL's yellow glow behind its flames): in a Diamond move a part that adds light is drawn after all the
    /// covering parts of its set with the same order number, wherever they stand.
    #[test]
    fn a_diamond_glow_is_drawn_after_its_sets_flame_however_much_nearer_that_stands() {
        let (flame, glow) = orders_at(true, 0, [-2., -2.5]);
        assert!(((-2.5 + glow) - (-2. + flame) - 0.005).abs() < 1e-5, "{flame} {glow}");
        assert_eq!(orders_at(true, 0, [-2.5, -2.]), (0., 0.), "a glow already nearer is drawn last where it stands");
        assert_eq!(orders_at(false, 0, [-2., -2.5]).0, 0., "Let's Go's flame is where it was");
    }

    #[test]
    fn a_diamond_part_stands_on_the_screen_layer_as_screen_values() {
        let (mut app, depth) = lay_app();
        let (made, diamond) = laid_of(&mut app, &depth, Made::default(), true, Blend::Add);
        assert_eq!(diamond, [(2., true, true)]);
        let (made, lets_go) = laid_of(&mut app, &depth, made, false, Blend::Subtract);
        // (a part that takes away stands twice: its shape, and the floor that holds the picture above nothing there)
        assert_eq!(lets_go, [(0., false, false); 2], "the entity kept from the frame before leaves the layer");
        let (made, multiplied) = laid_of(&mut app, &depth, made, true, Blend::Multiply);
        assert_eq!(multiplied, [(2., true, true)], "a multiplying part wears the own material too");
        let (_, taking) = laid_of(&mut app, &depth, made, true, Blend::Subtract);
        assert_eq!(taking, [(2., true, true); 2], "a part that takes away stands twice on the layer");
    }

    /// The made-up Diamond move of the maker's test (tools/letsgo/test_bd_particles.py, one emitter for each way it lays a part),
    /// read and played to its end: every part it lays stands on the screen layer as screen values.
    #[test]
    fn a_made_up_diamond_move_is_made_and_played_to_its_end() {
        let ways = ["add", "over", "subtract", "multiply", "screen", "squared", "reverse"];
        let emitters: Vec<String> = ways.iter().map(|w| format!(r#"{{"name":"{w}","blend":"{w}","count":2,"life":20,"size":[5,5,5],"picture":{{"file":"mist.png","across":1,"down":1,"frames":1}}}}"#)).collect();
        let m = made_move::Made::parse(&format!(
            r#"{{"format":1,"move":{{"game":"bdsp","rate":30,"end":40,"steps":[{{"at":0,"to":30,"do":"particle","handle":1,"file":"f"}},
              {{"at":0,"to":0,"do":"particle_place","handle":1,"who":0,"node":2,"pos":[0,0,0]}}]}},"files":{{"f":[{}]}}}}"#,
            emitters.join(",")
        )).expect("the made-up move reads");
        let (mut app, depth) = lay_app();
        let mut made = Made::default();
        let mut seen = 0;
        for frame in 0..=40 {
            let drawn = m.sprites(frame as f32, |_, _| made_move::Anchor { pos: [0.; 3], yaw: 0. });
            seen += drawn.len();
            use bevy::ecs::system::RunSystemOnce;
            let lent = depth.clone();
            let files = m.files.clone();
            made = app.world_mut().run_system_once_with(move |In(mut made): In<Made>, mut c: Commands, mut kit: ResMut<Kit>, server: Res<AssetServer>, mut meshes: ResMut<Assets<Mesh>>,
                mut materials: ResMut<Assets<StandardMaterial>>, mut twos: ResMut<Assets<TwoColour>>, mut bends: ResMut<Assets<Bend>>,
                mut held_two: Query<(Entity, &mut Transform, &mut MeshMaterial3d<TwoColour>, &mut Visibility, &mut Mesh3d), (With<MadeTwo>, Without<MadeBend>)>| {
                lay(&mut c, &mut kit, &server, &mut meshes, &mut materials, (&mut *twos, &mut *bends), &mut made, "effects", drawn.clone().into_iter().map(|s| (s, &files)), &Transform::IDENTITY,
                    std::iter::empty(), held_two.iter_mut(), std::iter::empty(), (), (&lent, false, false));
                made
            }, made).unwrap();
            app.world_mut().flush();
        }
        assert!(seen > ways.len(), "the move shows its parts");
        let world = app.world_mut();
        let found: Vec<_> = world.query_filtered::<(&MeshMaterial3d<TwoColour>, Has<MadeScreen>), With<MadeSprite>>().iter(world).map(|(m, marked)| (m.0.clone(), marked)).collect();
        assert!(!found.is_empty());
        let twos = world.resource::<Assets<TwoColour>>();
        assert!(found.iter().all(|(m, marked)| *marked && twos.get(m).is_some_and(|m| m.particle.added.z == 2.)), "every part, its own material");
        assert_eq!(world.query_filtered::<(), (With<MadeSprite>, Without<MadeTwo>)>().iter(world).count(), 0);
    }

    /// JUMP KICK's ring takes light away and says it is soft: the floor thins it as it thins any soft part, and draws no line.
    #[test]
    fn a_soft_part_that_takes_light_away_wears_the_own_material() {
        for blend in [Blend::Subtract, Blend::Multiply] {
            assert_eq!(laid_soft_as(blend, Some(1.), MOVES_FADE, false), (1., 0., true));
        }
    }

    /// JUMP KICK's tint: a subtracting part takes its own colour away from what is behind it, so blue and green go first.
    #[test]
    fn a_subtracting_part_is_laid_as_its_own_kind() {
        assert_eq!(super::laid_with(Blend::Subtract, false, false), 5);
        let left = crate::made_material::taken_away([0.5; 3], [0.373, 0.8095, 1.0], 0.8);
        assert!(left.iter().zip([0.2016, 0., 0.]).all(|(a, b)| (a - b).abs() < 0.001), "{left:?}");
        let takes = crate::made_material::takes_away();
        assert_eq!(takes.color.operation, bevy::render::render_resource::BlendOperation::ReverseSubtract);
        assert_eq!((takes.color.src_factor, takes.color.dst_factor), (bevy::render::render_resource::BlendFactor::SrcAlpha, bevy::render::render_resource::BlendFactor::One));
        assert!(crate::made_material::WGSL.contains("if (p.added.x > 4.5)"));
    }

    /// What a part takes away never leaves a value below nothing: after it, its shape is drawn once more, holding the picture at zero.
    #[test]
    fn what_is_taken_away_never_leaves_a_value_below_nothing() {
        let ways = |blend| laid_materials(blend, None, false, false).into_iter().map(|w| w.0).collect::<Vec<_>>();
        assert_eq!(ways(Blend::Subtract), [5., 6.]);
        assert_eq!(laid_materials(Blend::Multiply, Some(1.), true, false).len(), 1, "no other part is drawn twice");
        let holds = crate::made_material::floors();
        use bevy::render::render_resource::{BlendFactor, BlendOperation};
        assert_eq!((holds.color.operation, holds.color.src_factor, holds.color.dst_factor), (BlendOperation::Max, BlendFactor::One, BlendFactor::One));
        assert!(crate::made_material::WGSL.contains("if (p.added.x > 5.5)"));
    }

    /// Two of Brilliant Diamond's materials name a blend of their own (source, destination, operation): each is read by its
    /// word, worn by the own material, and the pipeline blends as the file says. What is behind keeps its alpha.
    #[test]
    fn a_blend_the_file_states_is_laid_as_stated() {
        use bevy::render::render_resource::{BlendFactor as F, BlendOperation as O};
        let state = |b| crate::made_material::file_blend(b, false).map(|s| (s.color.src_factor, s.color.dst_factor, s.color.operation));
        assert_eq!(state(Blend::Squared), Some((F::Src, F::OneMinusSrcAlpha, O::Add)));
        assert_eq!(state(Blend::Reverse), Some((F::SrcAlpha, F::OneMinusSrcAlpha, O::ReverseSubtract)));
        assert_eq!(state(Blend::Over), None);
        for (word, blend) in [("squared", Blend::Squared), ("reverse", Blend::Reverse)] {
            assert_eq!(serde_json::from_str::<Blend>(&format!("\"{word}\"")).unwrap(), blend);
            let worn = laid_materials(blend, None, false, false).into_iter().map(|w| w.0).collect::<Vec<_>>();
            assert_eq!(worn, [0.], "{word}: the own material, once");
        }
    }

    /// One sprite of an emitter that bends, laid: (bending entities, two-colour ones, plain ones).
    fn laid_bent(mesh: bool, strip: bool) -> (usize, usize, usize) {
        laid_bent_with(mesh, strip, &[]).0
    }

    #[test]
    fn a_bending_mesh_reads_its_mask_at_its_second_places() {
        assert_eq!(made_move::bend_mask_place([0.98, 1.], [0.5, 0.5], &[1]), [0.5, 0.5]);
        assert_eq!(made_move::bend_mask_place([0.98, 1.], [0.5, 0.5], &[]), [0.98, 1.]);
        assert!(crate::made_material::BEND_WGSL.contains("in.uv_b") && crate::made_material::BEND_WGSL.contains("p.mode.w"));
        let w = |mesh, second: &[u32]| laid_bent_with(mesh, false, second).1.iter().map(|b| b.0.w).collect::<Vec<_>>();
        assert_eq!((w(true, &[1]), w(true, &[]), w(false, &[1])), (vec![1.], vec![0.], vec![0.]));
    }

    /// (and what each bending material holds: its mode and its second colour)
    fn laid_bent_with(mesh: bool, strip: bool, second: &[u32]) -> ((usize, usize, usize), Vec<(Vec4, Vec4)>) {
        use bevy::ecs::system::RunSystemOnce;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()));
        app.init_asset::<Image>().init_asset::<Mesh>().init_asset::<StandardMaterial>().init_asset::<TwoColour>().init_asset::<Bend>();
        let world = app.world_mut();
        let kit = world.resource_scope(|world, mut meshes: Mut<Assets<Mesh>>| world.resource_scope(|_, mut images: Mut<Assets<Image>>| Kit::new(&mut meshes, &mut images)));
        world.insert_resource(kit);
        let depth = world.resource_mut::<Assets<Image>>().add(Image::default());
        let second = second.to_vec();
        world.run_system_once(move |mut c: Commands, mut kit: ResMut<Kit>, server: Res<AssetServer>, mut meshes: ResMut<Assets<Mesh>>,
            mut materials: ResMut<Assets<StandardMaterial>>, mut twos: ResMut<Assets<TwoColour>>, mut bends: ResMut<Assets<Bend>>| {
            let picture: made_move::Picture = serde_json::from_str(r#"{"file":"map.png","across":1,"down":1,"frames":1}"#).unwrap();
            let shape = mesh.then(|| serde_json::from_str(r#"{"pos":[[0,0,0],[1,0,0],[0,1,0]],"uv":[[0,0],[1,0],[0,1]],"tris":[0,1,2]}"#).unwrap());
            let files = std::collections::HashMap::from([("f".to_string(), vec![made_move::Emitter { picture: Some(picture), bend: Some([2., 2.]), bend_reach: 25., mesh: shape, second_places: second.clone(), ..Default::default() }])]);
            let line = if strip { vec![([0.; 3], [1.; 4]), ([0., 1., 0.], [1.; 4])] } else { Vec::new() };
            let sprite = made_move::Sprite { strip_wide: Vec::new(), dissolve: None, water: None, file_place: None, turn_of: None, file: "f".into(), emitter: 0, pos: [0.; 3], size: [1.; 2], deep: 1., rgba: [1.; 4], cell: 0, worn_cell: 0, turn: 0., blend: Blend::Over,
                second: None, combine: Combine::Product, screen: false, along: None, across: None, turn3: None, cut: false, erode: None, through: false, view_fade: None, lens: false, view: false, behind: false, strip: line, lie: None, apart: None, bend: 1., plus: [0.; 4] };
            let mut made = Made::default();
            lay(&mut c, &mut kit, &server, &mut meshes, &mut materials, (&mut *twos, &mut *bends), &mut made, "effects", [(sprite, &files)].into_iter(), &Transform::IDENTITY,
                std::iter::empty(), std::iter::empty(), std::iter::empty(), (), (&depth, false, false));
        }).unwrap();
        app.world_mut().flush();
        let world = app.world_mut();
        let bent = world.query_filtered::<(), With<MadeBend>>().iter(world).count();
        let two = world.query_filtered::<(), With<MadeTwo>>().iter(world).count();
        let all = world.query_filtered::<(), With<MadeSprite>>().iter(world).count();
        let held = world.resource::<Assets<Bend>>().iter().map(|(_, b)| (b.bending.mode, b.bending.dark)).collect();
        ((bent, two, all - bent - two), held)
    }

    #[test]
    fn a_part_that_bends_is_never_painted() {
        assert_eq!(laid_bent(true, false), (1, 0, 0), "a mesh bends");
        assert_eq!(laid_bent(false, false), (1, 0, 0), "a card bends");
        assert_eq!(laid_bent(false, true), (0, 0, 0), "a trail of it is not drawn at all");
    }

    /// Sprites of one plain part, each with one of `boxes`: each own material's box (its first x, its on mark); a plain material counts none.
    fn laid_boxes(boxes: &[Option<made_move::Water>]) -> Vec<[f32; 2]> {
        use bevy::ecs::system::RunSystemOnce;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()));
        app.init_asset::<Image>().init_asset::<Mesh>().init_asset::<StandardMaterial>().init_asset::<TwoColour>().init_asset::<Bend>();
        let world = app.world_mut();
        let kit = world.resource_scope(|world, mut meshes: Mut<Assets<Mesh>>| world.resource_scope(|_, mut images: Mut<Assets<Image>>| Kit::new(&mut meshes, &mut images)));
        world.insert_resource(kit);
        let depth = world.resource_mut::<Assets<Image>>().add(Image::default());
        let boxes = boxes.to_vec();
        world.run_system_once(move |mut c: Commands, mut kit: ResMut<Kit>, server: Res<AssetServer>, mut meshes: ResMut<Assets<Mesh>>,
            mut materials: ResMut<Assets<StandardMaterial>>, mut twos: ResMut<Assets<TwoColour>>, mut bends: ResMut<Assets<Bend>>| {
            let picture: made_move::Picture = serde_json::from_str(r#"{"file":"mist.png","across":1,"down":1,"frames":1}"#).unwrap();
            let files = std::collections::HashMap::from([("mist".to_string(), vec![made_move::Emitter { picture: Some(picture), ..Default::default() }])]);
            let sprites: Vec<_> = boxes.iter().map(|&water| made_move::Sprite { strip_wide: Vec::new(), dissolve: None, water, file_place: None, turn_of: None, file: "mist".into(), emitter: 0, pos: [0.; 3], size: [1.; 2], deep: 1., rgba: [1.; 4], cell: 0, worn_cell: 0, turn: 0., blend: Blend::Over,
                second: None, combine: Combine::Product, screen: true, along: None, across: None, turn3: None, cut: false, erode: None, through: false, view_fade: None, lens: false, view: false, behind: false, strip: Vec::new(), plus: [0.; 4], apart: None, lie: None, bend: 0. }).collect();
            let mut made = Made::default();
            lay(&mut c, &mut kit, &server, &mut meshes, &mut materials, (&mut *twos, &mut *bends), &mut made, "effects", sprites.into_iter().map(|s| (s, &files)), &Transform::IDENTITY,
                std::iter::empty(), std::iter::empty(), std::iter::empty(), (), (&depth, true, true));
        }).unwrap();
        app.world().resource::<Assets<TwoColour>>().iter().map(|(_, m)| [m.particle.water_x.x, m.particle.water_y.z]).collect()
    }

    /// A fall's card held to its water is the own material's work, and two boxes are two materials (BUG-5e1a7bcc).
    #[test]
    fn a_card_with_a_water_box_wears_the_own_material_with_it() {
        let west = [[6., 8., 5., 8.], [4., 5., 7., 0.], [0., 1., 1., 0.]];
        let east = [[13., 15., 13., 17.], [6., 7., 8., 0.], [0.69, 1., 1., 0.]];
        let mut boxes = laid_boxes(&[Some(west), Some(east), None]);
        boxes.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert_eq!(boxes, [[0., 0.], [6., 1.], [13., 1.]]);
    }

    #[test]
    fn a_soft_emitter_s_sprite_wears_the_own_material_with_its_distance() {
        assert_eq!(laid_soft(Some(1.), true, true), (1., 1., true), "the world's: thinned, and marked as the world's");
        assert_eq!(laid_soft(None, true, true), (0., 0., true));
        assert_eq!(laid_soft(Some(1.), false, false), (0., 0., true));
        assert_eq!(laid_soft(Some(1.), MOVES_FADE, false), (1., 0., true), "a move's soft card thins where it meets the ground, as the game's does");
    }

    #[test]
    fn an_emitter_s_soft_distance_is_read_from_its_file() {
        let e: made_move::Emitter = serde_json::from_str(r#"{"soft":1.0}"#).unwrap();
        assert_eq!((e.soft, made_move::Emitter::default().soft), (Some(1.), None));
    }

    #[test]
    fn a_screen_card_fills_the_same_share_of_the_picture_at_any_lens_and_window() {
        let near = |a: f32, b: f32| (a - b).abs() < 1e-4;
        for (aspect, size, up) in [(16. / 9., [1.0718, 0.5359], 0.2679), (21. / 9., [1.4067, 0.7034], 0.3517)] {
            let mut s = strip_of([0.; 3]);
            (s.pos, s.size) = ([0., 1., 0.], [4., 2.]);
            super::in_view(&mut s, 30_f32.to_radians(), aspect, 1.);
            assert!(near(s.size[0], size[0]) && near(s.size[1], size[1]), "{:?}", s.size);
            assert!(near(s.pos[0], 0.) && near(s.pos[1], up) && near(s.pos[2], 1.), "{:?}", s.pos);
        }
    }

    #[test]
    fn what_stands_before_the_lens_goes_with_the_camera() {
        // The camera looks along +x from (1, 2, 3): ahead of it is +x, its right is +z.
        let camera = Transform::from_xyz(1., 2., 3.).looking_to(Vec3::X, Vec3::Y);
        let (mut pos, mut along, mut strip) = ([0.1, 0.2, 0.5], Some([0., 0., 1.]), vec![([0., 0., 1.], [1.; 4])]);
        through_lens(&mut pos, &mut along, &mut strip, &camera);
        let near = |a: [f32; 3], b: [f32; 3]| (0..3).all(|i| (a[i] - b[i]).abs() < 1e-4);
        assert!(near(pos, [1.5, 2.2, 3.1]), "{pos:?}");
        assert!(near(along.expect("it flies"), [1., 0., 0.]), "{along:?}");
        assert!(near(strip[0].0, [2., 2., 3.]), "{strip:?}");
    }

    #[test]
    fn a_piece_s_place_on_a_pushed_body_is_where_it_stood_unpushed() {
        let (user, target) = (Vec3::ZERO, Vec3::new(0., 0., -2.));
        let by = pushed_by(user, target, 0.4, 0.5);
        assert!(by.distance(Vec3::new(0., 0., -0.2)) < 1e-6, "{by}");
        let own = Vec3::new(0., 0.25, -2.);
        let at = Vec3::from(anchor_at(target, 1, 0.5, 5, unpushed(Some(own + by), by)).pos);
        assert!(at.distance(own) < 1e-6, "{at}");
    }

    /// A model's points as `take` names them: (height up, way ahead) of its shoot locator and its mouth, on side 0 at the field's
    /// middle; each point's forward is told by its height, so the facing can be read back.
    fn mouth_and_locator(shoot: Option<(f32, f32)>, mouth: Option<(f32, f32)>) -> ([Option<Vec3>; 16], [Option<Vec3>; 16]) {
        let (mut at, mut ways, mut by_name) = ([None; 16], [None; 16], [false; 16]);
        for (name, place) in [("EffShoot01_01", shoot), ("EffMouth01", mouth)] {
            let Some((up, ahead)) = place else { continue };
            let place = Vec3::Y * up + battle_stage::facing(0) * Vec3::Z * ahead;
            for n in take(&mut at, &mut by_name, name, place) {
                ways[n] = Some(Vec3::splat(place.y));
            }
        }
        (at, ways)
    }

    fn two_of(shoot: Option<(f32, f32)>, mouth: Option<(f32, f32)>, lets_go: bool) -> Option<(f32, f32)> {
        let (mut at, mut ways) = mouth_and_locator(shoot, mouth);
        point_two(&mut at, &mut ways, lets_go, true, false, None);
        assert_eq!(at[2].map(|p| p.y), ways[2].map(|w| w.y), "its facing is its own");
        at[2].map(|p| (p.y, p.xz().length()))
    }

    #[test]
    fn number_2_is_the_models_shoot_locator_wherever_its_mouth_stands() {
        let near = |a: Option<(f32, f32)>, b: (f32, f32)| a.is_some_and(|a| (a.0 - b.0).abs() < 1e-3 && (a.1 - b.1).abs() < 1e-3);
        for lets_go in [true, false] {
            assert!(near(two_of(Some((1.36, 0.90)), Some((1.64, 0.44)), lets_go), (1.36, 0.90)), "SNORLAX");
            assert!(near(two_of(Some((0.29, 0.43)), Some((0.43, 0.20)), lets_go), (0.29, 0.43)), "CHARMANDER");
            assert!(near(two_of(Some((0.67, 0.35)), Some((0.28, 0.18)), lets_go), (0.67, 0.35)), "PIKACHU: the point hangs over its mouth");
            assert!(near(two_of(None, Some((0.43, 0.20)), lets_go), (0.43, 0.20)), "a mouth and no locator");
            assert_eq!(two_of(None, None, lets_go), None);
        }
    }

    #[test]
    fn number_2_stands_still_while_the_mouth_moves() {
        for mouth in [0.74, 1.59, 1.04] {
            assert_eq!(two_of(Some((1.12, 1.23)), Some((mouth, 0.5)), true).map(|p| p.0), Some(1.12), "KADABRA with its mouth at {mouth}");
        }
    }

    #[test]
    fn a_moves_offset_is_counted_from_the_shoot_locator() {
        // SHADOW BALL: the user's number 2, (0, 25, 35), times its body's number
        let (mut at, mut ways) = mouth_and_locator(Some((1.36, 0.90)), Some((1.64, 0.44)));
        point_two(&mut at, &mut ways, true, true, false, None);
        for (k, up) in [(1., 1.61), (1.35, 1.70)] {
            let ball = Vec3::from(anchor_at(Vec3::ZERO, 0, 2.02, 2, at[2]).place([0., 25. * k, 35. * k]));
            assert!((ball.y - up).abs() < 0.01, "{ball:?} at {k}");
            assert!((ball.xz().length() - (0.90 + 0.35 * k)).abs() < 0.01, "{ball:?} at {k}");
            assert!((ball.y - 1.64).abs() < 0.1, "within a tenth of a metre of his mouth: {ball:?}");
        }
    }

    #[test]
    fn number_2_is_the_shoot_locator_of_the_special_clip_the_user_is_asked() {
        use super::made_move::Made;
        // PIKACHU's row, numbers 30 to 42, and its two locators
        let row: Vec<String> = [1, 4, 1, 1, 0, 0, 1, 1, 4, 5, 4, 4, 4]
            .map(|v| if v < 4 { format!("ba20_buturi{:02}", v + 1) } else { format!("ba21_tokusyu{:02}", v - 3) })
            .to_vec();
        let second = Some((Vec3::new(0., 0.17, -0.56), Vec3::splat(0.17)));
        let asks = |game: &str, steps: &str| {
            let text = format!(r#"{{"format":1,"move":{{"game":"{game}","rate":60,"end":200,"steps":[{steps}]}},"files":{{}}}}"#);
            super::models::second_special(Made::parse(&text).expect("reads").attack_number(), &row)
        };
        let step = |n: u32| format!(r#"{{"at":90,"to":90,"do":"attack_motion","who":0,"motion":{n}}}"#);
        let two = |user: bool, special: bool, second: Option<(Vec3, Vec3)>, lets_go: bool| {
            let (mut at, mut ways) = mouth_and_locator(Some((0.67, 0.35)), Some((0.43, 0.18)));
            point_two(&mut at, &mut ways, lets_go, user, special, second);
            at[2].map(|p| p.y)
        };
        assert_eq!(two(true, asks("letsgo", &step(41)), second, true), Some(0.67), "41 asks the first special clip");
        assert_eq!(two(true, asks("letsgo", &step(39)), second, true), Some(0.17), "39 asks the second");
        assert_eq!(two(false, asks("letsgo", &step(39)), second, true), Some(0.67), "the target's number 2");
        assert_eq!(two(true, asks("letsgo", ""), second, true), Some(0.67), "a move with no attack step");
        assert_eq!(two(true, asks("letsgo", &step(39)), None, true), Some(0.67), "a model with no second locator");
        assert_eq!(two(true, asks("bdsp", &step(39)), second, false), Some(0.67), "a Brilliant Diamond file");
    }

    #[test]
    fn a_shot_placed_by_number_2_holds_the_body_whole() {
        use super::{made_move::Shot, shot_pose_beside};
        let (mut at, mut ways) = mouth_and_locator(Some((1.36, 0.90)), Some((1.64, 0.44)));
        point_two(&mut at, &mut ways, true, true, false, None);
        let mut held = HeldHead::default();
        held.hold(1, [at, [None; 16]]);
        let still = |who: usize, node: u32| still_at(&held, who, node, Vec3::ZERO, 0, 2.02);
        assert_eq!(Vec3::from(still(0, 2).pos), Vec3::from(anchor_at(Vec3::ZERO, 0, 2.02, 2, at[2]).pos), "the shot's point is the ball's");
        // HYPER BEAM's two rows on SNORLAX (his body's number 1.35): his ears, and his toes 0.40 ahead on the ground
        for eye in [[120., 160., 200.], [120., 60., 300.]] {
            let shot = Shot { who: 0, node: 2, eye, look: [0.; 3], fov: 30., own: false, since: 0., twin: None };
            let (from, look, lens) = shot_pose_beside(Some(shot), still, (Vec3::ONE, Vec3::ZERO, 0.7), [1.35, 1.]);
            let view = Transform::from_translation(from).looking_at(look, Vec3::Y).compute_affine().inverse();
            for (what, point) in [("ears", Vec3::Y * 2.02), ("toes", battle_stage::facing(0) * Vec3::Z * 0.40)] {
                let seen = view.transform_point3(point);
                let down = (1. - (seen.y / -seen.z) / (lens / 2.).tan()) / 2. * 100.;
                assert!((0. ..100.).contains(&down), "{what} stand {down:.0} hundredths from the top, the eye at {eye:?}");
            }
        }
    }

    #[test]
    fn point_16_is_the_ground_where_a_pokemon_stands_as_point_0_is() {
        let spot = Vec3::new(1., 0., 2.);
        for node in [0, 16] {
            assert_eq!(anchor_at(hovering(spot, 0.4, node), 0, 1.2, node, None).pos, spot.to_array(), "point {node}");
        }
        assert!(anchor_at(hovering(spot, 0.4, 5), 0, 1.2, 5, None).pos[1] > 0.9, "a point of the body stays on the body");
    }

    #[test]
    fn a_number_stands_at_the_models_own_point_of_its_name() {
        let (spot, own) = (Vec3::new(1., 0., 2.), Vec3::new(1., 1.6, 0.9));
        assert_eq!(anchor_at(spot, 0, 2., 2, Some(own)).pos, own.to_array());
        assert_eq!(anchor_at(spot, 0, 2., 2, None).pos, [1., 1.3, 2.]);
        // A made-up skeleton with a bone of every name: each number takes the bone of the game's own name for it (SEQ_DEF_NODE: 2
        // SHOOT, 3 WAIST, 4 HEAD, 5 FRONT, 7 EYE, 8 MOUTH, 9 HORN, 10 TAIL, 11 to 14 the hands and feet, 15 CENTER).
        let all = ["Origin", "Waist", "Head", "EffMouth01", "EffShoot01_01", "EffOverHead01", "EffFront01", "EffHeadCenter01", "EffEye01",
                   "EffHorn01", "EffTail01", "EffHand01", "EffHand02", "EffFoot01", "EffFoot02", "EffCenter01"];
        let taken = |bones: &[&'static str]| {
            let (mut at, mut by_name) = ([None; 16], [false; 16]);
            for name in bones {
                take(&mut at, &mut by_name, name, *name);
            }
            at
        };
        assert_eq!(taken(&all), [None, None, Some("EffShoot01_01"), Some("Waist"), Some("Head"), Some("EffFront01"), Some("EffHeadCenter01"), Some("EffEye01"),
                                 Some("EffMouth01"), Some("EffHorn01"), Some("EffTail01"), Some("EffHand01"), Some("EffHand02"), Some("EffFoot01"),
                                 Some("EffFoot02"), Some("EffCenter01")]);
        // A skeleton without the bone of the game's name keeps the bone the number took before, in whichever order they stand.
        let old = taken(&["EffOverHead01", "EffCenter01", "EffMouth01"]);
        assert_eq!((old[2], old[4], old[5], old[15]), (Some("EffMouth01"), Some("EffOverHead01"), Some("EffCenter01"), Some("EffCenter01")));
    }
}

#[cfg(test)]
#[path = "made_play_node_tests.rs"]
mod node_tests;

#[cfg(test)]
mod join_tests {
    use super::*;

    #[test]
    fn a_second_picture_brings_the_join_of_its_alpha_and_of_its_colour() {
        let second: made_move::Picture = serde_json::from_str(r#"{"file":"p","across":1,"down":1,"frames":1,"join":"add","colour_join":"subtract"}"#).unwrap();
        assert_eq!(joins(Some(&second)), Vec4::new(1., 2., 0., 0.));
        assert_eq!(joins(None), Vec4::ZERO);
    }
}

#[cfg(test)]
mod lens_tests {
    use super::*;

    /// A record that says no lens means the lens of the game it was read from (34.5 degrees high), not our battle view's wider one.
    #[test]
    fn a_shot_with_no_lens_of_its_own_is_seen_with_the_game_s_lens_not_the_battle_view_s() {
        let own = (Vec3::new(0., 2., 5.), Vec3::ZERO, 42_f32.to_radians());
        let anchor = |_: usize, _: u32| Anchor { pos: [0.; 3], yaw: 0. };
        let shot = |fov| Some(Shot { who: 1, node: 5, eye: [280., 80., 400.], look: [0., 30., 0.], fov, own: false, since: 0., twin: None });
        assert!((shot_pose(shot(0.), anchor, own).2.to_degrees() - 34.5).abs() < 1e-3);
        assert!((shot_pose(shot(40.), anchor, own).2.to_degrees() - 40.).abs() < 1e-3, "a lens the record says stands");
        assert_eq!(shot_pose(None, anchor, own), own, "the battle's own view keeps its own");
    }
}

#[cfg(test)]
mod view_fade_tests {
    #[test]
    fn a_particles_mesh_has_a_normal_for_every_point_and_its_program_fades_by_the_view_angle() {
        let data = super::made_move::MeshData { pos: vec![[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]], uv: vec![[0., 0.]; 3], uv2: Vec::new(), colour: Vec::new(), tris: vec![0, 1, 2], alpha: Vec::new() };
        let mesh = super::particle_mesh(&data);
        let normals = mesh.attribute(bevy::prelude::Mesh::ATTRIBUTE_NORMAL).map_or(0, |a| a.len());
        assert_eq!(normals, 3);
        let shader = crate::made_material::WGSL;
        assert!(shader.contains("smoothstep(0.0, 1.0, (facing - p.soft.z) / (p.soft.w - p.soft.z))"));
    }

    /// The sphere map's pictures and the ice combiner reach a battle through the player: an emitter of a made file that says
    /// them is laid as the own material, and that material holds what the shader reads.
    #[test]
    fn a_sphere_mapped_and_an_iced_mesh_are_laid_by_the_player_as_their_files_say() {
        use super::*;
        use bevy::ecs::system::RunSystemOnce;
        let worn_by = |sphere: Vec<u32>, ice: Vec<f32>, apart: bool, card: bool, plus: [f32; 4]| {
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, AssetPlugin::default()));
            app.init_asset::<Image>().init_asset::<Mesh>().init_asset::<StandardMaterial>().init_asset::<TwoColour>().init_asset::<Bend>();
            let world = app.world_mut();
            let kit = world.resource_scope(|world, mut meshes: Mut<Assets<Mesh>>| world.resource_scope(|_, mut images: Mut<Assets<Image>>| Kit::new(&mut meshes, &mut images)));
            world.insert_resource(kit);
            let depth = world.resource_mut::<Assets<Image>>().add(Image::default());
            world.run_system_once(move |mut c: Commands, mut kit: ResMut<Kit>, server: Res<AssetServer>, mut meshes: ResMut<Assets<Mesh>>,
                mut materials: ResMut<Assets<StandardMaterial>>, mut twos: ResMut<Assets<TwoColour>>, mut bends: ResMut<Assets<Bend>>| {
                let picture = || -> made_move::Picture { serde_json::from_str(r#"{"file":"mist.png","across":1,"down":1,"frames":1}"#).unwrap() };
                let mesh: made_move::MeshData = serde_json::from_str(r#"{"pos":[[0,0,0],[1,0,0],[0,1,0]],"uv":[[0,0],[1,0],[0,1]],"tris":[0,1,2]}"#).unwrap();
                let mut drawn = picture();
                drawn.second = Some(Box::new(picture()));
                drawn.third = apart.then(|| Box::new(picture()));
                let emitter = made_move::Emitter { picture: Some(drawn), mesh: (!card).then_some(mesh), sphere: sphere.clone(), ice: ice.clone(), ..Default::default() };
                let files = std::collections::HashMap::from([("mist".to_string(), vec![emitter])]);
                let sprite = made_move::Sprite { strip_wide: Vec::new(), dissolve: None, water: None, file_place: None, turn_of: None, file: "mist".into(), emitter: 0, pos: [0.; 3], size: [1.; 2], deep: 1., rgba: [1.; 4], cell: 0, worn_cell: 0, turn: 0., blend: Blend::Over,
                    second: None, combine: Combine::Product, screen: true, along: None, across: None, turn3: None, cut: false, erode: None, through: false, view_fade: None, lens: false, view: false, behind: false, strip: Vec::new(), lie: None, apart: apart.then_some(([2., 2., 0.5, 0.25], [0.; 3])), bend: 1., plus };
                let mut made = Made::default();
                lay(&mut c, &mut kit, &server, &mut meshes, &mut materials, (&mut *twos, &mut *bends), &mut made, "effects", [(sprite, &files)].into_iter(), &Transform::IDENTITY,
                    std::iter::empty(), std::iter::empty(), std::iter::empty(), (), (&depth, false, false));
            }).unwrap();
            let worn = app.world().resource::<Assets<TwoColour>>().iter().map(|(_, m)| (m.particle.added.y, m.particle.places.z, m.particle.third, m.last.is_some(), m.particle.plus)).collect::<Vec<_>>();
            assert_eq!(worn.len(), 1, "one own material");
            worn[0]
        };
        assert_eq!(worn_by(vec![0], Vec::new(), false, false, [0.; 4]).1, 1., "the sphere map places the first picture");
        assert_eq!(worn_by(vec![1], Vec::new(), false, true, [0.; 4]).1, 2., "and on a card the one worn over it");
        let (combine, _, third, _, _) = worn_by(Vec::new(), vec![1., 0., 2., 1.], false, false, [0.; 4]);
        assert_eq!((combine, third), (4., Vec4::new(1., 0., 2., 1.)), "the ice combiner and its numbers");
        let (_, _, third, last, _) = worn_by(vec![2], Vec::new(), true, false, [0.; 4]);
        assert_eq!((third, last), (Vec4::new(2., 2., 0.5, 0.25), true), "a further picture held apart, with where it lies");
        // (a card with nothing else of its own is laid by the own material for what is added to it)
        assert_eq!(worn_by(Vec::new(), Vec::new(), false, true, [0.25, 0., -1., 0.5]).4, Vec4::new(0.25, 0., -1., 0.5));
        assert!(crate::made_material::WGSL.contains("colour += p.plus.rgb;") && crate::made_material::WGSL.contains("alpha = clamp(alpha + p.plus.w, 0.0, 1.0);"));
    }

    #[test]
    fn each_blend_of_a_sliding_mesh_is_laid_on_its_own_way() {
        use super::made_move::Blend;
        let all = [Blend::Over, Blend::Add, Blend::Screen, Blend::Subtract, Blend::Multiply];
        assert_eq!(all.map(|b| super::laid_with(b, false, false)), [0, 1, 1, 5, 4]);
    }

    fn colours_of(mesh: &bevy::prelude::Mesh) -> Vec<[f32; 4]> {
        match mesh.attribute(bevy::prelude::Mesh::ATTRIBUTE_COLOR) {
            Some(bevy::mesh::VertexAttributeValues::Float32x4(colours)) => colours.clone(),
            _ => Vec::new(),
        }
    }

    /// Bevy draws nothing of a part until the pipeline for its points' layout stands: a shaped part in a layout of its own was not
    /// seen for the 1.3 s HYPER BEAM's beam leaves the mouth. The card and every mesh name the same things per point.
    #[test]
    fn a_card_and_a_shaped_part_hold_the_same_things_by_point() {
        let data = super::made_move::MeshData { pos: vec![[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]], uv: vec![[0., 0.]; 3], uv2: Vec::new(), colour: Vec::new(), tris: vec![0, 1, 2], alpha: Vec::new() };
        let (card, mesh) = (super::card_mesh(), super::particle_mesh(&data));
        assert_eq!(colours_of(&card), vec![[1.; 4]; 4]);
        let names = |m: &bevy::prelude::Mesh| m.attributes().map(|(a, _)| a.name).collect::<Vec<_>>();
        assert_eq!(names(&card), names(&mesh));
        assert_eq!(names(&card).len(), 5);
    }

    #[test]
    fn a_meshs_second_places_are_its_second_set_and_the_programs_pictures_are_read_there() {
        let second = |m: &bevy::prelude::Mesh| match m.attribute(bevy::prelude::Mesh::ATTRIBUTE_UV_1) {
            Some(bevy::mesh::VertexAttributeValues::Float32x2(at)) => at.clone(),
            _ => Vec::new(),
        };
        let two: super::made_move::MeshData = serde_json::from_str(r#"{"pos":[[0,0,0],[1,0,0],[0,1,0]],"uv":[[0,0],[1,0],[0,1]],"uv2":[[0.5,0.5],[0.25,1],[1,0.25]],"tris":[0,1,2]}"#).unwrap();
        assert_eq!(second(&super::particle_mesh(&two)), vec![[0.5, 0.5], [0.25, 1.], [1., 0.25]]);
        // Where the file gives none, the second set is the first, in the same layout.
        let one = super::made_move::MeshData { uv2: Vec::new(), ..two };
        assert_eq!(second(&super::particle_mesh(&one)), vec![[0., 0.], [1., 0.], [0., 1.]]);
        // CONFUSION's ball: the second picture at the second places; FIRE BLAST's flames: both.
        assert_eq!(super::at_second(&[1]), bevy::prelude::Vec4::new(0., 1., 0., 0.));
        assert_eq!(super::at_second(&[0, 1]), bevy::prelude::Vec4::new(1., 1., 0., 0.));
        assert_eq!(super::at_second(&[]), bevy::prelude::Vec4::ZERO);
        let shader = crate::made_material::WGSL;
        assert!(shader.contains("var first = select(own_place, second, p.places.x > 0.5);"));
        assert!(shader.contains("read_laid(picture, picture_sampler, turned(first, p.turn.x), p.lie + vec4<f32>(0.0, 0.0, push), p.wrap.xy"));
        assert!(shader.contains("var own = select(own_place, second, p.places.y > 0.5);"));
        // On a sheet of cells the game lays everything on the place in the whole sheet: the cell goes in ahead of the turn and the slide.
        for said in ["let c = vec2<f32>(at.x - 0.5, 0.5 - at.y);", "at = p.cell.xy + uv * p.cell.zw;", "sheet_place(uv, lie, wrap, of_cell)"] {
            assert!(shader.contains(said), "{said}");
        }
        assert!(shader.contains("turned(own, p.turn.y), p.over, p.wrap.zw"));
        // The third joins what the first two made, after them.
        let joins = |text: &str| shader.find(text).unwrap_or_else(|| panic!("{text}"));
        assert!(joins("var t = one * two;") < joins("let joined = t;") && joins("let joined = t;") < joins("t.a = joined.a * three.a;"));
        assert!(shader.contains("turned(three_place, p.turn.z), p.third, p.third_wrap.xy"));
        // A shifting card's mask is read where its own numbers say, unshifted.
        assert!(!shader.contains("p.third + vec4<f32>(0.0, 0.0, push)"));
    }

    #[test]
    fn a_meshs_own_colour_reaches_its_points_and_the_program_multiplies_by_it() {
        // HYDRO PUMP's jet: blue at the points its file colours so, over the alpha it already holds.
        let jet: super::made_move::MeshData = serde_json::from_str(r#"{"pos":[[0,0,0],[1,0,0],[0,1,0]],"uv":[[0,0],[1,0],[0,1]],"alpha":[1,0.5,0],"colour":[[0.7,0.82,1],[1,1,1],[0.5,0.25,0]],"tris":[0,1,2]}"#).unwrap();
        assert_eq!(colours_of(&super::particle_mesh(&jet)), vec![[0.7, 0.82, 1., 1.], [1., 1., 1., 0.5], [0.5, 0.25, 0., 0.]]);
        let shader = crate::made_material::WGSL;
        // The marker of "made linear" is the step that does it (a gain on a mist card's cover, which stood ahead of it, is gone).
        let (tinted, lit) = (shader.find("colour = select(colour * in.color.rgb, colour + in.color.rgb, p.kill.y > 0.5);"), shader.find("colour = pow(max(colour, vec3<f32>(0.0)), vec3<f32>(2.2));"));
        assert!(tinted.is_some() && tinted < lit, "the colour is multiplied among screen values, before they are made linear");
    }

    #[test]
    fn a_view_aligned_mesh_turns_with_the_camera() {
        use bevy::prelude::{Quat, Vec3};
        // The camera looks 20 degrees down: a view mesh's own up is the camera's up, one that stands in the world keeps the world's.
        let eye = Quat::from_rotation_x(-20f32.to_radians());
        let up = |stands| super::stood(stands, eye, Quat::IDENTITY, None) * Vec3::Y;
        assert!((up("view") - eye * Vec3::Y).length() < 1e-5 && (up("view") - Vec3::Y).length() > 0.3);
        assert!((up("") - Vec3::Y).length() < 1e-5);
        let made: super::made_move::Emitter = serde_json::from_str(r#"{"stands":"view"}"#).unwrap();
        assert_eq!(made.stands, "view");
    }

    #[test]
    fn a_meshs_own_alpha_thins_it_point_by_point() {
        // HYPER BEAM's beam fades to nothing at its end on the target.
        let pos = vec![[0., 0., -13.], [1., 0., -5.], [0., 1., 5.]];
        let data = super::made_move::MeshData { pos, uv: vec![[0., 0.]; 3], uv2: Vec::new(), colour: Vec::new(), tris: vec![0, 1, 2], alpha: vec![0., 0.2, 1.] };
        let mesh = super::particle_mesh(&data);
        let Some(bevy::mesh::VertexAttributeValues::Float32x4(colours)) = mesh.attribute(bevy::prelude::Mesh::ATTRIBUTE_COLOR) else {
            panic!("the mesh holds no colour by point");
        };
        assert_eq!(colours, &vec![[1., 1., 1., 0.], [1., 1., 1., 0.2], [1., 1., 1., 1.]]);
        // A mesh whose file gives none holds none.
        let whole = super::made_move::MeshData { alpha: Vec::new(), ..data };
        assert_eq!(colours_of(&super::particle_mesh(&whole)), vec![[1.; 4]; 3], "a file that gives none: whole, in the same layout");
        assert!(crate::made_material::WGSL.contains("alpha *= in.color.a;"));
    }
}

#[cfg(test)]
mod by_size_tests {
    use super::*;

    /// A body 0.5 m high (asked as node 0x200) at the origin: a sized shot's place and look are half as far.
    #[test]
    fn a_sized_shot_stands_nearer_a_small_body() {
        let anchor = |_: usize, node: u32| Anchor { pos: [0., if node & made_move::SIZE != 0 { 0.5 } else { 0. }, 0.], yaw: 0. };
        let of = |node| shot_pose(Some(Shot { who: 1, node, eye: [300., 30., 350.], look: [0., 0., 0.], fov: 30., own: false, since: 0., twin: None }), anchor, (Vec3::ZERO, Vec3::ZERO, 1.)).0;
        let (plain, sized) = (of(5), of(5 | 0x200));
        assert!((sized - plain * 0.5).length() < 1e-4, "{plain:?} {sized:?}");
    }
}

#[cfg(test)]
mod mesh_pivot_tests {
    use super::{mesh_place, Quat, Vec3};

    #[test]
    fn a_meshs_pivot_moves_it_by_shares_of_its_size() {
        let at = |turn, pivot| mesh_place(Vec3::new(1., 2., 3.), turn, Vec3::splat(2.), pivot).translation;
        assert_eq!(at(Quat::IDENTITY, [0., 0., 0.]), Vec3::new(1., 2., 3.));
        assert_eq!(at(Quat::IDENTITY, [0.5, 0.5, 0.]), Vec3::new(0., 3., 3.), "RAPID SPIN's bands, half their height up");
        let turned = at(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2), [0., 0.5, 0.]);
        assert!((turned - Vec3::new(0., 2., 3.)).length() < 1e-5, "in its own frame: {turned}");
    }
}

#[cfg(test)]
mod alpha_test_tests {
    use crate::made_material::WGSL;
    use firered_native_prototype::made_move::Made;

    #[test]
    fn a_part_with_an_alpha_test_is_cut_at_it_and_takes_the_place_of_what_is_behind() {
        let made = Made::parse(r#"{"format":1,"move":{"rate":60,"end":1,"steps":[]},"files":{"f":[{"count":1,"life":1,"size":[1,1,1],"alpha_ref":0.5,"solid":true}]}}"#)
            .expect("the made-up move reads");
        assert_eq!(made.files["f"][0].alpha_ref, Some(0.5));
        let at = WGSL.find("if (p.added.w < 0.0)").expect("the test");
        assert!(WGSL[at..].contains("if (alpha < -p.added.w)") && WGSL[..at].contains("alpha *= in.color.a;"));
    }
}

#[cfg(test)]
mod bend_edge_tests {
    use crate::made_material::BEND_WGSL;
    use firered_native_prototype::made_move::bend_edge;

    #[test]
    fn a_bending_mesh_is_thinned_by_its_points_own_alpha_not_a_cards_falloff() {
        assert_eq!(bend_edge(0., Some(1.)), 1., "a ring's point at u = 0");
        assert_eq!(bend_edge(0.6, None), 0.6);
        let (lets_go, diamond) = BEND_WGSL.split_once("    let t = textureSample(picture, picture_sampler, in.uv * p.cell.zw + p.cell.xy);").expect("the two branches");
        for branch in [lets_go, diamond] {
            let at = branch.find("in.color.a").expect("the point's alpha");
            assert!(branch[..at].rfind("#ifdef VERTEX_COLORS").is_some_and(|open| !branch[open..at].contains("#endif")));
        }
    }
}

#[cfg(test)]
mod model_light_tests {
    use super::*;

    /// SHARPEN's own lines: the camera on the user at (300, 250, 350) looking at (0, 80, 0), the light pair at frame 30.
    #[test]
    fn sharpens_light_comes_from_where_its_camera_stands() {
        let text = r#"{"format":1,"move":{"rate":60,"end":190,"steps":[{"at":0,"to":190,"do":"model","handle":10,"file":"made/coin.gfbmdl"},
            {"at":0,"to":0,"do":"camera_to","who":0,"node":0,"pos":[300,250,350],"look":[0,80,0]},
            {"at":30,"to":30,"do":"model_light","handle":11,"dir":[-0.3,-0.5,0.6],"variant":20},{"at":30,"to":30,"do":"model_light","handle":11,"dir":[-0.3,-0.5,-0.6],"variant":21}]},
            "files":{},"models":{"made/coin.gfbmdl":"models/coin.glb"}}"#;
        let made = made_move::Made::parse(text).expect("the made-up move reads");
        let anchor = |who: usize, _: u32| made_move::Anchor { pos: [0., 0., if who == 0 { 2. } else { -2. }], yaw: if who == 0 { std::f32::consts::PI } else { 0. } };
        let way = Vec3::from(made.models(40., anchor)[0].light.expect("a light is on")[0]);
        let (eye, look, _) = shot_pose(Some(made.cuts()[0].0), anchor, (Vec3::ZERO, Vec3::ZERO, 0.));
        let toward_eye = (eye - look).normalize();
        assert!((-way).dot(toward_eye) > 0.9, "{}", (-way).dot(toward_eye));
    }
}

#[cfg(test)]
mod glare_tests {
    use super::*;

    fn standing() -> Bloom {
        Bloom { intensity: 0.08, ..Bloom::NATURAL }
    }

    /// Bevy's `compute_blend_factor`, which is private, written out for Additive.
    fn weight(b: &Bloom, mip: f32) -> f32 {
        let boost = (1. - (1. - mip / 7.).powf(1. / (1. - b.low_frequency_boost_curvature))) * b.low_frequency_boost;
        let high = 1. - ((mip / 7. - b.high_pass_frequency) / b.high_pass_frequency).clamp(0., 1.);
        (b.intensity + boost) * high
    }

    /// What the glow adds to a field that all passes its threshold, in that field's own light.
    fn whole_picture_gain(glow: &Bloom) -> f32 {
        let (mut sum, mut octave) = (1., 1.);
        for mip in 1..=7 {
            octave *= weight(glow, mip as f32);
            sum += octave;
        }
        glow.intensity * sum
    }

    /// BUG-5e1a7c02: HYDRO PUMP's ball had no halo. The glow's strength is the file's luminance.
    #[test]
    fn a_glare_sets_the_glow_by_its_luminance() {
        for (share, luminance, want, within) in [(1., 20., 0.0252, 0.0005), (0.5, 20., 0.0126, 0.0005), (1., 50., 0.063, 0.0005), (1., 0.5, 0.00063, 0.0001)] {
            let got = glow_set(&standing(), share, luminance, 0.);
            assert!((got.intensity - want).abs() < within, "{share} of {luminance}: {}", got.intensity);
            assert!(matches!(got.composite_mode, BloomCompositeMode::Additive));
        }
    }

    /// A glide begun at threshold nought lit the whole arena for its first frames.
    #[test]
    fn a_glare_gliding_in_keeps_its_threshold() {
        let got = glow_set(&standing(), 0.1, 20., 0.8);
        assert_eq!((got.prefilter.threshold, got.prefilter.threshold_softness), (0.8, 0.));
        assert!((got.intensity - 0.0054).abs() < 0.0003, "{}", got.intensity);
    }

    /// The soft fall round the real ball lies in the blurs a few hundredths of the picture across.
    #[test]
    fn a_glare_puts_its_light_in_the_middle_octaves() {
        for (luminance, strength) in [(20., 0.0252), (50., 0.063), (200., 0.252)] {
            let b = glow_set(&standing(), 1., luminance, 0.);
            assert!((weight(&b, 0.) - strength).abs() < 0.001, "{luminance}: {}", weight(&b, 0.));
            assert!((2.85..=2.88).contains(&weight(&b, 1.)), "{luminance}: {}", weight(&b, 1.));
            assert!((2.99..=3.00).contains(&weight(&b, 2.)), "{luminance}: {}", weight(&b, 2.));
            for (mip, want) in [(3., 2.786), (4., 1.714), (5., 0.643), (6., 0.), (7., 0.)] {
                assert!((weight(&b, mip) - want).abs() < 0.01, "{luminance}, octave {mip}: {}", weight(&b, mip));
            }
        }
    }

    /// SOLAR BEAM's strike and HYPER BEAM's end: the field is lifted, not washed white.
    #[test]
    fn a_glare_of_ten_at_threshold_nothing_lifts_a_field_by_about_its_own_light() {
        for (luminance, least, most) in [(10., 1.1, 1.5), (0.5, 0., 0.1), (4., 0.4, 0.65)] {
            let got = whole_picture_gain(&glow_set(&standing(), 1., luminance, 0.));
            assert!((least..=most).contains(&got), "{luminance}: {got}");
        }
    }

    /// What is brighter than a threshold glows as if the whole of it passed; nothing is taken past 0.8.
    #[test]
    fn a_glare_over_a_threshold_glows_as_if_white_passed_whole() {
        for (threshold, want) in [(0., 0.0252), (0.4, 0.0344), (0.8, 0.0540), (1.1, 0.0540)] {
            let got = glow_set(&standing(), 1., 20., threshold).intensity;
            assert!((got - want).abs() < 0.0005, "{threshold}: {got}");
        }
    }

    /// A square picture's value at (`x`, `y`) in texels (a texel's middle at its number and a half), between texels, edges held.
    fn at(picture: &[f32], side: usize, x: f32, y: f32) -> f32 {
        let (x, y) = (x - 0.5, y - 0.5);
        let (left, top, tx, ty) = (x.floor(), y.floor(), x - x.floor(), y - y.floor());
        let texel = |i: f32, j: f32| picture[(j.max(0.) as usize).min(side - 1) * side + (i.max(0.) as usize).min(side - 1)];
        let row = |j: f32| texel(left, j) * (1. - tx) + texel(left + 1., j) * tx;
        row(top) * (1. - ty) + row(top + 1.) * ty
    }

    /// bloom.wgsl's 3 by 3 tent.
    fn tent(picture: &[f32], side: usize, x: f32, y: f32) -> f32 {
        let mut sum = 0.;
        for (dy, wy) in [(-1., 0.25), (0., 0.5), (1., 0.25)] {
            for (dx, wx) in [(-1., 0.25), (0., 0.5), (1., 0.25)] {
                sum += wx * wy * at(picture, side, x + dx, y + dy);
            }
        }
        sum
    }

    /// Bevy's bloom (bevy_post_process 0.17.3, bloom.wgsl) on one grey channel of a square picture, its eight pictures from the
    /// picture's own size down.
    fn glowed(picture: &[f32], side: usize, bloom: &Bloom) -> Vec<f32> {
        let taps = |src: &[f32], s: usize, x: f32, y: f32| -> [f32; 13] {
            [(-2., 2.), (0., 2.), (2., 2.), (-2., 0.), (0., 0.), (2., 0.), (-2., -2.), (0., -2.), (2., -2.), (-1., 1.), (1., 1.), (-1., -1.), (1., -1.)]
                .map(|(dx, dy): (f32, f32)| at(src, s, x + dx, y + dy))
        };
        let karis = |v: f32| v / (1. + v.powf(1. / 2.2) / 4.);
        let mut first = vec![0.; side * side];
        for j in 0..side {
            for i in 0..side {
                let [a, b, c, d, e, f, g, h, k, l, m, n, o] = taps(picture, side, i as f32 + 0.5, j as f32 + 0.5);
                let groups = [(a + b + d + e) / 32., (b + c + e + f) / 32., (d + e + g + h) / 32., (e + f + h + k) / 32., (l + m + n + o) / 8.];
                let v: f32 = groups.into_iter().map(karis).sum::<f32>().max(0.0001);
                first[j * side + i] = v * (v - bloom.prefilter.threshold).max(0.) / v;
            }
        }
        let mut mips = vec![(side, first)];
        for _ in 1..8 {
            let (s, src) = mips.last().unwrap();
            let half = s / 2;
            let mut next = vec![0.; half * half];
            for j in 0..half {
                for i in 0..half {
                    let [a, b, c, d, e, f, g, h, k, l, m, n, o] = taps(src, *s, (i as f32 + 0.5) * 2., (j as f32 + 0.5) * 2.);
                    next[j * half + i] = (a + c + g + k) * 0.03125 + (b + d + f + h) * 0.0625 + (e + l + m + n + o) * 0.125;
                }
            }
            mips.push((half, next));
        }
        for n in (1..8).rev() {
            let (small_side, small) = mips.pop().unwrap();
            let (s, big) = &mut mips[n - 1];
            for j in 0..*s {
                for i in 0..*s {
                    big[j * *s + i] += weight(bloom, n as f32) * tent(&small, small_side, (i as f32 + 0.5) / 2., (j as f32 + 0.5) / 2.);
                }
            }
        }
        let glow = &mips[0].1;
        (0..side * side).map(|p| picture[p] + weight(bloom, 0.) * tent(glow, side, (p % side) as f32 + 0.5, (p / side) as f32 + 0.5)).collect()
    }

    /// BUG-5e1a7c02: the ball's own hard rim showed. Let's Go's falls off softly, about as far on the screen at every size.
    #[test]
    fn a_white_ball_under_a_glare_fades_out_softly() {
        const SIDE: usize = 512;
        let picture: Vec<f32> = (0..SIDE * SIDE).map(|p| if ((p % SIDE) as f32 - 256.).hypot((p / SIDE) as f32 - 256.) <= 100. { 1.5 } else { 0.15 }).collect();
        let out = glowed(&picture, SIDE, &glow_set(&standing(), 1., 20., 0.8));
        let seen = |x: usize| out[256 * SIDE + x];
        let row = || format!("{:?}", [361, 366, 371, 376, 386, 406, 456, 506].map(|x| (x, seen(x))));
        assert!(seen(361) >= 0.80, "{}", row());
        assert!((0.45..=0.70).contains(&seen(371)) && (0.24..=0.40).contains(&seen(386)), "{}", row());
        assert!([361, 366, 371, 376, 386, 406].windows(2).all(|w| seen(w[1]) < seen(w[0])), "{}", row());
        assert!(seen(456) <= 0.17 && seen(506) <= 0.16, "the far arena: {}", row());
        assert!(seen(256) >= 1.5, "the ball: {}", seen(256));
        let soft = (256..=456).filter(|&x| (0.5..0.9).contains(&((seen(x).min(1.) - 0.15) / 0.85))).count();
        assert!(soft >= 6, "the fall takes {soft} pixels: {}", row());
    }

    const WIDE: usize = 512;

    /// The standing glow laid on a square picture made by `light` at each texel.
    fn under_the_standing_glow(light: impl Fn(f32, f32) -> f32) -> Vec<f32> {
        let picture: Vec<f32> = (0..WIDE * WIDE).map(|p| light((p % WIDE) as f32 + 0.5, (p / WIDE) as f32 + 0.5)).collect();
        glowed(&picture, WIDE, &glow_set(&standing(), 1., STANDING, STANDING_THRESHOLD))
    }

    /// BUG-5e1a7bfd: PSYBEAM's stars, 21 wide in a white heart 64 wide at the film's own size, stayed dark under a glow of 1.5.
    #[test]
    fn a_star_in_a_white_heart_is_taken_at_the_films_own_size() {
        let out = under_the_standing_glow(|x, y| {
            let r = (x - 256.).hypot(y - 256.);
            if r <= 10.5 { 0. } else if r <= 32. { 1.75 } else { 0.15 }
        });
        assert!(out[256 * WIDE + 256] >= 0.305, "the star's middle: {}", out[256 * WIDE + 256]);
    }

    /// Grains of SURF's foam run into one band, the water under it stays itself.
    #[test]
    fn grains_of_foam_run_together() {
        let out = under_the_standing_glow(|x, y| {
            let near = |v: f32, from: f32, count: f32| from + ((v - from) / 14.).round().clamp(0., count - 1.) * 14.;
            if (x - near(x, 4., 37.)).hypot(y - near(y, 228., 5.)) <= 5. { 1.75 } else { 0.35 }
        });
        let (between, under) = (out[249 * WIDE + 263], out[330 * WIDE + 256]);
        assert!(between >= 0.48 && under <= 0.37, "between the grains {between}, the water under {under}");
    }

    /// HYPER BEAM's bolt on its young ball stays dark under the standing glow.
    #[test]
    fn a_bolt_on_a_young_ball_stays_dark() {
        let out = under_the_standing_glow(|x, y| {
            let r = (x - 256.).hypot(y - 256.);
            if (y - 256.).abs() <= 1.5 { 0. } else if r <= 5. { 1.3 } else if r <= 12. { 1. } else { 0.15 }
        });
        assert!(out[256 * WIDE + 256] <= 0.01, "{}", out[256 * WIDE + 256]);
    }

    fn a_move(game: &str, steps: &str) -> made_move::Made {
        made_move::Made::parse(&format!(r#"{{"format":1,"move":{{"rate":60,"end":60,"game":"{game}","steps":[{steps}]}},"files":{{}}}}"#)).expect("reads")
    }

    /// BUG-5e1a7bfd: PSYBEAM's dark stars stood on its white hit; its file sets no glow.
    #[test]
    fn a_lets_go_move_with_no_word_glows_past_white_alone() {
        let plain = a_move("lgpe", "");
        for (frame, share) in [(0., None), (6., Some(0.5)), (12., Some(1.)), (30., Some(1.)), (54., Some(0.5)), (60., None)] {
            assert_eq!(glow_of(&plain, 0, frame / 60.), share.map(|s| (s, STANDING, 1.0)), "frame {frame}");
        }
        let set = glow_set(&standing(), 1., STANDING, STANDING_THRESHOLD);
        assert!(set.intensity > 0. && set.prefilter.threshold == 1.0, "{} {}", set.intensity, set.prefilter.threshold);
        assert_eq!(glow_of(&a_move("bdsp", ""), 0, 0.5), None, "Brilliant Diamond's keeps the camera's own glow");
    }

    /// BUG-5e1a7c4e, D-2335: the game never reads a Diamond move's `glare` step.
    #[test]
    fn a_diamond_moves_glare_step_does_nothing() {
        let step = r#"{"at":10,"to":10,"do":"glare","luminance":45,"threshold":0.5}"#;
        assert_eq!(glow_of(&a_move("bdsp", step), 0, 30. / 60.), None);
        assert_eq!(glow_of(&a_move("lgpe", step), 0, 30. / 60.), Some((1., 45., 0.5)));
    }

    #[test]
    fn a_move_s_own_glow_word_is_untouched_where_it_stands() {
        let worded = a_move("lgpe", r#"{"at":10,"to":10,"do":"glare","luminance":20,"threshold":0.8},{"at":20,"to":20,"do":"glare","reset":1}"#);
        for frame in [10., 15., 19.] {
            assert_eq!(glow_of(&worded, 0, frame / 60.), Some((1., 20., 0.8)), "frame {frame}");
        }
        assert_eq!(glow_of(&worded, 0, 30. / 60.), Some((1., STANDING, STANDING_THRESHOLD)), "after its word");
    }

    /// A disc of `disc` on a field of 0.15, `core` in its middle 40 pixels, a black stroke 8 pixels wide across it.
    fn stroke(disc: f32, core: f32) -> Vec<f32> {
        (0..512 * 512)
            .map(|p| {
                let (x, y) = ((p % 512) as f32 + 0.5 - 256., (p / 512) as f32 + 0.5 - 256.);
                let r = x.hypot(y);
                if r > 100. { 0.15 } else if y.abs() < 4. { 0. } else if r <= 40. { core } else { disc }
            })
            .collect()
    }

    fn standing_glow() -> Bloom {
        glow_set(&standing(), 1., STANDING, STANDING_THRESHOLD)
    }

    #[test]
    fn a_dark_stroke_in_light_summed_past_white_is_taken() {
        let out = glowed(&stroke(2.5, 2.5), 512, &standing_glow());
        assert!(out[256 * 512 + 256] >= 0.30, "the stroke's middle: {}", out[256 * 512 + 256]);
        assert!(out[226 * 512 + 256] >= 2.5, "the light beside it: {}", out[226 * 512 + 256]);
    }

    /// This does not hold the threshold (0.8 passes it too): `light_at_white_or_under_gets_no_fringe` (the design's test 4) does.
    #[test]
    fn a_dark_stroke_on_light_at_white_stays_as_dark_as_today() {
        let picture = stroke(1.0, 1.25);
        let (out, today) = (glowed(&picture, 512, &standing_glow()), glowed(&picture, 512, &standing()));
        assert!(out[256 * 512 + 256] <= today[256 * 512 + 256] + 0.01, "{} against {}", out[256 * 512 + 256], today[256 * 512 + 256]);
    }

    #[test]
    fn light_at_white_or_under_gets_no_fringe() {
        let picture: Vec<f32> = (0..512_u32 * 512).map(|p| if (p % 512).abs_diff(256) < 60 && (p / 512).abs_diff(256) < 60 { 1.0 } else { 0.5 }).collect();
        let out = glowed(&picture, 512, &standing_glow());
        let most = out.iter().zip(&picture).map(|(a, b)| (a - b).abs()).fold(0., f32::max);
        assert!(most <= 0.005, "{most}");
    }
}

#[cfg(test)]
mod onlooker_view_tests {
    use super::*;

    /// BUG-5e1a7c9a (D-2345): people watching stay in view through a move, but one whose body the move's own model passes through is
    /// away while the move's file has the trainers away, and back with them (VICE GRIP's pincer through Route 1's boy).
    #[test]
    fn an_onlooker_a_moves_model_passes_through_is_away_while_the_trainers_are() {
        let feet = Vec3::new(2., 0., 1.);
        let arm = (Vec3::new(1.8, 0.5, 0.9), Vec3::new(2.4, 0.9, 1.1));
        assert!(passes_through(arm.0, arm.1, feet));
        let off = Vec3::X * 1.6;
        assert!(!passes_through(arm.0 + off, arm.1 + off, feet), "a metre off his body");
        assert!(!passes_through(arm.0 + Vec3::Y * 2., arm.1 + Vec3::Y * 2., feet), "over his head");
        assert!(!passes_through(Vec3::new(0., -0.05, 0.), Vec3::new(4., 0.05, 2.), feet), "a patch of ground under his feet");
        assert!(!passes_through(Vec3::new(-20., 0., -20.), Vec3::new(20., 12., 20.), feet), "a move's own dome about the whole field");

        let who = Entity::from_raw_u32(7).expect("an entity");
        // The trainers are away from 20 to 160; the model is in him from 28 to 35.
        let mut passed = Passed::default();
        let seen: Vec<bool> = (0..200).map(|f| !passed.away(who, !(20..160).contains(&f), || (28..35).contains(&f))).collect();
        assert!(seen[10] && !seen[30] && !seen[100] && seen[160] && seen[190], "{:?}", [10, 30, 100, 160, 190].map(|f| seen[f]));
        let mut clear = Passed::default();
        assert!((0..200).all(|f| !clear.away(who, !(20..160).contains(&f), || false)), "one a metre off is never hidden");
        let mut wordless = Passed::default();
        assert!((0..200).all(|f| !wordless.away(who, true, || (28..35).contains(&f))), "a move without the word hides nobody");
    }

    /// BUG-5e1a7c0a: the cameras a made move cuts to are asked of those who watch: the foe's shot lies at the foe, from either side.
    #[test]
    fn a_made_moves_camera_is_asked_from_both_sides() {
        let layout = battle_stage::Layout::SINGLE.local();
        let made = made_move::Made::parse(r#"{"format":1,"move":{"rate":60,"end":90,"game":"lgpe","steps":[
            {"at":46,"to":70,"do":"camera_to","who":1,"node":5,"pos":[150,80,280],"look":[0,50,50],"by_size":1}]},"files":{}}"#).expect("reads");
        for user in [0, 1] {
            let views = camera_views(layout, &made, user, [0.7, 0.7], [1.; 2], [0.7; 2]);
            assert_eq!(views.len(), 4 * battle_sight::turns().count(), "the quarters of the way there, each as it stands and turned");
            let (eye, look, lens) = views[3];
            // (the camera's give-way turns the shot about the one it is placed by: the foe)
            let about = layout.battler(user ^ 1) + Vec3::Y * 0.35;
            let turned = battle_sight::turned(&[View { eye, look, lens }], about, 40.)[0];
            assert!(views.iter().any(|v| v.0.distance(turned.eye) < 1e-3 && v.1.distance(turned.look) < 1e-3), "user {user}: the view turned 40 degrees is not asked");
            let (target, other) = (layout.battler(user ^ 1), layout.battler(user));
            assert!(look.distance(target) < look.distance(other), "user {user}: {look} is not at the one shot");
            assert!(eye.distance(target) > 0.5 && (lens - GAME_LENS_DEGREES).abs() < 1e-3, "{eye} {lens}");
        }
    }
}

#[cfg(test)]
mod own_shot_size_tests {
    use super::*;

    const BEHIND: (Vec3, Vec3, f32) = (Vec3::new(1., 1.3, 8.8), Vec3::ZERO, 0.75);
    /// SNORLAX drawn 1.35 times as large as Let's Go's battle draws him, at 1.50 m there.
    const GROWN: f32 = 1.35;

    fn body(height: f32) -> impl Fn(usize, u32) -> Anchor {
        move |_, _| Anchor { pos: [0., 0.8 * height, 0.], yaw: 0. }
    }

    fn plain(who: usize, node: u32) -> Shot {
        Shot { who, node, eye: [120., 60., 300.], look: [0.; 3], fov: 30., own: false, since: 0., twin: None }
    }

    /// The angle at the eye between the head's top and the feet.
    fn share(eye: Vec3, height: f32) -> f32 {
        (Vec3::Y * height - eye).angle_between(-eye)
    }

    /// BUG-5e1a7bb2: HYPER BEAM's gathering view cut SNORLAX's head or feet off.
    #[test]
    fn a_move_s_own_shot_round_a_body_keeps_that_body_s_share_of_the_picture() {
        let big = 1.5 * GROWN;
        let (small_eye, ..) = shot_pose_beside(Some(plain(0, 2)), body(1.5), BEHIND, [1.; 2]);
        let (eye, ..) = shot_pose_beside(Some(plain(0, 2)), body(big), BEHIND, [GROWN; 2]);
        assert!((share(eye, big) - share(small_eye, 1.5)).abs() < 1e-3, "{eye} {small_eye}");
        let point = |h: f32| Vec3::Y * 0.8 * h;
        assert!((eye.distance(point(big)) - GROWN * small_eye.distance(point(1.5))).abs() < 1e-4);
    }

    #[test]
    fn a_shot_moved_from_where_it_stands_keeps_the_body_s_share() {
        let made = made_move::Made::parse(r#"{"format":1,"move":{"rate":60,"end":60,"game":"lgpe","steps":[
            {"at":0,"to":0,"do":"camera_to","who":0,"node":2,"pos":[120,60,300],"look":[0,0,0],"fov":30},
            {"at":10,"to":10,"do":"camera_pos","pos":[0,50,0],"look":[0,0,0],"relative":1}]},"files":{}}"#).expect("reads");
        let (eye, ..) = shot_pose_beside(made.camera(20.).to, body(2.), BEHIND, [GROWN; 2]);
        let want = GROWN * Vec3::new(120., 110., 300.).length() * made_move::UNIT;
        assert!((eye.distance(Vec3::Y * 1.6) - want).abs() < 1e-3, "{eye}");
    }

    #[test]
    fn a_shot_sized_by_its_body_takes_no_second_measure() {
        let sized = plain(0, 2 | made_move::SIZE);
        assert_eq!(shot_pose_beside(Some(sized), body(2.), BEHIND, [GROWN; 2]), shot_pose(Some(sized), body(2.), BEHIND));
    }

    #[test]
    fn a_shot_between_the_two_or_of_the_battle_s_own_camera_keeps_its_metres() {
        for shot in [plain(2, 0), Shot { own: true, ..plain(0, 0) }] {
            assert_eq!(shot_pose_beside(Some(shot), body(2.), BEHIND, [GROWN; 2]), shot_pose(Some(shot), body(2.), BEHIND), "{shot:?}");
        }
        let point = Vec3::Y * 1.6;
        let (eye, ..) = shot_pose_beside(Some(plain(1, 0)), body(2.), BEHIND, [1., GROWN]);
        assert!((eye.distance(point) - GROWN * shot_pose(Some(plain(1, 0)), body(2.), BEHIND).0.distance(point)).abs() < 1e-4, "{eye}");
    }

    fn made_of(game: &str) -> made_move::Made {
        let text = format!(r#"{{"format":1,"move":{{"rate":60,"end":60,"game":"{game}","steps":[
            {{"at":0,"to":0,"do":"camera_to","who":0,"node":2,"pos":[120,60,300],"look":[0,0,0],"fov":30}}]}},"files":{{}}}}"#);
        made_move::Made::parse(&text).expect("reads")
    }

    #[test]
    fn a_brilliant_diamond_shot_keeps_its_own_metres() {
        let layout = battle_stage::Layout::SINGLE.local();
        let views = |grown| camera_views(layout, &made_of("bdsp"), 0, [2., 2.], grown, [2.; 2]);
        assert_eq!(views([GROWN; 2]), views([1.; 2]));
    }

    #[test]
    fn the_views_the_ring_is_asked_about_are_the_views_drawn() {
        let layout = battle_stage::Layout::SINGLE.local();
        let (eye, ..) = camera_views(layout, &made_of("lgpe"), 0, [2., 2.], [GROWN; 2], [2.; 2])[3];
        let point = Vec3::from(anchor_at(layout.battler(0), 0, 2., 2, None).pos);
        let want = GROWN * Vec3::new(120., 60., 300.).length() * made_move::UNIT;
        assert!((eye.distance(point) - want).abs() < 1e-3, "{eye} {point}");
    }
}

#[cfg(test)]
mod surf_sheet_tests {
    use super::{made_move, mesh_place, mesh_scale, mesh_turn, Anchor, Quat, Vec3};

    /// SURF's flat sheet (ew057_base_wave02, made103's row 57; BUG-5e1a7c43) as the player lays it: its four corners in the
    /// battle's frame, the user at the origin facing +z, the foe 6 m ahead, the eye 0.6 m up over (2, 8). The mesh is its box.
    #[test]
    fn surfs_sheet_lies_level_from_behind_the_user_to_under_the_eye() {
        let mut pos = Vec::new();
        for x in [-500., 500.] {
            for y in [-14.3, 14.3] {
                for z in [-350., 350.] {
                    pos.push(format!("[{x},{y},{z}]"));
                }
            }
        }
        let uv = vec!["[0,0]"; pos.len()].join(",");
        let text = r#"{"format":1,"move":{"game":"letsgo","rate":60,"end":286,"steps":[
            {"at":0,"to":186,"do":"particle","handle":0,"file":"w"},
            {"at":0,"to":0,"do":"particle_place","handle":0,"who":0,"node":0,"pos":[0,50,0],"rate":100,"ease":1},
            {"at":0,"to":0,"do":"particle_scale","handle":0,"scale":[2,0.1,2],"relative":0,"ease":0},
            {"at":0,"to":39,"do":"particle_scale","handle":0,"scale":[2,1.5,2],"relative":0,"ease":0},
            {"at":0,"to":186,"do":"particle_move","handle":0,"pos":[300,0,0],"relative":1,"ease":0}]},
          "files":{"w":[{"name":"sheet","delay":0,"duration":2,"count":1,"every":40,"life":300,"size":[2,1,2],"draw":"own","shape":"point","blend":"over",
            "radius":[300,300,300],"direction":[0,1,0],"pivot":[0,0.12,0],"grow":[[0,1,0.5,1],[0.35,1,0.85,1],[1,1,1,1]],"follows":true,
            "mesh":{"pos":[POS],"uv":[UV],"tris":[0,1,2]}}]}}"#;
        let made = made_move::Made::parse(&text.replace("POS", &pos.join(",")).replace("UV", &uv)).expect("SURF's row reads");
        let anchor = |who: usize, _: u32| if who == 0 { Anchor { pos: [0.; 3], yaw: 0. } } else { Anchor { pos: [0., 0., 6.], yaw: std::f32::consts::PI } };
        let foot = anchor(0, 0).place([200., 0., 800.]);
        for frame in [100., 186.] {
            let sprites = made.sprites(frame, anchor);
            let s = sprites.first().expect("the sheet is out");
            let turn = mesh_turn("own", s, Quat::IDENTITY, Vec3::Z);
            let place = mesh_place(Vec3::from(s.pos), turn, mesh_scale(s), [0.; 3]);
            let (mut low, mut high) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
            for x in [-500., 500.] {
                for y in [-14.3, 14.3] {
                    for z in [-350., 350.] {
                        let p = place.transform_point(Vec3::new(x, y, z));
                        (low, high) = (low.min(p), high.max(p));
                    }
                }
            }
            let told = format!("SURF sheet at {frame}: box {low} to {high}, size {:?} deep {}, turn3 {:?} turn {}, eye foot {foot:?}", s.size, s.deep, s.turn3, s.turn);
            assert!(high.y - low.y <= 0.6 && low.y >= 0. && high.y <= 0.9, "level, at or just over the floor: {told}");
            assert!(low.z <= -0.5 && high.z >= 6.5 && low.x <= -1. && high.x >= 1., "from behind the user to past the foe: {told}");
            assert!((low.x..=high.x).contains(&foot[0]) && (low.z..=high.z).contains(&foot[2]), "under the eye: {told}");
        }
    }
}


/// BUG-5e1a7c1a and 5e1a7be5 (D-2148): the player's own sum on the rows Let's Go's films show.
#[cfg(test)]
mod node0_camera_tests {
    use super::*;

    const OWN: (Vec3, Vec3, f32) = (Vec3::new(0., 2., 5.), Vec3::ZERO, 1.);

    /// Where `point` is seen in a picture of 16 by 9, in hundredths from the left and from the top.
    fn seen((eye, look, lens): (Vec3, Vec3, f32), point: Vec3) -> (f32, f32) {
        let ahead = (look - eye).normalize();
        let right = ahead.cross(Vec3::Y).normalize();
        let (up, to) = (right.cross(ahead), point - eye);
        let half = to.dot(ahead) * (lens * 0.5).tan();
        (50. + to.dot(right) / (half * 16. / 9.) * 50., 50. - to.dot(up) / half * 50.)
    }

    fn row(node: u32, at: Vec3, eye: [f32; 3], look: [f32; 3], height: f32) -> (Vec3, Vec3, f32) {
        let shot = Shot { who: 1, node, eye, look, fov: 0., own: false, since: 0., twin: None };
        shot_pose(Some(shot), |side, node| anchor_at(Vec3::ZERO, side, height, node, Some(at)), OWN)
    }

    /// The foe as `anchor_at` turns it, toward the one it faces.
    fn ahead() -> Vec3 {
        battle_stage::facing(1) * Vec3::Z
    }

    #[test]
    fn a_ground_row_without_a_lens_keeps_the_file_s_centimetres() {
        let of = |height| {
            let shot = Shot { who: 1, node: 0, eye: [300., 50., 450.], look: [0., 20., 0.], fov: 0., own: false, since: 0., twin: None };
            shot_pose(Some(shot), |side, node| anchor_at(Vec3::ZERO, side, height, node, None), OWN)
        };
        assert_eq!(of(0.6), of(2.0));
        let (eye, look, _) = of(0.6);
        assert!(((eye - look) - (battle_stage::facing(1) * Vec3::new(3., 0.3, 4.5))).length() < 1e-3, "{eye} {look}");
    }

    #[test]
    fn megahorn_s_lower_row_holds_a_small_foe_whole() {
        let node = Vec3::Y * 0.24 + ahead() * 0.44;
        let shot = row(5, node, [280., 80., 320.], [0., 20., -50.], 0.6);
        let (feet, top) = (seen(shot, Vec3::ZERO), seen(shot, Vec3::Y * 0.6));
        assert!((60. ..70.).contains(&feet.1) && (38. ..48.).contains(&top.1) && (45. ..52.).contains(&feet.0), "{feet:?} {top:?}");
    }

    #[test]
    fn seismic_toss_s_last_row_holds_the_foe_in_the_middle() {
        let shot = row(15, Vec3::Y * 0.27, [350., 30., 500.], [0., 0., 0.], 0.7);
        let (feet, top) = (seen(shot, Vec3::ZERO), seen(shot, Vec3::Y * 0.7));
        assert!((55. ..60.).contains(&feet.1) && (36. ..41.).contains(&top.1) && (48. ..52.).contains(&feet.0), "{feet:?} {top:?}");
    }

    #[test]
    fn jump_kick_s_shot_at_the_foe_stands_as_the_file_has_it() {
        // The stage's own places: the two Pokemon, RED behind his, the battle's home view.
        let stand = |x: f32, z: f32, height: f32, radius: f32| Stand { feet: Vec3::new(x, 0., z), height, radius };
        let (foe, user, red) = (stand(0., -3.8, 0.65, 0.35), stand(0., 1.6, 1.5, 0.5), stand(-0.3, 3.9, 1.6, 0.35));
        let home = View { eye: Vec3::new(0.9, 1.5, 5.6), look: Vec3::new(-0.1, 0.45, -1.), lens: 42. };
        let node = foe.feet + Vec3::Y * 0.33 + ahead() * 0.3;
        let shot = Shot { who: 1, node: 5 | made_move::SIZE, eye: [280., 80., 400.], look: [0., 30., 0.], fov: 0., own: false, since: 0., twin: None };
        let anchor = |side, number| {
            if number & made_move::SIZE != 0 { anchor_at(foe.feet, side, foe.height, number, None) } else { anchor_at(foe.feet, side, foe.height, number, Some(node)) }
        };
        let (eye, look, lens) = shot_pose(Some(shot), anchor, OWN);
        let end = View { eye, look, lens: lens.to_degrees() };
        let open = battle_sight::Sight::new(Vec::new(), Vec3::ZERO);
        let clear = |clip: &[View]| clip.iter().all(|v| !battle_sight::crowded(*v, foe, &[user, red], battle_sight::CROWD)) && open.shot(clip, &[foe], &[user, foe], 0.);
        let take = |clip: &[View]| battle_sight::taken(clip, None, foe.feet + Vec3::Y * 0.3, clear, clear);
        assert_ne!(take(&[home, end]), Taken::Stands, "RED fills the view the step starts from");
        assert_eq!(take(&judged(true, home, end)), Taken::Stands);
        let off = (eye - look) * Vec3::new(1., 0., 1.);
        let bearing = off.normalize().dot(ahead()).acos().to_degrees();
        assert!((bearing - 35.).abs() < 1., "{bearing}");
    }
}
