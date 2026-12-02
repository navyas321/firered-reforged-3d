//! 0.11.0 "a look for every move", step L1 (ML-5, ML-8, ML-15): draws the move the director is playing (battle_director's
//! `MoveLook` beat) from its row (move_looks.rs) and its recipe's parts, with the game's own plain shapes: spheres, cones,
//! rings, streaks and soft pictures that face the camera; additive, never lit, coloured by the move's type (the one table of
//! eighteen, move_looks::type_colour). A part leaves the user's joint and arrives at the target's, both read from the models'
//! bones EVERY frame (the pattern the ball uses for the trainer's hand), sized by the models' real heights. The user's own
//! body moves with it (ML-15 a: a move that touches carries the user to the target and back, a physical move that does not
//! takes a step) and the target is pushed back a little at the hit: that is `Player::body`, which the models add to the spots
//! and which is exactly zero outside a look. Nothing here outlives the look: every part is despawned the frame the look ends,
//! or the battle does.
use super::*;
use super::{battle_director, battle_screen, battle_stage, models};
use bevy::asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use firered_native_prototype::move_looks::{self, Place, Plane, Shape, Side};
use std::collections::HashMap;

/// One drawn piece of a look: its recipe's part, which copy of it, and the material only it uses.
#[derive(Component)]
pub(super) struct LookPart {
    part: usize,
    copy: u32,
    material: Handle<StandardMaterial>,
}

/// The shared shapes, made once.
pub(super) struct Kit {
    sphere: Handle<Mesh>,
    cone: Handle<Mesh>,
    ring: Handle<Mesh>,
    streak: Handle<Mesh>,
    quad: Handle<Mesh>,
    soft: Handle<Image>,
}

