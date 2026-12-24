//! Bill's teleporter scene drawn (0.12.0): the Sea Cottage's two machines and the cable between them lit as FireRed's
//! own frames light them (teleporter_scene.rs). Each machine has its lamp (green, then yellow and red while its housing
//! works) and a door that opens and glows half or fully with the housing; a soft light of the lamp's colour pulses with
//! them. The cable's ball is a bright bead that runs along the cable with a light of its own. Every cell comes from the
//! map's metatiles (`Machines::find`), none is listed here. The scene itself is the script's: this only shows what the
//! field's `teleporter` says.
//!
//! Two ways to draw it, by what the room is:
//! - A room built from Let's Go's pieces (BILL's look, 0.12.0): every look is placed from the placed piece's box
//!   (`PlacedPiece`, which the room builder leaves on the machines and the cable): the lamp bead on the machine's top at its
//!   front, the door's glow on its front, the bead along the cable's front at its middle height over the piece's length cut
//!   into the cable's cells. The machine's own door, when the import cut it out as a piece of its own (`PlacedDoor`), slides
//!   up into the machine by its own height as the door opens; with no door of its own, a pair of leaves slides apart on
//!   the machine's front, as before.
//! - A room drawn as FireRed's blocks (the assets are missing): today's drawing on the block tops (`TOP`).
use super::{field_screen::Field, Simulation};
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use firered_native_prototype::floor_geom::Side;
use firered_native_prototype::teleporter_scene::{Lamp, Machine, Machines};

/// Where the top of a wall block of a map drawn as plain blocks lies (presentation.rs spawn_map_blocks: 0.55 high, its
/// wooden cap 0.08 thick).
const TOP: f32 = 0.62;
/// How high a door's leaves stand on the block's front face, and how wide a door is.
const LEAF_HEIGHT: f32 = 0.5;
const DOOR_WIDTH: f32 = 0.9;

#[derive(Component)]
pub(super) struct TeleporterPart;

/// A Sea Cottage machine or its cable as the room builder placed it: its box in the room (map x, y, z) and the side it faces.
#[derive(Component)]
pub(super) struct PlacedPiece {
    pub map: String,
    pub kind: String,
    pub lo: Vec3,
    pub hi: Vec3,
    pub front: Side,
    /// The box of the lamp the import left out of the piece (its dome), in the room.
    pub lamp: Option<(Vec3, Vec3)>,
    /// The lamp's own mesh and where its piece stands, when the import wrote it (BUG-b28c2333).
    pub lamp_mesh: Option<(Handle<Mesh>, Transform)>,
}
/// A machine's door cut out of its piece: where its scene stands (`base`) and how it is scaled, its box in the room, and the side it faces.
#[derive(Component)]
pub(super) struct PlacedDoor {
    pub map: String,
    pub base: Vec3,
    pub scale: Vec3,
    pub lo: Vec3,
    pub hi: Vec3,
}

/// One machine as drawn: its box, the side it faces, and its door's box when the door is a piece of its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Pod {
    pub lo: Vec3,
    pub hi: Vec3,
    pub front: Side,
    pub door: Option<(Vec3, Vec3)>,
    /// The box of its lamp, when the import cut the lamp out of the machine.
    pub lamp: Option<(Vec3, Vec3)>,
}
/// The room's pieces the lights go on: the machines in `Machines`' order (right, left) and the cable.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Built {
    pub pods: [Pod; 2],
    pub cable: Option<(Vec3, Vec3, Side)>,
}

/// The unit vectors of a side: forward (the way its front looks) and across (along its face).
fn axes(side: Side) -> (Vec3, Vec3) {
    let s = side.step();
    let front = Vec3::new(s.0 as f32, 0., s.1 as f32);
    (front, Vec3::new(front.z.abs(), 0., front.x.abs()))
}
/// A box's size along the front and along the face.
fn extent(lo: Vec3, hi: Vec3, side: Side) -> (f32, f32) {
    let (front, across) = axes(side);
    let d = hi - lo;
    (d.dot(front).abs(), d.dot(across).abs())
}

