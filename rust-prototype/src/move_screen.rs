//! 0.11.0 step L4 (ML-7, ML-12, ML-13, ML-15), the game's half: FireRed's own screen tasks play in the move's look, each as our own 3D
//! thing (move_tasks.rs says which). This is the one player: every frame of a look it asks move_tasks.rs what the tasks show at the
//! look's own clock (the clock the move's sounds use: `Look::t`, 60 a second), by the turn the engine's event carries, and puts it
//! on the stage:
//!   * the two models' poses (`Player::mon_pose`, which models.rs adds to their spots): shake, sway, squash and stretch, turn, lunge,
//!     dip, ellipse, and a Pokemon that really leaves and returns (FLY up, DIG down, TELEPORT);
//!   * a tint of the whole view: a quad just in front of the camera, in the 3D scene, so the battle's text and buttons stay above it
//!     (colour washes, flashes, inverts); and a colour wash on one battler (that model's own materials, cloned for the look and put
//!     back exactly when it ends);
//!   * the stage's ground (the `StagePart` entities) and, only where FireRed shakes the whole screen, the camera (battle_stage.rs);
//!   * a type-coloured backdrop behind the two models with stripes that slide;
//!   * a status condition's own row (burn, poison ...), played by the same code on the afflicted Pokemon.
//! Nothing outlives the look: with no look every pose is `Pose::REST` again, every tint, shake and backdrop is gone, the ground is
//! on its place. A user whose charge turn took it off the stage stays gone until its release turn has played (`held_gone`, from the
//! engine's own word about who is away; a look that played to its end with its user hidden bridges the text lines until that word).
use super::*;
use super::{battle_director, battle_screen, battle_stage, letsgo_material, models};
use firered_native_prototype::{move_looks, move_tasks};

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
/// How far in front of the camera the tint quad is (metres): in front of everything on the stage, which is never that close.
const TINT_DISTANCE: f32 = 0.3;

