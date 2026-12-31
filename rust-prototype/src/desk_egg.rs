//! D-570(2): the fifth desk of the GAME FREAK room (Celadon Condominiums 3F), where the 3D REMAKER sits, and the POKeMON EGG on it.
//! The desk is two own objects (GF_REMAKER_DESK and _2, own-scenes.json: they block their two cells and say what lies on the desk); the
//! people's update draws nothing for them (people-models.json: REMAKER_DESK is drawn "with its area"): the desk itself is the room's own.
//! The egg is drawn here while the player is on the map, in an EGG CASE as the anime's (BUG-5e1a7c79): a yellow foot with two lights,
//! a soft blanket, the egg with bright spots painted on its shell, a clear glass closed by a clear dome, and no more lid than a narrow
//! yellow ring and a small cap with a POKe BALL, so that the egg is seen from the camera's height. The egg has the shape of Let's Go's own egg (EGG BOMB's model, from the player's files), else the same by rule, and rocks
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
/// Where the glass cylinder ends and its dome begins, and the dome's height.
const GLASS_TOP: f32 = 0.52;
const DOME_TALL: f32 = 0.22;
/// The lid's cap: no wider than a third of the egg.
const CAP_RADIUS: f32 = 0.055;
pub(crate) const CASE_TALL: f32 = 0.80;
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
            // (a little of its own light: under the room's and behind the glass the cream and the spots read pale)
            let paint = images.add(shell_picture());
            let shell = materials.add(StandardMaterial { base_color_texture: Some(paint.clone()), emissive_texture: Some(paint), emissive: LinearRgba::rgb(0.18, 0.18, 0.18), perceptual_roughness: 0.4, ..default() });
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
    // (all but colourless: the shell's cream and spots are seen as painted through it)
    let glass = materials.add(StandardMaterial {
        base_color: Color::srgba(0.96, 0.99, 1.0, 0.05),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.08,
        reflectance: 0.25,
        ..default()
    });
    let shine = materials.add(StandardMaterial { base_color: Color::srgba(1.0, 1.0, 1.0, 0.22), alpha_mode: AlphaMode::Blend, unlit: true, ..default() });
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
    // The glass, a cylinder closed by a clear dome, its bright rim at the foot and the light down its side.
    put(lathe(&[(GLASS_RADIUS, GLASS_FOOT), (GLASS_RADIUS, GLASS_TOP)], 48), &glass, up(0.));
    let dome = |wide: f32, foot: f32, tall: f32| -> Vec<(f32, f32)> { (0..=12).map(|i| { let a = i as f32 / 12. * FRAC_PI_2; (wide * a.cos(), foot + tall * a.sin()) }).collect() };
    put(lathe(&dome(GLASS_RADIUS, GLASS_TOP, DOME_TALL), 48), &glass, up(0.));
    put(ring(GLASS_RADIUS, 0.007), &rim, up(GLASS_FOOT + 0.022));
    let side = -0.7f32;
    put(Cuboid::new(0.012, 0.32, 0.004).into(), &shine, Transform::from_xyz((GLASS_RADIUS + 0.003) * side.sin(), 0.32, (GLASS_RADIUS + 0.003) * side.cos()).with_rotation(Quat::from_rotation_y(side)));
    // All the lid's yellow: a narrow ring where the dome begins, and a small cap on its top with the little POKe BALL.
    put(ring(GLASS_RADIUS, 0.009), &yellow, up(GLASS_TOP));
    let crown = GLASS_TOP + DOME_TALL;
    put(lathe(&dome(CAP_RADIUS, crown - 0.006, 0.03), 32), &yellow, up(0.));
    let ball = Vec3::new(0., CASE_TALL - 0.03, 0.);
    put(Sphere::new(0.03).into(), &white, Transform::from_translation(ball));
    let cap: Vec<(f32, f32)> = (0..=8).map(|i| { let a = i as f32 / 8. * FRAC_PI_2; (0.031 * a.cos(), 0.031 * a.sin()) }).collect();
    put(lathe(&cap, 24), &red, Transform::from_translation(ball));
    put(ring(0.0305, 0.004), &black, Transform::from_translation(ball));
    put(Sphere::new(0.009).into(), &white, Transform::from_translation(ball + Vec3::Z * 0.029));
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

    /// The case's parts that nothing is seen through, as triangles from the case's own foot.
    fn opaque() -> Vec<[Vec3; 3]> {
        use bevy::ecs::system::RunSystemOnce;
        let mut world = World::new();
        world.init_resource::<Assets<Mesh>>();
        world.init_resource::<Assets<StandardMaterial>>();
        world.run_system_once(|mut c: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>| {
            case(&mut c, &mut meshes, &mut materials);
        }).unwrap();
        let mut parts = world.query::<(&Mesh3d, &MeshMaterial3d<StandardMaterial>, &Transform)>();
        let mut out = Vec::new();
        for (mesh, material, at) in parts.iter(&world) {
            if world.resource::<Assets<StandardMaterial>>().get(&material.0).unwrap().alpha_mode != AlphaMode::Opaque {
                continue;
            }
            let mesh = world.resource::<Assets<Mesh>>().get(&mesh.0).unwrap();
            let Some(bevy::mesh::VertexAttributeValues::Float32x3(points)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!("no points") };
            let indices: Vec<usize> = mesh.indices().unwrap().iter().collect();
            out.extend(indices.chunks_exact(3).map(|t| [t[0], t[1], t[2]].map(|i| at.transform_point(Vec3::from(points[i])))));
        }
        out
    }

    /// Whether the ray from `from` along `way` meets the triangle.
    fn meets(from: Vec3, way: Vec3, [a, b, c]: [Vec3; 3]) -> bool {
        let (e1, e2) = (b - a, c - a);
        let p = way.cross(e2);
        let det = e1.dot(p);
        if det.abs() < 1e-10 {
            return false;
        }
        let s = from - a;
        let u = s.dot(p) / det;
        let q = s.cross(e1);
        let v = way.dot(q) / det;
        u >= 0. && v >= 0. && u + v <= 1. && e2.dot(q) / det > 1e-4
    }

    /// THE OWNER's words seen from where the game is played (the camera high, to the south): the first case's lid, wider than the
    /// egg, lay over its upper half. From any of a room's angles the egg's outline is all but clear of anything solid, and the yellow
    /// above the egg is a small cap, no wider than a third of it.
    #[test]
    fn from_plays_eye_the_lid_leaves_the_egg_seen() {
        let case = opaque();
        let (at, _) = rule_egg();
        for pitch in [35f32, 42., 49., 55.] {
            let way = Vec3::new(0., pitch.to_radians().sin(), pitch.to_radians().cos());
            // (the points of the shell that look at the eye)
            let shown: Vec<Vec3> = at.iter().map(|p| Vec3::from(*p)).filter(|p| Vec3::new(p.x, (p.y - EGG_TALL / 2.) * 0.55, p.z).dot(way) > 0.01)
                .map(|p| p + Vec3::Y * EGG_FOOT).collect();
            let clear: Vec<&Vec3> = shown.iter().filter(|p| !case.iter().any(|t| meets(**p, way, *t))).collect();
            let covered = 1. - clear.len() as f32 / shown.len() as f32;
            assert!(covered < 0.25, "at {pitch} degrees {covered} of the egg is covered");
            let rows: std::collections::BTreeSet<usize> = clear.iter().map(|p| (((p.y - EGG_FOOT) / EGG_TALL * 19.999) as usize).min(19)).collect();
            assert!(rows.len() >= 15, "at {pitch} degrees {} of 20 rows of its height are seen", rows.len());
        }
        let wide = case.iter().flatten().filter(|p| p.y > EGG_FOOT + EGG_TALL).map(|p| p.x.hypot(p.z)).fold(0., f32::max);
        assert!(wide <= EGG_HALF_WIDE / 3. + 1e-4, "the cap is {wide} to a side");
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
            let in_dome = (leaned.y - GLASS_TOP).max(0.) / DOME_TALL;
            assert!(leaned.x.hypot(leaned.z) < GLASS_RADIUS * (1. - in_dome * in_dome).max(0.).sqrt(), "{leaned:?}");
        }
    }
}