/// The lamp: where the lit part lies and its size. A machine whose lamp the import cut out has it lit in its own place and shape (the
/// box of the dome); with none, a bead on the machine's top at the middle of its front.
pub(super) fn lamp_shape(p: &Pod) -> (Vec3, Vec3) {
    match p.lamp {
        Some((lo, hi)) => ((lo + hi) / 2., Vec3::new((hi.x - lo.x).max(0.05), (hi.y - lo.y).max(0.05), (hi.z - lo.z).max(0.05))),
        None => (lamp_spot(p), Vec3::new(0.3, 0.08, 0.3)),
    }
}
/// BUG-b28c2333 (bill-green-cards): the lamp the import cut out is Let's Go's dome, so it is lit round (`dome`), never as a flat block that stood over the
/// machine like a green card; a lamp of our own on a block top stays a block.
pub(super) fn lamp_mesh<M>(pod: Option<&Pod>, dome: M, block: M) -> M {
    if pod.is_some_and(|p| p.lamp.is_some()) { dome } else { block }
}
/// BUG-b28c2333: a lamp whose own mesh the import wrote is that mesh where its piece stands; else the lit shape (`lamp_mesh`) at the lamp's place.
pub(super) fn lamp_drawn<M>(own: Option<(M, Transform)>, shape: M, at: Vec3, scale: Vec3) -> (M, Transform) {
    own.unwrap_or_else(|| (shape, Transform::from_translation(at).with_scale(scale)))
}
/// Where the lamp's bead lies on a machine with no lamp part of its own: its top, at the middle of its front.
pub(super) fn lamp_spot(p: &Pod) -> Vec3 {
    let (front, _) = axes(p.front);
    let (depth, _) = extent(p.lo, p.hi, p.front);
    let c = (p.lo + p.hi) / 2.;
    Vec3::new(c.x, p.hi.y + 0.03, c.z) + front * (depth / 2. - 0.14).max(0.)
}
/// The door's glow: the middle of the door's front face (the door's own box, or the lower half of the machine's front), and its
/// width and height; a door of its own is as high as it is, the machine's front shows a door of today's size.
pub(super) fn door_spot(p: &Pod) -> (Vec3, f32, f32, Vec3) {
    let (front, _) = axes(p.front);
    let (lo, hi) = p.door.unwrap_or((p.lo, p.hi));
    let (depth, width) = extent(lo, hi, p.front);
    let c = (lo + hi) / 2.;
    let face = Vec3::new(c.x, 0., c.z) + front * (depth / 2. + 0.012);
    match p.door {
        Some(_) => (Vec3::new(face.x, lo.y, face.z), width, hi.y - lo.y, front),
        None => (Vec3::new(face.x, p.lo.y, face.z), DOOR_WIDTH.min(width), LEAF_HEIGHT, front),
    }
}
/// The bead's place for the cable's `i`-th cell of `n` counted from the right machine: along the cable's front at its middle height, the
/// piece's length cut into the cable's cells.
pub(super) fn bead_spot(cable: (Vec3, Vec3, Side), right: Vec3, left: Vec3, i: usize, n: usize) -> Vec3 {
    let (lo, hi, side) = cable;
    let (front, _) = axes(side);
    let (depth, _) = extent(lo, hi, side);
    let c = (lo + hi) / 2.;
    let mut along = Vec3::new(left.x - right.x, 0., left.z - right.z);
    along = if along.length() > 1e-4 { along.normalize() } else { Vec3::NEG_X };
    let half = ((hi - lo).dot(along)).abs() / 2.;
    let t = (i as f32 + 0.5) / n.max(1) as f32;
    let start = Vec3::new(c.x, 0., c.z) - along * half;
    let at = start + along * (2. * half * t) + front * (depth / 2. + 0.04);
    Vec3::new(at.x, (lo.y + hi.y) / 2., at.z)
}

