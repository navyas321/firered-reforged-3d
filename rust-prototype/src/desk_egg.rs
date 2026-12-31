//! D-570(2): the fifth desk of the GAME FREAK room (Celadon Condominiums 3F), where the 3D REMAKER sits, and the POKeMON EGG on it.
//! The desk is two own objects (GF_REMAKER_DESK and _2, own-scenes.json: they block their two cells and say what lies on the desk); the
//! people's update draws nothing for them (people-models.json: REMAKER_DESK is drawn "with its area"): the desk itself is the room's own.
//! The egg is drawn here while the player is on the map, in an EGG CASE as the anime's (BUG-5e1a7c79): a yellow foot with two lights,
//! a soft blanket, the egg with bright spots painted on its shell, a clear glass with bright rims, a yellow lid with a handle and a small
//! POKe BALL. The egg has the shape of Let's Go's own egg (EGG BOMB's model, from the player's files), else the same by rule, and rocks
//! now and then. Its shapes and paint are `desk_egg_shape.rs`.
use super::desk_egg_shape::*;
use super::field_screen::Field;
use super::Simulation;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use std::f32::consts::FRAC_PI_2;

/// The map of the GAME FREAK room.
pub(super) const MAP: &str = "celadon_condo_3f";
/// The desk's two own objects, by their local ids (own-scenes.json GF_REMAKER_DESK, _2).
pub(super) const DESK_IDS: [u16; 2] = [743, 744];
/// Let's Go's egg, as Setup converts it for EGG BOMB.
const LETSGO_EGG: &str = "letsgo_effects/models/ew121_egg00.glb";
/// The made desk's top in the game's coordinates (x from, x to, z from, z to) and its height, as Let's Go's room model has them.
pub(crate) const DESK_BOX: [f32; 4] = [2.56, 5.08, 21.53, 22.47];
pub(crate) const DESK_TOP: f32 = 0.65;
/// What stands on that desk in the model and stays clear: the monitor, its tower and the keyboard.
#[cfg(test)]
const SCREEN_BOX: [f32; 4] = [2.86, 4.14, 21.54, 22.46];
/// The case's middle: the desk's free right end.
pub(crate) const CASE_AT: [f32; 2] = [4.75, 22.18];
/// The case's foot, glass and whole height, above the desk's top.
pub(crate) const FOOT_RADIUS: f32 = 0.27;
pub(crate) const GLASS_RADIUS: f32 = 0.25;
const GLASS_FOOT: f32 = 0.09;
const GLASS_TOP: f32 = 0.62;
pub(crate) const CASE_TALL: f32 = 0.85;
/// The egg's foot, in the blanket.
const EGG_FOOT: f32 = 0.12;

#[derive(Component)]
pub(super) struct DeskPart;
/// The egg: it rocks about its foot.
#[derive(Component)]
pub(super) struct Rocking;

/// What the case has been given so far.
#[derive(Default)]
pub(super) struct Egg {
    root: Option<Entity>,
    model: Option<Handle<Mesh>>,
    laid: bool,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    mut c: Commands,
    s: Res<Simulation>,
    field: Res<Field>,
    time: Res<Time>,
    server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    parts: Query<Entity, With<DeskPart>>,
    mut rocking: Query<&mut Transform, With<Rocking>>,
    mut egg: Local<Egg>,
) {
    let there = s.game.map == MAP && DESK_IDS.iter().all(|id| field.actors.displayed(*id).is_some());
    if !there {
        for e in &parts {
            c.entity(e).despawn();
        }
        *egg = Egg::default();
        return;
    }
    let root = match egg.root {
        Some(root) => root,
        None => {
            let root = case(&mut c, &mut meshes, &mut materials);
            egg.root = Some(root);
            if super::models::asset_root().join(LETSGO_EGG).is_file() {
                egg.model = Some(server.load(bevy::gltf::GltfAssetLabel::Primitive { mesh: 0, primitive: 0 }.from_asset(LETSGO_EGG)));
            }
            root
        }
    };
    if !egg.laid {
        let from_model = egg.model.as_ref().and_then(|h| meshes.get(h)).and_then(stood);
        let waiting = egg.model.as_ref().is_some_and(|h| from_model.is_none() && !server.load_state(h).is_failed() && meshes.get(h).is_none());
        if !waiting {
            let (at, indices) = from_model.unwrap_or_else(rule_egg);
            let shell = materials.add(StandardMaterial { base_color_texture: Some(images.add(shell_picture())), perceptual_roughness: 0.28, ..default() });
            let shape = meshes.add(shell_mesh(&at, &indices));
            c.spawn((Rocking, NotShadowCaster, Mesh3d(shape), MeshMaterial3d(shell), Transform::from_xyz(0., EGG_FOOT, 0.), ChildOf(root)));
            egg.laid = true;
        }
    }
    let lean = rock(time.elapsed_secs());
    for mut t in &mut rocking {
        t.rotation = Quat::from_rotation_z(lean);
    }
}

