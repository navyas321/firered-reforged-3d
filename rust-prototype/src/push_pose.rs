//! BUG-5e1a7c71: RED's hands on the back of what he pushes. The trainer's made motions hold no push (Idle, Walk, Run, Sit, ...), so his
//! arms are set forward by rule over his walk in place, after the animation has written its bones; and behind a thing that rolls away he
//! goes on a little before it leaves his hands.
use super::{field_screen::Field, models::Character, Simulation};
use bevy::prelude::*;

/// The way the upper arm and the forearm reach, in RED's own frame (+z the way he faces).
const UPPER: Vec3 = Vec3::new(0., -0.2, 1.);
const FORE: Vec3 = Vec3::new(0., 0.05, 1.);
/// (the bone, the bone at its far end, the way it reaches): the upper arms first, so that the forearms are read from where those now point.
const ARMS: [(&str, &str, Vec3); 4] = [("LArm", "LForeArm", UPPER), ("RArm", "RForeArm", UPPER), ("LForeArm", "LHand", FORE), ("RForeArm", "RHand", FORE)];
/// How far he goes on after what rolls away from him (cells).
pub const FOLLOW: f32 = firered_native_prototype::mew_truck::HANDS;

/// A bone's own turn that points it (its far end lies at `child` in its frame) along `want` in the world, its parent turned `parent` in
/// the world: `weight` of the way from the turn it has.
pub fn reach(parent: Quat, own: Quat, child: Vec3, want: Vec3, weight: f32) -> Quat {
    let now = (parent * own * child).normalize_or_zero();
    if now == Vec3::ZERO {
        return own;
    }
    let along = Quat::from_rotation_arc(now, want.normalize()) * parent * own;
    own.slerp(parent.inverse() * along, weight)
}

/// How far ahead of his cell he is drawn when what he pushes has rolled `rolled` cells.
pub fn follow(rolled: f32) -> f32 {
    rolled.clamp(0., FOLLOW)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    time: Res<Time>,
    s: Res<Simulation>,
    field: Res<Field>,
    people: Query<(Entity, &Character)>,
    children: Query<&Children>,
    parents: Query<&ChildOf>,
    names: Query<&Name>,
    mut transforms: Query<&mut Transform>,
    mut held: Local<(f32, f32)>,
    mut stood: Local<Option<firered_native_prototype::Cell>>,
) {
    let pushing = firered_native_prototype::strength::push_pace(&s.game).is_some();
    let rolled = firered_native_prototype::mew_truck::rolling(&field.actors).filter(|_| field.actors.map == s.game.map);
    if rolled.is_some() {
        *stood = Some(s.game.position);
    }
    // Where the push left him he stays until he walks away: never drawn sliding back.
    let stays = *stood == Some(s.game.position) && s.game.motion.is_none();
    let ease = 1. - (-12. * time.delta_secs()).exp();
    held.0 += (f32::from(u8::from(pushing)) - held.0) * ease;
    let target = rolled.map_or(if stays { held.1 } else { 0. }, |r| follow(r).max(held.1));
    held.1 += (target - held.1) * ease;
    let (weight, ahead) = *held;
    if weight < 0.001 && ahead < 0.001 {
        return;
    }
    for (root, _) in people.iter().filter(|(_, who)| who.is_player()) {
        let Ok(turn) = transforms.get(root).map(|t| t.rotation) else { continue };
        if let Ok(mut at) = transforms.get_mut(root) {
            at.translation += (turn * Vec3::Z).with_y(0.).normalize_or_zero() * ahead;
        }
        let named = |name: &str| children.iter_descendants(root).find(|e| names.get(*e).is_ok_and(|n| n.as_str() == name));
        for (bone, end, want) in ARMS {
            let (Some(bone), Some(end)) = (named(bone), named(end)) else { continue };
            let mut parent = Quat::IDENTITY;
            let mut up = bone;
            while let Ok(of) = parents.get(up) {
                up = of.parent();
                parent = transforms.get(up).map_or(Quat::IDENTITY, |t| t.rotation) * parent;
            }
            let Ok(child) = transforms.get(end).map(|t| t.translation) else { continue };
            if let Ok(mut own) = transforms.get_mut(bone) {
                own.rotation = reach(parent, own.rotation, child, turn * want, weight);
            }
        }
    }
}

#[cfg(test)]
#[path = "push_pose_test.rs"]
mod test;