/// The two machines and the pipe of Let's Go's own cottage (room r025r0101, a made zone), measured from its model in the
/// room's metres: the room builder places no piece in a made zone.
pub(super) fn made_cottage() -> Built {
    let spot = |x: f32, y: f32, z: f32| Vec3::from(firered_native_prototype::world_zone::placed([x, y, z]));
    let pod = |from: f32, to: f32| {
        let (lo, hi) = (spot(from, 0.23, 2.67), spot(to, 2.04, 3.91));
        Pod { lo, hi, front: Side::South, door: Some((lo, hi)), lamp: None }
    };
    Built { pods: [pod(9.94, 10.94), pod(5.48, 6.48)], cable: Some((spot(5.50, 2.81, 2.67), spot(10.92, 3.04, 3.62), Side::South)) }
}

/// The pieces of the map `map` the lights go on, when the room is built: a machine for each of `machines`' lamps, matched by x, and
/// the cable. None when the room has no machine piece (the assets are missing: FireRed's blocks).
pub(super) fn gather<'a>(map: &str, machines: &Machines, pieces: impl Iterator<Item = &'a PlacedPiece>, doors: &[(&PlacedDoor,)]) -> Option<Built> {
    let pieces: Vec<&PlacedPiece> = pieces.filter(|p| p.map == map).collect();
    let near = |x: f32, kind: &str| {
        pieces
            .iter()
            .filter(|p| p.kind == kind && p.lo.x - 0.6 <= x && x <= p.hi.x + 0.6)
            .min_by(|a, b| ((a.lo.x + a.hi.x) / 2. - x).abs().total_cmp(&((b.lo.x + b.hi.x) / 2. - x).abs()))
            .copied()
    };
    let pod = |m: Machine| {
        let p = near(m.light.0 as f32, "teleporter")?;
        let door = doors
            .iter()
            .map(|d| d.0)
            .filter(|d| d.map == map && (d.base.x - (p.lo.x + p.hi.x) / 2.).abs() < 0.6)
            .map(|d| (d.lo, d.hi))
            .next();
        Some(Pod { lo: p.lo, hi: p.hi, front: p.front, door, lamp: p.lamp })
    };
    let (right, left) = (pod(machines.right)?, pod(machines.left)?);
    let cable = pieces.iter().find(|p| p.kind == "cable").map(|p| (p.lo, p.hi, p.front));
    Some(Built { pods: [right, left], cable })
}

struct Door {
    left: Entity,
    right: Entity,
    inside: Entity,
    top: Entity,
    light: Entity,
    leaf_material: Handle<StandardMaterial>,
    inside_material: Handle<StandardMaterial>,
    top_material: Handle<StandardMaterial>,
}
struct Parts {
    machines: Option<Machines>,
    /// The room's own pieces the lights are on (None: FireRed's blocks).
    built: Option<Built>,
    lamp: [Entity; 2],
    lamp_material: [Handle<StandardMaterial>; 2],
    doors: [Door; 2],
    bars: Vec<Entity>,
    ball: Entity,
    ball_halo: Entity,
    ball_light: Entity,
    ball_material: Handle<StandardMaterial>,
}

#[derive(Resource, Default)]
pub(super) struct TeleporterDraw {
    parts: Option<Parts>,
    /// The map and the pieces the lights were last made for (so the map's cells are scanned once for a map, and the lights are made
    /// again when the room's own pieces turn up or go).
    looked: (String, Option<Built>),
}

fn lamp_colour(l: Lamp) -> [f32; 3] {
    match l {
        Lamp::Green => [0.18, 0.9, 0.35],
        Lamp::Yellow => [1.0, 0.86, 0.12],
        Lamp::Red => [1.0, 0.14, 0.1],
    }
}
/// How much of its colour a lamp's own mesh gives out, over what the room's light shows of it.
const LAMP_GLOW: f32 = 0.35;
const LEAF_DARK: [f32; 3] = [0.24, 0.29, 0.38];
const GLOW: [f32; 3] = [0.7, 0.95, 1.0];
const BALL: [f32; 3] = [0.95, 1.0, 0.85];
const CABLE: [f32; 3] = [0.14, 0.34, 0.42];

fn lit(c: [f32; 3], a: f32) -> Color {
    Color::srgba(c[0], c[1], c[2], a)
}
fn unlit(materials: &mut Assets<StandardMaterial>, c: Color, add: bool) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial {
        base_color: c,
        unlit: true,
        alpha_mode: if add { AlphaMode::Add } else { AlphaMode::Opaque },
        double_sided: true,
        cull_mode: None,
        ..default()
    })
}

