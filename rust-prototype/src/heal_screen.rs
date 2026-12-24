//! The Pokemon Center's healing drawn as a scene (BL-3194): the balls of the team on the healing machine, one by one,
//! each Let's Go's model of the ball its Pokemon was caught in; the glow over them and the machine's pulse while the
//! jingle plays; the nurse turned to the machine, and her bow. The rules and FireRed's frame counts are heal_scene.rs;
//! the clock is the sound player's own (sound.rs `heal_frame`): the sight and the sounds begin and end together, and
//! nothing the player holds hurries them. The healing itself, the words and the sounds stay the nurse's script's.
use super::{field_screen::Field, models, persistence::Session, scene_anim::SceneAnimRoot, sound_device::SoundPlayer, zone_scene::ZoneHeal, Preferences, Simulation};
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use firered_native_prototype::heal_scene::{self, Machine, Timeline};
use firered_native_prototype::{Cell, Service};

/// A ball on the machine is the one size a ball is in the whole game (battle_stage.rs `BALL_SCALE`: Let's Go's own, 8.5 cm
/// across); the machine's cups take it as it is. No second number: the places are fractions of the machine's own rectangle
/// (`heal_scene::places`), so nothing of the machine asks the ball to be larger; the glow and the pulse scale with the radius.
use super::battle_stage::{BALL_RADIUS, BALL_SCALE};
/// How far from the nurse a made machine is still hers, in cells.
const HEAL_REACH: f32 = 6.;

/// The rectangle of the plan around the balls' places.
fn around(balls: &[[f32; 3]]) -> firered_native_prototype::rooms::Rect {
    let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
    for b in balls {
        lo = [lo[0].min(b[0] - BALL_RADIUS * 2.), lo[1].min(b[2] - BALL_RADIUS * 2.)];
        hi = [hi[0].max(b[0] + BALL_RADIUS * 2.), hi[1].max(b[2] + BALL_RADIUS * 2.)];
    }
    firered_native_prototype::rooms::Rect { lo, hi }
}

/// How many times wider than the row of balls the close view is (the row spans a third of the picture's width).
const ROW_IN_VIEW: f32 = 2.;
/// A ball is put down over this many frames (it grows from nothing to its size).
const POP: f32 = 6.;
/// How far above the machine's top a Let's Go ball stands (a hair, so it never sinks into it).
const LIFT: f32 = 0.004;
/// Where the top of the machine lies in a Center drawn as FireRed's blocks (its machine cells are solid blocks there, as every
/// solid cell of such a room is): the top of that block, never the floor beneath it.
const FLAT_TOP: f32 = firered_native_prototype::rooms::BLOCK_TOP;
/// The warm colour of the glow.
const WARM: [f32; 3] = [1.0, 0.86, 0.35];

/// Where a ball stands on the machine: its bottom (a Let's Go model stands on its origin) a hair above the machine's top at its place.
pub(super) fn seat(top: f32, at: [f32; 2]) -> Vec3 {
    Vec3::new(at[0], top + LIFT, at[1])
}

/// BL-3269: how the machine's glow pad lies on its top: tilted along the slope of the surface (the tray falls toward the machine's front),
/// and the height of its middle. A flat pad at `top` where the surface is not known.
fn pad_lie(machine: &heal_scene::Machine, tops: Option<&firered_native_prototype::rooms::Tops>, top: f32) -> (Quat, f32) {
    let Some(t) = tops else { return (Quat::IDENTITY, top) };
    let f = machine.front.step();
    let [w, d] = machine.rect.size();
    let deep = (f.0 as f32).abs() * w + (f.1 as f32).abs() * d;
    let slope = (t.at(0.5, 0.85) - t.at(0.5, 0.15)) / (0.7 * deep.max(1e-3));
    let normal = Vec3::new(-slope * f.0 as f32, 1., -slope * f.1 as f32).normalize();
    (Quat::from_rotation_arc(Vec3::Y, normal), t.at(0.5, 0.5))
}

