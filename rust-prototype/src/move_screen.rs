//! 0.11.0 step L4 (ML-7, ML-12, ML-13, ML-15), the game's half: FireRed's own screen tasks play in the move's look, each as our own 3D
//! thing (move_tasks.rs says which). This is the one player: every frame of a look it asks move_tasks.rs what the tasks show at the
//! look's own clock (the clock the move's sounds use: `Look::t`, 60 a second), by the turn the engine's event carries, and puts it
//! on the stage:
//!   * the two models' poses (`Player::mon_pose`, which models.rs adds to their spots): shake, sway, squash and stretch, turn, lunge,
//!     dip, ellipse, and a Pokemon that really leaves and returns (FLY up, DIG down, TELEPORT);
//!   * a tint of the view: a quad in the 3D scene, so the battle's text and buttons stay above it; just in front of the camera for
//!     a tint of the whole screen (flashes, inverts, overlays), and behind the battlers for a colour wash on the background, which
//!     tints the backdrop and never the Pokemon (`tint_distance`); and a colour wash on one battler (that model's own materials,
//!     cloned for the look and put back exactly when it ends);
//!   * the stage's ground (the `StagePart` entities) and, only where FireRed shakes the whole screen, the camera (battle_stage.rs);
//!   * a type-coloured backdrop behind the two models with stripes that slide;
//!   * a status condition's own row (burn, poison ...), played by the same code on the afflicted Pokemon.
//! Nothing outlives the look: with no look every pose is `Pose::REST` again, every tint, shake and backdrop is gone, the ground is
//! on its place. A user whose charge turn took it off the stage stays gone until its release turn has played (`held_gone`, from the
//! engine's own word about who is away; a look that played to its end with its user hidden bridges the text lines until that word).
use super::*;
use super::{battle_director, battle_screen, battle_stage, letsgo_material, models};
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use firered_native_prototype::{move_looks, move_tasks};
use firered_native_prototype::made_move::Asked;

/// The tint quad of the whole view (spawned on first use).
#[derive(Component)]
pub(super) struct TintQuad;

/// A piece of the backdrop: the veil (index 0) or one of its stripes.
#[derive(Component)]
pub(super) struct Backdrop {
    index: usize,
}

/// A mesh of a battler whose material is a copy for a colour wash: the handle it had is kept here and put back at the end.
#[derive(Component)]
pub(super) struct Washed {
    standard: Option<(Handle<StandardMaterial>, Handle<StandardMaterial>)>,
    field: Option<(Handle<letsgo_material::FieldMaterial>, Handle<letsgo_material::FieldMaterial>)>,
}

const STRIPES: usize = 9;
/// How far in front of the camera the tint quad of the whole screen is (metres): in front of everything on the stage, which is never
/// that close.
const TINT_DISTANCE: f32 = 0.3;
/// A tint of the backdrop stands behind each battler's spot by this share of the model's height, and this many metres more.
const BEHIND_BY: f32 = 1.;
const BEHIND_GAP: f32 = 0.25;
/// How far the sheet behind a move stands while the arena is away (metres): beyond the widest floor a move lays (125 m across),
/// short of the camera's far plane (600 m).
const ARENA_AWAY_AT: f32 = 400.;

/// How far along the camera's forward the tint quad stands (metres). A tint of the whole screen (a flash, an invert, an overlay):
/// `TINT_DISTANCE`, in front of everything. A tint of the backdrop alone (BUG-7b2dfc40: FireRed's blend of the background palette, which
/// never tints the Pokemon): behind the farthest battler, by its own size, so every model stands in front of the quad and only what is
/// behind them is tinted. `battlers`: each battler's depth along the camera's forward and its model's height. `room`: the free ground
/// behind the foe; the veil stands in front of a wall there, never behind it.
pub(super) fn tint_distance(on_backdrop: bool, battlers: &[(f32, f32)], room: f32) -> f32 {
    if !on_backdrop {
        return TINT_DISTANCE;
    }
    let most = (room - 0.05).max(BEHIND_GAP);
    battlers.iter().map(|(depth, height)| depth + (height * BEHIND_BY + BEHIND_GAP).min(most)).fold(TINT_DISTANCE, f32::max)
}

/// Where a darkening's sheet stands, and whether its part on the ground is wanted: (metres along the camera's forward, ground).
/// With the arena gone for a move (`away`) the colour behind is one far sheet with no part on the ground: every part of the move,
/// solid or blended, on the ground or over it, stands in front of it (BUG-b2c8d680: the ground part covered the open box's walls).
pub(super) fn tint_place(on_backdrop: bool, away: bool, battlers: &[(f32, f32)], room: f32) -> (f32, bool) {
    if on_backdrop && away {
        return (ARENA_AWAY_AT, false);
    }
    (tint_distance(on_backdrop, battlers, room), on_backdrop)
}

/// The veil of the backdrop that lies on the ground (with `TintQuad`, in the same material).
#[derive(Component)]
pub(super) struct TintFloor;

/// What marks the ground's veil. Its mesh is laid anew wherever the camera goes, and the box Bevy culls a mesh by is taken once, from the
/// first one: past the first cut the veil was culled by a box left behind, and the ground stayed light up to the standing veil's edge.
fn on_the_ground() -> (TintFloor, bevy::camera::visibility::NoFrustumCulling) {
    (TintFloor, bevy::camera::visibility::NoFrustumCulling)
}

/// What marks every sheet of a look's darkening and backdrop: it casts no shadow. A blended mesh casts the sun's shadow in Bevy
/// wherever its alpha is over a twentieth, and the standing veil's lay over the floor behind it: the far floor fell to a quarter
/// while the near floor and the wall fell to a half, with a straight line between them (BUG-5e1a7b44).
fn veil<M: Component>(mark: M) -> (M, bevy::light::NotShadowCaster) {
    (mark, bevy::light::NotShadowCaster)
}

/// Where the veil of the backdrop lies on the ground: the standing veil meets the ground in a straight line, and the ground nearer
/// than that line stayed light, so its lower edge showed across the view. This one covers the ground from under the camera to that
/// line. It lies along the ground from the near battler's feet `near` to the far one's `far` (a sloped route), and ends exactly where
/// it meets the standing veil, `at` metres along the camera's forward. The unit square's place; None when the camera looks straight up
/// or down, or the line is behind it.
pub(super) fn tint_floor(pos: Vec3, forward: Vec3, at: f32, near: Vec3, far: Vec3, width: f32) -> Option<Transform> {
    let along = Vec3::new(forward.x, 0., forward.z);
    let flat = along.length();
    if flat < 0.05 {
        return None;
    }
    let dir = along / flat;
    let (s_near, s_far) = ((near - pos).dot(dir), (far - pos).dot(dir));
    let slope = if (s_far - s_near).abs() > 0.5 { ((far.y - near.y) / (s_far - s_near)).clamp(-0.3, 0.3) } else { 0. };
    // The ground's line under the camera, a finger over the feet.
    let below = near.y - slope * s_near + 0.02;
    let length = (at - forward.y * (below - pos.y)) / (flat + slope * forward.y);
    if length <= 0. {
        return None;
    }
    let tilt = slope.atan();
    let yaw = Quat::from_rotation_y((-dir.x).atan2(-dir.z));
    let centre = Vec3::new(pos.x, below + slope * length * 0.5, pos.z) + dir * length * 0.5;
    Some(Transform::from_translation(centre).with_rotation(yaw * Quat::from_rotation_x(tilt - std::f32::consts::FRAC_PI_2)).with_scale(Vec3::new(width, length / tilt.cos(), 1.)))
}

/// How many parts the ground's veil is cut into each way.
const DRAPE: usize = 24;

/// How far over the ground the darkening's ground part lies: over a floor a finger or two higher than the reckoned one (a Gym's
/// tiles on the stage's plane), or its seams showed as light dots.
const VEIL_LIFT: f32 = 0.04;

/// The ground's veil laid over the ground as it is: the flat veil `floor` (`tint_floor`'s unit square) cut into `DRAPE` parts each
/// way, every corner `VEIL_LIFT` over the ground under it (`height`). A flat veil through the Pokemon's feet lay under ground that rose,
/// and there the standing veil's lower edge showed as a straight dark line. The corners in the world and the triangles.
pub(super) fn draped(floor: &Transform, height: &dyn Fn(f32, f32) -> f32) -> (Vec<[f32; 3]>, Vec<u32>) {
    draped_to(floor, height, None)
}

/// `draped`, its far edge on the standing veil (`stands`: the camera's place, its forward and how deep that veil stands):
/// the flat veil meets it in a straight line, ground that rises or falls meets it nearer or farther, and a veil cut at the
/// flat one's length left a light strip short of it or lay twice as dark beyond it.
pub(super) fn draped_to(floor: &Transform, height: &dyn Fn(f32, f32) -> f32, stands: Option<(Vec3, Vec3, f32)>) -> (Vec<[f32; 3]>, Vec<u32>) {
    let n = DRAPE + 1;
    // How long each line along the veil is, in the flat veil's own length.
    let reach: Vec<f32> = (0..n)
        .map(|i| {
            let Some((pos, forward, deep)) = stands else { return 1. };
            let across = i as f32 / DRAPE as f32 - 0.5;
            let (near, far) = (floor.transform_point(Vec3::new(across, -0.5, 0.)), floor.transform_point(Vec3::new(across, 0.5, 0.)));
            let step = far - near;
            let along = step.x * forward.x + step.z * forward.z;
            if along.abs() < 1e-4 {
                return 1.;
            }
            let mut share = 1.0_f32;
            for _ in 0..6 {
                let p = near + step * share;
                let p = Vec3::new(p.x, height(p.x, p.z) + VEIL_LIFT, p.z);
                share = (share + (deep - (p - pos).dot(forward)) / along).clamp(0.1, 2.);
            }
            share
        })
        .collect();
    let at = (0..n * n)
        .map(|i| {
            let down = (i / n) as f32 / DRAPE as f32 * reach[i % n] - 0.5;
            let p = floor.transform_point(Vec3::new((i % n) as f32 / DRAPE as f32 - 0.5, down, 0.));
            [p.x, height(p.x, p.z) + VEIL_LIFT, p.z]
        })
        .collect();
    let tris = (0..DRAPE * DRAPE)
        .flat_map(|i| {
            let a = (i + i / DRAPE) as u32;
            [a, a + 1, a + n as u32, a + 1, a + n as u32 + 1, a + n as u32]
        })
        .collect();
    (at, tris)
}

/// The whole darkening behind the battlers as one surface, corners in the world: the ground's part (`draped_to`, `floor`) up to the
/// camera's depth `at`, and from that far line the standing wall, `size` metres up the view. Two sheets cut to the same line lay
/// over each other there (that strip twice as dark) or fell short of each other (a light line); one surface shares the line's
/// corners, so every ray of the view crosses it once.
fn darkening(floor: &Transform, height: &dyn Fn(f32, f32) -> f32, pos: Vec3, rot: Quat, at: f32, size: f32) -> (Vec<[f32; 3]>, Vec<u32>) {
    let (mut corners, mut tris) = draped_to(floor, height, Some((pos, rot * Vec3::NEG_Z, at)));
    let (n, foot) = (DRAPE + 1, (DRAPE + 1) * DRAPE);
    let up = rot * Vec3::Y * size;
    let top = corners.len();
    let tops: Vec<[f32; 3]> = corners[foot..].iter().map(|p| (Vec3::from(*p) + up).to_array()).collect();
    corners.extend(tops);
    for i in 0..n - 1 {
        let (a, b, c, d) = ((foot + i) as u32, (foot + i + 1) as u32, (top + i) as u32, (top + i + 1) as u32);
        tris.extend([a, b, c, b, d, c]);
    }
    (corners, tris)
}

/// The height of the flat veil `floor`'s own plane at a place of the world (the far stage's ground: nothing to follow).
fn flat_under(floor: &Transform, x: f32, z: f32) -> f32 {
    let normal = floor.rotation * Vec3::Z;
    floor.translation.y - (normal.x * (x - floor.translation.x) + normal.z * (z - floor.translation.z)) / normal.y - 0.02
}

/// The ground's veil as its entity carries it: where it stands, and its corners from there.
fn from_middle(middle: Vec3, at: Vec<[f32; 3]>) -> (Transform, Vec<[f32; 3]>) {
    (Transform::from_translation(middle), at.into_iter().map(|p| (Vec3::from(p) - middle).to_array()).collect())
}