#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    mut c: Commands,
    mut draw: ResMut<TeleporterDraw>,
    field: Res<Field>,
    s: Res<Simulation>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut placed: Query<(&mut Transform, &mut Visibility), (With<TeleporterPart>, Without<PlacedDoor>)>,
    mut lights: Query<&mut PointLight, With<TeleporterPart>>,
    pieces: Query<&PlacedPiece>,
    mut door_pieces: Query<(&PlacedDoor, &mut Transform), Without<TeleporterPart>>,
) {
    let draw = &mut *draw;
    // The room's own pieces, when it is built; another map or other pieces: the old lights go, the new map's are made when it has machines.
    let found = Machines::find(s.world.map(&s.game.map));
    let built = found.as_ref().and_then(|m| {
        let doors: Vec<(&PlacedDoor,)> = door_pieces.iter().map(|(d, _)| (d,)).collect();
        gather(&s.game.map, m, pieces.iter(), &doors).or_else(|| (!s.world.map(&s.game.map).heights.is_empty()).then(made_cottage))
    });
    if draw.looked.0 != s.game.map || draw.looked.1 != built {
        draw.looked = (s.game.map.clone(), built);
        if let Some(old) = draw.parts.take() {
            despawn(&mut c, &old);
        }
        if let Some(machines) = found {
            let own = [0, 1].map(|i| built.and_then(|b| b.pods[i].lamp).and_then(|lamp| pieces.iter().find(|p| p.map == s.game.map && p.lamp == Some(lamp)).and_then(|p| p.lamp_mesh.clone())));
            draw.parts = Some(spawn(&mut c, &mut meshes, &mut materials, machines, built, own));
        }
    }
    let Some(parts) = &draw.parts else { return };
    let Some(m) = parts.machines.as_ref() else { return };
    let scene = &field.teleporter;
    let mut place = |e: Entity, at: Vec3, scale: Vec3, shown: bool| {
        if let Ok((mut t, mut v)) = placed.get_mut(e) {
            t.translation = at;
            t.scale = scale;
            // Let's Go's scene has its own lights: these are out of it while it plays.
            *v = if shown && scene.replica_left == 0 { Visibility::Inherited } else { Visibility::Hidden };
        }
    };
    for (i, machine) in [m.right, m.left].into_iter().enumerate() {
        let lamp = scene.lamp(i);
        if let Some(mat) = materials.get_mut(&parts.lamp_material[i]) {
            mat.base_color = lit(lamp_colour(lamp), 1.);
            if !mat.unlit {
                mat.emissive = LinearRgba::from(lit(lamp_colour(lamp), 1.)) * LAMP_GLOW;
            }
        }
        let door = &parts.doors[i];
        let level = scene.door_glow(i).level();
        let open = scene.door_open(machine.door);
        if let Some(b) = &parts.built {
            // The room's own machine: the glow on its door's front, the leaves on its front when it has no door of its own.
            let pod = &b.pods[i];
            let (foot, width, high, front) = door_spot(pod);
            let (_, across) = axes(pod.front);
            let own = pod.door.is_some();
            let slide = open * width / 2. * 0.9;
            let mid = foot + Vec3::Y * (LEAF_HEIGHT.min(high) / 2.);
            for (e, side) in [(door.left, -1.), (door.right, 1.)] {
                let leaf = Vec3::new(width / 2., LEAF_HEIGHT.min(high), 0.02);
                let leaf = if across.x > 0.5 { leaf } else { Vec3::new(leaf.z, leaf.y, leaf.x) };
                place(e, mid + across * side * (width / 4. + slide), leaf, !own);
            }
            // The bright inside shows as the door opens: as wide as the door and as high as it is open.
            let shown = Vec3::new(width, high * open.max(0.001), 0.02);
            let shown = if across.x > 0.5 { shown } else { Vec3::new(shown.z, shown.y, shown.x) };
            place(door.inside, foot + Vec3::Y * (shown.y / 2.) - front * 0.004, shown, open > 0.02);
            if let Some(mat) = materials.get_mut(&door.leaf_material) {
                let mix = |k: usize| LEAF_DARK[k] + (GLOW[k] - LEAF_DARK[k]) * level;
                mat.base_color = Color::srgb(mix(0), mix(1), mix(2));
            }
            if let Some(mat) = materials.get_mut(&door.inside_material) {
                mat.base_color = lit(GLOW, 0.85);
            }
            // The housing's glow over the door's front, half or full.
            let veil = Vec3::new(width, high, 0.02);
            let veil = if across.x > 0.5 { veil } else { Vec3::new(veil.z, veil.y, veil.x) };
            place(door.top, foot + Vec3::Y * (high / 2.) + front * 0.006, veil, level > 0.);
            if let Some(mat) = materials.get_mut(&door.top_material) {
                mat.base_color = lit(GLOW, level * 0.45);
            }
        } else {
            // The leaves: shut they meet at the door's middle; open they have slid beyond its sides.
            let (cx, cz) = (machine.door.0 as f32, machine.door.1 as f32 + 0.5 + 0.012);
            let half = DOOR_WIDTH / 2.;
            let slide = open * half * 0.9;
            for (e, side) in [(door.left, -1.), (door.right, 1.)] {
                place(e, Vec3::new(cx + side * (half / 2. + slide), LEAF_HEIGHT / 2., cz), Vec3::new(half, LEAF_HEIGHT, 0.02), true);
            }
            place(door.inside, Vec3::new(cx, LEAF_HEIGHT / 2., cz - 0.004), Vec3::new((DOOR_WIDTH * open).max(0.001), LEAF_HEIGHT, 0.02), open > 0.02);
            if let Some(mat) = materials.get_mut(&door.leaf_material) {
                let mix = |k: usize| LEAF_DARK[k] + (GLOW[k] - LEAF_DARK[k]) * level;
                mat.base_color = Color::srgb(mix(0), mix(1), mix(2));
            }
            if let Some(mat) = materials.get_mut(&door.inside_material) {
                mat.base_color = lit(GLOW, 0.85);
            }
            // The door's top: the housing's glow on the block, seen from above.
            place(door.top, Vec3::new(cx, TOP + 0.006, machine.door.1 as f32), Vec3::new(DOOR_WIDTH, 0.012, DOOR_WIDTH), level > 0.);
            if let Some(mat) = materials.get_mut(&door.top_material) {
                mat.base_color = lit(GLOW, level * 0.7);
            }
        }
        // A soft light, the lamp's colour, over the machine, as bright as its housing works.
        if let Ok(mut l) = lights.get_mut(door.light) {
            let working = if level > 0. { 1. } else { 0.12 };
            l.color = lit(lamp_colour(lamp), 1.);
            l.intensity = 90_000. * working * (0.4 + 0.6 * level.max(open));
        }
    }
    // A door of the machine's own slides up into the machine as it opens: it draws up under its top edge (Let's Go gives the door no
    // slide of its own: the room's animation has no track for it), a hand's breadth left showing when it is wide open.
    for (d, mut t) in &mut door_pieces {
        if d.map != s.game.map {
            continue;
        }
        let machine = if (d.base.x - m.right.door.0 as f32).abs() <= (d.base.x - m.left.door.0 as f32).abs() { m.right } else { m.left };
        let k = 1. - 0.95 * scene.door_open(machine.door);
        t.scale = Vec3::new(d.scale.x, d.scale.y * k, d.scale.z);
        t.translation = d.base + Vec3::Y * (d.hi.y * (1. - k));
    }
    // The cable's bead on the cell FireRed's task has it on, and its light.
    let ball = scene.ball().and_then(|i| m.cable.get(i).copied().map(|cell| (i, cell)));
    match ball {
        Some((i, cell)) => {
            let at = match parts.built.as_ref().and_then(|b| b.cable.map(|cable| (cable, b))) {
                Some((cable, b)) => bead_spot(cable, (b.pods[0].lo + b.pods[0].hi) / 2., (b.pods[1].lo + b.pods[1].hi) / 2., i, m.cable.len()),
                None => Vec3::new(cell.0 as f32, TOP + 0.16, cell.1 as f32 + 0.5),
            };
            place(parts.ball, at, Vec3::splat(0.32), true);
            place(parts.ball_halo, at, Vec3::splat(0.62), true);
            place(parts.ball_light, at + Vec3::Y * 0.3, Vec3::ONE, true);
            if let Ok(mut l) = lights.get_mut(parts.ball_light) {
                l.intensity = 110_000.;
            }
        }
        None => {
            for e in [parts.ball, parts.ball_halo] {
                place(e, Vec3::ZERO, Vec3::ZERO, false);
            }
            if let Ok(mut l) = lights.get_mut(parts.ball_light) {
                l.intensity = 0.;
            }
        }
    }
    if let Some(mat) = materials.get_mut(&parts.ball_material) {
        mat.base_color = lit(BALL, 0.5);
    }
}