#[derive(Default)]
pub(super) struct Last {
    serial: Option<u32>,
    status_serial: Option<u32>,
    side: usize,
    charging: bool,
    ends_hidden: bool,
    backdrop_key: Option<(move_tasks::Backdrop, Vec3, Quat)>,
    tint_key: Option<([f32; 4], Vec3, Quat)>,
    ground_key: Option<[f32; 3]>,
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

/// One frame of the screen tasks on the director's player: what the look shows now goes to the player's poses and screen fx (and the
/// kinds it plays are counted when it begins); with no look everything is at rest again. A look that played to its end with its
/// user hidden (a charge turn) holds the user gone until the engine says it is back. Returns what to put on the stage this frame.
/// This is the whole rule of the restore (the system below only draws it), so a test drives it through the real beats.
pub(super) fn drive(player: &mut battle_director::Player, active: bool, heights: [f32; move_tasks::SIDES], m: Measure, last: &mut Last) -> move_tasks::Out {
    let look = player.look.clone().filter(|l| active && l.delay <= 0.);
    let status = player.status_look.clone().filter(|_| active);
    let rest_out = |player: &mut battle_director::Player| {
        let held = player.held_gone;
        let rest = held.map(|h| if h { move_tasks::Pose::GONE } else { move_tasks::Pose::REST });
        player.mon_pose = rest;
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
        let Some(st) = status else { return rest_out(player) };
        // A status condition's row: the same drawing on the one afflicted Pokemon.
        let ctx = ctx_for(st.side, st.side, heights, m);
        if last.status_serial != Some(st.serial) {
            for (kind, n) in move_tasks::kind_counts(st.key, 0) {
                *player.tasks_played.entry(kind).or_default() += n;
            }
            player.tasks_inexact += move_tasks::inexact_count(st.key, 0);
            player.tasks_not_ours += move_tasks::not_ours_count(st.key, 0);
            last.status_serial = Some(st.serial);
        }
        let mut out = move_tasks::evaluate(st.key, 0, &ctx, st.t * move_tasks::FRAMES_PER_SEC, false, st.length * move_tasks::FRAMES_PER_SEC);
        for side in 0..move_tasks::SIDES {
            if player.held_gone[side] {
                out.pose[side] = move_tasks::Pose::GONE;
            }
        }
        player.mon_pose = out.pose;
        player.screen_fx = battle_director::ScreenFx { tint: out.tint, battler_tint: out.battler_tint, camera: out.camera, ground: out.ground, backdrop: out.backdrop, stripe: None };
        return out;
    };
    let target_side = if look.at_self { look.side } else { look.target };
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
    player.mon_pose = out.pose;
    // A stat change's look is stripes over its Pokemon (FireRed's own: `move_looks::stat_stripe_of`), blended as FireRed blends them.
    let stripe = move_looks::stat_stripe_of(&look.move_id).map(|stripe| {
        let (alpha, scroll_px) = move_looks::stat_stripe_at(&stripe, look.t * move_tasks::FRAMES_PER_SEC);
        battle_director::Stripe { side: look.side, stripe, alpha, scroll_px }
    });
    player.screen_fx = battle_director::ScreenFx { tint: out.tint, battler_tint: out.battler_tint, camera: out.camera, ground: out.ground, backdrop: out.backdrop, stripe };
    out
}

#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    mut c: Commands,
    screen: Res<battle_screen::Screen>,
    mut director: ResMut<battle_director::Director>,
    catalog: Res<models::Catalog>,
    roots: Query<&models::Character>,
    camera: Query<(&Transform, &Projection), With<SceneCamera>>,
    stage: Res<battle_stage::StageState>,
    mut tint: Query<(Entity, &mut Transform, &MeshMaterial3d<StandardMaterial>, &mut Visibility), (With<TintQuad>, Without<battle_stage::StagePart>, Without<Backdrop>)>,
    mut ground: Query<&mut Transform, (With<battle_stage::StagePart>, Without<Backdrop>, Without<TintQuad>)>,
    backdrop: Query<(Entity, &Backdrop, &MeshMaterial3d<StandardMaterial>), Without<battle_stage::StagePart>>,
    mut backdrop_t: Query<&mut Transform, (With<Backdrop>, Without<battle_stage::StagePart>, Without<TintQuad>)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut last: Local<Last>,
) {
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
    let out = drive(&mut director.player, screen.active, [height(0), height(1), height(2), height(3)], measure, &mut last);
    // The tint of the whole view.
    let want = if out.tint[3] > 0.002 { Some(out.tint) } else { None };
    // BC-23: this frame's pose (the Transform the camera wrote), not last frame's propagated one.
    let cam_pose = cam.map(|(g, _)| (g.translation, g.rotation));
    if tint.is_empty() && want.is_some() {
        let quad = meshes.add(Rectangle::new(1., 1.));
        let material = materials.add(StandardMaterial { base_color: Color::srgba(1., 1., 1., 0.), unlit: true, alpha_mode: AlphaMode::Blend, cull_mode: None, double_sided: true, fog_enabled: false, ..default() });
        c.spawn((TintQuad, Mesh3d(quad), MeshMaterial3d(material), Transform::default(), Visibility::Hidden));
    }
    for (_, mut t, m, mut vis) in &mut tint {
        match (want, cam_pose) {
            (Some(w), Some((pos, rot))) => {
                if last.tint_key != Some((w, pos, rot)) {
                    last.tint_key = Some((w, pos, rot));
                    // Big enough to fill any view from that close.
                    *t = Transform::from_translation(pos + rot * (Vec3::NEG_Z * TINT_DISTANCE)).with_rotation(rot).with_scale(Vec3::new(6., 6., 1.));
                    if let Some(mat) = materials.get_mut(&m.0) {
                        mat.base_color = Color::srgba(w[0], w[1], w[2], w[3]);
                    }
                }
                if *vis != Visibility::Visible {
                    *vis = Visibility::Visible;
                }
            }
            _ => {
                last.tint_key = None;
                if *vis != Visibility::Hidden {
                    *vis = Visibility::Hidden;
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
        let quad = meshes.add(Rectangle::new(1., 1.));
        for index in 0..=STRIPES {
            let material = materials.add(StandardMaterial { base_color: Color::srgba(1., 1., 1., 0.), unlit: true, alpha_mode: AlphaMode::Blend, cull_mode: None, double_sided: true, fog_enabled: false, ..default() });
            c.spawn((Backdrop { index }, Mesh3d(quad.clone()), MeshMaterial3d(material), Transform::default()));
        }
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

fn washed(c: [f32; 4], base: Color) -> (Color, LinearRgba) {
    let b = base.to_linear();
    let a = c[3].clamp(0., 1.);
    let tint = Color::srgb(c[0], c[1], c[2]).to_linear();
    let mix = |x: f32, y: f32| x + (y - x) * a;
    (
        Color::LinearRgba(LinearRgba::new(mix(b.red, tint.red), mix(b.green, tint.green), mix(b.blue, tint.blue), b.alpha)),
        LinearRgba::new(tint.red * a, tint.green * a, tint.blue * a, 1.),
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
    mut state: Local<[[f32; 4]; move_tasks::SIDES]>,
) {
    let want = if screen.active { director.player.screen_fx.battler_tint } else { [[0.; 4]; move_tasks::SIDES] };
    if want == *state {
        return;
    }
    *state = want;
    for (root, ch) in &roots {
        let Some(side) = ch.battle_side() else { continue };
        let w = want[side];
        let mut stack = vec![root];
        while let Some(e) = stack.pop() {
            if let Ok(kids) = children.get(e) {
                stack.extend(kids.iter());
            }
            if w[3] > 0.002 {
                if let Ok((m, had)) = standard.get(e) {
                    match had.and_then(|h| h.standard.as_ref()) {
                        Some((_, copy)) => {
                            let original = had.and_then(|h| h.standard.as_ref()).map(|(o, _)| o.clone());
                            if let (Some(original), Some(mat)) = (original.and_then(|o| std_assets.get(&o).map(|o| (o.base_color, o.emissive))), std_assets.get_mut(copy)) {
                                let (col, em) = washed(w, original.0);
                                mat.base_color = col;
                                mat.emissive = LinearRgba::new(original.1.red + em.red, original.1.green + em.green, original.1.blue + em.blue, 1.);
                            }
                        }
                        None => {
                            let Some(src) = std_assets.get(&m.0).cloned() else { continue };
                            let (col, em) = washed(w, src.base_color);
                            let mut copy = src.clone();
                            copy.base_color = col;
                            copy.emissive = LinearRgba::new(src.emissive.red + em.red, src.emissive.green + em.green, src.emissive.blue + em.blue, 1.);
                            let copy = std_assets.add(copy);
                            c.entity(e).insert((Washed { standard: Some((m.0.clone(), copy.clone())), field: None }, MeshMaterial3d(copy)));
                        }
                    }
                }
                if let Ok((m, had)) = field.get(e) {
                    match had.and_then(|h| h.field.as_ref()) {
                        Some((original, copy)) => {
                            let src = field_assets.get(original).map(|o| (o.base.base_color, o.base.emissive));
                            if let (Some(src), Some(mat)) = (src, field_assets.get_mut(copy)) {
                                let (col, em) = washed(w, src.0);
                                mat.base.base_color = col;
                                mat.base.emissive = LinearRgba::new(src.1.red + em.red, src.1.green + em.green, src.1.blue + em.blue, 1.);
                            }
                        }
                        None => {
                            let Some(src) = field_assets.get(&m.0).cloned() else { continue };
                            let (col, em) = washed(w, src.base.base_color);
                            let mut copy = src.clone();
                            copy.base.base_color = col;
                            copy.base.emissive = LinearRgba::new(src.base.emissive.red + em.red, src.base.emissive.green + em.green, src.base.emissive.blue + em.blue, 1.);
                            let copy = field_assets.add(copy);
                            c.entity(e).insert((Washed { standard: None, field: Some((m.0.clone(), copy.clone())) }, MeshMaterial3d(copy)));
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
                    c.entity(e).insert((Striped { original: m.0.clone(), copy: copy.clone() }, MeshMaterial3d(copy)));
                }
                (None, Some(h)) => {
                    c.entity(e).insert(MeshMaterial3d(h.original.clone()));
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
        c.entity(e).insert(MeshMaterial3d(orig.clone()));
        std_assets.remove(copy);
    }
    if let Some((orig, copy)) = &w.field {
        c.entity(e).insert(MeshMaterial3d(orig.clone()));
        field_assets.remove(copy);
    }
    c.entity(e).remove::<Washed>();
}

#[cfg(test)]
mod tests {
    use super::*;
    use battle_director::{Beat, Player};
    use firered_native_prototype::show::{AttackClass, ShowEvent};

    fn m() -> Measure {
        let l = battle_stage::Layout::SINGLE;
        Measure { ground_px: 0.02, view_px: 0.02, spots: [l.battler(0), l.battler(1), l.battler(0), l.battler(1)] }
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
}
