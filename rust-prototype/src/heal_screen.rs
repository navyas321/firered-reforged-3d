//! The Pokemon Center's healing drawn as a scene (BL-3194): the balls of the team on the healing machine, one by one,
//! each Let's Go's model of the ball its Pokemon was caught in; the glow over them and the machine's pulse while the
//! jingle plays; the nurse turned to the machine, and her bow. The rules and FireRed's frame counts are heal_scene.rs;
//! the clock is the sound player's own (sound.rs `heal_frame`): the sight and the sounds begin and end together, and
//! nothing the player holds hurries them. The healing itself, the words and the sounds stay the nurse's script's.
use super::{field_screen::Field, models, persistence::Session, sound_device::SoundPlayer, Preferences, Simulation};
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use firered_native_prototype::heal_scene::{self, Machine, Timeline};
use firered_native_prototype::{Cell, Service};

/// The ball model is 8.5 cm across at its own size: drawn as large as the battle stage draws it (battle_stage.rs).
const BALL_SCALE: f32 = 3.0;
/// The ball's radius at that scale.
const BALL_RADIUS: f32 = 0.0423 * BALL_SCALE;
/// A ball is put down over this many frames (it grows from nothing to its size).
const POP: f32 = 6.;
/// How far above the machine's top a Let's Go ball stands (a hair, so it never sinks into it).
const LIFT: f32 = 0.004;
/// Where the top of the machine lies when it is only FireRed's picture on the floor (a Center not drawn from Let's Go's things).
const FLAT_TOP: f32 = 0.03;
/// The bow: a quarter of a second down, held a moment, and up, tipping from the hip.
const BOW_DOWN: f32 = 0.28;
const BOW_HOLD: f32 = 0.22;
const BOW_ANGLE: f32 = 0.5;
const HIP: f32 = 0.5;
/// The warm colour of the glow.
const WARM: [f32; 3] = [1.0, 0.86, 0.35];

/// The model of each ball the team was caught in, by the ball's item number: Let's Go's for the kinds that have one, the
/// POKe BALL's for any other kind (a model of its own is brought for the kind where there is one), None when not even
/// that is in the game (a plain ball is drawn).
pub(super) fn ball_models(balls: &[u16], has: &dyn Fn(&str) -> bool) -> Vec<Option<&'static str>> {
    balls
        .iter()
        .map(|b| {
            let key = super::battle_stage::ball_key(*b);
            [key, "ball_poke"].into_iter().find(|k| has(k))
        })
        .collect()
}

#[derive(Component)]
pub(super) struct HealPart;

struct Ball {
    /// Drawn as a plain sphere: no model of any ball is in the game.
    plain: bool,
    root: Entity,
    halo: Entity,
    halo_material: Handle<StandardMaterial>,
}

struct Show {
    timeline: Timeline,
    map: String,
    nurse: u16,
    /// The way she faces while the machine works.
    face: Cell,
    machine: Machine,
    top: f32,
    spots: Vec<[f32; 2]>,
    balls: Vec<Ball>,
    pad: Entity,
    pad_material: Handle<StandardMaterial>,
    light: Entity,
}

/// What the last scene showed, for the hidden run's report (service_smoke.rs).
#[derive(Clone, Debug, Default)]
pub(super) struct Seen {
    pub started: bool,
    /// The most balls on the machine at once, the model of each, and the height of the machine's top.
    pub balls: usize,
    pub keys: Vec<Option<&'static str>>,
    pub top: f32,
    /// The middle of the machine's top (map x, z).
    pub centre: [f32; 2],
    /// The strongest glow of a ball and of the machine's pad.
    pub glow: f32,
    pub pad: f32,
    /// Her model is in the game, she was turned to the machine, and how many bows were drawn.
    pub person: bool,
    pub turned: bool,
    pub bows: u32,
}

#[derive(Resource, Default)]
pub(super) struct Heal {
    pub seen: Seen,
    scene: Option<Show>,
    /// The bows seen so far and the one under way: the nurse and when it began (seconds).
    bows_seen: u32,
    bow: Option<(u16, f32)>,
    /// The ball models of the team, asked for ahead in a map with a nurse so they are in when the first one is put down.
    warm: (String, Vec<u16>, Vec<Handle<Scene>>),
    /// The scene of the effect under way has been made (or found not to be: no machine): once for each effect.
    begun: bool,
}