fn despawn(c: &mut Commands, p: &Parts) {
    for e in p.lamp.iter().chain(&p.bars).chain([&p.ball, &p.ball_halo, &p.ball_light]) {
        c.entity(*e).despawn();
    }
    for d in &p.doors {
        for e in [d.left, d.right, d.inside, d.top, d.light] {
            c.entity(e).despawn();
        }
    }
}

fn spawn(c: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, machines: Machines, built: Option<Built>, own: [Option<(Handle<Mesh>, Transform)>; 2]) -> Parts {
    let cube = meshes.add(Cuboid::new(1., 1., 1.));
    let sphere = meshes.add(Sphere::new(0.5).mesh().build());
    let part = || (TeleporterPart, NotShadowCaster, NotShadowReceiver, Visibility::Hidden);
    let lamp_material = [0, 1].map(|_| unlit(materials, lit(lamp_colour(Lamp::Green), 1.), false));
    let lamp = [0, 1].map(|i| {
        let machine: Machine = if i == 0 { machines.right } else { machines.left };
        // On the room's own machine: its lamp part, lit (a bead on its top with none); on a block: the block's top.
        let (at, scale) = match &built {
            Some(b) => lamp_shape(&b.pods[i]),
            None => (Vec3::new(machine.light.0 as f32, TOP + 0.05, machine.light.1 as f32), Vec3::new(0.36, 0.1, 0.36)),
        };
        // (its own mesh is shaded, so its form reads; a flat unlit colour made the dome a green disc)
        if own[i].is_some() {
            if let Some(mat) = materials.get_mut(&lamp_material[i]) {
                (mat.unlit, mat.emissive) = (false, LinearRgba::from(lit(lamp_colour(Lamp::Green), 1.)) * LAMP_GLOW);
            }
        }
        let (mesh, placed) = lamp_drawn(own[i].clone(), lamp_mesh(built.as_ref().map(|b| &b.pods[i]), sphere.clone(), cube.clone()), at, scale);
        c.spawn((
            Mesh3d(mesh),
            MeshMaterial3d(lamp_material[i].clone()),
            placed,
            Visibility::Inherited,
            TeleporterPart,
            NotShadowCaster,
            NotShadowReceiver,
        ))
        .id()
    });
    let door = |c: &mut Commands, materials: &mut Assets<StandardMaterial>, machine: Machine, pod: Option<Pod>| {
        let leaf_material = unlit(materials, Color::srgb(LEAF_DARK[0], LEAF_DARK[1], LEAF_DARK[2]), false);
        let inside_material = unlit(materials, lit(GLOW, 0.85), true);
        let top_material = unlit(materials, lit(GLOW, 0.), true);
        let at = Vec3::new(machine.door.0 as f32, LEAF_HEIGHT / 2., machine.door.1 as f32 + 0.5);
        let leaf = |c: &mut Commands| c.spawn((Mesh3d(cube.clone()), MeshMaterial3d(leaf_material.clone()), Transform::from_translation(at), part())).id();
        let (left, right) = (leaf(&mut *c), leaf(&mut *c));
        let inside = c.spawn((Mesh3d(cube.clone()), MeshMaterial3d(inside_material.clone()), Transform::from_translation(at), part())).id();
        let top = c.spawn((Mesh3d(cube.clone()), MeshMaterial3d(top_material.clone()), Transform::from_translation(at), part())).id();
        let light_at = match &pod {
            Some(p) => {
                let (foot, _, _, front) = door_spot(p);
                foot + Vec3::Y * 1.1 + front * 0.4
            }
            None => Vec3::new(machine.door.0 as f32, 1.1, machine.door.1 as f32 - 0.4),
        };
        let light = c
            .spawn((
                PointLight { color: lit(lamp_colour(Lamp::Green), 1.), intensity: 0., range: 4., shadows_enabled: false, ..default() },
                Transform::from_translation(light_at),
                TeleporterPart,
            ))
            .id();
        Door { left, right, inside, top, light, leaf_material, inside_material, top_material }
    };
    let doors = [
        door(&mut *c, &mut *materials, machines.right, built.map(|b| b.pods[0])),
        door(&mut *c, &mut *materials, machines.left, built.map(|b| b.pods[1])),
    ];
    // The cable: on blocks, a dim bar on each cell of it; a built cable is Let's Go's own piece.
    let bar_material = unlit(materials, lit(CABLE, 1.), false);
    let bars = if built.is_some() {
        Vec::new()
    } else {
        machines
            .cable
            .iter()
            .map(|cell| {
                c.spawn((
                    Mesh3d(cube.clone()),
                    MeshMaterial3d(bar_material.clone()),
                    Transform::from_xyz(cell.0 as f32, TOP + 0.02, cell.1 as f32 + 0.5).with_scale(Vec3::new(0.98, 0.04, 0.3)),
                    Visibility::Inherited,
                    TeleporterPart,
                    NotShadowCaster,
                    NotShadowReceiver,
                ))
                .id()
            })
            .collect()
    };
    let ball_material = unlit(materials, lit(BALL, 0.5), true);
    let bead_material = unlit(materials, lit(BALL, 1.), false);
    let ball = c.spawn((Mesh3d(sphere.clone()), MeshMaterial3d(bead_material), Transform::default(), part())).id();
    let ball_halo = c.spawn((Mesh3d(sphere), MeshMaterial3d(ball_material.clone()), Transform::default(), part())).id();
    let ball_light = c
        .spawn((PointLight { color: lit(BALL, 1.), intensity: 0., range: 3.5, shadows_enabled: false, ..default() }, Transform::default(), TeleporterPart))
        .id();
    Parts { machines: Some(machines), built, lamp, lamp_material, doors, bars, ball, ball_halo, ball_light, ball_material }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pod(x: f32) -> Pod {
        // A machine 3 wide, 3 deep, 2.2 high on cells x-1..x+1, y 0..2, facing south.
        Pod { lo: Vec3::new(x - 1.4, 0., 0.2), hi: Vec3::new(x + 1.4, 2.2, 2.6), front: Side::South, door: None, lamp: None }
    }

    /// BUG-b28c2333 (bill-green-cards): the cut-out dome is lit round; a block's own lamp stays a block.
    #[test]
    fn the_made_cottages_glows_lie_on_its_two_machines_doors() {
        let built = made_cottage();
        let foot = built.pods.map(|p| door_spot(&p).0);
        assert!((foot[0].x - 9.94).abs() < 0.01 && (foot[1].x - 5.48).abs() < 0.01, "right, then left: {foot:?}");
        // Each door of the model is a metre wide: a wider sheet of light covered the pipe beside it.
        assert!(built.pods.map(|p| door_spot(&p).1).iter().all(|w| (w - 1.0).abs() < 0.01));
        assert!(foot.iter().all(|f| (f.z - 3.42).abs() < 0.02), "{foot:?}");
    }

    #[test]
    fn a_cut_out_lamp_is_lit_as_a_dome() {
        let cut = Pod { lamp: Some((Vec3::ZERO, Vec3::ONE)), ..pod(3.) };
        assert_eq!(lamp_mesh(Some(&cut), "dome", "block"), "dome");
        assert_eq!(lamp_mesh(Some(&pod(3.)), "dome", "block"), "block");
        assert_eq!(lamp_mesh(None, "dome", "block"), "block");
    }

    /// BUG-b28c2333 (bill-green-cards): the lamp's own mesh is drawn where its piece stands; a ball fitted to its box was a flat disc.
    #[test]
    fn a_lamp_with_its_own_mesh_is_that_mesh_where_the_piece_stands() {
        let piece = Transform::from_translation(Vec3::new(3., 0., 1.));
        assert_eq!(lamp_drawn(Some(("own", piece)), "dome", Vec3::Y, Vec3::ONE), ("own", piece));
        assert_eq!(lamp_drawn(None, "dome", Vec3::Y, Vec3::ONE), ("dome", Transform::from_translation(Vec3::Y)));
    }

    #[test]
    fn the_lamp_lies_on_the_machines_top_at_the_middle_of_its_front() {
        let p = pod(3.);
        let at = lamp_spot(&p);
        assert!((at.x - 3.).abs() < 1e-4, "the middle of the front");
        assert!(at.y > p.hi.y, "on the top");
        assert!(at.z > (p.lo.z + p.hi.z) / 2. && at.z < p.hi.z, "toward the front, inside the machine's depth: {at:?}");
    }

    #[test]
    fn a_lamp_the_import_cut_out_is_lit_where_and_as_big_as_it_is() {
        let mut p = pod(3.);
        p.lamp = Some((Vec3::new(2.5, 2.0, 1.0), Vec3::new(3.5, 2.3, 2.0)));
        let (at, size) = lamp_shape(&p);
        assert!((at - Vec3::new(3., 2.15, 1.5)).length() < 1e-4 && (size - Vec3::new(1., 0.3, 1.)).length() < 1e-4, "{at:?} {size:?}");
        p.lamp = None;
        assert_eq!(lamp_shape(&p).0, lamp_spot(&p), "a bead on the top with no lamp part");
    }

    #[test]
    fn the_door_glow_lies_on_the_front_of_the_door_or_of_the_machine() {
        let p = pod(3.);
        let (foot, width, high, front) = door_spot(&p);
        assert_eq!(front, Vec3::Z);
        assert!(foot.z > p.hi.z && foot.z < p.hi.z + 0.05, "in front of the machine's face: {foot:?}");
        assert!(width <= DOOR_WIDTH + 1e-4 && (high - LEAF_HEIGHT).abs() < 1e-4, "today's door on a machine with no door of its own");
        // A door of its own: its own box.
        let mut q = pod(3.);
        q.door = Some((Vec3::new(2.6, 0.1, 2.3), Vec3::new(3.4, 1.4, 2.5)));
        let (foot, width, high, _) = door_spot(&q);
        assert!((width - 0.8).abs() < 1e-4 && (high - 1.3).abs() < 1e-4, "{width} {high}");
        assert!((foot.y - 0.1).abs() < 1e-4 && (foot.x - 3.).abs() < 1e-4);
    }

    #[test]
    fn the_bead_runs_from_the_right_machine_to_the_left_one_along_the_cables_front_at_its_middle_height() {
        // The cable: x 5..9 (four cells), y 1.0..1.4, z 1.2..1.6, facing south; the right machine at x 10, the left at x 3.
        let cable = (Vec3::new(5., 1.0, 1.2), Vec3::new(9., 1.4, 1.6), Side::South);
        let (right, left) = (Vec3::new(10., 1., 1.), Vec3::new(3., 1., 1.));
        let spots: Vec<Vec3> = (0..4).map(|i| bead_spot(cable, right, left, i, 4)).collect();
        for (i, want) in [8.5, 7.5, 6.5, 5.5].into_iter().enumerate() {
            assert!((spots[i].x - want).abs() < 1e-4, "cell {i}: {:?}", spots[i]);
            assert!((spots[i].y - 1.2).abs() < 1e-4, "its middle height");
            assert!(spots[i].z > 1.6 && spots[i].z < 1.7, "on its front face, not inside it or floating off it: {:?}", spots[i]);
        }
    }
}