/// The case without its egg, at its place on the desk.
fn case(c: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>) -> Entity {
    let root = c.spawn((DeskPart, Transform::from_xyz(CASE_AT[0], DESK_TOP, CASE_AT[1]), Visibility::default())).id();
    let mut paint = |colour: Color, rough: f32, glow: LinearRgba| {
        materials.add(StandardMaterial { base_color: colour, perceptual_roughness: rough, emissive: glow, ..default() })
    };
    let dark = LinearRgba::BLACK;
    let yellow = paint(Color::srgb(0.99, 0.78, 0.10), 0.3, dark);
    let violet = paint(Color::srgb(0.47, 0.43, 0.60), 0.35, dark);
    let blanket = paint(Color::srgb(0.95, 0.45, 0.55), 0.95, LinearRgba::rgb(0.12, 0.05, 0.02));
    let warm = paint(Color::srgb(1.0, 0.85, 0.55), 0.6, LinearRgba::rgb(0.75, 0.45, 0.15));
    let rim = paint(Color::srgb(0.92, 0.97, 1.0), 0.1, LinearRgba::rgb(0.55, 0.65, 0.75));
    let green = paint(Color::srgb(0.3, 1.0, 0.4), 0.3, LinearRgba::rgb(0.2, 1.6, 0.4));
    let pink = paint(Color::srgb(1.0, 0.35, 0.45), 0.3, LinearRgba::rgb(1.6, 0.25, 0.4));
    let red = paint(Color::srgb(0.90, 0.10, 0.12), 0.25, dark);
    let white = paint(Color::srgb(0.96, 0.96, 0.96), 0.25, dark);
    let black = paint(Color::srgb(0.06, 0.06, 0.07), 0.4, dark);
    let glass = materials.add(StandardMaterial {
        base_color: Color::srgba(0.72, 0.90, 1.0, 0.13),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.06,
        reflectance: 0.8,
        ..default()
    });
    let shine = materials.add(StandardMaterial { base_color: Color::srgba(1.0, 1.0, 1.0, 0.45), alpha_mode: AlphaMode::Blend, unlit: true, ..default() });
    let mut put = |mesh: Mesh, material: &Handle<StandardMaterial>, at: Transform| {
        c.spawn((NotShadowCaster, Mesh3d(meshes.add(mesh)), MeshMaterial3d(material.clone()), at, ChildOf(root)));
    };
    let up = |y: f32| Transform::from_xyz(0., y, 0.);
    let ring = |major: f32, minor: f32| Mesh::from(Torus { minor_radius: minor, major_radius: major });
    // The foot, its two lights on the front, and the warm floor the blanket lies on.
    put(Cylinder::new(FOOT_RADIUS, GLASS_FOOT).mesh().resolution(48).into(), &yellow, up(GLASS_FOOT / 2.));
    put(ring(GLASS_RADIUS + 0.008, 0.016), &violet, up(GLASS_FOOT));
    for (side, material) in [(-1., &green), (1., &pink)] {
        put(Sphere::new(0.024).into(), material, Transform::from_xyz(side * 0.10, GLASS_FOOT / 2., (FOOT_RADIUS * FOOT_RADIUS - 0.01f32).sqrt()));
    }
    put(Cylinder::new(0.21, 0.012).mesh().resolution(40).into(), &warm, up(GLASS_FOOT + 0.006));
    put(ring(0.125, 0.045), &blanket, up(EGG_FOOT + 0.015));
    // The glass, its bright rims and the light down its side.
    put(lathe(&[(GLASS_RADIUS, GLASS_FOOT), (GLASS_RADIUS, GLASS_TOP)], 48), &glass, up(0.));
    for y in [GLASS_FOOT + 0.022, GLASS_TOP - 0.006] {
        put(ring(GLASS_RADIUS, 0.007), &rim, up(y));
    }
    let side = -0.7f32;
    put(Cuboid::new(0.018, 0.40, 0.004).into(), &shine, Transform::from_xyz((GLASS_RADIUS + 0.003) * side.sin(), 0.36, (GLASS_RADIUS + 0.003) * side.cos()).with_rotation(Quat::from_rotation_y(side)));
    // The lid: its collar, the yellow dome, the handle and the little POKe BALL on it.
    put(Cylinder::new(FOOT_RADIUS, 0.05).mesh().resolution(48).into(), &violet, up(GLASS_TOP + 0.025));
    let collar = GLASS_TOP + 0.05;
    let dome: Vec<(f32, f32)> = (0..=8).map(|i| { let a = i as f32 / 8. * FRAC_PI_2; (FOOT_RADIUS * 0.96 * a.cos(), collar + 0.09 * a.sin()) }).collect();
    put(lathe(&dome, 48), &yellow, up(0.));
    put(ring(0.062, 0.014), &yellow, Transform::from_xyz(0., collar + 0.075, 0.).with_rotation(Quat::from_rotation_x(FRAC_PI_2)));
    let ball = Vec3::new(0., CASE_TALL - 0.036, 0.);
    put(Sphere::new(0.035).into(), &white, Transform::from_translation(ball));
    let cap: Vec<(f32, f32)> = (0..=8).map(|i| { let a = i as f32 / 8. * FRAC_PI_2; (0.036 * a.cos(), 0.036 * a.sin()) }).collect();
    put(lathe(&cap, 24), &red, Transform::from_translation(ball));
    put(ring(0.0355, 0.0045), &black, Transform::from_translation(ball));
    put(Sphere::new(0.010).into(), &white, Transform::from_translation(ball + Vec3::Z * 0.034));
    root
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inside(at: [f32; 2], r: f32, b: [f32; 4]) -> bool {
        at[0] - r >= b[0] && at[0] + r <= b[1] && at[1] - r >= b[2] && at[1] + r <= b[3]
    }

    /// The fifth desk is the game's: its two objects and the REMAKER are put among the room's people (they block, and they speak), and
    /// his line credits both.
    #[test]
    fn the_fifth_desk_stands_and_says_its_line() {
        let people = &firered_native_prototype::own_scenes::file().people;
        for (id, local) in [("GF_REMAKER", 742), ("GF_REMAKER_DESK", DESK_IDS[0]), ("GF_REMAKER_DESK_2", DESK_IDS[1])] {
            let p = people.iter().find(|p| p.id == id).unwrap();
            assert_eq!((p.built, p.local_id, p.map.as_str()), (true, local, MAP), "{id}");
        }
        let own: serde_json::Value = serde_json::from_str(include_str!("../own-scenes.json")).unwrap();
        let line = own["texts"].as_array().unwrap().iter().find(|t| t["label"] == "OwnScene_Text_GameFreakRemaker").unwrap()["line"].as_str().unwrap();
        assert!(line.contains("NAVYAS321") && line.contains("CLAUDE") && line.contains("3D REMAKER"));
    }

    /// OWNER 12-31: "make it bigger and more colorful and encased". The egg is 0.45 to 0.5 m in a case 0.75 to 0.85 m, whole on the
    /// desk's top, clear of the monitor and keyboard; the glass holds the egg even at the end of a rock.
    #[test]
    fn the_case_is_big_stands_on_the_desks_free_end_and_holds_the_egg() {
        assert!((0.45..=0.5).contains(&EGG_TALL) && (0.75..=0.85).contains(&CASE_TALL));
        assert!(inside(CASE_AT, FOOT_RADIUS, DESK_BOX), "whole on the desk's top");
        assert!(CASE_AT[0] - FOOT_RADIUS > SCREEN_BOX[1], "clear of the monitor and keyboard");
        let (at, _) = rule_egg();
        for p in &at {
            let leaned = Quat::from_rotation_z(0.16) * Vec3::from(*p) + Vec3::Y * EGG_FOOT;
            assert!(leaned.x.hypot(leaned.z) < GLASS_RADIUS && leaned.y < GLASS_TOP, "{leaned:?}");
        }
    }
}
