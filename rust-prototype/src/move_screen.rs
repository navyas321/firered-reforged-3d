//! 0.11.0 step L4 (ML-7, ML-12, ML-13, ML-15), the game's half: FireRed's own screen tasks play in the move's look, each as our own 3D
//! thing (move_tasks.rs says which). This is the one player: every frame of a look it asks move_tasks.rs what the tasks show at the
//! look's own clock (the clock the move's sounds use: `Look::t`, 60 a second), by the turn the engine's event carries, and puts it
//! on the stage:
//!   * the two models' poses (`Player::pose`, which models.rs adds to their spots): shake, sway, squash and stretch, turn, lunge,
//!     dip, ellipse, and a Pokemon that really leaves and returns (FLY up, DIG down, TELEPORT);
//!   * a full-window tint (`Tint`, a node over the scene as the battle start's own full-window pieces are) for colour washes,
//!     flashes and inverts;
//!   * the stage's ground (the `StagePart` entities) and, only where FireRed shakes the whole screen, the camera (battle_stage.rs);
//!   * a type-coloured backdrop behind the two models with stripes that slide.
//! Nothing outlives the look: with no look every pose is `Pose::REST` again, every tint, shake and backdrop is gone, the ground is
//! on its place. A side whose charge turn took it off the stage stays gone until its release turn has played (`held_gone`), and is
//! shown again by rule when the battle ends, it faints or it is switched (battle_director.rs clears the hold).
use super::*;
use super::{battle_director, battle_screen, battle_stage, models};
use firered_native_prototype::move_tasks;

/// The full-window tint node (spawned with the director's black one).
#[derive(Component)]
pub(super) struct Tint;

/// A piece of the backdrop: the veil (index 0) or one of its stripes.
#[derive(Component)]
pub(super) struct Backdrop {
    index: usize,
}

const STRIPES: usize = 9;
const NODE_Z: i32 = 240;

pub(super) fn spawn_tint(c: &mut Commands) {
    c.spawn((
        Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() },
        BackgroundColor(Color::NONE),
        GlobalZIndex(NODE_Z),
        bevy::ui::FocusPolicy::Pass,
        Tint,
    ));
}

#[derive(Default)]
pub(super) struct Last {
    serial: Option<u32>,
    side: usize,
    charging: bool,
    ends_hidden: bool,
}

/// One frame of the screen tasks on the director's player: what the look shows now goes to the player's poses and screen fx (and the
/// kinds it plays are counted when it begins); with no look everything is at rest again, and a charge turn that took its user off
/// the stage and played to its end holds it gone until the release turn has played. Returns what to put on the stage this frame.
/// This is the whole rule of the restore (the system below only draws it), so a test drives it through the real beats.
pub(super) fn drive(player: &mut battle_director::Player, active: bool, heights: [f32; 2], last: &mut Last) -> move_tasks::Out {
    let look = player.look.clone().filter(|_| active);
    let Some(look) = look else {
        // The look that just ended decides whether its user stays gone (a charge turn that took it away); only a look that played
        // to its end does: one cut short (the battle was begun again) leaves nothing.
        if let Some(serial) = last.serial.take() {
            if player.look_serial == serial {
                player.held_gone[last.side] = last.charging && last.ends_hidden;
            }
        }
        let held = player.held_gone;
        let rest = [if held[0] { move_tasks::Pose::GONE } else { move_tasks::Pose::REST }, if held[1] { move_tasks::Pose::GONE } else { move_tasks::Pose::REST }];
        player.mon_pose = rest;
        player.screen_fx = battle_director::ScreenFx::default();
        return move_tasks::Out { pose: rest, ..move_tasks::Out::REST };
    };
    let target_side = if look.at_self { look.side } else { look.target };
    let toward = |side: usize| -> [f32; 3] {
        let way = battle_stage::spot(1 - side) - battle_stage::spot(side);
        let d = Vec3::new(way.x, 0., way.z).normalize_or_zero();
        [d.x, d.y, d.z]
    };
    let ctx = move_tasks::Ctx { attacker: look.side, target: target_side, heights, toward: [toward(0), toward(1)] };
    let turn = move_tasks::turn_index(&look.move_id, look.turn);
    if last.serial != Some(look.serial) {
        for (kind, n) in move_tasks::kind_counts(&look.move_id, turn) {
            *player.tasks_played.entry(kind).or_default() += n;
        }
        player.tasks_inexact += move_tasks::inexact_count(&look.move_id, turn);
        last.serial = Some(look.serial);
    }
    last.side = look.side;
    last.charging = look.charging;
    last.ends_hidden = move_tasks::ends_hidden(&look.move_id, turn, &ctx);
    let held = player.held_gone[look.side];
    let mut out = move_tasks::evaluate(&look.move_id, turn, &ctx, look.t * move_tasks::FRAMES_PER_SEC, held, look.length * move_tasks::FRAMES_PER_SEC);
    // The other side, if its own charge took it away, is still gone while this look plays.
    if player.held_gone[1 - look.side] {
        out.pose[1 - look.side] = move_tasks::Pose::GONE;
    }
    player.mon_pose = out.pose;
    player.screen_fx = battle_director::ScreenFx { tint: out.tint, camera: out.camera, ground: out.ground, backdrop: out.backdrop };
    out
}