/// The close view of the machine's balls: the camera on the machine's front side looking along it, the box of the machine's SIX places
/// (and the balls' own size) widened so that the row spans a third of the picture's width, from slightly above. The same framing
/// whatever the team's size (as Let's Go's own healing shot): one function gives the six places, the view is made from all six.
pub(super) fn balls_view(machine: &heal_scene::Machine, top: f32, aspect: f32) -> super::exhibit::Closeup {
    let spots = heal_scene::places(machine, heal_scene::PLACES);
    let front = machine.front.step();
    let ahead = Vec3::new(-(front.0 as f32), 0., -(front.1 as f32)).normalize_or_zero();
    let right = ahead.cross(Vec3::Y).normalize_or_zero();
    let (mut across, mut deep) = ((f32::MAX, f32::MIN), (f32::MAX, f32::MIN));
    for at in &spots {
        let p = Vec3::new(at[0], 0., at[1]);
        let (a, d) = (p.dot(right), p.dot(ahead));
        across = (across.0.min(a), across.1.max(a));
        deep = (deep.0.min(d), deep.1.max(d));
    }
    let (a, d) = ((across.0 + across.1) / 2., (deep.0 + deep.1) / 2.);
    let centre = right * a + ahead * d + Vec3::Y * (top + LIFT + BALL_RADIUS);
    let dims = Vec3::new((across.1 - across.0 + 2. * BALL_RADIUS) * ROW_IN_VIEW, 2. * BALL_RADIUS, deep.1 - deep.0 + 2. * BALL_RADIUS);
    super::exhibit::frame_box(centre, ahead, dims, aspect)
}

/// The model of each ball the team was caught in, by the ball's item number: Let's Go's for the kinds that have one, the
/// POKe BALL's for any other kind (a model of its own is brought for the kind where there is one), None when not even
/// that is in the game (a plain ball is drawn).
pub(super) fn ball_models(balls: &[u16], has: &dyn Fn(&str) -> bool) -> Vec<Option<&'static str>> {
    balls
        .iter()
        .map(|b| {
            let key = super::battle_stage::ball_key(*b, has);
            [key, "ball_poke"].into_iter().find(|k| has(k))
        })
        .collect()
}

/// The kinds the screen's cards show, in the team's order (the order the balls go down in).
pub(super) fn card_kinds(data: &firered_native_prototype::core::Data, team: &[firered_native_prototype::core::Pokemon]) -> Vec<String> {
    team.iter().map(|m| models::pokemon_key(data, m)).collect()
}

/// A card of the screen, in metres (Let's Go's own: 0.98 by 0.81).
const CARD: [f32; 2] = [0.98, 0.81];
/// How far under the floor a card waits before its ball (Let's Go's own parked place).
const PARKED: f32 = -0.84;