/// A soft round picture: white, clear at the edge, for the glows that face the camera.
fn soft_picture() -> Image {
    const N: usize = 64;
    let mut px = Vec::with_capacity(N * N * 4);
    for y in 0..N {
        for x in 0..N {
            let (dx, dy) = ((x as f32 + 0.5) / N as f32 * 2. - 1., (y as f32 + 0.5) / N as f32 * 2. - 1.);
            let d = (dx * dx + dy * dy).sqrt().min(1.);
            let a = (1. - d).powi(2);
            px.extend_from_slice(&[255, 255, 255, (a * 255.) as u8]);
        }
    }
    Image::new(Extent3d { width: N as u32, height: N as u32, depth_or_array_layers: 1 }, TextureDimension::D2, px, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default())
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
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut kit: Local<Option<Kit>>,
    mut live: Local<Option<u32>>,
) {
    let look = director.player.look.clone().filter(|_| screen.active);
    let row = look.as_ref().and_then(|l| move_looks::looks().row_for(&l.move_id, l.charging));
    let (Some(look), Some(row)) = (look, row) else {
        // No look: nothing of one is left, and every Pokemon stands on its spot.
        if live.take().is_some() || !parts.is_empty() {
            for (e, p, ..) in &parts {
                materials.remove(&p.material);
                c.entity(e).despawn();
            }
        }
        if director.player.body != [Vec3::ZERO; 2] {
            director.player.body = [Vec3::ZERO; 2];
        }
        return;
    };
    let looks = move_looks::looks();
    let recipe = &looks.recipes[&row.recipe];
    let kit = kit.get_or_insert_with(|| Kit {
        sphere: meshes.add(Sphere::new(1.).mesh().uv(24, 12)),
        cone: meshes.add(Cone::new(0.5, 1.)),
        ring: meshes.add(Annulus::new(0.82, 1.)),
        streak: meshes.add(Cylinder::new(1., 1.)),
        quad: meshes.add(Rectangle::new(1., 1.)),
        soft: images.add(soft_picture()),
    });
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
    // A new look: the last one's parts go, this one's are made.
    if *live != Some(look.serial) {
        for (e, p, ..) in &parts {
            materials.remove(&p.material);
            c.entity(e).despawn();
        }
        *live = Some(look.serial);
        for (i, part) in recipe.parts.iter().enumerate() {
            for copy in 0..part.count.max(1) {
                let soft = (part.shape == Shape::Glow).then(|| kit.soft.clone());
                let material = materials.add(StandardMaterial {
                    base_color: Color::srgba(1., 1., 1., 0.),
                    base_color_texture: soft,
                    unlit: true,
                    alpha_mode: AlphaMode::Add,
                    cull_mode: None,
                    double_sided: true,
                    fog_enabled: false,
                    ..default()
                });
                let mesh = match part.shape {
                    Shape::Sphere => kit.sphere.clone(),
                    Shape::Cone => kit.cone.clone(),
                    Shape::Ring => kit.ring.clone(),
                    Shape::Streak => kit.streak.clone(),
                    Shape::Glow => kit.quad.clone(),
                };
                c.spawn((LookPart { part: i, copy, material: material.clone() }, Mesh3d(mesh), MeshMaterial3d(material), Transform::default(), Visibility::Hidden));
            }
        }
    }
    // The bodies (ML-15 a): the user's own way to the target and back, the target's push.
    let u = (look.t / look.row_length.max(0.01)).clamp(0., 1.);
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
    // The parts.
    let place_of = |text: &str| -> Option<Vec3> {
        let a = move_looks::anchor(text)?;
        let m = if a.user { &user } else { &target };
        Some(m.at(&a.joint))
    };
    let (start, end) = (place_of(&row.start).unwrap_or(user.feet), place_of(&row.end).unwrap_or(target.feet));
    let size = looks.sizes.get(&row.size).copied().unwrap_or(1.);
    let tint = move_looks::type_colour(&row.kind);
    let facing = camera.iter().next().map_or(Quat::IDENTITY, |g| g.compute_transform().rotation);
    for (_, lp, mut tr, mut vis) in &mut parts {
        let Some(part) = recipe.parts.get(lp.part) else { continue };
        let delay = lp.copy as f32 * part.lag;
        let (s, e) = (part.t0 + delay, (part.t1 + delay).min(1.));
        if u < s || u > e || e - s < 0.02 {
            *vis = Visibility::Hidden;
            continue;
        }
        let w = (u - s) / (e - s);
        let at = |p: Place| if p == Place::Start { start } else { end };
        let (from, to) = (at(part.from), at(part.to));
        let reach = to - from;
        let height = if part.on == Side::User { user.height } else { target.height };
        let r = (part.r * height * size * (part.grow[0] + (part.grow[1] - part.grow[0]) * w)).clamp(0.03, 1.8);
        // Colour and opacity.
        let alpha = if part.pulse { part.alpha[0].max(part.alpha[1]) * (std::f32::consts::PI * w).sin() } else { part.alpha[0] + (part.alpha[1] - part.alpha[0]) * w };
        let k = part.white.clamp(0., 1.);
        let colour = Color::srgba(tint[0] + (1. - tint[0]) * k, tint[1] + (1. - tint[1]) * k, tint[2] + (1. - tint[2]) * k, alpha.clamp(0., 1.));
        if let Some(m) = materials.get_mut(&lp.material) {
            m.base_color = colour;
        }
        // Where: along the way from the start to the end (a thrown thing in an arc), round a circle for copies, rising.
        let mut p = from.lerp(to, w);
        if row.body == "step" && reach.length() > 0.01 {
            p.y += (std::f32::consts::PI * w).sin() * 0.15 * reach.length();
        }
        if part.spread > 0. && part.count > 1 {
            let a = lp.copy as f32 / part.count as f32 * std::f32::consts::TAU;
            p += Vec3::new(a.cos(), 0., a.sin()) * part.spread * height;
        }
        p.y += part.lift * f32::from(row.dir) * height * w;
        if part.plane == Plane::Ground {
            p.y = user.feet.y + 0.04 + part.lift * f32::from(row.dir) * height * w;
        }
        let way = if reach.length() > 0.01 { reach.normalize() } else { Vec3::Y };
        *tr = match part.shape {
            Shape::Sphere => Transform::from_translation(p).with_scale(Vec3::splat(r)),
            Shape::Glow => Transform::from_translation(p).with_rotation(facing).with_scale(Vec3::splat(2. * r)),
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
            Shape::Streak => {
                // The head runs from the start to the end; its tail follows `tail` of the way behind.
                let head = from.lerp(to, w);
                let tail = from.lerp(to, (w - part.tail).max(0.));
                let span = head - tail;
                let len = span.length().max(0.02);
                let dir = if span.length() > 0.001 { span / len } else { way };
                Transform::from_translation((head + tail) * 0.5).with_rotation(Quat::from_rotation_arc(Vec3::Y, dir)).with_scale(Vec3::new(r, len, r))
            }
        };
        *vis = Visibility::Inherited;
    }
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