#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    mut c: Commands,
    screen: Res<battle_screen::Screen>,
    mut director: ResMut<battle_director::Director>,
    catalog: Res<models::Catalog>,
    roots: Query<(&models::Character, &GlobalTransform)>,
    camera: Query<&GlobalTransform, With<SceneCamera>>,
    mut tint: Query<&mut BackgroundColor, With<Tint>>,
    mut ground: Query<&mut Transform, (With<battle_stage::StagePart>, Without<Backdrop>)>,
    backdrop: Query<(Entity, &Backdrop, &MeshMaterial3d<StandardMaterial>), Without<battle_stage::StagePart>>,
    mut backdrop_t: Query<&mut Transform, (With<Backdrop>, Without<battle_stage::StagePart>)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut last: Local<Last>,
) {
    let height = |side: usize| -> f32 {
        roots.iter().find(|(ch, _)| ch.ready && ch.battle_side() == Some(side)).map_or(0.7, |(ch, _)| catalog.height(&ch.key).max(0.2))
    };
    let out = drive(&mut director.player, screen.active, [height(0), height(1)], &mut last);
    for mut bg in &mut tint {
        let want = if out.tint[3] > 0.002 { Color::srgba(out.tint[0], out.tint[1], out.tint[2], out.tint[3]) } else { Color::NONE };
        if bg.0 != want {
            bg.0 = want;
        }
    }
    for mut t in &mut ground {
        let want = battle_stage::STAGE + Vec3::from(out.ground);
        if t.translation != want {
            t.translation = want;
        }
    }
    // The backdrop: a veil behind the two models and stripes that slide across it, placed from the camera so it is behind them from
    // wherever the camera looks.
    let Some(b) = out.backdrop else {
        for (e, _, m) in &backdrop {
            materials.remove(&m.0);
            c.entity(e).despawn();
        }
        return;
    };
    let Some(cam) = camera.iter().next() else { return };
    let (cam_pos, forward) = (cam.translation(), cam.forward().as_vec3());
    let far = [0usize, 1].iter().map(|s| (battle_stage::spot(*s) - cam_pos).dot(forward)).fold(0., f32::max) + 3.5;
    let rotation = cam.compute_transform().rotation;
    let right = rotation * Vec3::X;
    if backdrop.is_empty() {
        let quad = meshes.add(Rectangle::new(1., 1.));
        for index in 0..=STRIPES {
            let material = materials.add(StandardMaterial { base_color: Color::srgba(1., 1., 1., 0.), unlit: true, alpha_mode: AlphaMode::Blend, cull_mode: None, double_sided: true, fog_enabled: false, ..default() });
            c.spawn((Backdrop { index }, Mesh3d(quad.clone()), MeshMaterial3d(material), Transform::default()));
        }
        return;
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use battle_director::{Beat, Player};
    use firered_native_prototype::show::{AttackClass, ShowEvent};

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
                drive(p, true, [1., 1.], &mut last);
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
        assert_eq!(p.held_gone, [true, false]);
        assert_eq!(p.mon_pose[0], move_tasks::Pose::GONE, "and it is still gone between the turns");
        // The foe's own look goes by: the digger is still gone through it.
        let foe = run(&mut p, event(1, "MOVE_TACKLE", false, 0));
        assert!(foe.iter().all(|s| s.1.visible < 0.5), "gone through the foe's look");
        // The release turn: it comes back up and is exactly at rest when the look is over.
        let release = run(&mut p, event(0, "MOVE_DIG", false, 1));
        assert!(release.first().is_some_and(|s| s.1.visible < 0.5) && release.iter().any(|s| s.1.visible > 0.5), "back during its release");
        assert_eq!(p.held_gone, [false, false]);
        assert_eq!([p.mon_pose[0], p.mon_pose[1]], [move_tasks::Pose::REST; 2]);
        assert_eq!(p.screen_fx, battle_director::ScreenFx::default());
        // A charge cut short by the battle's end (the player is begun again) leaves nobody hidden.
        let beats = battle_director::turn_beats(&[event(0, "MOVE_FLY", true, 0)], false, "", true);
        p.chosen(beats);
        for _ in 0..4000 {
            p.step(1. / 60., false, false);
            drive(&mut p, true, [1., 1.], &mut last);
            if p.mon_pose[0].visible < 0.5 {
                break;
            }
        }
        assert!(p.mon_pose[0].visible < 0.5, "FLY's charge took it away");
        p.begin(vec![Beat::Choose]);
        drive(&mut p, true, [1., 1.], &mut last);
        assert_eq!([p.mon_pose[0], p.mon_pose[1]], [move_tasks::Pose::REST; 2], "cut: shown again");
        assert_eq!(p.held_gone, [false, false]);
        // A faint (or a switch) while it is held ends the hold.
        p.step(0.01, false, false);
        p.held_gone = [true, false];
        p.chosen(vec![Beat::Act(battle_director::Act::Faint { side: 0 })]);
        p.step(1. / 60., false, false);
        drive(&mut p, true, [1., 1.], &mut last);
        assert_eq!(p.mon_pose[0], move_tasks::Pose::REST);
        // The kinds the looks played are counted.
        assert!(p.tasks_played["battler_hide"] >= 1 && p.tasks_played["battler_show"] >= 1, "{:?}", p.tasks_played);
    }
}
