//! The Pokemon Center's healing drawn as a scene (BL-3194): the balls of the team on the healing machine, one by one,
//! each Let's Go's model of the ball its Pokemon was caught in; the glow over them and the machine's pulse while the
//! jingle plays; the nurse turned to the machine, and her bow. The rules and FireRed's frame counts are heal_scene.rs;
//! the clock is the sound player's own (sound.rs `heal_frame`): the sight and the sounds begin and end together, and
//! nothing the player holds hurries them. The healing itself, the words and the sounds stay the nurse's script's.
use super::{exhibit::{self, Closeup}, field_screen::Field, models, persistence::Session, scene_anim::SceneAnimRoot, sound_device::SoundPlayer, zone_scene::ZoneHeal, Preferences, Simulation};
use bevy::camera::primitives::Aabb;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use firered_native_prototype::heal_scene::{self, Machine, Timeline};
use firered_native_prototype::{Cell, Service};

/// A ball on the machine is the one size a ball is in the whole game (battle_stage.rs `BALL_SCALE`: Let's Go's own, 8.5 cm
/// across); the machine's cups take it as it is. No second number: the places are fractions of the machine's own rectangle
/// (`heal_scene::places`), so nothing of the machine asks the ball to be larger; the glow and the pulse scale with the radius.
use super::battle_stage::{BALL_RADIUS, BALL_SCALE};
use super::letsgo_material::FieldMaterial;
/// How far from the nurse a made machine is still hers, in cells.
const HEAL_REACH: f32 = 6.;

/// The rectangle of the plan around the balls' places.
fn around(balls: &[[f32; 3]]) -> firered_native_prototype::floor_geom::Rect {
    let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
    for b in balls {
        lo = [lo[0].min(b[0] - BALL_RADIUS * 2.), lo[1].min(b[2] - BALL_RADIUS * 2.)];
        hi = [hi[0].max(b[0] + BALL_RADIUS * 2.), hi[1].max(b[2] + BALL_RADIUS * 2.)];
    }
    firered_native_prototype::floor_geom::Rect { lo, hi }
}

/// The machine a made room's rows give the nurse on `nurse`: the nearest within a room's reach of her that says where its balls stand.
fn made_machine<'a>(rows: impl Iterator<Item = &'a firered_native_prototype::world_zone::Heal>, nurse: Cell) -> Option<(Machine, &'a firered_native_prototype::world_zone::Heal)> {
    let near = Vec3::new(nurse.0 as f32, 0., nurse.1 as f32);
    let flat = |h: &firered_native_prototype::world_zone::Heal| Vec3::new(h.at[0], 0., h.at[2]).distance(near);
    rows.filter(|h| flat(h) < HEAL_REACH && !h.balls.is_empty())
        .min_by(|a, b| flat(a).total_cmp(&flat(b)))
        .map(|h| (Machine { rect: around(&h.balls), front: firered_native_prototype::floor_geom::Side::South }, h))
}

/// The machine's screen from its piece's own origin: half its width, its foot and its head (metres; Let's Go's `display01_com_pc`).
const SCREEN_HALF: f32 = 2.09;
const SCREEN_FOOT: f32 = 0.67;
const SCREEN_HEAD: f32 = 2.9;

/// Let's Go's eye while the machine works (its own frames of the heal): over the nurse's head, this far above the floor and from the
/// screen, looking down this much at the screen's middle. From there the six places lie at the picture's lower edge and whoever stands
/// behind the counter is under it: nobody is hidden.
const EYE_UP: f32 = 3.15;
const EYE_BACK: f32 = 3.4;
const EYE_DOWN_DEGREES: f32 = 24.;

