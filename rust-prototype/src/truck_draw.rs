//! D-570(1): the truck of the S.S. ANNE's empty dock and the small statue under it (own-scenes.json MEW_TRUCK, MEW_SWITCH). They are things the
//! people's update draws nothing for (people-models.json: drawn "with their area"), so they are drawn here from solid shapes, each standing on
//! its object's own cell as the people's movement has it now: a pushed truck slides across the tile with STRENGTH's own 32 frames.
//! In the made world Let's Go's harbour holds a truck of its own in the zone's model (at an end no walk reaches): that one stands where the
//! object stands, in place of the drawn boxes.
use super::{field_screen::Field, Simulation};
use bevy::camera::primitives::Aabb;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

#[derive(Component)]
pub(super) struct DockPart {
    id: u16,
}

/// One part of a drawn thing: its middle (the thing's own frame, +z the way it faces), its size and its colour.
type Part = (Vec3, Vec3, [f32; 3]);

/// The truck: FireRed's own, three cells long (the way it faces) and two wide, on the object's cell as its tail end: a white box on a blue
/// cab with a windscreen, six dark wheels, a grey chassis. The frame is the object's own: +z the way it faces, +x to its left.
const TRUCK: [Part; 10] = [
    (Vec3::new(0.5, 0.20, 1.0), Vec3::new(1.70, 0.10, 2.90), [0.30, 0.30, 0.32]),
    (Vec3::new(0.5, 1.00, 0.52), Vec3::new(1.90, 1.60, 1.92), [0.92, 0.92, 0.90]),
    (Vec3::new(0.5, 0.70, 1.98), Vec3::new(1.90, 1.00, 0.96), [0.20, 0.36, 0.72]),
    (Vec3::new(0.5, 1.00, 2.47), Vec3::new(1.50, 0.40, 0.03), [0.12, 0.16, 0.22]),
    (Vec3::new(-0.45, 0.22, 0.10), Vec3::new(0.12, 0.44, 0.44), [0.08, 0.08, 0.09]),
    (Vec3::new(1.45, 0.22, 0.10), Vec3::new(0.12, 0.44, 0.44), [0.08, 0.08, 0.09]),
    (Vec3::new(-0.45, 0.22, 0.85), Vec3::new(0.12, 0.44, 0.44), [0.08, 0.08, 0.09]),
    (Vec3::new(1.45, 0.22, 0.85), Vec3::new(0.12, 0.44, 0.44), [0.08, 0.08, 0.09]),
    (Vec3::new(-0.45, 0.22, 2.00), Vec3::new(0.12, 0.44, 0.44), [0.08, 0.08, 0.09]),
    (Vec3::new(1.45, 0.22, 2.00), Vec3::new(0.12, 0.44, 0.44), [0.08, 0.08, 0.09]),
];
/// The chain across the departed ship's gangway: two posts and a red and white bar a cell wide.
const GATE: [Part; 3] = [
    (Vec3::new(-0.45, 0.30, 0.), Vec3::new(0.10, 0.60, 0.10), [0.30, 0.30, 0.32]),
    (Vec3::new(0.45, 0.30, 0.), Vec3::new(0.10, 0.60, 0.10), [0.30, 0.30, 0.32]),
    (Vec3::new(0., 0.50, 0.), Vec3::new(0.90, 0.07, 0.05), [0.85, 0.20, 0.18]),
];
/// The statue: a stone step with a small figure and a round red switch on its front.
const STATUE: [Part; 3] = [
    (Vec3::new(0., 0.12, 0.), Vec3::new(0.56, 0.24, 0.56), [0.55, 0.56, 0.58]),
    (Vec3::new(0., 0.42, 0.), Vec3::new(0.28, 0.36, 0.28), [0.62, 0.63, 0.66]),
    (Vec3::new(0., 0.18, 0.30), Vec3::new(0.12, 0.12, 0.05), [0.85, 0.15, 0.12]),
];