/// One card: its sprite's quad, its material, its place before the screen and the place under it.
struct Card {
    root: Entity,
    material: Handle<StandardMaterial>,
    spot: Vec3,
    parked: Vec3,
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
    /// The machine is drawn as a thing (a room built from Let's Go's): only then the close view. In a Center of plain blocks the
    /// machine is a picture on its block and the camera would end inside the next one; the counter's view stays.
    close: bool,
    top: f32,
    spots: Vec<[f32; 2]>,
    balls: Vec<Ball>,
    cards: Vec<Card>,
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
    /// The ball models of the team, asked for ahead in a map with a nurse so they are in when the first one is put down.
    warm: (String, Vec<u16>, Vec<Handle<Scene>>),
    /// The scene of the effect under way has been made (or found not to be: no machine): once for each effect.
    begun: bool,
    /// The camera is on the machine (the effect is playing): given back when it ends or is cut.
    framed: bool,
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
    (mut meshes, mut materials, mut exhibit, windows): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>, ResMut<super::exhibit::View>, Query<&Window, With<bevy::window::PrimaryWindow>>),
    mut placed: Query<(&mut Transform, &mut Visibility), (With<HealPart>, Without<models::Character>)>,
    mut lights: Query<&mut PointLight, With<HealPart>>,
    mut people: Query<(&models::Character, &mut Transform), Without<HealPart>>,
    (server, mut screens): (Res<AssetServer>, Query<(&ZoneHeal, Option<&mut SceneAnimRoot>)>),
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
            for card in &sc.cards {
                c.entity(card.root).despawn();
            }
            c.entity(sc.pad).despawn();
            c.entity(sc.light).despawn();
        }
    }
    // It begins with the effect (the script's dofieldeffect), once, where the nurse's machine is.
    if heal.scene.is_none() && !heal.begun && frame.is_some() {
        heal.begun = true;
        if let Some(nurse) = nurse_of(map, field.selected_person()).filter(|_| map.indoor) {
            // A made place's machine says where its balls and cards stand: the machine nearest the nurse, within a room's reach of her.
            let near = Vec3::new(nurse.at.0 as f32, 0., nurse.at.1 as f32);
            let flat = |h: &ZoneHeal| Vec3::new(h.0.at[0], 0., h.0.at[2]).distance(near);
            let said = screens.iter().map(|(h, _)| h).filter(|h| flat(h) < HEAL_REACH && !h.0.balls.is_empty()).min_by(|a, b| flat(a).total_cmp(&flat(b))).map(|h| h.0.clone());
            let machine = match &said {
                Some(h) => Some(Machine { rect: around(&h.balls), front: firered_native_prototype::rooms::Side::South }),
                None => heal_scene::machine(map, nurse.at),
            };
            if let Some(machine) = machine {
                let built = rooms.look(map).filter(|_| p.letsgo_scenery && map.indoor);
                let art = built.as_ref().and_then(|(look, _)| look.pieces.get("healing machine"));
                // A built Center with no machine piece (its nurse's counter stands on the machine's cells) rests the balls on the piece
                // that stands there, at its own measured top and in its own frame: never on the floor under it.
                let under = built.as_ref().and_then(|(look, plan)| {
                    let piece = heal_scene::piece_under(plan, &machine)?;
                    Some((look.pieces.get(&piece.kind).filter(|a| a.scene.is_some())?, Machine { rect: piece.rect, front: piece.front }))
                });
                let (art, surface) = match (art, &under) {
                    (Some(a), _) => (Some(a), machine.clone()),
                    (None, Some((a, piece))) => (Some(*a), piece.clone()),
                    (None, None) => (None, machine.clone()),
                };
                let drawn = art.map(|a| if under.is_some() { a.rest.unwrap_or(a.size.y + a.bottom) } else { a.size.y });
                let tops = art.and_then(|a| a.tops.as_ref());
                let keys = ball_models(&team, &|k| catalog.has(k));
                let timeline = Timeline::new(team.len());
                let spots = match &said {
                    Some(h) => h.balls.iter().take(timeline.mons).map(|b| [b[0], b[2]]).collect(),
                    None => heal_scene::places(&machine, timeline.mons),
                };
                // BL-3269: each ball stands on the machine's surface where it lies (its back panel is higher than its tray); the machine's
                // highest point only where its surface is not known (an import from before).
                let levels = match &said {
                    Some(h) => h.balls.iter().take(spots.len()).map(|b| b[1] - LIFT).collect(),
                    None => heal_scene::heights(&surface, tops, &spots, drawn.unwrap_or(FLAT_TOP)),
                };
                let top = if levels.is_empty() { drawn.unwrap_or(FLAT_TOP) } else { levels.iter().sum::<f32>() / levels.len() as f32 };
                heal.seen = Seen { started: true, keys: keys.clone(), top, centre: machine.rect.centre(), ..default() };
                let [cx, cz] = machine.rect.centre();
                let [w, d] = machine.rect.size();
                let hidden = || (Visibility::Hidden, NotShadowCaster, NotShadowReceiver, HealPart);
                let halo_mesh = meshes.add(Sphere::new(BALL_RADIUS * 1.5).mesh().build());
                let plain = meshes.add(Sphere::new(BALL_RADIUS).mesh().build());
                let plain_material = materials.add(StandardMaterial { base_color: Color::srgb(0.9, 0.15, 0.12), perceptual_roughness: 0.4, ..default() });
                let mut balls = Vec::new();
                for (k, at) in spots.iter().enumerate() {
                    let base = seat(levels[k], *at);
                    let root = match keys.get(k).copied().flatten() {
                        Some(key) => c.spawn((SceneRoot(catalog.scene(key)), Transform::from_translation(base).with_scale(Vec3::ZERO), hidden())).id(),
                        None => c.spawn((Mesh3d(plain.clone()), MeshMaterial3d(plain_material.clone()), Transform::from_translation(base + Vec3::Y * BALL_RADIUS).with_scale(Vec3::ZERO), hidden())).id(),
                    };
                    let halo_material = glow_material(&mut materials);
                    let halo = c.spawn((Mesh3d(halo_mesh.clone()), MeshMaterial3d(halo_material.clone()), Transform::from_translation(base + Vec3::Y * BALL_RADIUS), hidden())).id();
                    balls.push(Ball { plain: keys.get(k).copied().flatten().is_none(), root, halo, halo_material });
                }
                let mut cards = Vec::new();
                if let Some(h) = &said {
                    let kinds = card_kinds(&session.data, &session.state.party);
                    for (kind, spot) in kinds.iter().zip(&h.cards).take(timeline.mons) {
                        let (picture, half) = match super::portraits::fallback(&server, kind) {
                            super::ui_parts::Portrait::Battle(p) => (p, false),
                            super::ui_parts::Portrait::Icon(p) => (p, true),
                            _ => continue,
                        };
                        // (the party icon is two frames, one above the other: the first alone)
                        let uv = if half { bevy::math::Affine2::from_scale(Vec2::new(1., 0.5)) } else { bevy::math::Affine2::IDENTITY };
                        let material = materials.add(StandardMaterial { base_color_texture: Some(picture), uv_transform: uv, unlit: true, alpha_mode: AlphaMode::Blend,
                            double_sided: true, cull_mode: None, ..default() });
                        let spot = Vec3::from(*spot);
                        let parked = Vec3::new(spot.x, h.at[1] + PARKED, spot.z);
                        let root = c.spawn((Mesh3d(meshes.add(Rectangle::new(CARD[0], CARD[1]))), MeshMaterial3d(material.clone()), Transform::from_translation(parked), hidden())).id();
                        cards.push(Card { root, material, spot, parked });
                    }
                }
                let pad_material = glow_material(&mut materials);
                let (tilt, pad_at) = pad_lie(&surface, tops, top);
                let pad = c.spawn((Mesh3d(meshes.add(Cuboid::new(1., 1., 1.))), MeshMaterial3d(pad_material.clone()), Transform::from_xyz(cx, pad_at + 0.006, cz).with_rotation(tilt).with_scale(Vec3::new(w * 0.92, 0.012, d * 0.92)), hidden())).id();
                let light = c
                    .spawn((
                        PointLight { color: Color::srgb(WARM[0], WARM[1], WARM[2]), intensity: 0., range: 4., shadows_enabled: false, ..default() },
                        Transform::from_xyz(cx, top + 0.55, cz),
                        HealPart,
                    ))
                    .id();
                let [nx, nz] = [nurse.at.0 as f32, nurse.at.1 as f32];
                heal.scene = Some(Show { timeline, map: s.game.map.clone(), nurse: nurse.local_id, face: heal_scene::facing_toward([nx, nz], [cx, cz]), machine, cards, close: said.is_none() && drawn.is_some(), top, spots, balls, pad, pad_material, light });
            }
        }
    }
    // The made machine's screen: at rest at its clip's first frame, run from the jingle and held at its end until the balls go.
    let now = time.elapsed_secs_f64();
    let running = match (&heal.scene, frame) {
        (Some(sc), Some(f)) => sc.timeline.screen(f),
        _ => None,
    };
    for (_, root) in &mut screens {
        let Some(mut root) = root else { continue };
        let end = (root.data.frames.saturating_sub(1)) as f64 / root.data.fps as f64;
        if let Some(bound) = root.bound.as_mut() {
            bound.start = now - running.map_or(0., |s| s.min(end));
        }
    }
    // The camera is on the balls while the effect plays, from the first ball put down to the jingle's end: the museum exhibit's framing
    // (exhibit.rs `frame_box`) of the balls' own box (at the counter's view six true-size balls are dots), and the counter's view again
    // when the effect ends or is cut (the sound player's own clock says which: no frame, no close view).
    match (frame, heal.scene.as_ref()) {
        (Some(_), Some(sc)) if sc.close => {
            let aspect = windows.single().map_or(16. / 9., |w| w.width() / w.height().max(1.));
            exhibit.framed = Some(balls_view(&sc.machine, sc.top, aspect));
            heal.framed = true;
        }
        _ if heal.framed => {
            exhibit.framed = None;
            heal.framed = false;
        }
        _ => {}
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
        let middle = sc.cards.iter().map(|card| card.spot).sum::<Vec3>() / sc.cards.len().max(1) as f32;
        for (k, card) in sc.cards.iter().enumerate() {
            let shown = sc.timeline.card(f, k);
            if let Ok((mut t, mut v)) = placed.get_mut(card.root) {
                *v = if shown.is_some() { Visibility::Inherited } else { Visibility::Hidden };
                if let Some((rise, together)) = shown {
                    t.translation = card.parked.lerp(card.spot, rise).lerp(middle, together);
                    t.scale = Vec3::splat(1. - together);
                }
            }
            if let Some(m) = materials.get_mut(&card.material) {
                m.base_color = Color::WHITE.with_alpha(shown.map_or(0., |(_, together)| 1. - together));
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
    // The nurse's bow (Movement_Bow) is her model's own Bow clip, played where her script's movement makes her bow (models.rs: the
    // action 0x5b, for anyone); here it is only counted, for the run that checks the scene.
    let bows = field.actors.bows_of(field.selected_person());
    if bows > heal.bows_seen {
        heal.bows_seen = bows;
        heal.seen.bows += 1;
    }
    // The nurse: turned to the machine while it works; her own model, put over what the people's update drew.
    let turned = heal.scene.as_ref().filter(|_| frame.is_some()).map(|sc| (sc.nurse, sc.face));
    if let Some((id, face)) = turned {
        let Some((_, mut t)) = people.iter_mut().find(|(who, _)| who.is_person(id)) else { return };
        heal.seen.person = true;
        heal.seen.turned = true;
        t.rotation = Quat::from_rotation_y((face.0 as f32).atan2(face.1 as f32));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The close view: the camera is on the machine's front side, above the balls, and every ball is in the picture with the row about a
    /// third of its width, the same for any team (the view is of the six places).
    #[test]
    fn the_close_view_has_the_row_of_balls_a_third_of_the_picture_wide() {
        let m = heal_scene::Machine { rect: firered_native_prototype::rooms::Rect { lo: [3.04, 1.04], hi: [4.96, 1.96] }, front: firered_native_prototype::rooms::Side::South };
        let top = 0.945;
        let look = balls_view(&m, top, 16. / 9.);
        // The view is the same whatever the team's size; each ball a team puts down is in the picture.
        for n in 1..=6 {
            let spots = heal_scene::places(&m, n);
            assert!(look.eye.z > spots[0][1] && look.eye.y > top, "on the machine's front side, above");
            let xs: Vec<f32> = spots.iter().map(|at| super::super::exhibit::ndc(look.eye, look.target, seat(top, *at) + Vec3::Y * BALL_RADIUS, 16. / 9.).expect("in front of the camera").x).collect();
            let span = xs.iter().cloned().fold(f32::MIN, f32::max) - xs.iter().cloned().fold(f32::MAX, f32::min);
            assert!(xs.iter().all(|x| x.abs() < 1.), "every ball is in the picture: {xs:?}");
            if n == 6 {
                assert!((0.5..=0.9).contains(&span), "the row spans {span} of the picture's width (0 to 2): about a third of it");
            }
        }
    }

    /// One to six balls on the machine: each at a place of the rule, its bottom on the machine's top (a plain ball's centre one
    /// radius above it), all of them the game's one ball size.
    #[test]
    fn each_ball_stands_with_its_bottom_on_the_machine_at_its_place() {
        let m = heal_scene::Machine { rect: firered_native_prototype::rooms::Rect { lo: [3.04, 1.04], hi: [4.96, 1.96] }, front: firered_native_prototype::rooms::Side::South };
        let top = 0.945;
        for n in 1..=6 {
            let spots = heal_scene::places(&m, n);
            assert_eq!(spots.len(), n);
            for at in &spots {
                let base = seat(top, *at);
                let centre = base + Vec3::Y * BALL_RADIUS;
                assert!((centre.y - BALL_RADIUS - (top + LIFT)).abs() < 1e-6, "the bottom is on the top");
                assert!(centre.y < top + 2. * BALL_RADIUS + 2. * LIFT, "a ball, not floating");
            }
        }
        assert_eq!(BALL_SCALE, super::super::battle_stage::BALL_SCALE, "the one ball size");
    }

    /// The ball of each Pokemon's kind: Let's Go's five (FireRed's item numbers 1 MASTER, 2 ULTRA, 3 GREAT, 12 PREMIER, 4 POKe),
    /// the nearest-coloured one for the seven with no model (8 NEST: the PREMIER BALL's, battle_stage::ball_key) unless Brilliant Diamond's own is
    /// in the game, a plain ball when not even that is in the game.
    /// Each card of the screen is its own member's kind, in the team's order: the same order the balls go down in.
    #[test]
    fn each_card_is_its_own_members_kind_in_the_teams_order() {
        use firered_native_prototype::core::{Data, OtId, Pokemon, Rng};
        let data = Data::source();
        let team: Vec<Pokemon> = ["SPECIES_PIKACHU", "SPECIES_BULBASAUR", "SPECIES_PIKACHU"].iter().enumerate().map(|(k, name)| {
            let mut rng = Rng { state: 1, calls: 0 };
            Pokemon::create(&data, &mut rng, data.ids[*name], 20, 31, Some(k as u32 + 1), OtId::Player, 1).unwrap()
        }).collect();
        let kinds = card_kinds(&data, &team);
        assert_eq!(kinds.len(), 3);
        assert_eq!(kinds[0], kinds[2]);
        assert_ne!(kinds[0], kinds[1]);
        assert_eq!(kinds[1], super::super::models::pokemon_key(&data, &team[1]));
    }

    #[test]
    fn each_ball_is_the_model_of_the_kind_its_pokemon_was_caught_in() {
        let all = |_: &str| true;
        let lets_go = |k: &str| !["ball_safari", "ball_net", "ball_dive", "ball_nest", "ball_repeat", "ball_timer", "ball_luxury"].contains(&k);
        assert_eq!(
            ball_models(&[4, 3, 2, 1, 12, 8], &lets_go),
            [Some("ball_poke"), Some("ball_great"), Some("ball_ultra"), Some("ball_master"), Some("ball_premier"), Some("ball_premier")]
        );
        // With Brilliant Diamond's balls in the game the NEST BALL is its own.
        assert_eq!(ball_models(&[4, 8], &all), [Some("ball_poke"), Some("ball_nest")]);
        // A kind whose model the install lacks keeps the POKe BALL's; with none of them the ball is drawn plain.
        let no_great = |k: &str| k != "ball_great";
        assert_eq!(ball_models(&[3, 2], &no_great), [Some("ball_poke"), Some("ball_ultra")]);
        assert_eq!(ball_models(&[3], &|_: &str| false), [None]);
        assert!(ball_models(&[], &all).is_empty());
    }

}