/// The camera while the machine works: straight before the screen from the player's side. The screen's side is told by where the
/// places lie from the piece's origin, so a turned machine is followed; a picture narrower than 16:9 stands further back. None with
/// no place to tell the side by.
fn heal_view(origin: Vec3, balls: &[[f32; 3]], aspect: f32) -> Option<Closeup> {
    let middle = balls.iter().map(|b| Vec3::from(*b)).sum::<Vec3>() / balls.len().max(1) as f32;
    let back = Vec3::new(origin.x - middle.x, 0., origin.z - middle.z).try_normalize()?;
    let down = EYE_DOWN_DEGREES.to_radians();
    let target = Vec3::new(origin.x, origin.y + EYE_UP - EYE_BACK * down.tan(), origin.z);
    let look = back * down.cos() - Vec3::Y * down.sin();
    let far = EYE_BACK / down.cos() * (16. / 9. / aspect.max(0.1)).max(1.);
    Some(Closeup { eye: target - look * far, target })
}

/// A ball is put down over this many frames (it grows from nothing to its size).
const POP: f32 = 6.;
/// How far above the machine's top a Let's Go ball stands (a hair, so it never sinks into it).
const LIFT: f32 = 0.004;
/// Where the top of the machine lies in a Center drawn as FireRed's blocks (its machine cells are solid blocks there, as every
/// solid cell of such a room is): the top of that block, never the floor beneath it.
const FLAT_TOP: f32 = firered_native_prototype::furniture_plan::BLOCK_TOP;
/// The warm colour of the glow.
const WARM: [f32; 3] = [1.0, 0.86, 0.35];

/// Where a ball stands on the machine: its bottom (a Let's Go model stands on its origin) a hair above the machine's top at its place.
pub(super) fn seat(top: f32, at: [f32; 2]) -> Vec3 {
    Vec3::new(at[0], top + LIFT, at[1])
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

/// The screen's picture of a member: its party icon, where the install has it (`has`: a file under the assets).
fn card_picture(has: &dyn Fn(&str) -> bool, kind: &str) -> Option<String> {
    let file = super::portraits::icon_path(kind);
    has(&file).then_some(file)
}

/// The screen's shell of the machine whose piece is `piece` (its part named `box`): the box around it in the world, its mesh and
/// its material, which the screen's clip slides.
fn shell_of(piece: Entity, children: &Query<&Children>, names: &Query<&Name>, meshes: &Query<(&Aabb, &GlobalTransform)>,
    drawn: &Query<(&Mesh3d, &MeshMaterial3d<FieldMaterial>)>) -> Option<(heal_scene::Glass, Handle<Mesh>, Handle<FieldMaterial>)> {
    let node = children.iter_descendants(piece).find(|e| names.get(*e).is_ok_and(|n| n.as_str() == "box"))?;
    let part = std::iter::once(node).chain(children.iter_descendants(node)).find(|e| drawn.get(*e).is_ok() && meshes.get(*e).is_ok())?;
    let (aabb, place) = meshes.get(part).ok()?;
    let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
    for k in 0..8 {
        let side = Vec3::new(if k & 1 == 0 { -1. } else { 1. }, if k & 2 == 0 { -1. } else { 1. }, if k & 4 == 0 { -1. } else { 1. });
        let corner = place.transform_point(Vec3::from(aabb.center) + Vec3::from(aabb.half_extents) * side);
        (lo, hi) = (lo.min(corner), hi.max(corner));
    }
    let (mesh, material) = drawn.get(part).ok()?;
    Some((heal_scene::Glass { lo: lo.to_array(), hi: hi.to_array() }, mesh.0.clone(), material.0.clone()))
}

/// The shell's floor as a mesh: the flat box `flat` in the world, drawn from both sides, with the shell's own first normal, picture
/// place and colour (the shell samples one place of its picture all over), so that it reads as one with the walls.
fn floor_mesh(shell: &Mesh, flat: &heal_scene::Glass) -> Option<Mesh> {
    use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues as V};
    let (lo, hi) = (flat.lo, flat.hi);
    let at = vec![[lo[0], lo[1], lo[2]], [hi[0], lo[1], lo[2]], [hi[0], lo[1], hi[2]], [lo[0], lo[1], hi[2]]];
    let mut out = Mesh::new(PrimitiveTopology::TriangleList, default());
    out.insert_attribute(Mesh::ATTRIBUTE_POSITION, at);
    let normal = match shell.attribute(Mesh::ATTRIBUTE_NORMAL)? { V::Float32x3(n) => *n.first()?, _ => return None };
    out.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![normal; 4]);
    let uv = match shell.attribute(Mesh::ATTRIBUTE_UV_0)? { V::Float32x2(u) => *u.first()?, _ => return None };
    out.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![uv; 4]);
    if let Some(V::Float32x4(c)) = shell.attribute(Mesh::ATTRIBUTE_COLOR) {
        out.insert_attribute(Mesh::ATTRIBUTE_COLOR, vec![*c.first()?; 4]);
    }
    out.insert_indices(Indices::U32(vec![0, 1, 2, 0, 2, 3, 2, 1, 0, 3, 2, 0]));
    Some(out)
}

