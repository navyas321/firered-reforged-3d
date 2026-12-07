//! A part of `models` moved out of it whole (split-hot-files): nothing here changed but visibility.
use super::*;

/// Riding (R6): the Pokemon the player rides stands under RED, at the size its rider motions were made for, turned as he is and
/// playing the ride motion that matches his (RideIdle, RideWalk at his pace); gone when he is not riding, drawn in the field only
/// (a battle starts with the mount away; FireRed's avatar flags, so the mount is still set after it, riding.rs).
pub(crate) fn ride_mount(
    mut c: Commands,
    s: Res<Simulation>,
    catalog: Res<Catalog>,
    battle: Res<battle_screen::Screen>,
    mut roots: Query<(Entity, &mut Character, &mut Transform, &mut Visibility)>,
) {
    let wanted = catalog.carrier(&s.game).map(|(_, r)| r);
    let mut player = None;
    for (_, root, transform, visibility) in &roots {
        if matches!(root.role, Role::Player) {
            player = Some((*transform, *visibility, root.ride.as_ref().map(|(n, _)| n.ends_with("Walk")), root.ride_rate, root.rider_lift));
        }
    }
    let mut found = false;
    for (entity, mut root, mut transform, mut visibility) in &mut roots {
        if !matches!(root.role, Role::Mount) {
            continue;
        }
        match (&wanted, &player) {
            (Some(r), Some((at, shown, walking, rate, lift))) if r.key == root.key && !found => {
                let scale = &r.scale;
                found = true;
                transform.translation = at.translation - Vec3::Y * *lift;
                transform.rotation = at.rotation;
                transform.scale = Vec3::splat(*scale);
                *visibility = if !firered_native_prototype::riding::rider_shown(true, battle.active) || *shown == Visibility::Hidden { Visibility::Hidden } else { Visibility::Inherited };
                root.ride = Some((if walking.unwrap_or(false) { "RideWalk" } else { "RideIdle" }.to_owned(), None));
                root.ride_rate = *rate;
            }
            _ => c.entity(entity).despawn(),
        }
    }
    if let (false, Some(r), Some((at, _, _, _, lift))) = (found, wanted, player) {
        let e = spawn(&mut c, &catalog, &r.key, Role::Mount, at.translation - Vec3::Y * lift);
        c.entity(e).insert(Transform::from_translation(at.translation - Vec3::Y * lift).with_rotation(at.rotation).with_scale(Vec3::splat(r.scale)));
    }
}

/// The follower's model (follower.rs): spawned for the Pokemon the player chose when its model is installed, and gone when another
/// one is chosen or none. Where it stands and whether it is drawn is `update`'s (the `Role::Follower` arm).
pub(crate) fn follower_model(
    mut c: Commands,
    follow: Res<crate::follow_field::Follow>,
    catalog: Res<Catalog>,
    roots: Query<(Entity, &Character)>,
) {
    let mut found = false;
    for (entity, root) in &roots {
        if !matches!(root.role, Role::Follower) {
            continue;
        }
        if follow.key.as_deref() == Some(root.key.as_str()) && !found {
            found = true;
        } else {
            c.entity(entity).despawn();
        }
    }
    if let (false, Some(key)) = (found, follow.key.as_ref()) {
        if catalog.has(key) {
            spawn(&mut c, &catalog, key, Role::Follower, Vec3::ZERO);
        }
    }
}

impl Character {
    pub(super) fn new(key: &str, role: Role) -> Self {
        Character { key: key.into(), ready: false, failed: false, role, previous: None, mover: Default::default(), motion: 0, rate: 1., action: None, acting: false, first_seen: None, grown_from: None, animated: false, hold: None, throw_seen: 0, beaten_shown: false, attacked: false, ride: None, ride_rate: 1., rider_lift: 0., bows_seen: 0, hit_at: None }
    }
    /// How the model stands: loaded, still loading, or never to load.
    pub(crate) fn load(&self) -> Load {
        if self.ready { Load::Ready } else if self.failed { Load::Failed } else { Load::Pending }
    }
    /// A person whose model is still loading: the arrival fade waits for it (fade.rs).
    pub(crate) fn person_pending(&self) -> bool {
        matches!(self.role, Role::Npc(_)) && self.load() == Load::Pending
    }
    /// The side of the battle this model stands for (0 the player's Pokemon, 1 the foe's), None for any other role.
    pub(crate) fn battle_side(&self) -> Option<usize> {
        match self.role {
            Role::Battle(i) => Some(i),
            _ => None,
        }
    }
}

/// A model's head joint by its name, whatever its case or prefix: ends with "head", not an effect locator (loc_eff_head). The
/// look report and the battle's shots both find the head by this one function.
pub(crate) fn is_head_joint(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.ends_with("head") && !n.contains("eff")
}

/// Reads where each trainer on the stage holds its ball: the world place of the model's own ball locator (its hand bone
/// where a pack has none), every frame (the stage's ball leaves from it).
pub(crate) fn hands(
    mut hands: ResMut<battle_stage::Hands>,
    mut heads: ResMut<battle_stage::Heads>,
    roots: Query<(Entity, &Character)>,
    children: Query<&Children>,
    bones: Query<(&Name, &GlobalTransform)>,
) {
    let mut found = [None; 3];
    let mut tall = [None; 3];
    for (entity, root) in &roots {
        let Role::Trainer(side) = root.role else { continue };
        if !root.ready {
            continue;
        }
        let mut hand = None;
        let mut located = false;
        for bone in children.iter_descendants(entity) {
            let Ok((name, at)) = bones.get(bone) else { continue };
            match name.as_str() {
                "loc_ob_ball" => {
                    hand = Some(at.translation());
                    located = true;
                }
                "RHand" if !located => hand = Some(at.translation()),
                // The head's height above the trainer's feet (the stage stands at height 0), for the shots.
                n if is_head_joint(n) => {
                    tall[side].get_or_insert(at.translation().y - battle_stage::current_origin_y());
                }
                _ => {}
            }
        }
        found[side] = hand;
    }
    if hands.0 != found {
        hands.0 = found;
    }
    if heads.0 != tall {
        heads.0 = tall;
    }
}

