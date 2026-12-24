//! D-570(2): the fifth desk of the GAME FREAK room (Celadon Condominiums 3F), where the 3D REMAKER sits, and the POKeMON EGG on it.
//! The desk is two own objects (GF_REMAKER_DESK and _2, own-scenes.json: they block their two cells and say what lies on the desk); the
//! people's update draws nothing for them (people-models.json: REMAKER_DESK is drawn "with its area"): the desk itself is one of the room's
//! own, on which the layers stand the two objects (tools/letsgo/layers/own_people.py). The egg is drawn here, on that desk, while the
//! player is on the map: the smooth egg the hatching scene draws (hatch_screen.rs), at the size of a desk lamp.
use super::field_screen::Field;
use super::Simulation;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

/// The map of the GAME FREAK room.
pub(super) const MAP: &str = "celadon_condo_3f";
/// The desk's two own objects, by their local ids (own-scenes.json GF_REMAKER_DESK, _2).
pub(super) const DESK_IDS: [u16; 2] = [743, 744];
/// The egg as the lamp on the desk: 0.3 m tall, 0.22 across.
const EGG: Vec3 = Vec3::new(0.22, 0.30, 0.22);
/// How far from the desk's middle toward its first cell the egg stands, in cells.
const EGG_SIDE: f32 = -0.25;
/// A desk's top, in metres.
const DESK_TOP: f32 = 0.75;

/// Where the egg's middle is and its size, for the desk whose two objects stand at `first` and `second` (x, z of the floor).
pub(crate) fn egg_on(first: [f32; 2], second: [f32; 2]) -> (Vec3, Vec3) {
    let (x, z) = ((first[0] + second[0]) / 2. + EGG_SIDE, (first[1] + second[1]) / 2.);
    (Vec3::new(x, DESK_TOP + EGG.y / 2., z), EGG)
}

#[derive(Component)]
pub(super) struct DeskPart;

pub(super) fn update(
    mut c: Commands,
    s: Res<Simulation>,
    field: Res<Field>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    parts: Query<Entity, With<DeskPart>>,
) {
    let cells = |id: u16| field.actors.displayed(id).map(|(at, _)| at);
    let desk = if s.game.map == MAP { cells(DESK_IDS[0]).zip(cells(DESK_IDS[1])) } else { None };
    let Some((first, second)) = desk else {
        for e in &parts {
            c.entity(e).despawn();
        }
        return;
    };
    if !parts.is_empty() {
        return;
    }
    let shell = materials.add(StandardMaterial { base_color: Color::srgb(0.96, 0.93, 0.80), perceptual_roughness: 0.5, ..default() });
    let spot = materials.add(StandardMaterial { base_color: Color::srgb(0.45, 0.72, 0.42), perceptual_roughness: 0.5, ..default() });
    let sphere = meshes.add(Sphere::new(0.5).mesh().uv(24, 16));
    let (middle, size) = egg_on(first, second);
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

    /// The fifth desk is the game's: its two objects and the REMAKER are put among the room's people (they block, and they speak), the egg
    /// rests on the desk's top at a lamp's size, and his line credits both.
    #[test]
    fn the_fifth_desk_stands_and_the_egg_rests_on_it() {
        let people = &firered_native_prototype::own_scenes::file().people;
        for (id, local) in [("GF_REMAKER", 742), ("GF_REMAKER_DESK", DESK_IDS[0]), ("GF_REMAKER_DESK_2", DESK_IDS[1])] {
            let p = people.iter().find(|p| p.id == id).unwrap();
            assert_eq!((p.built, p.local_id, p.map.as_str()), (true, local, MAP), "{id}");
        }
        let (middle, size) = egg_on([6., 13.], [7., 13.]);
        assert!((middle.y - size.y / 2. - DESK_TOP).abs() < 1e-4, "its bottom is the desk's top");
        assert!((0.2..=0.4).contains(&size.y) && (6. ..=7.).contains(&middle.x) && middle.z == 13.);
        let own: serde_json::Value = serde_json::from_str(include_str!("../own-scenes.json")).unwrap();
        let line = own["texts"].as_array().unwrap().iter().find(|t| t["label"] == "OwnScene_Text_GameFreakRemaker").unwrap()["line"].as_str().unwrap();
        assert!(line.contains("NAVYAS321") && line.contains("CLAUDE") && line.contains("3D REMAKER"));
    }
}