/// How a picture is drawn on the glass: the upper of the icon's two frames, square, and never faded.
fn card_material(picture: Handle<Image>) -> StandardMaterial {
    StandardMaterial { base_color_texture: Some(picture), uv_transform: bevy::math::Affine2::from_scale(Vec2::new(1., 0.5)), unlit: true,
        alpha_mode: AlphaMode::Blend, double_sided: true, cull_mode: None, ..default() }
}

/// The glass of the machine whose piece is `piece`: the box, in the world, of the meshes under its glass part.
fn glass_of(piece: Entity, children: &Query<&Children>, names: &Query<&Name>, meshes: &Query<(&Aabb, &GlobalTransform)>) -> Option<heal_scene::Glass> {
    let parts = children.iter_descendants(piece).filter(|e| names.get(*e).is_ok_and(|n| n.as_str().starts_with(heal_scene::GLASS)));
    let boxes = parts.flat_map(|part| std::iter::once(part).chain(children.iter_descendants(part))).filter_map(|e| meshes.get(e).ok()).map(|(aabb, place)| {
        let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
        for k in 0..8 {
            let side = Vec3::new(if k & 1 == 0 { -1. } else { 1. }, if k & 2 == 0 { -1. } else { 1. }, if k & 4 == 0 { -1. } else { 1. });
            let corner = place.transform_point(Vec3::from(aabb.center) + Vec3::from(aabb.half_extents) * side);
            (lo, hi) = (lo.min(corner), hi.max(corner));
        }
        (heal_scene::GLASS, lo.to_array(), hi.to_array())
    });
    heal_scene::glass(boxes)
}

/// The kinds the screen's cards show, in the team's order (the order the balls go down in).
pub(super) fn card_kinds(data: &firered_native_prototype::core::Data, team: &[firered_native_prototype::core::Pokemon]) -> Vec<String> {
    team.iter().map(|m| models::pokemon_key(data, m)).collect()
}

/// One picture of the screen: its quad and its place on the glass.
struct Card {
    root: Entity,
    spot: Vec3,
    material: Handle<StandardMaterial>,
}

#[derive(Component)]
pub(super) struct HealPart;

struct Ball {
    /// Drawn as a plain sphere: no model of any ball is in the game.
    plain: bool,
    root: Entity,
}