/// `draped`'s corners and triangles as a mesh for the renderer; it is unlit, its normals are up.
fn veil_mesh((at, tris): (Vec<[f32; 3]>, Vec<u32>)) -> Mesh {
    let n = at.len();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0., 0.]; n])
        .with_inserted_indices(Indices::U32(tris))
}

/// A falling tint's strength at the top of the view over the one its file names, and how far down the view it is gone (both read from
/// SWORDS DANCE's frame: sky 59,3,2 at the top, the wall from 0.6 of the height as it is).
const FALL_TOP: f32 = 2.25;
const FALL_END: f32 = 0.6;

/// The upright veil of a falling tint: the unit quad in rows, whole down to the view's top, gone at `FALL_END` of the view.
/// `half_view` is half the view's height at the veil, `size` the quad's side.
fn fall_mesh(size: f32, half_view: f32) -> Mesh {
    let y = |down: f32| ((0.5 - down) * 2. * half_view / size).clamp(-0.5, 0.5);
    let rows = [(0.5, 1.), (y(0.), 1.), (y(FALL_END), 0.), (-0.5, 0.)];
    let at: Vec<[f32; 3]> = rows.iter().flat_map(|(y, _)| [[-0.5, *y, 0.], [0.5, *y, 0.]]).collect();
    let colour: Vec<[f32; 4]> = rows.iter().flat_map(|(_, a)| [[1., 1., 1., *a]; 2]).collect();
    let tris: Vec<u32> = (0..3).flat_map(|r| { let a = r * 2; [a, a + 2, a + 1, a + 1, a + 2, a + 3] }).collect();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 0., 1.]; 8])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0., 0.]; 8])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colour)
        .with_inserted_indices(Indices::U32(tris))
}

#[derive(Default)]
pub(super) struct Last {
    serial: Option<u32>,
    side: usize,
    charging: bool,
    ends_hidden: bool,
    backdrop_key: Option<(move_tasks::Backdrop, Vec3, Quat)>,
    tint_key: Option<([f32; 4], Vec3, Quat, f32, bool)>,
    under_key: Option<([f32; 4], Vec3, Quat, f32, bool)>,
    ground_key: Option<[f32; 3]>,
    /// The step of each Pokemon's clip the made move asked for last (the user's, the target's).
    clips: [Option<usize>; 2],
    /// The step of the run the made move asked of its user last.
    ran: Option<usize>,
}

/// The dark the file hid the arena under, held while its own stage is not yet in view.
fn dark_until_the_stage(out: &mut move_tasks::Out, made: &firered_native_prototype::made_move::Made, frame: f32, arena_left: bool) {
    if arena_left || !made.stage(frame, |_, _| firered_native_prototype::made_move::Anchor { pos: [0.; 3], yaw: 0. }).own_stage {
        return;
    }
    if let Some(dark) = made.dark_at_the_hide(frame) {
        (out.tint, out.tint_on_backdrop, out.tint_falls) = (dark, false, false);
    }
}

/// Whose own hurt clip stands down while a made move plays: its target's, where the move shows it hurt.
fn hurt_stood_down(target: usize, shows: bool) -> [bool; move_tasks::SIDES] {
    std::array::from_fn(|b| shows && b == target)
}

/// Hands each clip the made move asks for (`Made::clips`: the user's, the target's) to its battler once, as its step comes; a look on
/// the user alone has one Pokemon.
fn hand_clips(side: usize, target: usize, at_self: bool, asked: [Option<(usize, Asked)>; 2], last: &mut [Option<usize>; 2], clip: &mut [(u32, Asked); move_tasks::SIDES]) {
    for (who, asked) in asked.into_iter().enumerate().take(if at_self { 1 } else { 2 }) {
        let Some((step, asked)) = asked else { continue };
        if last[who] != Some(step) {
            last[who] = Some(step);
            let b = [side, target][who];
            clip[b] = (clip[b].0.wrapping_add(1), asked);
        }
    }
}

/// The metres one pixel of FireRed's screen is: on the stage's ground, and at the camera's distance.
#[derive(Clone, Copy)]
pub(super) struct Measure {
    pub ground_px: f32,
    pub view_px: f32,
    /// Where each battler stands (this battle's layout): a double battle has four.
    pub spots: [Vec3; move_tasks::SIDES],
}

fn ctx_for(side: usize, target: usize, heights: [f32; move_tasks::SIDES], m: Measure) -> move_tasks::Ctx {
    // Each battler faces the one on the other end of this move: the target for the user and for anyone else, the user for the target.
    let toward = |of: usize| -> [f32; 3] {
        let other = if of == target && target != side { side } else { target };
        let way = m.spots[other] - m.spots[of];
        let d = Vec3::new(way.x, 0., way.z).normalize_or_zero();
        [d.x, d.y, d.z]
    };
    move_tasks::Ctx { attacker: side, target, heights, toward: [toward(0), toward(1), toward(2), toward(3)], ground_px: m.ground_px, view_px: m.view_px }
}

/// A made move's stage (made_move.rs) as the screen's output; `sides` the user's and the target's battlers.
fn made_out(made: &firered_native_prototype::made_move::Made, frame: f32, sides: [usize; 2], heights: [f32; move_tasks::SIDES], spots: &[Vec3; 4], keep_others: bool) -> move_tasks::Out {
    let stage = made.stage(frame, |who, node| {
        let b = sides[who.min(1)];
        super::made_play::anchor_at(spots[b], b, heights[b], node, None)
    });
    let mut out = move_tasks::Out { tint: stage.tint, tint_on_backdrop: stage.on_backdrop, tint_falls: stage.falls, under: stage.under, ..move_tasks::Out::REST };
    if !stage.others && !keep_others {
        out.pose = [move_tasks::Pose::GONE; move_tasks::SIDES];
    }
    out.boxes_hidden = [!stage.other_boxes; move_tasks::SIDES];
    // A tint multiplies the Pokemon and lays nothing over it, in either game (BUG-5e1a7c55: PERISH SONG's bodies stayed grey in
    // the dark; BUG-5e1a7cb3: FIRE BLAST's became flat orange shapes); only a white, which no multiply can show, is laid flat
    // (fully from 0.9 in its least channel, not at all under 0.7).
    let wash = stage.wash.map(|w| [w[0], w[1], w[2], w[3] * ((w[0].min(w[1]).min(w[2]) - 0.7) / 0.2).clamp(0., 1.)]);
    // The user last: a look on itself is the user's.
    for who in [1, 0] {
        let visible = if stage.visible[who] { 1. } else { 0. };
        let [_, yaw, roll] = stage.turn[who];
        out.pose[sides[who]] = move_tasks::Pose { offset: stage.offset[who], scale: stage.scale[who], yaw, roll, visible };
        out.battler_tint[sides[who]] = made_wash(wash[who]);
        out.battler_shade[sides[who]] = shade_of(made, wash[who]);
        out.boxes_hidden[sides[who]] = !stage.boxes[who];
    }
    // A move at its user that tints both its bodies at once (PERISH SONG: the song is for all): its file's second body is
    // everyone else, not the user a second time.
    if sides[0] == sides[1] && made.tints_two() {
        for b in (0..move_tasks::SIDES).filter(|b| *b != sides[0]) {
            out.battler_tint[b] = made_wash(wash[1]);
            out.battler_shade[b] = shade_of(made, wash[1]);
        }
    }
    out
}

/// One frame of the screen tasks on the director's player: what the look shows now goes to the player's poses and screen fx (and the
/// kinds it plays are counted when it begins); with no look everything is at rest again. A look that played to its end with its
/// user hidden (a charge turn) holds the user gone until the engine says it is back. Returns what to put on the stage this frame.
/// This is the whole rule of the restore (the system below only draws it), so a test drives it through the real beats.
pub(super) fn drive(player: &mut battle_director::Player, active: bool, heights: [f32; move_tasks::SIDES], m: Measure, last: &mut Last) -> move_tasks::Out {
    let look = player.look.clone().filter(|l| active && l.delay <= 0.);
    let rest_out = |player: &mut battle_director::Player| {
        let held = player.held_gone;
        let rest = held.map(|h| if h { move_tasks::Pose::GONE } else { move_tasks::Pose::REST });
        player.mon_pose = rest;
        player.boxes_hidden = [false; move_tasks::SIDES];
        player.made_hurt = [false; move_tasks::SIDES];
        player.screen_fx = battle_director::ScreenFx::default();
        move_tasks::Out { pose: rest, ..move_tasks::Out::REST }
    };
    let Some(look) = look else {
        // The look that just ended: a charge turn that played to its end with its user hidden leaves it gone; a release turn that
        // played to its end leaves it back. One cut short (the battle was begun again) leaves nothing.
        if let Some(serial) = last.serial.take() {
            if player.look_serial == serial {
                player.held_gone[last.side] = last.charging && last.ends_hidden;
            }
        }
        return rest_out(player);
    };
    let target_side = if look.at_self { look.side } else { look.target };
    let m_spots = m.spots;
    let ctx = ctx_for(look.side, target_side, heights, m);
    let turn = move_tasks::turn_index(&look.move_id, look.turn);
    if last.serial != Some(look.serial) {
        for (kind, n) in move_tasks::kind_counts(&look.move_id, turn) {
            *player.tasks_played.entry(kind).or_default() += n;
        }
        player.tasks_inexact += move_tasks::inexact_count(&look.move_id, turn);
        player.tasks_not_ours += move_tasks::not_ours_count(&look.move_id, turn);
        last.serial = Some(look.serial);
        last.side = look.side;
        last.charging = look.charging;
        last.ends_hidden = move_tasks::ends_hidden(&look.move_id, turn, &ctx);
        last.clips = [None; 2];
        last.ran = None;
    }
    // A charge turn begins with its user on the stage; every other look begins gone only for a user the engine says is away.
    let held = !look.charging && player.held_gone[look.side];
    let mut out = move_tasks::evaluate(&look.move_id, turn, &ctx, look.t * move_tasks::FRAMES_PER_SEC, held, look.length * move_tasks::FRAMES_PER_SEC);
    // Any other battler whose own charge took it away is still gone while this look plays.
    for side in 0..move_tasks::SIDES {
        if side != look.side && player.held_gone[side] {
            out.pose[side] = move_tasks::Pose::GONE;
        }
    }
    // A move played as its game made it does with the screen and the Pokemon what its own file says, none of FireRed's.
    if let Some(m) = firered_native_prototype::made_move::plays(&look.move_id, look.charging) {
        let frame = m.frame(look.turn, look.t);
        out = made_out(m, frame, [look.side, target_side], heights, &m_spots, battle_stage::light_refused());
        // A second light at once (a double's send-out) poses its own Pokemon.
        if let Some(two) = player.second_look.as_ref() {
            if let Some(other) = firered_native_prototype::made_move::plays(&two.move_id, false) {
                out.pose[two.side] = made_out(other, other.frame(0, two.t), [two.side; 2], heights, &m_spots, false).pose[two.side];
            }
        }
        // D-1682: the target of a move in `made_move::PUSHES` slides back from the user and returns.
        let push = if look.at_self { 0. } else { m.push(&look.move_id, look.turn, frame) };
        if push > 0. {
            let mut away = m_spots[target_side] - m_spots[look.side];
            away.y = 0.;
            let by = away.normalize_or_zero() * push * heights[target_side];
            let at = &mut out.pose[target_side].offset;
            (at[0], at[2]) = (at[0] + by.x, at[2] + by.z);
        }
        player.made_hurt = hurt_stood_down(target_side, m.hurts_target(look.turn));
        hand_clips(look.side, target_side, look.at_self, m.clips(look.turn, frame), &mut last.clips, &mut player.made_clip);
        if let Some((step, secs)) = m.run(look.turn, frame).filter(|&(step, _)| last.ran != Some(step)) {
            last.ran = Some(step);
            let (count, _) = player.made_run[look.side];
            player.made_run[look.side] = (count.wrapping_add(1), secs);
        }
    }
    player.mon_pose = out.pose;
    player.boxes_hidden = out.boxes_hidden;
    // A stat change's look is stripes over its Pokemon (FireRed's own: `move_looks::stat_stripe_of`), blended as FireRed blends them.
    let stripe = stripes_of(&look.move_id, firered_native_prototype::made_move::plays(&look.move_id, false)).map(|stripe| {
        let (alpha, scroll_px) = move_looks::stat_stripe_at(&stripe, look.t * move_tasks::FRAMES_PER_SEC);
        battle_director::Stripe { side: look.side, stripe, alpha, scroll_px }
    });
    player.screen_fx = battle_director::ScreenFx { tint: out.tint, battler_tint: out.battler_tint, battler_shade: out.battler_shade, camera: out.camera, ground: out.ground, backdrop: out.backdrop, stripe };
    out
}