pub(super) fn update(
    mut c: Commands,
    s: Res<Simulation>,
    field: Res<Field>,
    session: Res<crate::persistence::Session>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut parts: Query<(Entity, &DockPart, &mut Transform)>,
    mut nodes: Query<(&Name, &ChildOf, &Children, &mut Transform), Without<DockPart>>,
    stands: Query<&GlobalTransform>,
    boxes: Query<&Aabb>,
) {
    let table = firered_native_prototype::people_models::table();
    // What is to be drawn now: the truck's and the statue's objects of the map the player is on, where they are.
    let mut wanted: Vec<(u16, &'static [Part], Vec3, f32)> = Vec::new();
    if field.actors.map == s.game.map && s.game.map == firered_native_prototype::mew_truck::DOCK {
        for a in field.actors.actors.iter().filter(|a| a.present && a.visible) {
            let shapes: &'static [Part] = match table.kind(&a.object.graphics) {
                "MEW_TRUCK" => &TRUCK,
                "MEW_SWITCH" => &STATUE,
                "MEW_GATE" => &GATE,
                _ => continue,
            };
            let Some((at, facing)) = field.actors.displayed(a.object.local_id) else { continue };
            wanted.push((a.object.local_id, shapes, Vec3::new(at[0], 0.0, at[1]), (facing.0 as f32).atan2(facing.1 as f32)));
        }
    }
    // Without map scenes (a still, a fixture) the people are not loaded from the own table; the same rows stand by their conditions.
    if field.actors.fixture && s.game.map == firered_native_prototype::mew_truck::DOCK {
        for p in firered_native_prototype::own_scenes::file().people.iter().filter(|p| p.map == s.game.map) {
            let shapes: &'static [Part] = match table.kind(&p.kind) {
                "MEW_TRUCK" => &TRUCK,
                "MEW_SWITCH" => &STATUE,
                "MEW_GATE" => &GATE,
                _ => continue,
            };
            if !firered_native_prototype::own_scenes::conditions(p).map(|c| c.iter().all(|c| c.holds(&session.state))).unwrap_or(false) {
                continue;
            }
            let facing = match p.facing.as_str() { "south" => 0.0, "north" => std::f32::consts::PI, "east" => std::f32::consts::FRAC_PI_2, _ => -std::f32::consts::FRAC_PI_2 };
            wanted.push((p.local_id, shapes, Vec3::new(p.at.0 as f32, 0.0, p.at.1 as f32), facing));
        }
    }
    // The harbour's own truck: its box is that of its two nodes' meshes, in the zone's cells.
    let theirs = |name: &Name| matches!(name.as_str(), "truck_main" | "truck_glass");
    let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
    for (name, _, children, _) in &nodes {
        if theirs(name) {
            for b in children.iter().filter_map(|child| boxes.get(child).ok()) {
                lo = lo.min(Vec3::from(b.min()));
                hi = hi.max(Vec3::from(b.max()));
            }
        }
    }
    let truck = wanted.iter().position(|w| w.1 == TRUCK.as_slice()).filter(|_| lo.x < hi.x).map(|i| wanted.remove(i));
    for (name, parent, _, mut transform) in &mut nodes {
        if !theirs(name) {
            continue;
        }
        // No object of ours on the dock: the truck is left where Let's Go put it.
        let mut stood = Transform::IDENTITY;
        if let (Some((_, _, at, yaw)), Ok(parent)) = (&truck, stands.get(parent.parent())) {
            let facing = (yaw.sin().round() as i32, yaw.cos().round() as i32);
            let (turn, size, origin) = firered_native_prototype::mew_truck::stand(lo.to_array(), hi.to_array(), [at.x, at.z], facing);
            let world = Transform::from_translation(Vec3::from(origin)).with_rotation(Quat::from_rotation_y(turn)).with_scale(Vec3::splat(size));
            stood = GlobalTransform::from(world).reparented_to(parent);
        }
        if *transform != stood {
            *transform = stood;
        }
    }
    for (entity, part, mut transform) in &mut parts {
        match wanted.iter().find(|w| w.0 == part.id) {
            Some(w) => *transform = Transform::from_translation(w.2).with_rotation(Quat::from_rotation_y(w.3)),
            None => c.entity(entity).despawn(),
        }
    }
    let mut cube: Option<Handle<Mesh>> = None;
    for (id, shapes, at, yaw) in wanted {
        if parts.iter().any(|p| p.1.id == id) {
            continue;
        }
        let cube = cube.get_or_insert_with(|| meshes.add(Cuboid::new(1., 1., 1.))).clone();
        c.spawn((DockPart { id }, Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw)), Visibility::default())).with_children(|p| {
            for (middle, size, colour) in shapes {
                let material = materials.add(StandardMaterial { base_color: Color::srgb(colour[0], colour[1], colour[2]), perceptual_roughness: 0.7, ..default() });
                p.spawn((NotShadowCaster, Mesh3d(cube.clone()), MeshMaterial3d(material), Transform::from_translation(*middle).with_scale(*size)));
            }
        });
    }
}
