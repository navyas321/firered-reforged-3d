//! 0.11.0 "a look for every move", steps L1 and L3 (ML-5, ML-8, ML-9, ML-10, ML-15): draws the move the director is playing
//! (battle_director's `MoveLook` beat) from its row's pieces (move_looks.rs) with the kit (move_kit.rs): plain shapes, billboard
//! emitters and ribbons; additive, unlit, never shadowed, coloured along the move's type's ramp. A piece leaves the
//! user's joint and arrives at the target's, both read from the models' bones EVERY frame (the pattern the ball uses for the
//! trainer's hand); sizes follow the larger of the two models' real heights. The user's own body moves with it (ML-15 a) and the
//! target is pushed back at the hit: that is `Player::body`, which the models add to the spots and which is exactly zero outside a
//! look. Nothing here outlives the look: every piece is despawned the frame the look ends, or the battle does.
use super::move_kit::{self, Kit};
use super::*;
use super::{battle_director, battle_screen, battle_stage, models};
use firered_native_prototype::move_looks::{self, Part, Piece, Place, Plane, Shape, Side};
use std::collections::HashMap;

/// The frame's height as a part of the distance from the battle's camera (2 tan of half its 42 degrees), and the floor of a part's
/// size as a part of the frame's height.
const FRAME_PER_DISTANCE: f32 = 0.7679;
const FLOOR_OF_FRAME: f32 = 0.015;

/// Makes the kit once, at the game's start: nothing is built when a look begins.
pub(super) fn setup(mut c: Commands, mut meshes: ResMut<Assets<Mesh>>, mut images: ResMut<Assets<Image>>) {
    c.insert_resource(Kit::new(&mut meshes, &mut images));
}

/// A tiny piece drawn once at a battle's start for each shape and each picture the kit can draw, so that no pipeline is compiled and
/// no picture or shape is sent to the graphics card for the first time while a look plays.
#[derive(Component)]
pub(super) struct Warm;

/// Warms the kit when a battle begins (the opening takes seconds): draws each shape and each picture once, nearly clear and
/// nearly nothing in size, in front of the battle camera, and takes them away a few frames later.
pub(super) fn warm(
    mut c: Commands,
    screen: Res<battle_screen::Screen>,
    kit: Res<Kit>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    warm: Query<(Entity, &MeshMaterial3d<StandardMaterial>), With<Warm>>,
    mut state: Local<(bool, u32)>,
) {
    if !screen.active {
        *state = (false, 0);
        return;
    }
    if !state.0 {
        state.0 = true;
        state.1 = 0;
        let at = Transform::from_translation(battle_stage::STAGE + Vec3::new(0., 0.6, 0.)).with_scale(Vec3::splat(0.001));
        let shapes = [kit.sphere.clone(), kit.cone.clone(), kit.ring.clone(), kit.cylinder.clone(), kit.slash.clone(), kit.quad.clone()];
        let mut textures: Vec<Option<Handle<Image>>> = vec![None];
        textures.extend(move_kit::PICTURES.iter().map(|(name, _)| Some(kit.picture(name))));
        for mesh in shapes {
            for texture in &textures {
                let material = materials.add(StandardMaterial {
                    base_color: Color::srgba(1., 1., 1., 0.003),
                    base_color_texture: texture.clone(),
                    unlit: true,
                    alpha_mode: AlphaMode::Add,
                    cull_mode: None,
                    double_sided: true,
                    fog_enabled: false,
                    ..default()
                });
                c.spawn((Warm, Mesh3d(mesh.clone()), MeshMaterial3d(material), at, bevy::light::NotShadowCaster, bevy::light::NotShadowReceiver));
            }
        }
    }
    state.1 += 1;
    if state.1 == 12 {
        for (e, m) in &warm {
            materials.remove(&m.0);
            c.entity(e).despawn();
        }
    }
}