/// The material of a sheet of a look: a flat colour over what is behind it. Unlit: it takes no shadow and no light of the scene.
fn sheet() -> StandardMaterial {
    StandardMaterial { base_color: Color::srgba(1., 1., 1., 0.), unlit: true, alpha_mode: AlphaMode::Blend, cull_mode: None, double_sided: true, fog_enabled: false, ..default() }
}

/// The darkening's veils are drawn ahead of every blended part of a move: blended things are drawn by the distance of their
/// middles, and the ground's veil, its middle nearer than a beam's, was drawn over the beam (BUG-5e1a7b4c). As a raster bias it
/// is about a hundred thousandth of the distance, far less than the ground's veil is lifted.
const VEIL_FIRST: f32 = -100.;

/// A tint of the whole view lies over everything the move draws: it is drawn after every blended part (D-2327).
const VEIL_LAST: f32 = 100.;

/// The bias of a tint's sheet by its kind.
fn veil_bias(on_backdrop: bool) -> f32 {
    if on_backdrop { VEIL_FIRST } else { VEIL_LAST }
}

/// The two meshes of a darkening, one colour: the quad in front of the view (or behind it, where no ground shows) and the one laid
/// over the ground and up (`darkening`). One of them shows at a time.
fn spawn_tint(c: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>) {
    let quad = meshes.add(Rectangle::new(1., 1.));
    let material = materials.add(StandardMaterial { depth_bias: VEIL_FIRST, ..sheet() });
    c.spawn((veil(TintQuad), Mesh3d(quad), MeshMaterial3d(material.clone()), Transform::default(), Visibility::Hidden));
    // The ground's veil has a mesh of its own: it is laid over the ground corner by corner (`draped`).
    let lying = meshes.add(veil_mesh(draped(&Transform::default(), &|_, _| 0.)));
    c.spawn((veil(TintQuad), on_the_ground(), Mesh3d(lying), MeshMaterial3d(material), Transform::default(), Visibility::Hidden));
}

/// Stands both darkenings' meshes, the one over the view's and the one behind the Pokemon's, at the first that is wanted: a veil
/// made only when it was first wanted showed a picture late, and a move's fade left that one picture bare.
fn stand_veils(c: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, standing: [bool; 2]) {
    if !standing[0] {
        spawn_tint(c, meshes, materials);
    }
    if !standing[1] {
        spawn_under(c, meshes, materials);
    }
}

/// A sheet like the veils', drawn covering nothing all through a battle. A sheet's render pipeline is built the first time one
/// is drawn, which can take seconds, and nothing of that kind shows until then: the first darkening of a run stood out in one
/// picture, half way through its look, after a whole move's light had shown nothing (BUG-5e1a7ba7).
#[derive(Component)]
pub(super) struct WarmVeil;

/// `WarmVeil`'s second sheet, at the whole view's bias: the bias is part of a sheet's pipeline.
#[derive(Component)]
pub(super) struct WarmLastVeil;

fn stand_warm(c: &mut Commands, battle: bool, standing: Option<(Entity, &mut Visibility)>, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>) {
    let want = if battle { Visibility::Visible } else { Visibility::Hidden };
    match standing {
        Some((_, shown)) => {
            if *shown != want {
                *shown = want;
            }
        }
        None if battle => {
            let mesh = meshes.add(veil_mesh(draped(&Transform::default(), &|_, _| 0.)));
            let material = materials.add(StandardMaterial { depth_bias: VEIL_FIRST, ..sheet() });
            // (never culled: a mesh out of the view asks for no pipeline)
            c.spawn((veil(WarmVeil), bevy::camera::visibility::NoFrustumCulling, Mesh3d(mesh), MeshMaterial3d(material), Transform::default(), want));
        }
        None => {}
    }
}

/// `stand_warm` as the game runs it.
pub(super) fn keep_warm(mut c: Commands, screen: Res<battle_screen::Screen>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut warm: Query<(Entity, &mut Visibility), With<WarmVeil>>, mut last: Query<&mut Visibility, (With<WarmLastVeil>, Without<WarmVeil>)>) {
    let want = if screen.active { Visibility::Visible } else { Visibility::Hidden };
    match last.iter_mut().next() {
        Some(mut shown) => {
            shown.set_if_neq(want);
        }
        None if screen.active => {
            let mesh = meshes.add(veil_mesh(draped(&Transform::default(), &|_, _| 0.)));
            let material = materials.add(StandardMaterial { depth_bias: VEIL_LAST, ..sheet() });
            c.spawn((veil(WarmLastVeil), bevy::camera::visibility::NoFrustumCulling, Mesh3d(mesh), MeshMaterial3d(material), Transform::default(), want));
        }
        None => {}
    }
    let mut standing = warm.iter_mut().next();
    stand_warm(&mut c, screen.active, standing.as_mut().map(|(e, v)| (*e, &mut **v)), &mut meshes, &mut materials);
}

/// Writes `mesh` over `id` where its corners differ. A changed mesh is taken off the card at once and waits its turn to go on
/// again behind whatever else the frame uploads (the trail pass's two pictures of the view): the veil was gone for two
/// pictures in the middle of HAIL's look (BUG-5e1a7ba7). A change of its colour alone is its material's.
fn write_veil(meshes: &mut Assets<Mesh>, id: &Handle<Mesh>, mesh: Mesh) -> bool {
    let at = |m: &Mesh| m.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|a| a.as_float3()).map(<[_]>::to_vec);
    if meshes.get(id).is_some_and(|old| at(old) == at(&mesh)) {
        return false;
    }
    let _ = meshes.insert(id, mesh);
    true
}

/// The veil behind the Pokemon under a tint of the whole view (spawned on first use, with `TintQuad` as the tint's).
#[derive(Component)]
pub(super) struct UnderVeil;

fn spawn_under(c: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>) {
    let quad = meshes.add(Rectangle::new(1., 1.));
    let material = materials.add(StandardMaterial { depth_bias: VEIL_FIRST, ..sheet() });
    c.spawn((veil(TintQuad), UnderVeil, Mesh3d(quad), MeshMaterial3d(material.clone()), Transform::default(), Visibility::Hidden));
    let lying = meshes.add(veil_mesh(draped(&Transform::default(), &|_, _| 0.)));
    c.spawn((veil(TintQuad), UnderVeil, on_the_ground(), Mesh3d(lying), MeshMaterial3d(material), Transform::default(), Visibility::Hidden));
}