struct Show {
    timeline: Timeline,
    map: String,
    nurse: u16,
    /// The way she faces while the machine works.
    face: Cell,
    machine: Machine,
    /// The machine's piece's origin and its places: the view while it works is told by them.
    stood: (Vec3, Vec<[f32; 3]>),
    top: f32,
    spots: Vec<[f32; 2]>,
    balls: Vec<Ball>,
    cards: Vec<Card>,
    /// The middle of the glass, where the pictures draw together.
    middle: Vec3,
    /// What the balls' model (8.5 cm) is drawn by, so that it fills Let's Go's share of the cups.
    fit: f32,
    /// The floor that closes the screen's shell while the eye is above it.
    floor: Option<Entity>,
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
    /// The strongest glow of a ball.
    pub glow: f32,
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
    /// The map whose machine has run while the nurse's script has not ended: its screen stays at its end.
    ran: Option<String>,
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
    (s, catalog, time): (Res<Simulation>, Res<models::Catalog>, Res<Time>),
    (mut meshes, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    mut placed: Query<(&mut Transform, &mut Visibility), (With<HealPart>, Without<models::Character>)>,
    mut lights: Query<&mut PointLight, With<HealPart>>,
    mut people: Query<(&models::Character, &mut Transform), Without<HealPart>>,
    (server, mut screens): (Res<AssetServer>, Query<(Entity, &ZoneHeal, Option<&mut SceneAnimRoot>)>),
    (children, names, drawn_meshes, shells): (Query<&Children>, Query<&Name>, Query<(&Aabb, &GlobalTransform)>, Query<(&Mesh3d, &MeshMaterial3d<FieldMaterial>)>),
    (mut view, windows): (ResMut<exhibit::View>, Query<&Window, With<bevy::window::PrimaryWindow>>),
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
            }
            for card in &sc.cards {
                c.entity(card.root).despawn();
            }
            if let Some(floor) = sc.floor {
                c.entity(floor).despawn();
            }
            c.entity(sc.light).despawn();
        }
    }
    // It begins with the effect (the script's dofieldeffect), once, where the nurse's machine is.
    if heal.scene.is_none() && !heal.begun && frame.is_some() {
        heal.begun = true;
        if let Some(nurse) = nurse_of(map, field.selected_person()).filter(|_| map.indoor) {
            // A made place's machine says where its balls and cards stand; a nurse with none has no scene (no old room builder is asked).
            if let Some((machine, said)) = made_machine(screens.iter().map(|(_, h, _)| &h.0), nurse.at) {
                let keys = ball_models(&team, &|k| catalog.has(k));
                let timeline = Timeline::new(team.len());
                let spots: Vec<[f32; 2]> = said.balls.iter().take(timeline.mons).map(|b| [b[0], b[2]]).collect();
                // BL-3269: each ball stands on the machine's surface where it lies (its back panel is higher than its tray); the machine's
                // highest point only where its surface is not known (an import from before).
                let levels: Vec<f32> = said.balls.iter().take(spots.len()).map(|b| b[1] - LIFT).collect();
                let top = if levels.is_empty() { FLAT_TOP } else { levels.iter().sum::<f32>() / levels.len() as f32 };
                heal.seen = Seen { started: true, keys: keys.clone(), top, centre: machine.rect.centre(), ..default() };
                let [cx, cz] = machine.rect.centre();
                let [w, d] = machine.rect.size();
                let hidden = || (Visibility::Hidden, NotShadowCaster, NotShadowReceiver, HealPart);
                let fit = heal_scene::ball_width(&said.balls).map_or(1., |w| w / (2. * BALL_RADIUS));
                let plain = meshes.add(Sphere::new(BALL_RADIUS).mesh().build());
                let plain_material = materials.add(StandardMaterial { base_color: Color::srgb(0.9, 0.15, 0.12), perceptual_roughness: 0.4, ..default() });
                let mut balls = Vec::new();
                for (k, at) in spots.iter().enumerate() {
                    let base = seat(levels[k], *at);
                    let middle = base + Vec3::Y * BALL_RADIUS * fit;
                    let root = match keys.get(k).copied().flatten() {
                        Some(key) => c.spawn((SceneRoot(catalog.scene(key)), Transform::from_translation(base).with_scale(Vec3::ZERO), hidden())).id(),
                        None => c.spawn((Mesh3d(plain.clone()), MeshMaterial3d(plain_material.clone()), Transform::from_translation(middle).with_scale(Vec3::ZERO), hidden())).id(),
                    };
                    balls.push(Ball { plain: keys.get(k).copied().flatten().is_none(), root });
                }
                // The pictures lie on the machine's own glass, seen from the side its places are on; a machine whose glass is not
                // there shows none.
                let toward = said.balls.iter().map(|b| Vec3::from(*b)).sum::<Vec3>() / said.balls.len().max(1) as f32 - Vec3::from(said.at);
                let front = Vec2::new(toward.x, toward.z).normalize_or(Vec2::Y);
                let piece = screens.iter().find(|(_, h, _)| h.0.at == said.at).map(|(e, ..)| e);
                let glass = piece.and_then(|e| glass_of(e, &children, &names, &drawn_meshes));
                let mut cards = Vec::new();
                let middle = glass.map_or(Vec3::ZERO, |g| {
                    let kinds = card_kinds(&session.data, &session.state.party);
                    let has = |file: &str| models::asset_root().join(file).is_file();
                    for (kind, (spot, side)) in kinds.iter().zip(heal_scene::card_boxes(&g, front.to_array(), timeline.mons)) {
                        let Some(file) = card_picture(&has, kind) else { continue };
                        let material = materials.add(card_material(server.load(file)));
                        let spot = Vec3::from(spot);
                        let place = Transform::from_translation(spot).with_rotation(Quat::from_rotation_y(front.x.atan2(front.y))).with_scale(Vec3::ZERO);
                        let root = c.spawn((Mesh3d(meshes.add(Rectangle::new(side, side))), MeshMaterial3d(material.clone()), place, hidden())).id();
                        cards.push(Card { root, spot, material });
                    }
                    let centre = heal_scene::card_boxes(&g, front.to_array(), 2)[1].0;
                    Vec3::new(centre[0], (g.lo[1] + g.hi[1]) / 2., centre[2])
                });
                let floor = piece.zip(glass).and_then(|(e, g)| {
                    let (shell, mesh, material) = shell_of(e, &children, &names, &drawn_meshes, &shells)?;
                    let flat = heal_scene::shell_floor(&shell, &g);
                    let mesh = meshes.get(&mesh)?;
                    let made = floor_mesh(mesh, &flat)?;
                    Some(c.spawn((Mesh3d(meshes.add(made)), MeshMaterial3d(material), Transform::IDENTITY, NotShadowCaster, NotShadowReceiver, HealPart)).id())
                });
                let light = c
                    .spawn((
                        PointLight { color: Color::srgb(WARM[0], WARM[1], WARM[2]), intensity: 0., range: 4., shadows_enabled: false, ..default() },
                        Transform::from_xyz(cx, top + 0.55, cz),
                        HealPart,
                    ))
                    .id();
                let [nx, nz] = [nurse.at.0 as f32, nurse.at.1 as f32];
                heal.scene = Some(Show { timeline, map: s.game.map.clone(), nurse: nurse.local_id, face: heal_scene::facing_toward([nx, nz], [cx, cz]), machine, middle, fit, stood: (Vec3::from(said.at), said.balls.clone()), cards, top, spots, balls, floor, light });
            }
        }
    }
    // The made machine's screen: at rest at its clip's first frame, run from the jingle and held at its end until the nurse's
    // script is over.
    if heal.scene.is_some() {
        heal.ran = Some(s.game.map.clone());
    } else if !field.active() || heal.ran.as_ref().is_some_and(|map| *map != s.game.map) {
        heal.ran = None;
    }
    let now = time.elapsed_secs_f64();
    let running = match (&heal.scene, frame) {
        (Some(sc), Some(f)) => sc.timeline.screen(f),
        _ => None,
    };
    let running = heal_scene::screen_time(running, heal.scene.is_none() && heal.ran.is_some());
    for (_, _, root) in &mut screens {
        let Some(mut root) = root else { continue };
        let end = (root.data.frames.saturating_sub(1)) as f64 / root.data.fps as f64;
        if let Some(bound) = root.bound.as_mut() {
            bound.start = now - running.map_or(0., |s| s.min(end));
        }
    }
    // The balls, the glow and the machine's pulse at this frame of the effect.
    if let (Some(sc), Some(f)) = (&heal.scene, frame) {
        let on = f < sc.timeline.balls_go();
        let fit = sc.fit;
        let (mut drawn, mut drawn_glow) = (0, 0f32);
        for (k, ball) in sc.balls.iter().enumerate() {
            let since = f.saturating_sub(sc.timeline.placed_at(k)) as f32;
            let shown = f >= sc.timeline.placed_at(k);
            let grow = (since / POP).clamp(0., 1.);
            // A small overshoot as it lands.
            let size = if grow < 1. { grow * (1. + 0.25 * (1. - grow)) } else { 1. };
            if let Ok((mut t, mut v)) = placed.get_mut(ball.root) {
                *v = if shown { Visibility::Inherited } else { Visibility::Hidden };
                drawn += usize::from(shown);
                // A plain ball is a sphere of its own size; a model is made small and drawn at the stage's scale.
                t.scale = Vec3::splat(if ball.plain { size } else { BALL_SCALE * size } * fit);
            }
            let glow = if on { sc.timeline.glow(f, k) } else { 0. };
            if shown {
                drawn_glow = drawn_glow.max(glow);
            }
        }
        for (k, card) in sc.cards.iter().enumerate() {
            let shown = sc.timeline.card(f, k);
            if let Ok((mut t, mut v)) = placed.get_mut(card.root) {
                *v = if shown.is_some() { Visibility::Inherited } else { Visibility::Hidden };
                if let Some((rise, together)) = shown {
                    let (at, size) = heal_scene::card_pose(card.spot.to_array(), sc.middle.to_array(), rise, together);
                    t.translation = Vec3::from(at);
                    t.scale = Vec3::splat(size * f.checked_sub(sc.timeline.light_from()).map_or(1., heal_scene::card_bounce));
                    if let Some(m) = materials.get_mut(&card.material) {
                        m.base_color = Color::WHITE.with_alpha(heal_scene::card_alpha(together));
                    }
                }
            }
        }
        heal.seen.balls = heal.seen.balls.max(drawn);
        heal.seen.glow = heal.seen.glow.max(drawn_glow);
        let lit: f32 = if on { (0..sc.balls.len()).map(|k| sc.timeline.glow(f, k)).sum::<f32>() / sc.balls.len().max(1) as f32 } else { 0. };
        let pulse = sc.timeline.monitor(f);
        if let Ok(mut l) = lights.get_mut(sc.light) {
            l.intensity = 260_000. * (pulse * 0.6 + lit * 0.5).min(1.);
        }
    }
    // While the effect lasts the view is Let's Go's; it then goes straight back to play's.
    let aspect = windows.single().map_or(16. / 9., |w| w.width() / w.height().max(1.));
    let framed = heal.scene.as_ref().zip(frame).and_then(|(sc, _)| heal_view(sc.stood.0, &sc.stood.1, aspect));
    if view.framed != framed {
        view.framed = framed;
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

    /// A nurse's machine is the made room's own: with none within her reach there is no scene, and nothing asks the old room builder.
    #[test]
    fn a_nurse_reaches_only_a_made_machine() {
        let row = |x: f32| firered_native_prototype::world_zone::Heal { at: [x, 0., 2.], balls: vec![[x, 1., 2.]], cards: vec![], screen: None };
        let nurse = Cell(5, 2);
        assert!(made_machine([].into_iter(), nurse).is_none());
        let far = row(40.);
        assert!(made_machine([&far].into_iter(), nurse).is_none());
        let (near, further) = (row(4.), row(8.));
        let (machine, said) = made_machine([&further, &near].into_iter(), nurse).expect("hers");
        assert_eq!((said.at[0], machine.rect.centre()), (4., [4., 2.]));
    }

    /// One to six balls on the machine: each at a place of the rule, its bottom on the machine's top (a plain ball's centre one
    /// radius above it), all of them the game's one ball size.
    #[test]
    fn each_ball_stands_with_its_bottom_on_the_machine_at_its_place() {
        let m = heal_scene::Machine { rect: firered_native_prototype::floor_geom::Rect { lo: [3.04, 1.04], hi: [4.96, 1.96] }, front: firered_native_prototype::floor_geom::Side::South };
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

    /// The screen's picture of a member is FireRed's party icon, its first frame, never the battle portrait, and opaque.
    #[test]
    fn a_screen_picture_is_the_party_icons_first_frame() {
        let all = |_: &str| true;
        assert_eq!(card_picture(&all, "pikachu"), Some("battle/pikachu_icon.png".into()));
        assert_eq!(card_picture(&|_: &str| false, "pikachu"), None);
        let m = card_material(Handle::default());
        assert_eq!(m.base_color.alpha(), 1.);
        assert_eq!(m.uv_transform.transform_point2(Vec2::ONE), Vec2::new(1., 0.5), "the upper of its two frames");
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

    /// BUG-5e1a7b8b: while the machine works the view is Let's Go's, straight before the screen, the screen whole and all six places in
    /// it above the text box, however the machine is turned. The speaker's camera stood to the nurse's side and cut the screen.
    #[test]
    fn the_heal_is_seen_straight_before_the_screen_with_every_place_in_it() {
        let aspect = 16. / 9.;
        for turn in [0., std::f32::consts::FRAC_PI_2] {
            let (origin, turned) = (Vec3::new(9., 0., 2.96), Quat::from_rotation_y(turn));
            // Viridian City's machine: its six places from the piece's origin.
            let places = [[-0.46, 0.73, 0.62], [0., 0.73, 0.62], [0.46, 0.73, 0.62], [-0.46, 0.73, 1.], [0., 0.73, 1.], [0.46, 0.73, 1.]];
            let balls: Vec<[f32; 3]> = places.iter().map(|b| (origin + turned * Vec3::from(*b)).to_array()).collect();
            let view = heal_view(origin, &balls, aspect).expect("the heal has a view of its own");
            let ahead = turned * Vec3::NEG_Z;
            let right = ahead.cross(Vec3::Y);
            assert!((view.eye - origin).dot(right).abs() < 0.01 && (view.target - origin).dot(right).abs() < 0.01, "straight before the screen's middle: {view:?}");
            assert!((view.eye - origin).dot(ahead) < 0., "from the player's side");
            let mut seen: Vec<Vec3> = [-1., 1.].iter().flat_map(|x| [SCREEN_FOOT, SCREEN_HEAD].map(|y| origin + turned * Vec3::new(x * SCREEN_HALF, y, 0.))).collect();
            seen.extend(balls.iter().map(|b| Vec3::from(*b)));
            for point in seen {
                let at = exhibit::ndc(view.eye, view.target, point, aspect).expect("in front of the eye");
                assert!(at.x.abs() <= 1. && at.y.abs() <= 1., "{point} at {at} (turn {turn})");
            }
            let edge = exhibit::ndc(view.eye, view.target, origin + turned * Vec3::new(SCREEN_HALF, 1.8, 0.), aspect).unwrap();
            assert!(edge.x.abs() > 0.5, "the screen fills the picture: its edge at {edge}");
            let y_of = |p: Vec3| exhibit::ndc(view.eye, view.target, p, aspect).map(|at| at.y);
            let lowest = balls.iter().filter_map(|b| y_of(Vec3::from(*b))).fold(1., f32::min);
            assert!(lowest < -0.7, "the six places are at the lower edge: {lowest}");
            // The made Centers' nurse stands on cell (9, 5), her machine's piece at (9, 2.96); a head 1.7 up is under the picture.
            let head = origin + turned * Vec3::new(0., 1.7, 5. - 2.96);
            assert!(y_of(head).is_none_or(|y| y < -1.), "she is under the picture, not hidden: {:?}", y_of(head));
        }
    }

}