/// One drawn piece of a look: its piece's number in the row, which copy or particle of it, and the material only it uses.
#[derive(Component)]
pub(super) struct LookPart {
    piece: usize,
    copy: u32,
    material: Handle<StandardMaterial>,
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

/// The user's body along the way to the target at `u` (0 to 1 of the look), `h` the part of it the hit is at (ML-15 a): out to
/// the hit, a short hold, back. A fast move (priority) is snappy going out.
fn lunge_k(u: f32, h: f32, fast: bool) -> f32 {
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
/// The target's push: nothing before the hit, a quick shove at it, settling back.
fn push_k(u: f32, h: f32) -> f32 {
    let x = (u - h) / 0.25;
    if (0. ..1.).contains(&x) { (1. - x).powi(2) * (x * 8.).min(1.) } else { 0. }
}

/// Where each side's Pokemon is away from its spot at `u` (the user, then the target), by the row's body word.
pub(super) fn body_offsets(row: &move_looks::Row, at_self: bool, user: Vec3, target: Vec3, heights: [f32; 2], u: f32) -> (Vec3, Vec3) {
    let way = Vec3::new(target.x - user.x, 0., target.z - user.z);
    let gap = way.length();
    let dir = if gap > 0.01 { way / gap } else { Vec3::ZERO };
    let h = row.hit as f32 / row.length as f32;
    if at_self {
        return (Vec3::ZERO, Vec3::ZERO);
    }
    let mine = match row.body.as_str() {
        // Striking distance by both models' sizes, a hand's breadth between them.
        "lunge" => dir * ((gap - (0.35 * heights[0] + 0.35 * heights[1] + 0.25)).max(0.) * lunge_k(u, h, row.fast)),
        "step" => dir * ((0.25 * heights[0]).clamp(0.1, 0.5) * step_k(u, h)),
        _ => Vec3::ZERO,
    };
    let pushed = matches!(row.recipe.as_str(), "strike" | "projectile" | "beam" | "burst" | "wave");
    let theirs = if pushed { dir * ((0.18 * heights[1]).clamp(0.08, 0.4) * push_k(u, h)) } else { Vec3::ZERO };
    (mine, theirs)
}

/// Makes every piece of a row as an entity (hidden until it is drawn): a mesh part and its copies, an emitter's particles.
/// has none. Returns how many.
pub(super) fn spawn_pieces(c: &mut Commands, kit: &Kit, materials: &mut Assets<StandardMaterial>, parts: &[Piece]) -> usize {
    let mut made = 0;
    for (i, piece) in parts.iter().enumerate() {
        let (count, shape_mesh, picture) = match piece {
            Piece::Mesh(m) => {
                let mesh = match m.shape {
                    Shape::Sphere => kit.sphere.clone(),
                    Shape::Cone => kit.cone.clone(),
                    Shape::Ring => kit.ring.clone(),
                    Shape::Streak | Shape::Cylinder => kit.cylinder.clone(),
                    Shape::Slash => kit.slash.clone(),
                    Shape::Glow => kit.quad.clone(),
                };
                (m.count.max(1), mesh, (m.shape == Shape::Glow).then(|| kit.picture("soft")))
            }
            Piece::Emitter(e) => {
                if e.dense && move_kit::dense_or_own(e) == move_kit::Emitting::Dense {
                    continue;
                }
                (e.count, kit.quad.clone(), Some(kit.picture(if e.picture == "type" { "soft" } else { &e.picture })))
            }
        };
        for copy in 0..count {
            let material = materials.add(StandardMaterial {
                base_color: Color::srgba(1., 1., 1., 0.),
                base_color_texture: picture.clone(),
                unlit: true,
                alpha_mode: AlphaMode::Add,
                cull_mode: None,
                double_sided: true,
                fog_enabled: false,
                ..default()
            });
            c.spawn((
                LookPart { piece: i, copy, material: material.clone() },
                Mesh3d(shape_mesh.clone()),
                MeshMaterial3d(material),
                Transform::default(),
                Visibility::Hidden,
                bevy::light::NotShadowCaster,
                bevy::light::NotShadowReceiver,
            ));
            made += 1;
        }
    }
    made
}

/// Takes every piece of a look off the stage, and its materials with it.
pub(super) fn clear_pieces(c: &mut Commands, materials: &mut Assets<StandardMaterial>, parts: &Query<(Entity, &LookPart, &mut Transform, &mut Visibility)>) {
    for (e, p, ..) in parts {
        materials.remove(&p.material);
        c.entity(e).despawn();
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    mut c: Commands,
    screen: Res<battle_screen::Screen>,
    mut director: ResMut<battle_director::Director>,
    catalog: Res<models::Catalog>,
    roots: Query<(Entity, &models::Character, &GlobalTransform)>,
    children: Query<&Children>,
    bones: Query<(&Name, &GlobalTransform)>,
    camera: Query<&GlobalTransform, With<SceneCamera>>,
    mut parts: Query<(Entity, &LookPart, &mut Transform, &mut Visibility)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    kit: Res<Kit>,
    mut live: Local<Option<u32>>,
) {
    let look = director.player.look.clone().filter(|_| screen.active);
    let row = look.as_ref().and_then(|l| move_looks::looks().row_for(&l.move_id, l.charging));
    let (Some(look), Some(row)) = (look, row) else {
        // No look: nothing of one is left, and every Pokemon stands on its spot.
        if live.take().is_some() || !parts.is_empty() {
            clear_pieces(&mut c, &mut materials, &parts);
        }
        if director.player.body != [Vec3::ZERO; 2] {
            director.player.body = [Vec3::ZERO; 2];
        }
        return;
    };
    let kit = &*kit;
    // The two Pokemon: where they are, how tall, their effect joints (read every frame from the bones).
    let target_side = if look.at_self { look.side } else { look.target };
    let mon = |side: usize| -> Mon {
        let spot = battle_stage::spot(side) + director.player.body[side];
        let found = roots.iter().find(|(_, ch, _)| ch.ready && ch.battle_side() == Some(side));
        let Some((entity, ch, at)) = found else { return Mon { feet: spot, height: 0.7, joints: HashMap::new() } };
        let mut joints = HashMap::new();
        for bone in children.iter_descendants(entity) {
            if let Ok((name, g)) = bones.get(bone) {
                if name.as_str().starts_with("Eff") {
                    joints.insert(name.to_string(), g.translation());
                }
            }
        }
        Mon { feet: at.translation(), height: catalog.height(&ch.key).max(0.2), joints }
    };
    let (user, target) = (mon(look.side), if target_side == look.side { mon(look.side) } else { mon(target_side) });
    // A new look: the last one's pieces go, this one's are made.
    if *live != Some(look.serial) {
        clear_pieces(&mut c, &mut materials, &parts);
        *live = Some(look.serial);
        spawn_pieces(&mut c, kit, &mut materials, &row.parts);
    }
    // The bodies (ML-15 a): the user's own way to the target and back, the target's push, and nothing else (FireRed's screen tasks are step L4's).
    let u = (look.t / look.length).clamp(0., 1.);
    let spots = [battle_stage::spot(look.side), battle_stage::spot(target_side)];
    let (mine, theirs) = body_offsets(&row, look.at_self, spots[0], spots[1], [user.height, target.height], u);
    let mut body = [Vec3::ZERO; 2];
    body[look.side] += mine;
    if target_side != look.side {
        body[target_side] += theirs;
    }
    if director.player.body != body {
        director.player.body = body;
    }
    // The pieces.
    let place_of = |text: &str| -> Option<Vec3> {
        let a = move_looks::anchor(text)?;
        let m = if a.user { &user } else { &target };
        Some(m.at(&a.joint))
    };
    let (start, end) = (place_of(&row.start).unwrap_or(user.feet), place_of(&row.end).unwrap_or(target.feet));
    let ramp = move_looks::type_ramp(&row.kind);
    let tint = ramp[1];
    let facing = camera.iter().next().map_or(Quat::IDENTITY, |g| g.compute_transform().rotation);
    // Sizes follow the larger of the two models (a WEEDLE's shot beside an ONIX is still seen), each piece measured on its own
    // model but never under half the larger one's height.
    let larger = user.height.max(target.height);
    let eye = camera.iter().next().map_or(Vec3::ZERO, |g| g.translation());
    // The floor of a part's size: never under about one and a half hundredths of the frame's height on screen (the frame is
    // 2 tan(21 degrees) of the distance high at the battle's camera), so a small part is seen in the wide frame.
    let floor = |p: Vec3| FLOOR_OF_FRAME * FRAME_PER_DISTANCE * (p - eye).length() * 0.5;
    let height_of = |side: Side| (if side == Side::User { user.height } else { target.height }).max(0.5 * larger);
    let at = |p: Place| if p == Place::Start { start } else { end };
    let secs = row.length_secs();
    for (_, lp, mut tr, mut vis) in &mut parts {
        let Some(piece) = row.parts.get(lp.piece) else { continue };
        match piece {
            Piece::Emitter(e) => {
                let height = height_of(e.on);
                let (from, to) = (at(e.from), at(e.to));
                let origin = |p: f32| move_kit::path_point(e.path, e.bend, from, to, p);
                let scene = move_kit::Scene { origin: &origin, way: to - from, height, secs, dir: f32::from(row.dir), serial: look.serial, piece: lp.piece as u32 };
                let Some(pt) = move_kit::particle(e, lp.copy, u, &scene) else {
                    *vis = Visibility::Hidden;
                    continue;
                };
                // Its colour along the ramp by age; its picture's sheet frame by age.
                let rgb = move_kit::ramp_colour(&ramp, pt.age, e.white);
                if let Some(m) = materials.get_mut(&lp.material) {
                    m.base_color = Color::srgba(rgb[0], rgb[1], rgb[2], pt.alpha);
                    let name = if e.picture == "type" { move_looks::type_picture(&row.kind) } else { e.picture.as_str() };
                    let frames = move_kit::PICTURES.iter().find(|(n, _)| *n == name).map_or(1, |(_, f)| *f);
                    m.base_color_texture = Some(kit.picture(name));
                    m.uv_transform = bevy::math::Affine2::from_scale_angle_translation(Vec2::new(1. / frames as f32, 1.), 0., Vec2::new((pt.frame.min(frames - 1)) as f32 / frames as f32, 0.));
                }
                *tr = Transform::from_translation(pt.pos).with_rotation(facing).with_scale(Vec3::splat(2. * pt.radius.max(floor(pt.pos))));
                *vis = Visibility::Inherited;
            }
            Piece::Mesh(part) => {
                let delay = lp.copy as f32 * part.lag;
                let (s, e) = (part.t0 + delay, (part.t1 + delay).min(1.));
                if u < s || u > e || e - s < 0.02 {
                    *vis = Visibility::Hidden;
                    continue;
                }
                draw_mesh(part, lp, (u - s) / (e - s), &row, (start, end), (user.feet, larger, height_of(part.on)), &floor, tint, facing, &mut materials, &mut tr, &mut vis);
            }
        }
    }
}

/// One mesh part at `w` (0 to 1 of its own life).
#[allow(clippy::too_many_arguments)]
fn draw_mesh(
    part: &Part,
    lp: &LookPart,
    w: f32,
    row: &move_looks::Row,
    (start, end): (Vec3, Vec3),
    (user_feet, larger, height): (Vec3, f32, f32),
    floor: &dyn Fn(Vec3) -> f32,
    tint: [f32; 3],
    facing: Quat,
    materials: &mut Assets<StandardMaterial>,
    tr: &mut Transform,
    vis: &mut Visibility,
) {
    let at = |p: Place| if p == Place::Start { start } else { end };
    let (from, to) = (at(part.from), at(part.to));
    let reach = to - from;
    let wanted = part.r * height * (part.grow[0] + (part.grow[1] - part.grow[0]) * w);
    let r = wanted.max(floor(from.lerp(to, w))).clamp(0.02 * larger.max(0.5), 1.8);
    // Colour and opacity.
    let alpha = if part.pulse { part.alpha[0].max(part.alpha[1]) * (std::f32::consts::PI * w).sin() } else { part.alpha[0] + (part.alpha[1] - part.alpha[0]) * w };
    let k = part.white.clamp(0., 1.);
    let colour = Color::srgba(tint[0] + (1. - tint[0]) * k, tint[1] + (1. - tint[1]) * k, tint[2] + (1. - tint[2]) * k, alpha.clamp(0., 1.));
    if let Some(m) = materials.get_mut(&lp.material) {
        m.base_color = colour;
    }
    // Where: along the mover's path, round a circle for copies, rising.
    let mut p = move_kit::path_point(part.path, part.bend, from, to, w);
    if part.spread > 0. && part.count > 1 {
        let a = lp.copy as f32 / part.count as f32 * std::f32::consts::TAU;
        p += Vec3::new(a.cos(), 0., a.sin()) * part.spread * height;
    }
    p.y += part.lift * f32::from(row.dir) * height * w;
    if part.plane == Plane::Ground {
        p.y = user_feet.y + 0.04 + part.lift * f32::from(row.dir) * height * w;
    }
    let way = if reach.length() > 0.01 { reach.normalize() } else { Vec3::Y };
    *tr = match part.shape {
        Shape::Sphere => Transform::from_translation(p).with_scale(Vec3::splat(r)),
        Shape::Glow => Transform::from_translation(p).with_rotation(facing).with_scale(Vec3::splat(2. * r)),
        Shape::Slash => Transform::from_translation(p).with_rotation(facing * Quat::from_rotation_z(0.6)).with_scale(Vec3::splat(2. * r)),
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
    *vis = Visibility::Inherited;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(body: &str, fast: bool) -> move_looks::Row {
        let mut r = move_looks::looks().row("MOVE_TACKLE").unwrap().clone();
        r.body = body.into();
        r.fast = fast;
        r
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
mod spawn_tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    /// The real path of a look's pieces: a row's parts are spawned (a mesh and its copies, every particle of an emitter) and are all gone when the look ends, or is cut off, with their materials; and the next look starts from nothing.
    #[test]
    fn a_rows_pieces_are_spawned_and_gone_when_the_look_ends_or_is_cut() {
        let mut world = bevy::ecs::world::World::new();
        world.insert_resource(Assets::<Mesh>::default());
        world.insert_resource(Assets::<StandardMaterial>::default());
        world.insert_resource(Assets::<Image>::default());
        for id in ["MOVE_TACKLE", "MOVE_EMBER", "MOVE_HYPER_BEAM", "MOVE_CONFUSION", "MOVE_GROWL", "MOVE_SWORDS_DANCE", "MOVE_SLEEP_POWDER", "MOVE_HARDEN"] {
            let row = move_looks::looks().row(id).unwrap().clone();
            let want: usize = row.parts.iter().map(|p| match p { Piece::Mesh(m) => m.count.max(1) as usize, Piece::Emitter(e) => e.count as usize }).sum();
            let made = world
                .run_system_once(move |mut c: Commands, mut meshes: ResMut<Assets<Mesh>>, mut images: ResMut<Assets<Image>>, mut mats: ResMut<Assets<StandardMaterial>>| {
                    let kit = Kit::new(&mut meshes, &mut images);
                    spawn_pieces(&mut c, &kit, &mut mats, &row.parts)
                })
                .unwrap();
            assert_eq!(made, want, "{id}");
            assert_eq!(world.query::<&LookPart>().iter(&world).count(), want, "{id}");
            assert_eq!(world.resource::<Assets<StandardMaterial>>().len(), want, "{id}: one material each");
            // The look ends (or is cut): nothing is left, the materials neither.
            world
                .run_system_once(|mut c: Commands, mut mats: ResMut<Assets<StandardMaterial>>, parts: Query<(Entity, &LookPart, &mut Transform, &mut Visibility)>| clear_pieces(&mut c, &mut mats, &parts))
                .unwrap();
            assert_eq!(world.query::<&LookPart>().iter(&world).count(), 0, "{id}");
            assert_eq!(world.resource::<Assets<StandardMaterial>>().len(), 0, "{id}");
        }
    }
}