/// The backdrop's veil and its stripes.
fn spawn_backdrop(c: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>) {
    let quad = meshes.add(Rectangle::new(1., 1.));
    for index in 0..=STRIPES {
        let material = materials.add(sheet());
        c.spawn((veil(Backdrop { index }), Mesh3d(quad.clone()), MeshMaterial3d(material), Transform::default()));
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    mut c: Commands,
    screen: Res<battle_screen::Screen>,
    mut director: ResMut<battle_director::Director>,
    catalog: Res<models::Catalog>,
    roots: Query<&models::Character>,
    camera: Query<(&Transform, &Projection), (With<SceneCamera>, Without<TintQuad>, Without<battle_stage::StagePart>, Without<Backdrop>)>,
    stage: Res<battle_stage::StageState>,
    mut tint: Query<(Entity, &mut Transform, &MeshMaterial3d<StandardMaterial>, &Mesh3d, &mut Visibility, Has<TintFloor>, Has<UnderVeil>), (With<TintQuad>, Without<battle_stage::StagePart>, Without<Backdrop>)>,
    mut ground: Query<&mut Transform, (With<battle_stage::StagePart>, Without<Backdrop>, Without<TintQuad>)>,
    backdrop: Query<(Entity, &Backdrop, &MeshMaterial3d<StandardMaterial>), Without<battle_stage::StagePart>>,
    mut backdrop_t: Query<&mut Transform, (With<Backdrop>, Without<battle_stage::StagePart>, Without<TintQuad>)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut last: Local<Last>,
    (prefs, sim, scenery, arena): (Res<Preferences>, Res<Simulation>, Res<models::Scenery>, Option<Res<battle_stage::MoveStage>>),
) {
    let away = arena.is_some_and(|gone| gone.0);
    let height = |side: usize| -> f32 { roots.iter().find(|ch| ch.ready && ch.battle_side() == Some(side)).map_or(0.7, |ch| catalog.height(&ch.key).max(0.2)) };
    // The stage's measures: FireRed's two Pokemon are ~104 pixels apart on its 240 pixel wide screen (the single battle's two, in a
    // double too: the pixel is the screen's, not the layout's).
    let layout = battle_stage::Layout::of(&screen);
    let between = (battle_stage::spot(0) - battle_stage::spot(1)).length();
    let spots = [layout.battler(0), layout.battler(1), layout.battler(2.min(layout.count() - 1)), layout.battler(3.min(layout.count() - 1))];
    let mut measure = Measure { ground_px: between / 104., view_px: between / 104., spots };
    let cam = camera.iter().next();
    if let Some((g, Projection::Perspective(p))) = cam {
        let mid = (layout.battler(0) + layout.battler(1)) * 0.5;
        // BC-21: FireRed's poses in pixels are measured from the reference pose of the look, not the moving camera.
        let (ref_eye, ref_look) = stage.reference();
        let depth = (if ref_eye != ref_look && ref_eye.is_finite() && ref_look.is_finite() { (mid - ref_eye).dot((ref_look - ref_eye).normalize()) } else { (mid - g.translation).dot(g.forward().as_vec3()) }).max(0.5);
        measure.view_px = 2. * depth * (p.fov * 0.5).tan() * p.aspect_ratio / 240.;
    }
    let mut out = drive(&mut director.player, screen.active, [height(0), height(1), height(2), height(3)], measure, &mut last);
    // (made_play.rs has run: `MoveStage` says whether the stage has taken the arena's place in this picture)
    if let Some(look) = director.player.look.as_ref().filter(|l| screen.active && l.delay <= 0.) {
        if let Some(m) = firered_native_prototype::made_move::plays(&look.move_id, look.charging) {
            dark_until_the_stage(&mut out, m, m.frame(look.turn, look.t), away);
        }
    }
    // BC-23: this frame's pose (the Transform the camera wrote), not last frame's propagated one.
    let cam_pose = cam.map(|(g, _)| (g.translation, g.rotation));
    // The tint of the view: over the whole of it, or behind the battlers (the backdrop alone). Under one that is over the whole view
    // a veil behind the battlers may stand too.
    for (under, colour, on_backdrop, falls) in [(false, out.tint, out.tint_on_backdrop, out.tint_falls), (true, out.under, true, false)] {
        let want = if colour[3] > 0.002 { Some(colour) } else { None };
        let (tint_at, on_floor) = cam_pose.map_or((TINT_DISTANCE, false), |(pos, rot)| {
            let forward = rot * Vec3::NEG_Z;
            let battlers: Vec<(f32, f32)> = (0..layout.count()).map(|s| ((layout.battler(s) - pos).dot(forward), height(s))).collect();
            tint_place(on_backdrop, away, &battlers, battle_strip::back_room())
        });
        let standing = [tint.iter().any(|t| !t.6), tint.iter().any(|t| t.6)];
        if want.is_some() {
            stand_veils(&mut c, &mut meshes, &mut materials, standing);
        }
        // Big enough to fill any view from that far (6 metres across at TINT_DISTANCE).
        let size = 6. / TINT_DISTANCE * tint_at;
        // Only a veil of the backdrop has a lower edge to close.
        let floor = cam_pose.filter(|_| on_floor).and_then(|(pos, rot)| tint_floor(pos, rot * Vec3::NEG_Z, tint_at, layout.battler(0), layout.battler(1), size));
        // A tint that falls is gone at the walls: the upright quad alone, its corners' strength by their height on the screen.
        let floor = floor.filter(|_| !falls);
        let half_view = match cam { Some((_, Projection::Perspective(p))) => tint_at * (p.fov * 0.5).tan(), _ => size * 0.5 };
        // Written only when the colour or the pose changed, both veils in that frame.
        let key = want.zip(cam_pose).map(|(w, (pos, rot))| (w, pos, rot, tint_at, falls));
        let seen = if under { &mut last.under_key } else { &mut last.tint_key };
        let changed = key.is_some() && *seen != key;
        *seen = key;
        for (_, mut t, m, mesh, mut vis, on_ground, _) in tint.iter_mut().filter(|t| t.6 == under) {
            // Where there is ground to cover, the one surface over it and up; else the quad.
            match (want.filter(|_| on_ground == floor.is_some()), cam_pose) {
                (Some(w), Some((pos, rot))) => {
                    if changed {
                        *t = match floor.filter(|_| on_ground) {
                            Some(lying) => {
                                // On the world the ground is not flat; the far stage's is the veil's own plane.
                                let height = |x: f32, z: f32| if battle_strip::world_battle() { scenery.ground(prefs.letsgo_scenery, &sim.game.map, x, z) } else { flat_under(&lying, x, z) };
                                let (corners, tris) = darkening(&lying, &height, pos, rot, tint_at, size);
                                let (place, corners) = from_middle(lying.translation, corners);
                                write_veil(&mut meshes, &mesh.0, veil_mesh((corners, tris)));
                                place
                            }
                            None => Transform::from_translation(pos + rot * (Vec3::NEG_Z * tint_at)).with_rotation(rot).with_scale(Vec3::new(size, size, 1.)),
                        };
                        if !on_ground {
                            write_veil(&mut meshes, &mesh.0, if falls { fall_mesh(size, half_view) } else { Rectangle::new(1., 1.).into() });
                        }
                        if let Some(mat) = materials.get_mut(&m.0) {
                            mat.depth_bias = veil_bias(on_backdrop);
                            let strength = if falls { (w[3] * FALL_TOP).min(1.) } else { w[3] };
                            mat.base_color = Color::srgba(w[0], w[1], w[2], strength);
                        }
                    }
                    if *vis != Visibility::Visible {
                        *vis = Visibility::Visible;
                    }
                }
                _ => {
                    if *vis != Visibility::Hidden {
                        *vis = Visibility::Hidden;
                    }
                }
            }
        }
    }
    // The stage's ground.
    if last.ground_key != Some(out.ground) {
        last.ground_key = Some(out.ground);
        for mut t in &mut ground {
            t.translation = battle_stage::STAGE + Vec3::from(out.ground);
        }
    }
    // The backdrop: a veil behind the two models and stripes that slide across it, placed from the camera so it is behind them from
    // wherever the camera looks. Materials and transforms are written only when something changed.
    let Some(b) = out.backdrop else {
        last.backdrop_key = None;
        for (e, _, m) in &backdrop {
            materials.remove(&m.0);
            c.entity(e).despawn();
        }
        return;
    };
    let Some((cam_pos, rotation)) = cam_pose else { return };
    if backdrop.is_empty() {
        spawn_backdrop(&mut c, &mut meshes, &mut materials);
        last.backdrop_key = None;
        return;
    }
    if last.backdrop_key == Some((b, cam_pos, rotation)) {
        return;
    }
    last.backdrop_key = Some((b, cam_pos, rotation));
    let forward = rotation * Vec3::NEG_Z;
    let right = rotation * Vec3::X;
    let far = (0..layout.count()).map(|s| (layout.battler(s) - cam_pos).dot(forward)).fold(0., f32::max) + 3.5;
    let (w, h) = (far * 2.4, far * 1.6);
    let centre = cam_pos + forward * far;
    for (e, bd, m) in &backdrop {
        let Ok(mut t) = backdrop_t.get_mut(e) else { continue };
        if bd.index == 0 {
            *t = Transform::from_translation(centre).with_rotation(rotation).with_scale(Vec3::new(w, h, 1.));
            if let Some(mat) = materials.get_mut(&m.0) {
                mat.base_color = Color::srgba(b.rgb[0] * 0.55, b.rgb[1] * 0.55, b.rgb[2] * 0.55, b.alpha);
            }
        } else {
            // Thin stripes, spread across and wrapped as they slide.
            let spacing = w / STRIPES as f32;
            let x = (bd.index as f32 * spacing + b.slide * far * 2.).rem_euclid(w) - w * 0.5;
            *t = Transform::from_translation(centre + right * x - forward * 0.02).with_rotation(rotation).with_scale(Vec3::new(spacing * 0.22, h, 1.));
            if let Some(mat) = materials.get_mut(&m.0) {
                mat.base_color = Color::srgba((b.rgb[0] + 0.3).min(1.), (b.rgb[1] + 0.3).min(1.), (b.rgb[2] + 0.3).min(1.), b.alpha * 0.45);
            }
        }
    }
}

/// The wash a made move's `tint` puts on a Pokemon.
fn made_wash(w: [f32; 4]) -> [f32; 4] {
    // Bounded as our own moves' washes are (move_tasks: at most 0.65 of the colour).
    // But a made move's own darkening goes as far as its file says, on either side (Harden turns its user black; PERISH SONG's foe
    // goes as dark as its field, BUG-5e1a7c55), and so does a colour (TOXIC's magenta at 0.8 on its foe); white light does not.
    let (high, low) = (w[0].max(w[1]).max(w[2]), w[0].min(w[1]).min(w[2]));
    let hue = if high > 0. { ((high - low) / high).clamp(0., 1.) } else { 0. };
    let dark = 1. - high.clamp(0., 1.);
    [w[0], w[1], w[2], w[3].min(0.65 + 0.35 * hue.max(dark))]
}

/// The colour of a made move's `tint` also multiplies the Pokemon's own, and its power then lays the colour flat over it: with no
/// power (SUPERPOWER's gold, BULK UP's red) that is all it does. (A reading: those files give a colour and no power at either end.)
fn made_shade(w: [f32; 4]) -> [f32; 3] {
    // The file's numbers are light's own: Let's Go's body program multiplies its finished colour by them as they stand
    // (BUG-5e1a7bf6: turned from screen values, SUPERPOWER's gold made the body dark brown).
    let left = 1. - w[3].clamp(0., 1.);
    [0, 1, 2].map(|i| (1. - w[i]).clamp(0., 1.) * left)
}

/// Brilliant Diamond multiplies screen values, as its black veil lies over them (BUG-5e1a7c55): ours multiplies light, so the
/// share kept is the file's raised to that power. Let's Go's numbers are light's own.
fn shade_of(made: &firered_native_prototype::made_move::Made, w: [f32; 4]) -> [f32; 3] {
    let shade = made_shade(w);
    if made.lets_go() { shade } else { shade.map(|s| 1. - (1. - s).powf(2.2)) }
}

/// (the colour, the light to add, and the share of its own light and shine the material keeps: all of it up to the bound, none
/// under a whole black)
fn washed(c: [f32; 4], shade: [f32; 3], base: Color) -> (Color, LinearRgba, f32) {
    let mut b = base.to_linear();
    (b.red, b.green, b.blue) = (b.red * (1. - shade[0]), b.green * (1. - shade[1]), b.blue * (1. - shade[2]));
    let a = c[3].clamp(0., 1.);
    let tint = Color::srgb(c[0], c[1], c[2]).to_linear();
    // The wash is the colour drawn mixed to the tint: its own gives way by `a` and the tint's light stands in for it. (Mixing its own colour
    // to the tint as well lit the tint twice: TOXIC's magenta-red foe came out pale pink.)
    let from = LinearRgba::BLACK;
    let mix = |x: f32, y: f32| x + (y - x) * a;
    (
        Color::LinearRgba(LinearRgba::new(mix(b.red, from.red), mix(b.green, from.green), mix(b.blue, from.blue), b.alpha)),
        LinearRgba::new(tint.red * a, tint.green * a, tint.blue * a, 1.),
        // (and a multiply takes the shine down with the colour, by the channel it keeps most of: Let's Go's program multiplies
        // its finished colour, and Diamond's dark bodies kept a grey gloss)
        (1. - ((a - 0.65) / 0.35).max(0.) * (1. - c[0].max(c[1]).max(c[2]).clamp(0., 1.))) * (1. - shade[0].min(shade[1]).min(shade[2])),
    )
}

/// A colour wash on one battler: its meshes get copies of their materials, tinted for the wash; at the end the very handles they
/// had are put back and the copies dropped, so nothing is left tinted (the stage's own material cache is never written).
#[allow(clippy::too_many_arguments)]
pub(super) fn apply_wash(
    mut c: Commands,
    screen: Res<battle_screen::Screen>,
    director: Res<battle_director::Director>,
    roots: Query<(Entity, &models::Character)>,
    children: Query<&Children>,
    standard: Query<(&MeshMaterial3d<StandardMaterial>, Option<&Washed>)>,
    field: Query<(&MeshMaterial3d<letsgo_material::FieldMaterial>, Option<&Washed>)>,
    washed_q: Query<(Entity, &Washed)>,
    mut std_assets: ResMut<Assets<StandardMaterial>>,
    mut field_assets: ResMut<Assets<letsgo_material::FieldMaterial>>,
    mut state: Local<([[f32; 4]; move_tasks::SIDES], [[f32; 3]; move_tasks::SIDES])>,
) {
    let fx = &director.player.screen_fx;
    let now = if screen.active { (fx.battler_tint, fx.battler_shade) } else { Default::default() };
    if now == *state {
        return;
    }
    *state = now;
    let (want, shaded) = now;
    for (root, ch) in &roots {
        let Some(side) = ch.battle_side() else { continue };
        let (w, shade) = (want[side], shaded[side]);
        let mut stack = vec![root];
        while let Some(e) = stack.pop() {
            if let Ok(kids) = children.get(e) {
                stack.extend(kids.iter());
            }
            if w[3] > 0.002 || shade.iter().any(|x| *x > 0.002) {
                if let Ok((m, had)) = standard.get(e) {
                    match had.and_then(|h| h.standard.as_ref()) {
                        Some((_, copy)) => {
                            let original = had.and_then(|h| h.standard.as_ref()).map(|(o, _)| o.clone());
                            if let (Some(original), Some(mat)) = (original.and_then(|o| std_assets.get(&o).map(|o| (o.base_color, o.emissive, o.reflectance))), std_assets.get_mut(copy)) {
                                let (col, em, keep) = washed(w, shade, original.0);
                                mat.base_color = col;
                                mat.reflectance = original.2 * keep;
                                mat.emissive = LinearRgba::new(original.1.red * keep * (1. - shade[0]) + em.red, original.1.green * keep * (1. - shade[1]) + em.green, original.1.blue * keep * (1. - shade[2]) + em.blue, 1.);
                            }
                        }
                        None => {
                            let Some(src) = std_assets.get(&m.0).cloned() else { continue };
                            let (col, em, keep) = washed(w, shade, src.base_color);
                            let mut copy = src.clone();
                            copy.base_color = col;
                            copy.reflectance = src.reflectance * keep;
                            copy.emissive = LinearRgba::new(src.emissive.red * keep * (1. - shade[0]) + em.red, src.emissive.green * keep * (1. - shade[1]) + em.green, src.emissive.blue * keep * (1. - shade[2]) + em.blue, 1.);
                            let copy = std_assets.add(copy);
                            c.entity(e).try_insert((Washed { standard: Some((m.0.clone(), copy.clone())), field: None }, MeshMaterial3d(copy)));
                        }
                    }
                }
                if let Ok((m, had)) = field.get(e) {
                    match had.and_then(|h| h.field.as_ref()) {
                        Some((original, copy)) => {
                            let src = field_assets.get(original).map(|o| (o.base.base_color, o.base.emissive, o.base.reflectance));
                            if let (Some(src), Some(mat)) = (src, field_assets.get_mut(copy)) {
                                let (col, em, keep) = washed(w, shade, src.0);
                                mat.base.base_color = col;
                                mat.base.reflectance = src.2 * keep;
                                mat.base.emissive = LinearRgba::new(src.1.red * keep * (1. - shade[0]) + em.red, src.1.green * keep * (1. - shade[1]) + em.green, src.1.blue * keep * (1. - shade[2]) + em.blue, 1.);
                            }
                        }
                        None => {
                            let Some(src) = field_assets.get(&m.0).cloned() else { continue };
                            let (col, em, keep) = washed(w, shade, src.base.base_color);
                            let mut copy = src.clone();
                            copy.base.base_color = col;
                            copy.base.reflectance = src.base.reflectance * keep;
                            copy.base.emissive = LinearRgba::new(src.base.emissive.red * keep * (1. - shade[0]) + em.red, src.base.emissive.green * keep * (1. - shade[1]) + em.green, src.base.emissive.blue * keep * (1. - shade[2]) + em.blue, 1.);
                            let copy = field_assets.add(copy);
                            c.entity(e).try_insert((Washed { standard: None, field: Some((m.0.clone(), copy.clone())) }, MeshMaterial3d(copy)));
                        }
                    }
                }
            } else {
                restore(&mut c, e, &washed_q, &mut std_assets, &mut field_assets);
            }
        }
    }
}

/// A stat change's stripes on one battler: its meshes get copies of their materials with FireRed's stripes (colours, direction, how much
/// they show, how far they have run) set for this frame; when they are over the very handles they had are put back and the copies
/// dropped. Only Let's Go materials (the character shader draws the stripes).
#[derive(Component)]
pub(super) struct Striped {
    original: Handle<letsgo_material::FieldMaterial>,
    copy: Handle<letsgo_material::FieldMaterial>,
}

/// The stripes a look shows: a stat change's own (FireRed's), unless its game's effect of the change plays (`made`).
fn stripes_of(id: &str, made: Option<&firered_native_prototype::made_move::Made>) -> Option<move_looks::StatStripe> {
    move_looks::stat_stripe_of(id).filter(|_| made.is_none())
}

#[allow(clippy::too_many_arguments)]
pub(super) fn apply_stripes(
    mut c: Commands,
    screen: Res<battle_screen::Screen>,
    director: Res<battle_director::Director>,
    catalog: Res<models::Catalog>,
    roots: Query<(Entity, &models::Character)>,
    children: Query<&Children>,
    field: Query<(&MeshMaterial3d<letsgo_material::FieldMaterial>, Option<&Striped>, Option<&Washed>)>,
    mut assets: ResMut<Assets<letsgo_material::FieldMaterial>>,
    mut on: Local<bool>,
) {
    let want = director.player.screen_fx.stripe.clone().filter(|_| screen.active);
    if want.is_none() && !*on {
        return;
    }
    *on = want.is_some();
    for (root, ch) in &roots {
        let Some(side) = ch.battle_side() else { continue };
        let mine = want.as_ref().filter(|w| w.side == side);
        // FireRed's tile is 32 pixels of a 64 pixel Pokemon: half its height; a pixel is a 64th of it.
        let height = catalog.height(&ch.key).max(0.2);
        let mut stack = vec![root];
        while let Some(e) = stack.pop() {
            if let Ok(kids) = children.get(e) {
                stack.extend(kids.iter());
            }
            let Ok((m, had, washed)) = field.get(e) else { continue };
            if washed.is_some() {
                continue;
            }
            match (mine, had) {
                (Some(w), Some(h)) => {
                    if let Some(mat) = assets.get_mut(&h.copy) {
                        letsgo_material::set_stripe(mat, w.alpha, w.scroll_px * height / 64., height * 0.5, w.stripe.down, w.stripe.colours);
                    }
                }
                (Some(w), None) => {
                    let Some(src) = assets.get(&m.0).cloned() else { continue };
                    let mut copy = src;
                    letsgo_material::set_stripe(&mut copy, w.alpha, w.scroll_px * height / 64., height * 0.5, w.stripe.down, w.stripe.colours);
                    let copy = assets.add(copy);
                    c.entity(e).try_insert((Striped { original: m.0.clone(), copy: copy.clone() }, MeshMaterial3d(copy)));
                }
                (None, Some(h)) => {
                    c.entity(e).try_insert(MeshMaterial3d(h.original.clone()));
                    assets.remove(&h.copy);
                    c.entity(e).remove::<Striped>();
                }
                (None, None) => {}
            }
        }
    }
}

fn restore(
    c: &mut Commands,
    e: Entity,
    washed_q: &Query<(Entity, &Washed)>,
    std_assets: &mut Assets<StandardMaterial>,
    field_assets: &mut Assets<letsgo_material::FieldMaterial>,
) {
    let Ok((_, w)) = washed_q.get(e) else { return };
    if let Some((orig, copy)) = &w.standard {
        c.entity(e).try_insert(MeshMaterial3d(orig.clone()));
        std_assets.remove(copy);
    }
    if let Some((orig, copy)) = &w.field {
        c.entity(e).try_insert(MeshMaterial3d(orig.clone()));
        field_assets.remove(copy);
    }
    c.entity(e).remove::<Washed>();
}

#[cfg(test)]
mod tests {
    /// BUG-5e1a7c55: Diamond's bodies go down with the ground to a twentieth: its tint multiplies alone, shine and all. Only a
    /// white is laid flat (a flash to white). Let's Go's multiplies too, in light (BUG-5e1a7cb3).
    #[test]
    fn a_diamond_tint_multiplies_and_only_white_is_laid_flat() {
        use bevy::prelude::{Color, Vec3};
        let out = |game: &str, colour: &str| {
            let made = firered_native_prototype::made_move::Made::parse(&format!(r#"{{"format":1,"move":{{"game":"{game}","rate":30,"end":40,"steps":[{{"at":0,"to":10,"do":"tint","who":1,"colour_from":[1,1,1],"power_from":0,"colour_to":{colour},"power_to":1}}]}},"files":{{}}}}"#)).expect("the made-up move reads");
            super::made_out(&made, 10., [0, 1], [1.; super::move_tasks::SIDES], &[Vec3::ZERO; 4], false)
        };
        let dim = out("bdsp", "[0.45,0.35,0.3]");
        assert_eq!(dim.battler_tint[1][3], 0.);
        // The file's colour multiplies screen values (JYNX on the real strip, 711.47 to 712.00: hair 176,173,130 to 112,85,58, as
        // the colour at that frame over the colour at the first; in light it would show 0.70, 0.62, 0.58 of a whole body).
        let shown = super::washed(dim.battler_tint[1], dim.battler_shade[1], Color::WHITE).0.to_srgba();
        assert!([shown.red, shown.green, shown.blue].iter().zip([0.45, 0.35, 0.3]).all(|(a, b)| (a - b).abs() < 0.01), "{shown:?}");
        assert!((super::washed(dim.battler_tint[1], dim.battler_shade[1], Color::WHITE).2 - 0.45f32.powf(2.2)).abs() < 1e-3, "its shine goes down with it");
        assert_eq!(out("bdsp", "[1,1,1]").battler_tint[1][3], 0.65, "a flash to white still whitens");
        assert_eq!(out("lgpe", "[1,1,1]").battler_tint[1][3], 0.65, "Let's Go's flash to white too");
    }

    /// BUG-5e1a7cb3: FIRE BLAST's (1, 0.5, 0) at power 1 made both bodies flat orange shapes. Let's Go's body program multiplies
    /// its finished colour and lays nothing over it: the body keeps its shading, its blue gone and half its green (in light).
    #[test]
    fn a_lets_go_colour_multiplies_the_body_whatever_its_power_says() {
        use bevy::prelude::{Color, LinearRgba, Vec3};
        let made = firered_native_prototype::made_move::Made::parse(r#"{"format":1,"move":{"game":"letsgo","rate":60,"end":40,"steps":[{"at":0,"to":10,"do":"tint","who":1,"colour_from":[1,1,1],"power_from":0,"colour_to":[1,0.5,0],"power_to":1}]},"files":{}}"#).expect("the made-up move reads");
        for (frame, green, blue) in [(5., 0.75, 0.5), (10., 0.5, 0.)] {
            let out = super::made_out(&made, frame, [0, 1], [1.; super::move_tasks::SIDES], &[Vec3::ZERO; 4], false);
            let grey = Color::srgb(0.6, 0.6, 0.6);
            let (own, light, keep) = super::washed(out.battler_tint[1], out.battler_shade[1], grey);
            let (own, was) = (own.to_linear(), grey.to_linear());
            assert!([(own.red, was.red, 1.), (own.green, was.green, green), (own.blue, was.blue, blue)].iter().all(|(o, w, k)| (o - w * k).abs() < 0.001), "{frame}: {own:?} of {was:?}");
            assert_eq!((light, keep), (LinearRgba::new(0., 0., 0., 1.), 1.), "{frame}: nothing laid over it");
        }
    }

    /// BUG-5e1a7c13: EARTHQUAKE faded to black, hid the arena and faded in again while its floor was still being made ready: one
    /// black picture, then the lawn once more. The dark holds until the stage has taken the arena's place.
    #[test]
    fn the_dark_the_arena_was_hidden_under_holds_until_the_stage_is_in_view() {
        use bevy::prelude::Vec3;
        let made = |model: &str| firered_native_prototype::made_move::Made::parse(&format!(r#"{{"format":1,"move":{{"game":"letsgo","rate":60,"end":245,"steps":[{{"at":10,"to":20,"do":"fade_out","colour":[0,0,0],"alpha":255}},{{"at":20,"to":212,"do":"model","handle":10,"file":"{model}"}},{{"at":20,"to":20,"do":"background","visible":0}},{{"at":20,"to":30,"do":"fade_in"}}]}},"files":{{}}}}"#)).expect("the made-up move reads");
        let tint = |model: &str, frame: f32, left: bool| {
            let m = made(model);
            let mut out = super::made_out(&m, frame, [0, 1], [1.; super::move_tasks::SIDES], &[Vec3::ZERO; 4], false);
            super::dark_until_the_stage(&mut out, &m, frame, left);
            (out.tint[3], out.tint_on_backdrop)
        };
        assert_eq!(tint("ew089_floor.gfbmdl", 40., false), (1., false), "faded in by the file, the stage not yet in view");
        assert_eq!(tint("ew089_floor.gfbmdl", 40., true).0, 0., "in view");
        assert_eq!(tint("ew089_floor.gfbmdl", 5., false).0, 0., "the arena not yet hidden");
        assert!(tint("ew089_rock.gfbmdl", 40., false).1, "a move with no ground of its own keeps its black behind the Pokemon");
    }

    /// design/earthquake-dark-hold-1231.md (BUG-5e1a7c13): the floor is made ready 0.3 s ahead of its step, and the black holds from
    /// the hide until the arena has left, where the floor comes a step or two after the hide too (FISSURE, SEISMIC TOSS).
    #[test]
    fn the_floor_is_asked_ahead_and_the_dark_holds_from_the_hide() {
        use bevy::prelude::Vec3;
        use firered_native_prototype::made_move::{Anchor, Made, Stood};
        let made = |rate: u32, model: &str, from: u32, hide: u32, floor: u32| Made::parse(&format!(r#"{{"format":1,"move":{{"game":"letsgo","rate":{rate},"end":245,"steps":[{{"at":{from},"to":{hide},"do":"fade_out","colour":[0,0,0],"alpha":255}},{{"at":{hide},"to":{hide},"do":"background","visible":0}},{{"at":{hide},"to":{},"do":"fade_in"}},{{"at":{floor},"to":212,"do":"model","handle":10,"file":"{model}"}}]}},"files":{{}},"models":{{"{model}":"models/floor.glb"}}}}"#, hide + 10)).expect("the made-up move reads");
        let asked = |m: &Made, frame: f32| m.stage_ahead(frame, &Stood::default(), |_, _| Anchor { pos: [0.; 3], yaw: 0. }).len();
        let quake = made(60, "ew089_floor.gfbmdl", 10, 20, 20);
        assert_eq!([asked(&quake, 1.), asked(&quake, 2.), asked(&quake, 19.), asked(&quake, 20.)], [0, 1, 1, 0]);
        let rock = made(60, "ew089_rock.gfbmdl", 10, 20, 20);
        assert_eq!([asked(&rock, 2.), asked(&rock, 19.)], [0, 0], "no ground of its own");
        assert_eq!(asked(&made(30, "ew523_earth.gfbmdl", 0, 6, 6), 0.), 1, "never before the move's first step");
        let tint = |m: &Made, frame: f32, left: bool| {
            let mut out = super::made_out(m, frame, [0, 1], [1.; super::move_tasks::SIDES], &[Vec3::ZERO; 4], false);
            super::dark_until_the_stage(&mut out, m, frame, left);
            (out.tint, out.tint_on_backdrop)
        };
        assert!((tint(&quake, 15., false).0[3] - 0.5).abs() < 0.01, "the file's own, half way");
        for frame in [22., 30., 60.] {
            assert_eq!(tint(&quake, frame, false), ([0., 0., 0., 1.], false), "{frame}");
        }
        assert!((tint(&quake, 22., true).0[3] - 0.8).abs() < 0.01);
        assert_eq!(tint(&quake, 30., true).0[3], 0.);
        let fissure = made(60, "ew090_floor.gfbmdl", 31, 38, 40);
        assert_eq!(tint(&fissure, 39., false), ([0., 0., 0., 1.], false), "hidden two steps before its floor");
    }

    /// BUG-5e1a7c55: PERISH SONG dims its user and its foe by one word each (`tint`, `who` 0 and 1); aimed at its user, both
    /// bodies were the user's and the foe stayed lit.
    #[test]
    fn a_move_at_its_user_that_tints_two_bodies_tints_the_others() {
        use bevy::prelude::Vec3;
        let tint = |who: u8| format!(r#"{{"at":0,"to":10,"do":"tint","who":{who},"colour_from":[1,1,1],"power_from":0,"colour_to":[0.1,0.1,0.1],"power_to":1}}"#);
        let made = |steps: String| firered_native_prototype::made_move::Made::parse(&format!(r#"{{"format":1,"move":{{"rate":30,"end":40,"steps":[{steps}]}},"files":{{}}}}"#)).expect("the made-up move reads");
        let out = |steps: String| super::made_out(&made(steps), 10., [0, 0], [1.; super::move_tasks::SIDES], &[Vec3::ZERO; 4], false);
        let all = out(format!("{},{}", tint(0), tint(1)));
        assert_eq!((all.battler_tint[1], all.battler_shade[1]), (all.battler_tint[0], all.battler_shade[0]));
        assert_ne!(all.battler_tint[1], super::move_tasks::Out::REST.battler_tint[1]);
        let own = out(tint(1));
        assert_eq!(own.battler_tint[1], super::move_tasks::Out::REST.battler_tint[1], "a file that tints one body alone means the user");
    }

    /// A falling tint's veil: whole at the view's top, gone 0.6 of the way down it.
    #[test]
    fn a_falling_veil_is_whole_at_the_top_of_the_view_and_gone_at_the_walls() {
        use bevy::mesh::VertexAttributeValues as V;
        // A view 2 high at the veil, a quad 4 on a side.
        let mesh = super::fall_mesh(4., 1.);
        let (Some(V::Float32x3(at)), Some(V::Float32x4(colour))) = (mesh.attribute(bevy::mesh::Mesh::ATTRIBUTE_POSITION), mesh.attribute(bevy::mesh::Mesh::ATTRIBUTE_COLOR)) else { panic!("corners and colours") };
        let rows: Vec<(f32, f32)> = at.iter().zip(colour).step_by(2).map(|(p, c)| (p[1] * 4., c[3])).collect();
        assert_eq!(rows.len(), 4);
        for ((y, a), (want_y, want_a)) in rows.iter().zip([(2., 1.), (1., 1.), (-0.2, 0.), (-2., 0.)]) {
            assert!((y - want_y).abs() < 1e-5 && *a == want_a, "{rows:?}");
        }
    }

    /// A return's light hides the others for its own close camera; where that camera is refused they stay drawn (BUG-5e1a7ba0).
    #[test]
    fn a_light_whose_camera_is_refused_hides_nobody_else() {
        let made = firered_native_prototype::made_move::Made::parse(r#"{"format":1,"move":{"rate":60,"end":20,"steps":[{"at":0,"to":0,"do":"visible_others","visible":0}]},"files":{}}"#).expect("the made-up light reads");
        let spots = [Vec3::ZERO; 4];
        let other = |keep: bool| super::made_out(&made, 5., [0, 0], [1.; move_tasks::SIDES], &spots, keep).pose[1].visible;
        assert_eq!((other(false), other(true)), (0., 1.));
    }

    use bevy::ecs::system::RunSystemOnce;
    use super::*;

    /// BUG-5e1a7ba7: from a battle's start a sheet of the veils' own kind is drawn covering nothing, so that its pipeline is
    /// there when a look first darkens; outside a battle it is not drawn.
    #[test]
    fn a_battle_draws_a_veil_that_covers_nothing_from_its_start() {
        let mut world = bevy::ecs::world::World::new();
        world.init_resource::<Assets<Mesh>>();
        world.init_resource::<Assets<StandardMaterial>>();
        let stand = |world: &mut bevy::ecs::world::World, battle: bool| {
            world
                .run_system_once(move |mut c: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut warm: Query<(Entity, &mut Visibility), With<WarmVeil>>| {
                    let mut standing = warm.iter_mut().next();
                    stand_warm(&mut c, battle, standing.as_mut().map(|(e, v)| (*e, &mut **v)), &mut meshes, &mut materials);
                })
                .expect("the system runs");
            let mut q = world.query_filtered::<(&Visibility, &MeshMaterial3d<StandardMaterial>), With<WarmVeil>>();
            q.iter(world).map(|(v, m)| (*v, m.0.clone())).collect::<Vec<_>>()
        };
        assert!(stand(&mut world, false).is_empty(), "nothing outside a battle");
        let drawn = stand(&mut world, true);
        assert_eq!(drawn.len(), 1, "one sheet in a battle");
        assert_eq!(drawn[0].0, Visibility::Visible, "and drawn");
        let material = world.resource::<Assets<StandardMaterial>>().get(&drawn[0].1).expect("its material");
        // (what picks the pipeline is the veils' own)
        assert_eq!((material.base_color.alpha(), material.unlit, material.depth_bias), (0., true, VEIL_FIRST));
        assert_eq!(stand(&mut world, true).len(), 1, "still one");
        assert_eq!(stand(&mut world, false)[0].0, Visibility::Hidden, "and put away after");
    }

    /// BUG-5e1a7ba7: a veil whose corners stand is not uploaded again, so a change of its light alone never takes it off the
    /// card; a veil laid elsewhere is.
    #[test]
    fn a_veil_is_uploaded_again_only_when_its_corners_move() {
        let mut meshes = Assets::<Mesh>::default();
        let at = |y: f32| veil_mesh(draped(&Transform::from_xyz(0., y, 0.), &|_, _| 0.));
        let lifted = |y: f32| veil_mesh(draped(&Transform::from_xyz(y, 0., 0.), &|_, _| 0.));
        let id = meshes.add(at(0.));
        assert!(!write_veil(&mut meshes, &id, at(0.)), "the same corners");
        assert!(write_veil(&mut meshes, &id, lifted(1.)), "others");
        assert!(!write_veil(&mut meshes, &id, lifted(1.)));
    }

    /// BUG-5e1a7b44: no sheet of a look's darkening or backdrop, as the game spawns them, casts a shadow (where one did, the floor
    /// behind it fell by two shares and the wall and the near floor by one) or can take one (it is unlit).
    #[test]
    fn no_veil_of_a_look_casts_a_shadow_or_takes_one() {
        let mut world = bevy::ecs::world::World::new();
        world.init_resource::<Assets<Mesh>>();
        world.init_resource::<Assets<StandardMaterial>>();
        world
            .run_system_once(|mut c: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>| {
                spawn_tint(&mut c, &mut meshes, &mut materials);
                spawn_backdrop(&mut c, &mut meshes, &mut materials);
            })
            .expect("the system runs");
        let mut q = world.query::<(&MeshMaterial3d<StandardMaterial>, Has<bevy::light::NotShadowCaster>, Has<TintQuad>)>();
        let sheets: Vec<_> = q.iter(&world).map(|(m, quiet, tint)| (m.0.clone(), quiet, tint)).collect();
        assert_eq!((sheets.iter().filter(|s| s.2).count(), sheets.len()), (2, 2 + 1 + STRIPES), "two veils, the backdrop and its stripes");
        for (material, quiet, _) in sheets {
            assert!(quiet, "a sheet casts the sun's shadow over what is behind it");
            assert!(world.resource::<Assets<StandardMaterial>>().get(&material).expect("its material").unlit, "a sheet takes the scene's shadows");
        }
    }

    /// BUG-5e1a7b4c: HYPER BEAM's lower half was dull brown under a straight line. Blended sheets are drawn by the distance of
    /// their middles, and the ground's veil, whose middle was nearer than the beam's, was drawn over the beam. A darkening's two
    /// veils are drawn ahead of every blended part of a move, wherever the camera stands; the move's own parts keep their places.
    #[test]
    fn both_veils_are_drawn_ahead_of_every_blended_part_of_a_move() {
        let mut world = bevy::ecs::world::World::new();
        world.init_resource::<Assets<Mesh>>();
        world.init_resource::<Assets<StandardMaterial>>();
        world
            .run_system_once(|mut c: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>| {
                spawn_tint(&mut c, &mut meshes, &mut materials);
                spawn_backdrop(&mut c, &mut meshes, &mut materials);
            })
            .expect("the system runs");
        let mut q = world.query::<(&MeshMaterial3d<StandardMaterial>, Has<TintQuad>)>();
        let sheets: Vec<_> = q.iter(&world).map(|(m, tint)| (m.0.clone(), tint)).collect();
        for (material, tint) in sheets {
            let bias = world.resource::<Assets<StandardMaterial>>().get(&material).expect("its material").depth_bias;
            // (the sort adds it to the distance along the lens, which is negative ahead: a metre of the arena is 1)
            assert!(if tint { bias <= -100. } else { bias == 0. }, "veil {tint}: {bias}");
        }
        assert_eq!(StandardMaterial::default().depth_bias, 0., "a move's own parts are sorted by where they are");
    }

    /// Let's Go's Harden turns its user flat black for a moment (its frames: reference harden sheet, frame 34): the file's power 1
    /// FLAME WHEEL on the ninety seventh program: one picture at full brightness in the middle of the darkening. Where its fade
    /// begins the darkening behind the Pokemon passes to the second veil, which was made only then and showed a picture late.
    #[test]
    fn the_veil_behind_the_pokemon_stands_from_the_first_darkening() {
        let mut world = bevy::ecs::world::World::new();
        world.init_resource::<Assets<Mesh>>();
        world.init_resource::<Assets<StandardMaterial>>();
        world
            .run_system_once(|mut c: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>| {
                stand_veils(&mut c, &mut meshes, &mut materials, [false; 2]);
            })
            .expect("the system runs");
        let mut q = world.query_filtered::<Has<UnderVeil>, With<TintQuad>>();
        let under: Vec<bool> = q.iter(&world).collect();
        assert_eq!((under.iter().filter(|u| !**u).count(), under.iter().filter(|u| **u).count()), (2, 2));
    }

    /// stands for the user's darkening. A wash of light on it, and any wash on the other side, keep the bound.
    #[test]
    fn a_made_move_darkens_a_pokemon_as_far_as_its_file_says() {
        let (colour, _, keep) = washed(made_wash([0., 0., 0., 1.]), [0.; 3], Color::WHITE);
        let c = colour.to_linear();
        assert!(c.red < 1e-6 && c.green < 1e-6 && c.blue < 1e-6 && keep < 1e-6, "flat black: {c:?} {keep}");
        assert_eq!(made_wash([1., 1., 1., 1.])[3], 0.65, "a flash of white keeps the bound");
        assert!((made_wash([0.1, 0.1, 0.1, 1.])[3] - 0.965).abs() < 1e-4, "a dim field's Pokemon goes with it, either side");
        assert_eq!(made_wash([0.2, 0., 0.8, 0.4]), [0.2, 0., 0.8, 0.4], "a wash under the bound is as the file says");
        assert_eq!(washed([0., 0., 0., 0.65], [0.; 3], Color::WHITE).2, 1., "up to the bound its own light and shine stay");
    }

    /// TOXIC's file lays (0.7, 0.1, 0.5) at power 0.8 on its foe: a yellow body comes out that share of the way to it.
    #[test]
    fn a_made_colour_on_the_foe_goes_as_far_as_its_file_says() {
        let body = Color::srgb(0.98, 0.82, 0.24);
        let (own, light, _) = washed(made_wash([0.7, 0.1, 0.5, 0.8]), made_shade([0.7, 0.1, 0.5, 0.8]), body);
        let (own, body, tint) = (own.to_linear(), body.to_linear(), Color::srgb(0.7, 0.1, 0.5).to_linear());
        let shown = [own.red + light.red, own.green + light.green, own.blue + light.blue];
        let asked = [(body.red, tint.red), (body.green, tint.green), (body.blue, tint.blue)].map(|(b, t)| b * 0.2 + t * 0.8);
        assert!(shown.iter().zip(asked).all(|(s, a)| (s - a).abs() < 0.03), "{shown:?} for {asked:?}");
    }

    /// SUPERPOWER's file gives its user a gold and no power: the grey body takes the colour. No tint at all changes nothing.
    #[test]
    fn a_made_colour_with_no_power_multiplies_the_pokemons_own() {
        let grey = Color::srgb(0.6, 0.6, 0.6);
        let (own, light, _) = washed(made_wash([1., 0.6, 0.3, 0.]), made_shade([1., 0.6, 0.3, 0.]), grey);
        let (own, was) = (own.to_linear(), grey.to_linear());
        assert!([(own.red, was.red, 1.), (own.green, was.green, 0.6), (own.blue, was.blue, 0.3)].iter().all(|(o, w, k)| (o - w * k).abs() < 0.001), "{own:?} of {was:?}");
        assert!(made_shade([1., 0.6, 0.3, 0.]).iter().zip([0., 0.4, 0.7]).all(|(a, b)| (a - b).abs() < 1e-6));
        assert_eq!(light, LinearRgba::new(0., 0., 0., 1.));
        assert_eq!(made_shade([1., 1., 1., 0.]), [0.; 3]);
    }

    /// DIG's SANDSLASH went down and came up pitch black (5a311030f): a Pokemon no step tints takes no shade. A tint with no power still
    /// multiplies its own colour.
    #[test]
    fn a_pokemon_no_step_tints_is_not_darkened() {
        let made = |steps: &str| firered_native_prototype::made_move::Made::parse(&format!(r#"{{"format":1,"move":{{"rate":30,"end":20,"steps":[{steps}]}},"files":{{}}}}"#)).expect("the made-up move reads");
        let out = |m: &firered_native_prototype::made_move::Made| made_out(m, 5., [0, 1], [1.; move_tasks::SIDES], &[Vec3::ZERO; 4], false);
        let none = out(&made(r#"{"at":0,"to":10,"do":"move_back","who":0}"#));
        assert_eq!([none.battler_shade[0], none.battler_shade[1]], [[0.; 3]; 2], "neither is darkened");
        assert_eq!([none.battler_tint[0][3], none.battler_tint[1][3]], [0.; 2]);
        let gold = out(&made(r#"{"at":0,"to":10,"do":"tint","who":0,"colour_from":[1,0.6,0.3],"power_from":0,"colour_to":[1,0.6,0.3],"power_to":0}"#));
        assert_eq!(gold.battler_shade[0], made_shade([1., 0.6, 0.3, 0.]), "the user takes its gold");
        assert_eq!(gold.battler_shade[1], [0.; 3], "the other, untouched, keeps its own");
        // (a tint that starts later leaves the colours until its frame, one on the foe alone leaves the user, and black with no
        // power is nothing)
        let late = out(&made(r#"{"at":10,"to":12,"do":"tint","who":1,"colour_from":[1,1,1],"power_from":0,"colour_to":[0,0,0],"power_to":1}"#));
        assert_eq!([late.battler_shade[0], late.battler_shade[1]], [[0.; 3]; 2]);
        let nothing = out(&made(r#"{"at":0,"to":10,"do":"tint","who":0,"colour_from":[0,0,0],"power_from":0,"colour_to":[0,0,0],"power_to":0}"#));
        assert_eq!(nothing.battler_shade[0], [0.; 3]);
    }

    /// TOXIC's foe: the share that is washed is the tint's, not its own colour.
    #[test]
    fn a_wash_takes_its_share_of_the_own_colour_away() {
        let (colour, light, _) = washed([1., 0., 0., 0.5], [0.; 3], Color::WHITE);
        let c = colour.to_linear();
        assert!((c.red - 0.5).abs() < 1e-4 && (c.green - 0.5).abs() < 1e-4, "{c:?}");
        assert!((light.red - 0.5).abs() < 1e-4 && light.green == 0., "{light:?}");
    }

    #[test]
    fn a_made_moves_clips_go_to_its_two_battlers_and_in_a_double_battle_the_others_are_left_alone() {
        let (mut last, mut clip) = ([None; 2], [(0u32, Asked::Wait); 4]);
        // Side 0's move at battler 3: the user waits (step 0), the target is hurt (step 1).
        hand_clips(0, 3, false, [Some((0, Asked::Wait)), Some((1, Asked::Hurt))], &mut last, &mut clip);
        assert_eq!(clip, [(1, Asked::Wait), (0, Asked::Wait), (0, Asked::Wait), (1, Asked::Hurt)]);
        // The same step is handed on once; the next hurt again.
        hand_clips(0, 3, false, [Some((0, Asked::Wait)), Some((1, Asked::Hurt))], &mut last, &mut clip);
        assert_eq!(clip[3], (1, Asked::Hurt));
        hand_clips(0, 3, false, [Some((0, Asked::Wait)), Some((4, Asked::Hurt))], &mut last, &mut clip);
        assert_eq!((clip[3], clip[1], clip[2]), ((2, Asked::Hurt), (0, Asked::Wait), (0, Asked::Wait)));
        // A look on the user alone has one Pokemon.
        let (mut last, mut clip) = ([None; 2], [(0u32, Asked::Wait); 4]);
        hand_clips(2, 2, true, [None, Some((3, Asked::Hurt))], &mut last, &mut clip);
        assert_eq!(clip, [(0, Asked::Wait); 4]);
        // A named clip counts up once and is handed on.
        let (mut last, mut clip) = ([None; 2], [(0u32, Asked::Wait); 4]);
        hand_clips(0, 3, false, [None, Some((0, Asked::Special))], &mut last, &mut clip);
        hand_clips(0, 3, false, [None, Some((0, Asked::Special))], &mut last, &mut clip);
        assert_eq!(clip[3], (1, Asked::Special));
        // Only the target's battle hurt stands down: a second target of a spread move keeps the battle's own.
        assert_eq!(hurt_stood_down(3, true), [false, false, false, true]);
        assert_eq!(hurt_stood_down(3, false), [false; 4]);
    }
    #[test]
    fn the_grounds_veil_is_never_culled_by_the_box_of_its_first_place() {
        use bevy::camera::{primitives::Aabb, visibility::{calculate_bounds, NoFrustumCulling}};
        let mut app = App::new();
        app.add_plugins(AssetPlugin::default()).init_asset::<Mesh>().add_systems(Update, calculate_bounds);
        let mesh = app.world_mut().resource_mut::<Assets<Mesh>>().add(veil_mesh(draped(&Transform::default(), &|_, _| 0.)));
        let veil = app.world_mut().spawn((on_the_ground(), Mesh3d(mesh))).id();
        app.update();
        assert!(app.world().get::<NoFrustumCulling>(veil).is_some());
        assert!(app.world().get::<Aabb>(veil).is_none(), "no box of its first place is kept");
    }

    #[test]
    fn the_backdrops_veil_covers_the_ground_up_to_where_the_standing_one_meets_it() {
        let (pos, forward, at) = (Vec3::new(1., 4., 9.), Vec3::new(0., -0.28, -0.96).normalize(), 12.);
        // Flat ground, a foe standing higher, a foe standing lower.
        for rise in [0., 0.6, -0.6] {
            let (near, far) = (Vec3::new(0., 0., 1.6), Vec3::new(0., rise, -2.2));
            let lying = tint_floor(pos, forward, at, near, far, 20.).unwrap();
            for side in [-0.5, 0.5] {
                let edge = lying.transform_point(Vec3::new(side, 0.5, 0.));
                assert!(((edge - pos).dot(forward) - at).abs() < 1e-3, "rise {rise}: its far edge is on the standing veil: {edge}");
            }
            // It lies along the two Pokemon's feet, a finger over them.
            for feet in [near, far] {
                let normal = lying.rotation * Vec3::Z;
                let over = (lying.translation - feet).dot(normal) / normal.y;
                assert!((over - 0.02).abs() < 1e-3, "rise {rise}: {over} over the feet at {feet}");
            }
        }
        assert!(tint_floor(pos, Vec3::NEG_Y, at, Vec3::ZERO, Vec3::NEG_Z, 20.).is_none());
    }

    /// The judge's straight dark edge across Thunderbolt, Hyper Beam, Flamethrower and Crunch: the flat veil lay under ground that rose
    /// over the Pokemon's feet, and the standing veil's lower edge showed. The veil of the ground is laid over the ground as it is.
    #[test]
    fn the_veil_of_the_ground_follows_ground_that_is_not_flat() {
        let lying = tint_floor(Vec3::new(1., 4., 9.), Vec3::new(0., -0.28, -0.96).normalize(), 12., Vec3::new(0., 0., 1.6), Vec3::new(0., 0., -2.2), 20.).unwrap();
        let height = |x: f32, z: f32| 0.3 * (x * 0.7).sin() + 0.2 * (z * 0.9).cos();
        let (at, tris) = draped(&lying, &height);
        assert_eq!((at.len(), tris.len()), ((DRAPE + 1) * (DRAPE + 1), DRAPE * DRAPE * 6));
        for p in &at {
            assert!((p[1] - height(p[0], p[2]) - VEIL_LIFT).abs() < 1e-4, "{p:?} is not a finger over its own ground");
        }
        // It covers what the flat veil covered: the same four corners, seen from above.
        for (i, local) in [(0, [-0.5, -0.5]), (DRAPE, [0.5, -0.5]), ((DRAPE + 1) * DRAPE, [-0.5, 0.5]), ((DRAPE + 1) * (DRAPE + 1) - 1, [0.5, 0.5])] {
            let c = lying.transform_point(Vec3::new(local[0], local[1], 0.));
            assert!((at[i][0] - c.x).abs() < 1e-3 && (at[i][2] - c.z).abs() < 1e-3, "corner {i}");
        }
    }

    /// The dark back half that ended in a straight line on the ground: where the ground is not flat the veil of the ground
    /// stopped short of the standing one (a light strip) or ran past it (twice as dark).
    #[test]
    fn the_veil_of_the_ground_ends_on_the_standing_one_over_ground_that_is_not_flat() {
        let (pos, forward, reach) = (Vec3::new(1., 4., 9.), Vec3::new(0., -0.45, -0.89).normalize(), 12.);
        let lying = tint_floor(pos, forward, reach, Vec3::new(0., 0., 1.6), Vec3::new(0., 0., -2.2), 20.).unwrap();
        for rise in [0.7, -0.7] {
            let height = move |_: f32, z: f32| if z < 0. { rise } else { 0. };
            let (at, _) = draped_to(&lying, &height, Some((pos, forward, reach)));
            for p in &at[(DRAPE + 1) * DRAPE..] {
                let deep = (Vec3::from(*p) - pos).dot(forward);
                assert!((deep - reach).abs() < 0.05, "rise {rise}: the far edge lies {deep} deep, not {reach}");
                // Lifted as the rest: the wall starts on these corners, so nothing lies twice here (it did while two sheets met).
                assert!((p[1] - height(p[0], p[2]) - VEIL_LIFT).abs() < 0.002, "rise {rise}: the far edge stands {} over the ground", p[1] - height(p[0], p[2]));
            }
        }
    }

    /// The light line, four pixels high over a Gym's floor, and the light dots at its tiles' seams: the darkening is one surface, and
    /// every row of the view crosses it once over a floor 2 cm higher than the reckoned one too, the join included.
    #[test]
    fn every_row_of_the_view_is_darkened_once_over_a_floor_two_centimetres_high() {
        let (pos, forward, reach) = (Vec3::new(1., 4., 9.), Vec3::new(0., -0.28, -0.96).normalize(), 12.);
        let rot = Transform::IDENTITY.looking_to(forward, Vec3::Y).rotation;
        let lying = tint_floor(pos, forward, reach, Vec3::new(0., 0., 1.6), Vec3::new(0., 0., -2.2), 20.).unwrap();
        let (corners, tris) = darkening(&lying, &|_, _| 0., pos, rot, reach, 20.);
        for floor in [0., 0.02] {
            for row in -500..=500 {
                let ray = forward + rot * Vec3::Y * (row as f32 * 0.0005) + rot * Vec3::X * 0.0137;
                let to_floor = if ray.y < 0. { (floor - pos.y) / ray.y } else { f32::MAX };
                let crossed = tris.chunks(3).filter(|t| {
                    let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(corners[t[k] as usize]));
                    let (ab, ac, p) = (b - a, c - a, ray.cross(c - a));
                    let det = ab.dot(p);
                    if det.abs() < 1e-9 {
                        return false;
                    }
                    let from = pos - a;
                    let q = from.cross(ab);
                    let (u, v, depth) = (from.dot(p) / det, ray.dot(q) / det, ac.dot(q) / det);
                    u >= 0. && v >= 0. && u + v <= 1. && depth > 0. && depth < to_floor
                });
                assert_eq!(crossed.count(), 1, "floor {floor}, row {row}");
            }
        }
    }

    /// The renderer draws see-through things farthest first, by where their entity stands. The ground's veil stood at the world's
    /// origin with its corners far off: the farthest thing there was, painted over by the ground's blended layer, so a move's
    /// darkening ended in a straight line across the ground.
    #[test]
    fn the_grounds_veil_stands_where_it_lies() {
        let world = vec![[4000., 0.02, 3999.], [4002., 0.02, 4001.]];
        let middle = Vec3::new(4001., 0.02, 4000.);
        let (place, at) = from_middle(middle, world.clone());
        assert_eq!(place.translation, middle);
        for (own, was) in at.iter().zip(&world) {
            assert!((place.translation + Vec3::from(*own)).abs_diff_eq(Vec3::from(*was), 1e-3), "the same corner: {own:?}");
        }
    }

    #[test]
    fn the_backdrops_veil_stands_in_front_of_a_wall_behind_the_foe() {
        let battlers = [(3., 0.7), (7., 1.6)];
        assert!((tint_distance(true, &battlers, f32::MAX) - 8.85).abs() < 1e-3);
        assert!(tint_distance(true, &battlers, 1.0) < 8.0, "short of the wall 1 m behind the foe");
        assert!(tint_distance(true, &battlers, 0.) >= 7.25, "never inside the foe");
    }

    use battle_director::{Beat, Player};
    use firered_native_prototype::show::{AttackClass, ShowEvent};

    fn m() -> Measure {
        let l = battle_stage::Layout::SINGLE;
        Measure { ground_px: 0.02, view_px: 0.02, spots: [l.battler(0), l.battler(1), l.battler(0), l.battler(1)] }
    }

    /// BUG-7b2dfc40: a colour wash on the background (ABSORB's) is drawn behind both battlers, so the two Pokemon stand in front of the
    /// tint as FireRed's background palette blend leaves them; a tint of the whole screen (ENCORE's fade and spotlight) is drawn in front
    /// of everything. Through the real move data and the stage's own measures.
    #[test]
    fn a_background_wash_stands_behind_both_battlers_and_a_whole_screen_tint_in_front_of_them() {
        let ctx = ctx_for(0, 1, [0.7; move_tasks::SIDES], m());
        let first_tint = |id: &str| (0..600).map(|f| move_tasks::evaluate(id, 0, &ctx, f as f32, false, 1e9)).find(|o| o.tint[3] > 0.05).unwrap_or_else(|| panic!("{id} tints the view"));
        let (wash, whole) = (first_tint("MOVE_ABSORB"), first_tint("MOVE_ENCORE"));
        assert!(wash.tint_on_backdrop && !whole.tint_on_backdrop, "ABSORB's wash is on the backdrop, ENCORE's tint on the whole screen");
        // The player's battler near the camera, the foe farther, a big foe.
        let battlers = [(3., 0.7), (7., 1.6)];
        let behind = tint_distance(wash.tint_on_backdrop, &battlers, f32::MAX);
        assert!(battlers.iter().all(|(depth, height)| behind > depth + height), "behind both models: {behind}");
        let front = tint_distance(whole.tint_on_backdrop, &battlers, f32::MAX);
        assert!(battlers.iter().all(|(depth, height)| front < depth - height), "in front of everything: {front}");
    }

    /// Where Let's Go's own effect of the change is made, it plays on that Pokemon and FireRed's stripes are not drawn; without
    /// it they are.
    #[test]
    fn a_stat_changes_stripes_give_way_to_its_games_own_effect() {
        let made = firered_native_prototype::made_move::Made::parse(r#"{"format":1,"move":{"rate":60,"end":61,"steps":[]},"files":{}}"#).expect("made");
        assert!(stripes_of("STAT_DOWN_DEF", Some(&made)).is_none(), "a fall: its own effect alone");
        assert!(stripes_of("STAT_UP2_ATK", Some(&made)).is_none(), "a rise too");
        assert_eq!(stripes_of("STAT_DOWN_DEF", None), move_looks::stat_stripe_of("STAT_DOWN_DEF"));
        assert!(stripes_of("MOVE_GROWL", None).is_none());
    }

    /// A stat change's look is FireRed's stripes over the Pokemon, through the real path (the engine's event, the beats, the player
    /// stepping them): a fall (GROWL-like: DEFENSE down) shows downward stripes that run down, a rise two stages up (ATTACK sharply) shows
    /// upward ones that run up, each in the stat's own colours, blended as FireRed blends them (10/16 at most, 13/16 sharply) and gone
    /// again at the look's end.
    #[test]
    fn a_stat_change_shows_fire_reds_stripes_over_its_pokemon_down_for_a_fall_and_up_for_a_rise() {
        let mut p = Player::default();
        p.begin(vec![Beat::Choose]);
        p.step(0.01, false, false);
        let mut last = Last::default();
        let mut run = |p: &mut Player, side: u8, stat: u8, down: bool, by_two: bool| -> Vec<battle_director::Stripe> {
            let e = ShowEvent::PlayStatChangeAnimation { side, stats: vec![stat], down, by_two, multiple: false, plays: true };
            p.chosen(battle_director::turn_beats(&[e], false, "", true));
            let mut seen = Vec::new();
            for _ in 0..4000 {
                p.step(1. / 60., false, false);
                drive(p, true, [1.; move_tasks::SIDES], m(), &mut last);
                seen.extend(p.screen_fx.stripe.clone());
                if p.choosing() && p.look.is_none() {
                    break;
                }
            }
            seen
        };
        let fall = run(&mut p, 1, 2, true, false);
        assert!(!fall.is_empty() && fall.iter().all(|s| s.side == 1 && s.stripe.down && !s.stripe.sharply), "DEFENSE down: stripes on the target, running down");
        assert_eq!(fall[0].stripe.colours, move_looks::STAT_STRIPE_COLOURS[1], "DEFENSE has its own colours");
        let peak = fall.iter().map(|s| s.alpha).fold(0., f32::max);
        assert!((peak - 10. / 16.).abs() < 1e-4, "10/16 at most: {peak}");
        assert!(fall.last().unwrap().scroll_px < 0. && fall.last().unwrap().alpha < 0.1, "they ran down and faded");
        let rise = run(&mut p, 0, 1, false, true);
        assert!(rise.iter().all(|s| s.side == 0 && !s.stripe.down && s.stripe.sharply), "ATTACK up two: stripes on the user, running up");
        assert_eq!(rise[0].stripe.colours, move_looks::STAT_STRIPE_COLOURS[0]);
        assert!(rise.iter().any(|s| (s.alpha - 13. / 16.).abs() < 1e-4) && rise.last().unwrap().scroll_px > 0.);
        assert_eq!(p.screen_fx.stripe, None, "nothing is left after the look");
    }

    /// The restore rule through the real path: a move's events become beats, the player steps them, and each frame `drive` shows what
    /// the tasks show. DIG's charge turn takes its user off the stage and holds it gone through the foe's own look; its release turn,
    /// begun gone, brings it back; and the stage is exactly at rest after it. A look cut short by the battle's end leaves nothing, a
    /// charge that played to its end holds its user only until the release; a faint ends the hold.
    #[test]
    fn the_restore_rule_holds_a_charged_user_gone_until_its_release_and_never_after_a_cut() {
        let event = |side: u8, id: &str, charging: bool, turn: u8| ShowEvent::AttackAnimation { side, target: 1 - side, move_id: id.into(), class: AttackClass::Physical, at_self: false, plays: true, charging, turn };
        let mut p = Player::default();
        p.begin(vec![Beat::Choose]);
        p.step(0.01, false, false);
        let mut last = Last::default();
        let mut run = |p: &mut Player, e: ShowEvent| -> Vec<(f32, move_tasks::Pose, move_tasks::Pose)> {
            let beats = battle_director::turn_beats(&[e], false, "", true);
            p.chosen(beats);
            let mut seen = Vec::new();
            for _ in 0..4000 {
                p.step(1. / 60., false, false);
                drive(p, true, [1.; move_tasks::SIDES], m(), &mut last);
                seen.push((p.look.as_ref().map_or(-1., |l| l.t), p.mon_pose[0], p.mon_pose[1]));
                if p.choosing() && p.look.is_none() {
                    break;
                }
            }
            seen
        };
        // DIG's charge: it sinks out of sight during its look, and stays gone after it.
        let charge = run(&mut p, event(0, "MOVE_DIG", true, 0));
        assert!(charge.iter().any(|s| s.1.offset[1] < -0.05 && s.1.visible > 0.5), "it sinks first: {} samples, every 8th (t, y, visible) {:?}", charge.len(), charge.iter().step_by(8).map(|s| (s.0, s.1.offset[1], s.1.visible)).collect::<Vec<_>>());
        assert!(charge.iter().any(|s| s.1.visible < 0.5), "it is gone in its look");
        assert_eq!(p.held_gone, [true, false, false, false]);
        assert_eq!(p.mon_pose[0], move_tasks::Pose::GONE, "and it is still gone between the turns");
        // The foe's own look goes by: the digger is still gone through it.
        let foe = run(&mut p, event(1, "MOVE_TACKLE", false, 0));
        assert!(foe.iter().all(|s| s.1.visible < 0.5), "gone through the foe's look");
        // The release turn: it comes back up and is exactly at rest when the look is over.
        let release = run(&mut p, event(0, "MOVE_DIG", false, 1));
        assert!(release.first().is_some_and(|s| s.1.visible < 0.5) && release.iter().any(|s| s.1.visible > 0.5), "back during its release");
        assert_eq!(p.held_gone, [false; 4]);
        assert_eq!(p.mon_pose, [move_tasks::Pose::REST; move_tasks::SIDES]);
        assert_eq!(p.screen_fx, battle_director::ScreenFx::default());
        // A charge cut short by the battle's end (the player is begun again) leaves nobody hidden.
        let beats = battle_director::turn_beats(&[event(0, "MOVE_FLY", true, 0)], false, "", true);
        p.chosen(beats);
        for _ in 0..4000 {
            p.step(1. / 60., false, false);
            drive(&mut p, true, [1.; move_tasks::SIDES], m(), &mut last);
            if p.mon_pose[0].visible < 0.5 {
                break;
            }
        }
        assert!(p.mon_pose[0].visible < 0.5, "FLY's charge took it away");
        p.begin(vec![Beat::Choose]);
        drive(&mut p, true, [1.; move_tasks::SIDES], m(), &mut last);
        assert_eq!(p.mon_pose, [move_tasks::Pose::REST; move_tasks::SIDES], "cut: shown again");
        assert_eq!(p.held_gone, [false; 4]);
        // A faint (or a switch) while it is held ends the hold.
        p.step(0.01, false, false);
        p.held_gone = [true, false, false, false];
        p.chosen(vec![Beat::Act(battle_director::Act::Faint { side: 0 })]);
        p.step(1. / 60., false, false);
        drive(&mut p, true, [1.; move_tasks::SIDES], m(), &mut last);
        assert_eq!(p.mon_pose[0], move_tasks::Pose::REST);
        // The kinds the looks played are counted.
        assert!(p.tasks_played["battler_hide"] >= 1 && p.tasks_played["battler_show"] >= 1, "{:?}", p.tasks_played);
    }

    /// BUG-b2c8d680: with the arena gone for a move, the black behind is one far sheet and nothing of it lies on the ground, where
    /// the move's own floor, box and dome stand.
    #[test]
    fn with_the_arena_gone_the_colour_behind_is_one_far_sheet() {
        let battlers = [(5., 1.7), (8., 0.6)];
        let (at, ground) = super::tint_place(true, true, &battlers, 1.);
        assert!(at > 200. && at < 600. && !ground, "farther than any part of a move (125 m sheet) and short of the camera's far plane: {at} {ground}");
        assert_eq!(super::tint_place(true, false, &battlers, 1.), (super::tint_distance(true, &battlers, 1.), true), "with the arena, as before");
        assert_eq!(super::tint_place(false, true, &battlers, 1.), (super::tint_distance(false, &battlers, 1.), false), "a flash stays before the lens");
    }
}

#[cfg(test)]
mod veil_order_tests {
    use super::{veil_bias, VEIL_FIRST, VEIL_LAST};

    /// BUG-5e1a7c36: EXPLOSION's closing white was drawn ahead of its clouds and flames, which were painted over it.
    #[test]
    fn a_tint_of_the_whole_view_is_drawn_last_and_a_backdrops_veil_first() {
        assert_eq!((veil_bias(true), veil_bias(false)), (VEIL_FIRST, VEIL_LAST));
    }
}
