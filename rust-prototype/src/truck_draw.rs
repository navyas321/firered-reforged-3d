//! D-570(1): the truck of the S.S. ANNE's empty dock and the small statue under it (own-scenes.json MEW_TRUCK, MEW_SWITCH). They are things the
//! people's update draws nothing for (people-models.json: drawn "with their area"), so they are drawn here from solid shapes, each standing on
//! its object's own cell as the people's movement has it now: a pushed truck slides across the tile with STRENGTH's own 32 frames.
//! In the made world Let's Go's harbour holds a truck of its own in the zone's model (at an end no walk reaches): that one stands where the
//! object stands, in place of the drawn boxes.
use super::{field_screen::Field, letsgo_material::FieldMaterial, Simulation};
use bevy::camera::primitives::Aabb;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

/// The little dust at the rolling truck's back wheels.
#[derive(Component)]
pub(super) struct Dust(f32);

#[derive(Component)]
pub(super) struct DockPart {
    id: u16,
}

/// The switch on the statue's plinth.
#[derive(Component)]
pub(super) struct Switch(bool);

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
/// Those two posts and that bar are drawn only where there is no made world; there the gate is cut from the dock's own rail
/// (`mew_truck::gate_span`).
type Drawn<'w, 's> = Query<'w, 's, (&'static Mesh3d, &'static MeshMaterial3d<FieldMaterial>), Without<DockPart>>;

/// The statue where there is no made world: a stone step with a small figure and a red switch on its front.
const STATUE: [Part; 3] = [
    (Vec3::new(0., 0.12, 0.), Vec3::new(0.56, 0.24, 0.56), [0.55, 0.56, 0.58]),
    (Vec3::new(0., 0.42, 0.), Vec3::new(0.28, 0.36, 0.28), [0.62, 0.63, 0.66]),
    (Vec3::new(0., 0.18, 0.305), Vec3::new(0.12, 0.12, 0.05), [0.85, 0.15, 0.12]),
];

