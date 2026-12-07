//! D-570(2): the fifth desk of the GAME FREAK room (Celadon Condominiums 3F), where the 3D REMAKER sits, and the POKeMON EGG on it.
//! The desk is two own objects (GF_REMAKER_DESK and _2, own-scenes.json: they block their two cells and say what lies on the desk); the
//! people's update draws nothing for them (people-models.json: REMAKER_DESK is drawn "with its area"), so it is drawn here, once, while the
//! player is on the map: a copy of Let's Go's own office desk piece (the developers' desk of Oak's lab, with its PC) from the room art the
//! rooms import made, standing over the two cells, facing south. The egg is the smooth egg the hatching scene draws (hatch_screen.rs), at the
//! size of a desk lamp, resting on the desk's top beside the PC.
use super::models::RoomArt;
use super::Simulation;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

/// The map of the GAME FREAK room, and the cells of the desk (the own objects', own-scenes.json): the desk's middle is between them.
pub(super) const MAP: &str = "celadon_condo_3f";
pub(super) const DESK_CELLS: [(i32, i32); 2] = [(6, 13), (7, 13)];
/// The room whose desk piece is copied: Let's Go's office desk (the importer's piece of kind "desk").
const DESK_ROOM: &str = "PalletTown_ProfessorOaksLab";
/// The egg as the lamp on the desk: 0.3 m tall, 0.22 across.
const EGG: Vec3 = Vec3::new(0.22, 0.30, 0.22);
/// How far along the desk's width (from its middle, in the piece's own size) the egg stands: away from the PC at the right end.
const EGG_SIDE: f32 = -0.25;
/// A desk's top, in metres, for a room import that measured no surface (rooms.json without `rest`): the box round the office desk is as tall
/// as the monitor that stood on it, not the board the egg lies on.
const DESK_TOP: f32 = 0.75;

/// Where the desk piece's middle is on the floor: between its two cells.
pub(crate) fn desk_at() -> Vec3 {
    let n = DESK_CELLS.len() as f32;
    Vec3::new(DESK_CELLS.iter().map(|c| c.0 as f32).sum::<f32>() / n, 0., DESK_CELLS[0].1 as f32)
}
/// Where the egg's middle is and its size, for a desk piece `width` wide with its top at `top`, standing at `desk`: it rests on the top.
pub(crate) fn egg_on(desk: Vec3, width: f32, top: f32) -> (Vec3, Vec3) {
    (desk + Vec3::new(EGG_SIDE * width, top + EGG.y / 2., 0.), EGG)
}

#[derive(Component)]
pub(super) struct DeskPart;

pub(super) fn update(
    mut c: Commands,
    s: Res<Simulation>,
    art: Res<RoomArt>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    parts: Query<Entity, With<DeskPart>>,
) {
    if s.game.map != MAP {
        for e in &parts {
            c.entity(e).despawn();
        }
        return;
    }
    if !parts.is_empty() {
        return;
    }
    // Without the room art (the rooms import not run) nothing is drawn: the own objects still block their cells and speak.
    let Some(desk) = art.rooms.get(DESK_ROOM).and_then(|r| r.pieces.get("desk")).filter(|p| p.scene.is_some()) else { return };
    let base = desk_at();
    c.spawn((DeskPart, SceneRoot(desk.scene.clone().unwrap_or_default()), Transform::from_translation(base)));
    let shell = materials.add(StandardMaterial { base_color: Color::srgb(0.96, 0.93, 0.80), perceptual_roughness: 0.5, ..default() });
    let spot = materials.add(StandardMaterial { base_color: Color::srgb(0.45, 0.72, 0.42), perceptual_roughness: 0.5, ..default() });
    let sphere = meshes.add(Sphere::new(0.5).mesh().uv(24, 16));
    let (middle, size) = egg_on(base, desk.size.x, desk.rest.unwrap_or(DESK_TOP));
    let mut part = |material: &Handle<StandardMaterial>, at: Vec3, size: Vec3| {
        c.spawn((DeskPart, NotShadowCaster, Mesh3d(sphere.clone()), MeshMaterial3d(material.clone()), Transform::from_translation(at).with_scale(size)));
    };
    // The egg, with the green spots of FireRed's own.
    part(&shell, middle, size);
    for (dx, dy, dz, r) in [(0.0, 0.18, 0.6, 0.07), (0.45, -0.05, 0.4, 0.06), (-0.42, 0.02, 0.45, 0.06)] {
        part(&spot, middle + Vec3::new(dx * size.x * 0.5, dy * size.y * 0.5, dz * size.z * 0.5), Vec3::splat(r));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The egg rests on a desk's top and is a lamp's size, never a Pokemon's; the desk stands over the two cells the own objects block, where
    /// the REMAKER's script is found, and his line credits both.
    #[test]
    fn the_egg_rests_on_the_desk_at_a_lamp_s_size() {
        let (middle, size) = egg_on(Vec3::ZERO, 1.9, 0.68);
        assert!((middle.y - size.y / 2. - 0.68).abs() < 1e-4, "its bottom is the desk's top");
        assert!((0.2..=0.4).contains(&size.y), "about a desk lamp: {}", size.y);
        assert!(middle.x.abs() < 1.9 / 2., "on the desk, not beside it");
        let own: serde_json::Value = serde_json::from_str(include_str!("../own-scenes.json")).unwrap();
        let people = own["people"].as_array().unwrap();
        for (cell, id) in DESK_CELLS.iter().zip(["GF_REMAKER_DESK", "GF_REMAKER_DESK_2"]) {
            let desk = people.iter().find(|p| p["id"] == id).unwrap();
            assert_eq!((desk["at"][0].as_i64(), desk["at"][1].as_i64(), desk["map"].as_str()), (Some(cell.0 as i64), Some(cell.1 as i64), Some(MAP)));
        }
        let line = own["texts"].as_array().unwrap().iter().find(|t| t["label"] == "OwnScene_Text_GameFreakRemaker").unwrap()["line"].as_str().unwrap();
        assert!(line.contains("NAVYAS321") && line.contains("CLAUDE") && line.contains("3D REMAKER"));
    }
}
