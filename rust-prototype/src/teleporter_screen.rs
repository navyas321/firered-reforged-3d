//! Bill's teleporter scene drawn (0.12.0): the Sea Cottage's two machines and the cable between them lit as FireRed's
//! own frames light them (teleporter_scene.rs), on the map's own blocks. Each machine has its lamp (green, then yellow and
//! red while its housing works) on the block FireRed's metatile puts it on, and its door two cells below, a pair of
//! leaves that slide apart (the bright inside shows) and glow half or fully with the housing; a soft light of the lamp's
//! colour pulses with them. The cable's ball is a bright bead that runs along the cable's four cells with a light of
//! its own. Every cell comes from the map's metatiles (`Machines::find`), none is listed here, so a room built later
//! from other pieces puts the same lights on its own pieces by the same cells. The scene itself is the script's: this
//! only shows what the field's `teleporter` says.
use super::{field_screen::Field, Simulation};
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use firered_native_prototype::teleporter_scene::{Lamp, Machine, Machines};

/// Where the top of a wall block of a map drawn as plain blocks lies (presentation.rs spawn_map_blocks: 0.55 high, its
/// wooden cap 0.08 thick).
const TOP: f32 = 0.62;
/// How high a door's leaves stand on the block's front face, and how wide a door is.
const LEAF_HEIGHT: f32 = 0.5;
const DOOR_WIDTH: f32 = 0.9;

#[derive(Component)]
pub(super) struct TeleporterPart;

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
    /// The map the lights were last looked for in (so the map's cells are scanned once for a map, not for every frame).
    looked: String,
}

fn lamp_colour(l: Lamp) -> [f32; 3] {
    match l {
        Lamp::Green => [0.18, 0.9, 0.35],
        Lamp::Yellow => [1.0, 0.86, 0.12],
        Lamp::Red => [1.0, 0.14, 0.1],
    }
}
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
    mut placed: Query<(&mut Transform, &mut Visibility), With<TeleporterPart>>,
    mut lights: Query<&mut PointLight, With<TeleporterPart>>,
) {
    let draw = &mut *draw;
    // Another map: the old lights go, the new map's are made when it has machines.
    if draw.looked != s.game.map {
        draw.looked = s.game.map.clone();
        if let Some(old) = draw.parts.take() {
            despawn(&mut c, &old);
        }
        if let Some(machines) = Machines::find(s.world.map(&s.game.map)) {
            draw.parts = Some(spawn(&mut c, &mut meshes, &mut materials, machines));
        }
    }
    let Some(parts) = &draw.parts else { return };
    let Some(m) = parts.machines.as_ref() else { return };
    let scene = &field.teleporter;
    let mut place = |e: Entity, at: Vec3, scale: Vec3, shown: bool| {
        if let Ok((mut t, mut v)) = placed.get_mut(e) {
            t.translation = at;
            t.scale = scale;
            *v = if shown { Visibility::Inherited } else { Visibility::Hidden };
        }
    };
    for (i, machine) in [m.right, m.left].into_iter().enumerate() {
        let lamp = scene.lamp(i);
        if let Some(mat) = materials.get_mut(&parts.lamp_material[i]) {
            mat.base_color = lit(lamp_colour(lamp), 1.);
        }
        let door = &parts.doors[i];
        let level = scene.door_glow(i).level();
        let open = scene.door_open(machine.door);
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
        // A soft light, the lamp's colour, over the machine, as bright as its housing works.
        if let Ok(mut l) = lights.get_mut(door.light) {
            let working = if level > 0. { 1. } else { 0.12 };
            l.color = lit(lamp_colour(lamp), 1.);
            l.intensity = 90_000. * working * (0.4 + 0.6 * level.max(open));
        }
    }
    // The cable's bead on the cell FireRed's task has it on, and its light.
    let ball = scene.ball().and_then(|i| m.cable.get(i).copied());
    match ball {
        Some(cell) => {
            let at = Vec3::new(cell.0 as f32, TOP + 0.16, cell.1 as f32 + 0.5);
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

fn spawn(c: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, machines: Machines) -> Parts {
    let cube = meshes.add(Cuboid::new(1., 1., 1.));
    let sphere = meshes.add(Sphere::new(0.5).mesh().build());
    let part = || (TeleporterPart, NotShadowCaster, NotShadowReceiver, Visibility::Hidden);
    let lamp_material = [0, 1].map(|_| unlit(materials, lit(lamp_colour(Lamp::Green), 1.), false));
    let lamp = [0, 1].map(|i| {
        let machine: Machine = if i == 0 { machines.right } else { machines.left };
        c.spawn((
            Mesh3d(cube.clone()),
            MeshMaterial3d(lamp_material[i].clone()),
            Transform::from_xyz(machine.light.0 as f32, TOP + 0.05, machine.light.1 as f32).with_scale(Vec3::new(0.36, 0.1, 0.36)),
            Visibility::Inherited,
            TeleporterPart,
            NotShadowCaster,
            NotShadowReceiver,
        ))
        .id()
    });
    let door = |c: &mut Commands, materials: &mut Assets<StandardMaterial>, machine: Machine| {
        let leaf_material = unlit(materials, Color::srgb(LEAF_DARK[0], LEAF_DARK[1], LEAF_DARK[2]), false);
        let inside_material = unlit(materials, lit(GLOW, 0.85), true);
        let top_material = unlit(materials, lit(GLOW, 0.), true);
        let at = Vec3::new(machine.door.0 as f32, LEAF_HEIGHT / 2., machine.door.1 as f32 + 0.5);
        let leaf = |c: &mut Commands| c.spawn((Mesh3d(cube.clone()), MeshMaterial3d(leaf_material.clone()), Transform::from_translation(at), part())).id();
        let (left, right) = (leaf(&mut *c), leaf(&mut *c));
        let inside = c.spawn((Mesh3d(cube.clone()), MeshMaterial3d(inside_material.clone()), Transform::from_translation(at), part())).id();
        let top = c.spawn((Mesh3d(cube.clone()), MeshMaterial3d(top_material.clone()), Transform::from_translation(at), part())).id();
        let light = c
            .spawn((
                PointLight { color: lit(lamp_colour(Lamp::Green), 1.), intensity: 0., range: 4., shadows_enabled: false, ..default() },
                Transform::from_xyz(machine.door.0 as f32, 1.1, machine.door.1 as f32 - 0.4),
                TeleporterPart,
            ))
            .id();
        Door { left, right, inside, top, light, leaf_material, inside_material, top_material }
    };
    let doors = [door(&mut *c, &mut *materials, machines.right), door(&mut *c, &mut *materials, machines.left)];
    // The cable: a dim bar on each cell of it.
    let bar_material = unlit(materials, lit(CABLE, 1.), false);
    let bars = machines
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
        .collect();
    let ball_material = unlit(materials, lit(BALL, 0.5), true);
    let bead_material = unlit(materials, lit(BALL, 1.), false);
    let ball = c.spawn((Mesh3d(sphere.clone()), MeshMaterial3d(bead_material), Transform::default(), part())).id();
    let ball_halo = c.spawn((Mesh3d(sphere), MeshMaterial3d(ball_material.clone()), Transform::default(), part())).id();
    let ball_light = c
        .spawn((PointLight { color: lit(BALL, 1.), intensity: 0., range: 3.5, shadows_enabled: false, ..default() }, Transform::default(), TeleporterPart))
        .id();
    Parts { machines: Some(machines), lamp, lamp_material, doors, bars, ball, ball_halo, ball_light, ball_material }
}
