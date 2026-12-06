//! D-570(2): the fifth desk of the GAME FREAK room (Celadon Condominiums 3F), where the 3D REMAKER sits, and the POKeMON EGG on it.
//! The desk is the own object GF_REMAKER_DESK (own-scenes.json: it blocks its cell and says what lies on it); the people's update draws
//! nothing for it (people-models.json: REMAKER_DESK is drawn "with its area"), so it is drawn here, once, while the player is on the
//! map. The egg is the smooth egg the hatching scene draws (hatch_screen.rs), at the size of a desk lamp, resting on the desk's top.
use super::Simulation;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

/// The map of the GAME FREAK room, and the cell of the desk (the own object's, own-scenes.json).
pub(super) const MAP: &str = "celadon_condo_3f";
pub(super) const DESK_CELL: (i32, i32) = (6, 13);
/// The desk: a metre wide, 0.7 deep, its top 0.74 m up and 0.05 thick.
const DESK: Vec3 = Vec3::new(0.95, 0.74, 0.7);
const TOP: f32 = 0.05;
/// The egg as the lamp on the desk: 0.3 m tall, 0.22 across.
const EGG: Vec3 = Vec3::new(0.22, 0.30, 0.22);

/// Where the egg's middle is and its size, for a desk standing at `desk` (the middle of its cell, on the floor): it rests on the top.
pub(crate) fn egg_on(desk: Vec3) -> (Vec3, Vec3) {
    (desk + Vec3::Y * (DESK.y + EGG.y / 2.), EGG)
}

#[derive(Component)]
pub(super) struct DeskPart;

pub(super) fn update(
    mut c: Commands,
    s: Res<Simulation>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    parts: Query<Entity, With<DeskPart>>,
) {
    let here = s.game.map == MAP;
    if !here {
        for e in &parts {
            c.entity(e).despawn();
        }
        return;
    }
    if !parts.is_empty() {
        return;
    }
    let base = Vec3::new(DESK_CELL.0 as f32, 0., DESK_CELL.1 as f32);
    let wood = materials.add(StandardMaterial { base_color: Color::srgb(0.55, 0.38, 0.22), perceptual_roughness: 0.8, ..default() });
    let shell = materials.add(StandardMaterial { base_color: Color::srgb(0.96, 0.93, 0.80), perceptual_roughness: 0.5, ..default() });
    let spot = materials.add(StandardMaterial { base_color: Color::srgb(0.45, 0.72, 0.42), perceptual_roughness: 0.5, ..default() });
    let cube = meshes.add(Cuboid::new(1., 1., 1.));
    let sphere = meshes.add(Sphere::new(0.5).mesh().uv(24, 16));
    let mut part = |mesh: &Handle<Mesh>, material: &Handle<StandardMaterial>, at: Vec3, size: Vec3, shadow: bool| {
        let mut e = c.spawn((DeskPart, Mesh3d(mesh.clone()), MeshMaterial3d(material.clone()), Transform::from_translation(at).with_scale(size)));
        if !shadow {
            e.insert(NotShadowCaster);
        }
    };
    // The top, and four legs under it.
    part(&cube, &wood, base + Vec3::Y * (DESK.y - TOP / 2.), Vec3::new(DESK.x, TOP, DESK.z), true);
    for (sx, sz) in [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)] {
        part(&cube, &wood, base + Vec3::new(sx * (DESK.x / 2. - 0.05), (DESK.y - TOP) / 2., sz * (DESK.z / 2. - 0.05)), Vec3::new(0.06, DESK.y - TOP, 0.06), true);
    }
    // The egg, with the green spots of FireRed's own.
    let (middle, size) = egg_on(base);
    part(&sphere, &shell, middle, size, true);
    for (dx, dy, dz, r) in [(0.0, 0.18, 0.6, 0.07), (0.45, -0.05, 0.4, 0.06), (-0.42, 0.02, 0.45, 0.06)] {
        part(&sphere, &spot, middle + Vec3::new(dx * size.x * 0.5, dy * size.y * 0.5, dz * size.z * 0.5), Vec3::splat(r), false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The egg rests on the desk's top and is a lamp's size, never a Pokemon's; the desk stands on the cell the own object blocks, which is
    /// where the REMAKER's script is found, and his line credits both.
    #[test]
    fn the_egg_rests_on_the_desk_at_a_lamp_s_size() {
        let (middle, size) = egg_on(Vec3::ZERO);
        assert!((middle.y - size.y / 2. - DESK.y).abs() < 1e-4, "its bottom is the desk's top");
        assert!((0.2..=0.4).contains(&size.y), "about a desk lamp: {}", size.y);
        let own: serde_json::Value = serde_json::from_str(include_str!("../own-scenes.json")).unwrap();
        let desk = own["people"].as_array().unwrap().iter().find(|p| p["id"] == "GF_REMAKER_DESK").unwrap();
        assert_eq!((desk["at"][0].as_i64(), desk["at"][1].as_i64(), desk["map"].as_str()), (Some(DESK_CELL.0 as i64), Some(DESK_CELL.1 as i64), Some(MAP)));
        let line = own["texts"].as_array().unwrap().iter().find(|t| t["label"] == "OwnScene_Text_GameFreakRemaker").unwrap()["line"].as_str().unwrap();
        assert!(line.contains("NAVYAS321") && line.contains("CLAUDE") && line.contains("3D REMAKER"));
    }
}