pub(super) fn update(
    mut c: Commands,
    s: Res<Simulation>,
    field: Res<Field>,
    session: Res<crate::persistence::Session>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut parts: Query<(Entity, &DockPart, &mut Transform), Without<Dust>>,
    mut nodes: Query<(&Name, &ChildOf, &Children, &mut Transform), (Without<DockPart>, Without<Dust>)>,
    stands: Query<&GlobalTransform>,
    boxes: Query<&Aabb>,
    (zones, server): (Option<Res<crate::zone_scene::ZoneScenes>>, Res<AssetServer>),
    drawn: Drawn,
    mut dust: Query<(Entity, &Dust, &mut Transform), (Without<DockPart>, Without<Name>, Without<Switch>)>,
    mut switches: Query<(&mut Switch, &mut Transform, &MeshMaterial3d<StandardMaterial>), (Without<DockPart>, Without<Name>, Without<Dust>)>,
) {
    let table = firered_native_prototype::people_models::table();
    // What is to be drawn now: the truck's and the statue's objects of the map the player is on, where they are.
    let mut wanted: Vec<(u16, &'static [Part], Vec3, f32)> = Vec::new();
    if field.actors.map == s.game.map && s.game.map == firered_native_prototype::mew_truck::DOCK {
        for (id, kind, at, facing) in firered_native_prototype::mew_truck::drawn(&field.actors) {
            let shapes: &'static [Part] = match kind {
                "MEW_TRUCK" => &TRUCK,
                "MEW_SWITCH" => &STATUE,
                _ => &GATE,
            };
            wanted.push((id, shapes, Vec3::new(at[0], 0.0, at[1]), (facing.0 as f32).atan2(facing.1 as f32)));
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
    // Dust at the wheels while it rolls: a puff by each, swelling and gone as the truck comes to rest.
    let roll = firered_native_prototype::mew_truck::rolling(&field.actors).filter(|_| field.actors.map == s.game.map);
    let tail = wanted.iter().find(|w| w.1 == TRUCK.as_slice()).map(|w| (w.2, Quat::from_rotation_y(w.3)));
    match (roll, tail) {
        (Some(t), Some((at, turn))) => {
            let puff = (std::f32::consts::PI * t).sin();
            let place = |side: f32| Transform::from_translation(at + turn * Vec3::new(side, 0.08 + 0.10 * puff, -0.35 - 0.20 * t)).with_scale(Vec3::splat(0.08 + 0.24 * puff));
            if dust.is_empty() {
                let ball = meshes.add(Sphere::new(0.5));
                let pale = materials.add(StandardMaterial { base_color: Color::srgba(0.78, 0.73, 0.64, 0.55), alpha_mode: AlphaMode::Blend, unlit: true, ..default() });
                for side in [-0.45, 0.5, 1.45] {
                    c.spawn((Dust(side), NotShadowCaster, Mesh3d(ball.clone()), MeshMaterial3d(pale.clone()), place(side)));
                }
            }
            for (_, d, mut transform) in &mut dust {
                *transform = place(d.0);
            }
        }
        _ => dust.iter().for_each(|(e, _, _)| c.entity(e).despawn()),
    }
    // The statue's front and its switch look at the player, who stands behind the way its object faces.
    for w in wanted.iter_mut().filter(|w| w.1 == STATUE.as_slice()) {
        w.3 = firered_native_prototype::mew_truck::statue_turn((w.3.sin().round() as i32, w.3.cos().round() as i32));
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
            Some(w) => *transform = Transform { translation: w.2, rotation: Quat::from_rotation_y(w.3), scale: transform.scale },
            None => c.entity(entity).despawn(),
        }
    }
    let pressed = firered_native_prototype::own_scenes::term("FLAG_GAME_MEW_SWITCH").is_ok_and(|t| session.state.events.flag_get(t.0 as u16));
    let (knob, knob_size, knob_colour) = firered_native_prototype::mew_truck::switch(pressed);
    let painted = |colour: [f32; 3]| StandardMaterial { base_color: Color::srgb(colour[0], colour[1], colour[2]), perceptual_roughness: 0.7, ..default() };
    for (mut switch, mut transform, material) in &mut switches {
        if switch.0 != pressed {
            switch.0 = pressed;
            *transform = Transform::from_translation(Vec3::from(knob)).with_scale(Vec3::from(knob_size));
            if let Some(material) = materials.get_mut(&material.0) {
                *material = painted(knob_colour);
            }
        }
    }
    // The gate in the made world: the meshes of the dock's rail, cut to one span and turned across the gangway.
    let made = zones.as_deref().and_then(|z| z.0.as_ref()).is_some();
    let mut rail: Vec<(Mesh, MeshMaterial3d<FieldMaterial>)> = Vec::new();
    if made && wanted.iter().any(|w| w.1 == GATE.as_slice() && !parts.iter().any(|p| p.1.id == w.0)) {
        use firered_native_prototype::mew_truck::{gate_span, GATE_MIDDLE, GATE_PARTS};
        for (name, _, children, node) in &nodes {
            if !GATE_PARTS.iter().any(|part| name.as_str().starts_with(part)) {
                continue;
            }
            for (mesh, look) in children.iter().filter_map(|child| drawn.get(child).ok()) {
                let Some(source) = meshes.get(&mesh.0) else { continue };
                let Some(positions) = source.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|a| a.as_float3()) else { continue };
                let indices: Vec<u32> = source.indices().map(|i| i.iter().map(|i| i as u32).collect()).unwrap_or_default();
                let kept = gate_span(positions, &indices, node.translation.to_array());
                if kept.is_empty() {
                    continue;
                }
                let mut span = source.clone();
                span.insert_indices(bevy::mesh::Indices::U32(kept));
                let shift = node.translation - Vec3::new(GATE_MIDDLE[0], 0.0, GATE_MIDDLE[1]);
                let across = Transform::from_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2))
                    * Transform::from_scale(Vec3::new(1.0, 1.0, firered_native_prototype::mew_truck::GATE_SQUEEZE))
                    * Transform::from_translation(shift);
                rail.push((span.transformed_by(across), look.clone()));
            }
        }
    }
    let mut cube: Option<Handle<Mesh>> = None;
    for (id, shapes, at, yaw) in wanted {
        if parts.iter().any(|p| p.1.id == id) {
            continue;
        }
        if made && shapes == GATE.as_slice() {
            // (the dock's model not loaded or not yet dressed: asked again the next frame)
            if rail.len() >= firered_native_prototype::mew_truck::GATE_PARTS.len() {
                let at = Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw));
                c.spawn((DockPart { id }, at, Visibility::default())).with_children(|p| {
                    for (span, look) in rail.drain(..) {
                        p.spawn((Mesh3d(meshes.add(span)), look, Transform::IDENTITY));
                    }
                });
            }
            continue;
        }
        let cube = cube.get_or_insert_with(|| meshes.add(Cuboid::new(1., 1., 1.))).clone();
        // In the made world the statue is Let's Go's own of the Mansion, where the same question is asked, small enough to lie under the truck.
        let statue = (shapes == STATUE.as_slice()).then(|| zones.as_deref().and_then(|z| z.0.as_ref())).flatten()
            .and_then(|(folder, name)| firered_native_prototype::world_zone::statue(folder).map(|(file, high)| (format!("{name}/{file}"), high)));
        if let Some((file, high)) = statue {
            let size = firered_native_prototype::mew_truck::STATUE_HIGH / high;
            let scene: Handle<Scene> = server.load(bevy::gltf::GltfAssetLabel::Scene(0).from_asset(file));
            let at = Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw)).with_scale(Vec3::splat(size));
            c.spawn((DockPart { id }, crate::presentation::geo(), SceneRoot(scene), at, Visibility::default())).with_children(|p| {
                let place = Transform::from_translation(Vec3::from(knob)).with_scale(Vec3::from(knob_size));
                p.spawn((Switch(pressed), Mesh3d(cube.clone()), MeshMaterial3d(materials.add(painted(knob_colour))), place));
            });
            continue;
        }
        c.spawn((DockPart { id }, Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw)), Visibility::default())).with_children(|p| {
            for (middle, size, colour) in shapes {
                let material = materials.add(StandardMaterial { base_color: Color::srgb(colour[0], colour[1], colour[2]), perceptual_roughness: 0.7, ..default() });
                p.spawn((NotShadowCaster, Mesh3d(cube.clone()), MeshMaterial3d(material), Transform::from_translation(*middle).with_scale(*size)));
            }
        });
    }
}