/// What the director has asked of the stage so far (W-1): the count of the last ask this module saw.
#[derive(Default)]
pub(crate) struct BattleCue {
    pub(super) serial: u32,
    /// Whose line is printing (talk.rs).
    pub(super) talk: firered_native_prototype::talk::Talk,
}

/// The attack motions the made models hold, by name: only the two class clips so far (clips 3 and 6). The re-made models
/// will hold the others by name (ML-16) and they are found here without a change anywhere else.
pub(super) const NAMED_CLIPS: [(&str, usize); 2] = [("Attack", 3), ("Special", 6)];

/// ML-16: the clip a move's attacker plays: the move's own motion BY NAME (its row's `motion`, with the one chain of fall-backs
/// of move-looks.json), and when the model has none of that chain's named motions, the clip of the move's class as today.
pub(super) fn attack_clip(move_id: &str, class_clip: usize) -> usize {
    let looks = firered_native_prototype::move_looks::looks();
    let named = looks.row(move_id).and_then(|row| firered_native_prototype::move_looks::motion_clip(row, &|n| NAMED_CLIPS.iter().any(|(name, _)| *name == n)));
    named.and_then(|n| NAMED_CLIPS.iter().find(|(name, _)| *name == n).map(|(_, clip)| *clip)).unwrap_or(class_clip)
}

/// The longest an attack clip is given (they run 1.7 to 2.4 s), and a hurt clip (the Pokemon is held that long at most).
pub(super) const ATTACK_LIMIT_SECS: f32 = 4.0;

pub(super) const HURT_SECS: f32 = 1.0;

pub(crate) fn preview_ready(roots: &Query<&Character>, index: usize, key: &str) -> bool {
    roots.iter().any(|r| matches!(r.role, Role::Battle(i) if i == index) && r.key.eq_ignore_ascii_case(key) && r.ready)
}

/// Which kind of model of the field a Character is, for the walking pictures (walk_stills.rs).
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum FieldKind {
    Player,
    Npc,
    Wild,
}

impl Character {
    /// The local id of the person this model draws, and the name of the clip it was asked for (the talking pictures).
    pub(crate) fn person_clip(&self) -> Option<(u16, &'static str)> {
        match self.role {
            Role::Npc(id) if self.ready => Some((id, MOTIONS[self.motion])),
            _ => None,
        }
    }
    /// A model of the field that is drawn, with the clip it plays now (0 Idle, 1 Walk, 2 Run): for the walking pictures.
    pub(crate) fn field_clip(&self) -> Option<(FieldKind, usize)> {
        let kind = match self.role {
            Role::Player => FieldKind::Player,
            Role::Npc(_) => FieldKind::Npc,
            Role::Wild(_) => FieldKind::Wild,
            _ => return None,
        };
        self.ready.then_some((kind, self.motion))
    }
    /// Holds the model's idle at `t` seconds, posed and paused every frame (the portraits draw one pose through
    /// both framing passes and the copy, BL-3106).
    pub(crate) fn hold_at(&mut self, t: f32) {
        self.hold = Some(t);
    }
    /// The model sheet's `--motion walk|run` (BL-3241): plays the field clip `motion` (1 Walk, 2 Run) for good.
    pub(crate) fn play_motion(&mut self, motion: usize) {
        self.action = Some((motion, f32::INFINITY));
    }
    /// Holds the Idle pose at `t` seconds (None plays it again).
    pub(crate) fn hold(&mut self, t: Option<f32>) {
        self.hold = t;
    }
    /// The ride sheet (R5): plays the model's riding clip `name` (RideIdle, RideWalk; Ride0059Walk on RED), held at `at` seconds
    /// or playing when None.
    pub(crate) fn ride(&mut self, name: &str, at: Option<f32>) {
        self.ride = Some((name.to_owned(), at));
    }
    /// Ready and playing its clips.
    pub(crate) fn animated(&self) -> bool {
        self.ready && self.animated
    }
    /// A person of the field with this local id (the healing scene turns and bows the nurse's).
    pub(crate) fn is_person(&self, id: u16) -> bool {
        matches!(self.role, Role::Npc(i) if i == id)
    }
    /// A person's model that goes through a border's crossing takes the part it has on the map the player is on then: 0 for a
    /// neighbour's person, the person's own number for the map's own.
    pub(crate) fn set_npc(&mut self, id: u16) {
        self.role = Role::Npc(id);
        self.previous = None;
        self.motion = 0;
        self.mover = Default::default();
    }
    /// How many bows of this person have been played (the Bow clip, once each).
    pub(crate) fn bows_played(&self) -> u32 {
        self.bows_seen
    }
    /// The player's own model.
    pub(crate) fn is_player(&self) -> bool {
        matches!(self.role, Role::Player)
    }
    /// On the battle stage on side `i` (1: the foe).
    pub(crate) fn is_battle(&self, i: usize) -> bool {
        matches!(self.role, Role::Battle(j) if j == i)
    }
}

pub(crate) fn player_ready(roots: &Query<&Character>) -> bool {
    roots.iter().any(|r| matches!(r.role, Role::Player) && r.ready)
}
