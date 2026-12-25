//! `FR3D_LOG_SUN=1`: one line a frame over a battle's opening, to name why a floor stands in shadow and is lit in one frame (BUG-5e1a7b49): the
//! sun, what can cast its shadow (the largest first), and which scenery is visible. Without the variable the system is not added.
use bevy::camera::primitives::Aabb;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

/// How many of the largest shadow casters a line names.
const NAMED: usize = 10;

pub(super) fn wanted() -> bool {
    std::env::var_os("FR3D_LOG_SUN").is_some()
}

/// Prints the line while a battle's opening plays. `frame` counts the frames since the battle's screen came up.
pub(super) fn log(world: &mut World, mut frame: Local<u32>) {
    if !world.get_resource::<super::battle_screen::Screen>().is_some_and(|s| s.active) {
        *frame = 0;
        return;
    }
    *frame += 1;
    let director = world.resource::<super::battle_director::Director>();
    let (opening, view) = (director.opening(), director.player.view);
    if opening || *frame == 1 {
        eprintln!("[sun] frame {} view {view:?} {}", *frame, line(world));
    }
}

/// The nearest name above a mesh (its own, else a parent's).
fn name_of(world: &World, mut e: Entity) -> String {
    loop {
        if let Some(name) = world.get::<Name>(e) {
            return name.as_str().to_string();
        }
        match world.get::<ChildOf>(e) {
            Some(parent) => e = parent.parent(),
            None => return format!("{e}"),
        }
    }
}

/// Whether `e` or anything above it carries `T`.
fn under<T: Component>(world: &World, mut e: Entity) -> bool {
    loop {
        if world.get::<T>(e).is_some() {
            return true;
        }
        match world.get::<ChildOf>(e) {
            Some(parent) => e = parent.parent(),
            None => return false,
        }
    }
}

pub(super) fn line(world: &mut World) -> String {
    let mut out = String::new();
    let mut suns = world.query::<(&DirectionalLight, &GlobalTransform, Option<&super::presentation::SceneSun>)>();
    for (sun, at, scene) in suns.iter(world) {
        let toward = at.forward();
        out += &format!(
            "| {} lux {:.0} travels ({:.2},{:.2},{:.2}) shadows {} ",
            if scene.is_some() { "sun" } else { "light" }, sun.illuminance, toward.x, toward.y, toward.z, if sun.shadows_enabled { "on" } else { "off" }
        );
    }
    let mut meshes = world.query_filtered::<(Entity, &GlobalTransform, &Aabb, &InheritedVisibility, Has<NotShadowCaster>), With<Mesh3d>>();
    let all: Vec<(Entity, f32, Vec3, bool, bool)> = meshes
        .iter(world)
        .map(|(e, at, aabb, seen, no_cast)| {
            let half = at.affine().matrix3.abs() * aabb.half_extents;
            (e, 2. * half.max_element(), Vec3::from(at.affine().transform_point3a(aabb.center)), seen.get(), no_cast)
        })
        .collect();
    let mut casters: Vec<_> = all.iter().filter(|m| m.3 && !m.4).collect();
    casters.sort_by(|a, b| b.1.total_cmp(&a.1));
    out += &format!("| casters {} ", casters.len());
    for (e, wide, at, ..) in casters.iter().take(NAMED) {
        out += &format!("[{} {wide:.1}m at {:.0},{:.0},{:.0}]", name_of(world, *e), at.x, at.y, at.z);
    }
    // (visible / all) of the field's made zone pieces, the field's other scenery and the battle's own stage.
    let mut groups = [(0, 0); 3];
    for (e, _, _, seen, _) in &all {
        let group = if under::<super::zone_scene::ZonePiece>(world, *e) {
            0
        } else if under::<super::presentation::LetsGoScene>(world, *e) || under::<super::presentation::Geometry>(world, *e) {
            1
        } else if under::<super::battle_stage::StagePart>(world, *e) {
            2
        } else {
            continue;
        };
        groups[group].0 += usize::from(*seen);
        groups[group].1 += 1;
    }
    out += &format!("| visible: zone {}/{} scenery {}/{} stage {}/{}", groups[0].0, groups[0].1, groups[1].0, groups[1].1, groups[2].0, groups[2].1);
    let mut panel = world.query_filtered::<(&Transform, &InheritedVisibility, Has<NotShadowCaster>), With<super::battle_stage::SpeedLines>>();
    for (at, seen, no_cast) in panel.iter(world) {
        out += &format!("| versus panel wide {:.1} visible {} casts {}", at.scale.x, seen.get(), !no_cast);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_names_the_sun_the_casters_largest_first_and_the_panel() {
        let mut world = World::new();
        world.spawn((DirectionalLight { illuminance: 3400., shadows_enabled: true, ..default() }, GlobalTransform::default(), super::super::presentation::SceneSun));
        let mesh = |half: f32| (Mesh3d(Handle::default()), Aabb { center: Vec3::ZERO.into(), half_extents: Vec3::splat(half).into() }, GlobalTransform::default(), InheritedVisibility::VISIBLE);
        world.spawn((mesh(1.), Name::new("pebble")));
        let roof = world.spawn(Name::new("roof")).id();
        world.spawn((mesh(10.), ChildOf(roof)));
        world.spawn((mesh(50.), Name::new("sky"), NotShadowCaster));
        world.spawn((mesh(0.5), Name::new("panel"), super::super::battle_stage::SpeedLines, Transform::from_scale(Vec3::ZERO)));
        let said = line(&mut world);
        assert!(said.contains("sun lux 3400") && said.contains("shadows on"), "{said}");
        assert!(said.contains("casters 3 ") && said.find("[roof 20.0m").unwrap() < said.find("[pebble 2.0m").unwrap() && !said.contains("sky"), "{said}");
        assert!(said.contains("versus panel wide 0.0 visible true casts true"), "{said}");
    }
}