fn glow_material(materials: &mut Assets<StandardMaterial>) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial { base_color: Color::srgba(WARM[0], WARM[1], WARM[2], 0.), unlit: true, alpha_mode: AlphaMode::Add, double_sided: true, cull_mode: None, ..default() })
}

/// The nurse the player talks to: the one talked to, else the first of the map's healers.
fn nurse_of(map: &firered_native_prototype::Map, selected: u16) -> Option<&firered_native_prototype::Npc> {
    map.npcs.iter().find(|n| n.local_id == selected && map.service(n) == Some(Service::Heal)).or_else(|| map.npcs.iter().find(|n| map.service(n) == Some(Service::Heal)))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    mut c: Commands,
    mut heal: ResMut<Heal>,
    field: Res<Field>,
    sound: Res<SoundPlayer>,
    session: Res<Session>,
    (s, p, rooms, catalog, time): (Res<Simulation>, Res<Preferences>, Res<models::RoomArt>, Res<models::Catalog>, Res<Time>),
    (mut meshes, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    mut placed: Query<(&mut Transform, &mut Visibility), (With<HealPart>, Without<models::Character>)>,
    mut lights: Query<&mut PointLight, With<HealPart>>,
    mut people: Query<(&models::Character, &mut Transform), Without<HealPart>>,
) {
    let heal = &mut *heal;
    let map = s.world.map(&s.game.map);
    let team: Vec<u16> = session.state.party.iter().map(|m| m.poke_ball).collect();
    // The ball models are asked for as the player comes into a room with a nurse in it (once for a room and a team).
    if heal.warm.0 != s.game.map || heal.warm.1 != team {
        let warm = if map.npcs.iter().any(|n| map.service(n) == Some(Service::Heal)) {
            ball_models(&team, &|k| catalog.has(k)).iter().flatten().map(|k| catalog.scene(k)).collect()
        } else {
            Vec::new()
        };
        heal.warm = (s.game.map.clone(), team.clone(), warm);
    }
    let frame = sound.sounds.heal_frame();
    if frame.is_none() {
        heal.begun = false;
    }
    // The scene ends with the effect, or when the player is no longer in its room.
    if heal.scene.as_ref().is_some_and(|sc| frame.is_none() || sc.map != s.game.map) {
        if let Some(sc) = heal.scene.take() {
            for b in &sc.balls {
                c.entity(b.root).despawn();
                c.entity(b.halo).despawn();
            }
            c.entity(sc.pad).despawn();
            c.entity(sc.light).despawn();
        }
    }
    // It begins with the effect (the script's dofieldeffect), once, where the nurse's machine is.
    if heal.scene.is_none() && !heal.begun && frame.is_some() {
        heal.begun = true;
        if let Some(nurse) = nurse_of(map, field.selected_person()).filter(|_| map.indoor) {
            if let Some(machine) = heal_scene::machine(map, nurse.at) {
                let built = rooms.look(map).filter(|_| p.letsgo_scenery && map.indoor);
                let top = built.and_then(|(look, _)| look.pieces.get("healing machine").map(|a| a.size.y)).unwrap_or(FLAT_TOP);
                let keys = ball_models(&team, &|k| catalog.has(k));
                heal.seen = Seen { started: true, keys: keys.clone(), top, centre: machine.rect.centre(), ..default() };
                let timeline = Timeline::new(team.len());
                let spots = heal_scene::places(&machine, timeline.mons);
                let [cx, cz] = machine.rect.centre();
                let [w, d] = machine.rect.size();
                let hidden = || (Visibility::Hidden, NotShadowCaster, NotShadowReceiver, HealPart);
                let halo_mesh = meshes.add(Sphere::new(BALL_RADIUS * 1.5).mesh().build());
                let plain = meshes.add(Sphere::new(BALL_RADIUS).mesh().build());
                let plain_material = materials.add(StandardMaterial { base_color: Color::srgb(0.9, 0.15, 0.12), perceptual_roughness: 0.4, ..default() });
                let mut balls = Vec::new();
                for (k, at) in spots.iter().enumerate() {
                    let base = Vec3::new(at[0], top + LIFT, at[1]);
                    let root = match keys.get(k).copied().flatten() {
                        Some(key) => c.spawn((SceneRoot(catalog.scene(key)), Transform::from_translation(base).with_scale(Vec3::ZERO), hidden())).id(),
                        None => c.spawn((Mesh3d(plain.clone()), MeshMaterial3d(plain_material.clone()), Transform::from_translation(base + Vec3::Y * BALL_RADIUS).with_scale(Vec3::ZERO), hidden())).id(),
                    };
                    let halo_material = glow_material(&mut materials);
                    let halo = c.spawn((Mesh3d(halo_mesh.clone()), MeshMaterial3d(halo_material.clone()), Transform::from_translation(base + Vec3::Y * BALL_RADIUS), hidden())).id();
                    balls.push(Ball { plain: keys.get(k).copied().flatten().is_none(), root, halo, halo_material });
                }
                let pad_material = glow_material(&mut materials);
                let pad = c.spawn((Mesh3d(meshes.add(Cuboid::new(1., 1., 1.))), MeshMaterial3d(pad_material.clone()), Transform::from_xyz(cx, top + 0.006, cz).with_scale(Vec3::new(w * 0.92, 0.012, d * 0.92)), hidden())).id();
                let light = c
                    .spawn((
                        PointLight { color: Color::srgb(WARM[0], WARM[1], WARM[2]), intensity: 0., range: 4., shadows_enabled: false, ..default() },
                        Transform::from_xyz(cx, top + 0.55, cz),
                        HealPart,
                    ))
                    .id();
                let [nx, nz] = [nurse.at.0 as f32, nurse.at.1 as f32];
                heal.scene = Some(Show { timeline, map: s.game.map.clone(), nurse: nurse.local_id, face: heal_scene::facing_toward([nx, nz], [cx, cz]), machine, top, spots, balls, pad, pad_material, light });
            }
        }
    }
    // The balls, the glow and the machine's pulse at this frame of the effect.
    if let (Some(sc), Some(f)) = (&heal.scene, frame) {
        let on = f < sc.timeline.balls_go();
        let (mut drawn, mut drawn_glow) = (0, 0f32);
        for (k, ball) in sc.balls.iter().enumerate() {
            let since = f.saturating_sub(sc.timeline.placed_at(k)) as f32;
            let shown = on && f >= sc.timeline.placed_at(k);
            let grow = (since / POP).clamp(0., 1.);
            // A small overshoot as it lands.
            let size = if grow < 1. { grow * (1. + 0.25 * (1. - grow)) } else { 1. };
            if let Ok((mut t, mut v)) = placed.get_mut(ball.root) {
                *v = if shown { Visibility::Inherited } else { Visibility::Hidden };
                drawn += usize::from(shown);
                // A plain ball is a sphere of its own size; a model is made small and drawn at the stage's scale.
                t.scale = Vec3::splat(if ball.plain { size } else { BALL_SCALE * size });
            }
            let glow = if on { sc.timeline.glow(f, k) } else { 0. };
            if let Ok((_, mut v)) = placed.get_mut(ball.halo) {
                *v = if shown && glow > 0.01 { Visibility::Inherited } else { Visibility::Hidden };
                if shown {
                    drawn_glow = drawn_glow.max(glow);
                }
            }
            if let Some(m) = materials.get_mut(&ball.halo_material) {
                m.base_color = Color::srgba(WARM[0], WARM[1], WARM[2], glow * 0.55);
            }
        }
        heal.seen.balls = heal.seen.balls.max(drawn);
        heal.seen.glow = heal.seen.glow.max(drawn_glow);
        let lit: f32 = if on { (0..sc.balls.len()).map(|k| sc.timeline.glow(f, k)).sum::<f32>() / sc.balls.len().max(1) as f32 } else { 0. };
        let pulse = sc.timeline.monitor(f);
        let pad = (pulse * 0.55 + lit * 0.2).min(0.8);
        if let Ok((_, mut v)) = placed.get_mut(sc.pad) {
            *v = if pad > 0.01 { Visibility::Inherited } else { Visibility::Hidden };
            if pad > 0.01 {
                heal.seen.pad = heal.seen.pad.max(pad);
            }
        }
        if let Some(m) = materials.get_mut(&sc.pad_material) {
            m.base_color = Color::srgba(WARM[0], WARM[1], WARM[2], pad);
        }
        if let Ok(mut l) = lights.get_mut(sc.light) {
            l.intensity = 260_000. * (pulse * 0.6 + lit * 0.5).min(1.);
        }
    }
    // A bow of the nurse's (Movement_Bow) begins when her script asks for it.
    let now = time.elapsed_secs();
    if field.bows != heal.bows_seen {
        heal.bows_seen = field.bows;
        heal.seen.bows += 1;
        heal.bow = Some((field.selected_person(), now));
    }
    if heal.bow.is_some_and(|(_, at)| now - at > 2. * BOW_DOWN + BOW_HOLD) {
        heal.bow = None;
    }
    // The nurse: turned to the machine while it works, and bowing; her own model, put over what the people's update drew.
    let turned = heal.scene.as_ref().filter(|_| frame.is_some()).map(|sc| (sc.nurse, sc.face));
    let bow = heal.bow.map(|(id, at)| (id, bow_pitch(now - at)));
    for id in [turned.map(|t| t.0), bow.map(|b| b.0)].into_iter().flatten().collect::<std::collections::BTreeSet<u16>>() {
        let Some((_, mut t)) = people.iter_mut().find(|(who, _)| who.is_person(id)) else { continue };
        let facing = match turned.filter(|t| t.0 == id) {
            Some((_, face)) => Some(face),
            None => field.actors.displayed(id).map(|(_, facing)| facing),
        };
        heal.seen.person = true;
        let Some(facing) = facing else { continue };
        heal.seen.turned |= turned.is_some_and(|t| t.0 == id);
        let yaw = Quat::from_rotation_y((facing.0 as f32).atan2(facing.1 as f32));
        let pitch = Quat::from_rotation_x(bow.filter(|b| b.0 == id).map_or(0., |b| b.1));
        let hip = Vec3::Y * HIP;
        t.rotation = yaw * pitch;
        t.translation += yaw * (hip - pitch * hip);
    }
}

/// How far she has tipped forward `t` seconds into a bow: down, held, up (an ease in and out).
pub(super) fn bow_pitch(t: f32) -> f32 {
    let ease = |x: f32| {
        let x = x.clamp(0., 1.);
        x * x * (3. - 2. * x)
    };
    if t < BOW_DOWN {
        BOW_ANGLE * ease(t / BOW_DOWN)
    } else if t < BOW_DOWN + BOW_HOLD {
        BOW_ANGLE
    } else {
        BOW_ANGLE * (1. - ease((t - BOW_DOWN - BOW_HOLD) / BOW_DOWN))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The ball of each Pokemon's kind: Let's Go's five (FireRed's item numbers 1 MASTER, 2 ULTRA, 3 GREAT, 12 PREMIER, 4 POKe),
    /// the POKe BALL's for any other kind, a plain ball when not even that is in the game.
    #[test]
    fn each_ball_is_the_model_of_the_kind_its_pokemon_was_caught_in() {
        let all = |_: &str| true;
        assert_eq!(
            ball_models(&[4, 3, 2, 1, 12, 8], &all),
            [Some("ball_poke"), Some("ball_great"), Some("ball_ultra"), Some("ball_master"), Some("ball_premier"), Some("ball_poke")]
        );
        // A kind whose model the install lacks keeps the POKe BALL's; with none of them the ball is drawn plain.
        let no_great = |k: &str| k != "ball_great";
        assert_eq!(ball_models(&[3, 2], &no_great), [Some("ball_poke"), Some("ball_ultra")]);
        assert_eq!(ball_models(&[3], &|_: &str| false), [None]);
        assert!(ball_models(&[], &all).is_empty());
    }

    #[test]
    fn the_bow_goes_down_holds_and_comes_back_up() {
        assert_eq!(bow_pitch(0.), 0.);
        assert!((bow_pitch(BOW_DOWN) - BOW_ANGLE).abs() < 1e-6 && (bow_pitch(BOW_DOWN + BOW_HOLD / 2.) - BOW_ANGLE).abs() < 1e-6);
        assert!(bow_pitch(2. * BOW_DOWN + BOW_HOLD).abs() < 1e-6 && bow_pitch(5.).abs() < 1e-6);
    }
}
