//! 2.0.0: what a made zone's material says that the field material does not hold (tools/letsgo/world/make_zone.py, `extras.lg`): a mesh whose
//! material has Let's Go's CastShadow off throws no shadow (`no_cast`), one with ReceiveShadow off takes none (`no_receive`).

use super::battle_stage::{StagePart, STAGE};
use super::zone_scene::{ZonePiece, ZoneShell};
use bevy::camera::primitives::Aabb;
use bevy::gltf::GltfMaterialExtras;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;

/// (throws no shadow, takes none) by a material's extras. Extras that are not the importers' say neither.
pub(super) fn shadows_off(extras: &str) -> (bool, bool) {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(extras) else { return (false, false) };
    (v["lg"]["no_cast"].as_u64() == Some(1), v["lg"]["no_receive"].as_u64() == Some(1))
}

/// Let's Go's ground (kind 1) and cliffs (kind 2) by a material's extras.
pub(super) fn terrain(extras: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(extras).is_ok_and(|v| matches!(v["lg"]["kind"].as_u64(), Some(1 | 2)))
}

/// A piece of ground or cliff.
#[derive(Component)]
pub(super) struct CaveTerrain;

/// A piece this module stopped from casting in a cave: the only kind it lets cast again.
#[derive(Component)]
pub(super) struct CaveNoShadow;

/// A cave's ground and cliffs throw no shadow. Its light comes straight down, so the ground's edge laid a half shadow over every
/// wall face; Let's Go's own cliffs cast none, and its pictures show walls unshaded (the ground's part is our stand-in). They still
/// take the shadows of people, Pokemon and objects.
pub(super) fn cave_shadows(
    mut c: Commands,
    indoors: Res<super::daynight_scene::Indoors>,
    s: Res<super::Simulation>,
    arrived: Query<(), Added<CaveTerrain>>,
    pieces: Query<(Entity, Has<NotShadowCaster>, Has<CaveNoShadow>), With<CaveTerrain>>,
) {
    if !indoors.is_changed() && arrived.is_empty() {
        return;
    }
    let cave = indoors.0 && !s.world.map(&s.game.map).indoor;
    for (entity, uncast, ours) in &pieces {
        if cave && !uncast {
            c.entity(entity).try_insert((NotShadowCaster, CaveNoShadow));
        } else if !cave && ours {
            c.entity(entity).try_remove::<(NotShadowCaster, CaveNoShadow)>();
        }
    }
}

/// Once for each mesh, as it arrives in the world; the field material that takes its glTF material's place leaves these alone.
pub(super) fn shadows(mut c: Commands, meshes: Query<(Entity, &GltfMaterialExtras), Added<GltfMaterialExtras>>) {
    for (entity, extras) in &meshes {
        let (cast, receive) = shadows_off(&extras.value);
        if cast {
            c.entity(entity).try_insert(NotShadowCaster);
        }
        if receive {
            c.entity(entity).try_insert(NotShadowReceiver);
        }
        if terrain(&extras.value) {
            c.entity(entity).try_insert(CaveTerrain);
        }
    }
}

/// Head height over the floor, in cells.
const HEAD: f32 = 2.5;

/// Under a roof the light comes straight down, so whatever is over the people shades all of them and takes their form away. Over the
/// people is what lies wholly above every head (a ceiling, a lamp, a beam), and what reaches above them across the middle of the floor
/// (a room's shell or backdrop made as one closed mesh, whose lower edge is under the floor). `lo` and `hi` are a mesh's box.
fn over_the_people(lo: Vec3, hi: Vec3, floor: f32, middle: Option<Vec3>) -> bool {
    let head = floor + HEAD;
    lo.y > head || middle.is_some_and(|m| hi.y > head && (lo.x..=hi.x).contains(&m.x) && (lo.z..=hi.z).contains(&m.z))
}

/// What is over the people in a roofed place throws no shadow: an arena's ceiling and backdrop in a battle, and in the field the
/// lamps and beams of the place's pieces over its highest floor. Once for each mesh, when its box is known and before it is drawn.
pub(super) fn roof_shadows(
    mut c: Commands,
    s: Res<super::Simulation>,
    meshes: Query<(Entity, &GlobalTransform, &Aabb), (With<Mesh3d>, Added<Aabb>, Without<NotShadowCaster>)>,
    parents: Query<&ChildOf>,
    stage: Query<(), With<StagePart>>,
    pieces: Query<(), With<ZonePiece>>,
    shells: Query<(), With<ZoneShell>>,
) {
    let map = s.world.map(&s.game.map);
    if super::battle_stage::far_set(map) == super::battle_stage::FarSet::Outdoor {
        return;
    }
    let highest = map.heights.iter().copied().fold(0., f32::max);
    for (entity, at, aabb) in &meshes {
        let under = |wanted: &dyn Fn(Entity) -> bool| std::iter::successors(Some(entity), |e| parents.get(*e).ok().map(ChildOf::parent)).take(65).any(wanted);
        let (floor, middle) = if under(&|e| stage.contains(e)) {
            (STAGE.y, Some(STAGE))
        } else if under(&|e| pieces.contains(e)) {
            (highest, None)
        } else {
            continue;
        };
        let half = at.affine().matrix3.abs() * aabb.half_extents;
        let centre = at.affine().transform_point3a(aabb.center);
        // In the field the room's own model holds its beams on their posts, one mesh from the floor up: what of it reaches over
        // head height goes too. Under a straight-down light a post shades only the floor it stands on.
        let beam = under(&|e| shells.contains(e)) && centre.y + half.y > floor + HEAD;
        if beam || over_the_people(Vec3::from(centre - half), Vec3::from(centre + half), floor, middle) {
            c.entity(entity).try_insert(NotShadowCaster);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::daynight_scene::Indoors;

    #[test]
    fn a_mesh_of_a_material_with_a_shadow_switch_off_is_marked_so() {
        let mut app = App::new();
        app.add_systems(Update, shadows);
        let mesh = |app: &mut App, lg: &str| app.world_mut().spawn(GltfMaterialExtras { value: format!("{{\"lg\":{lg}}}") }).id();
        let none = mesh(&mut app, "{\"kind\":0}");
        let no_cast = mesh(&mut app, "{\"no_cast\":1}");
        let no_receive = mesh(&mut app, "{\"no_receive\":1}");
        let other = app.world_mut().spawn(GltfMaterialExtras { value: "not json".into() }).id();
        app.update();
        let marked = |e: Entity| (app.world().get::<NotShadowCaster>(e).is_some(), app.world().get::<NotShadowReceiver>(e).is_some());
        assert_eq!([marked(none), marked(no_cast), marked(no_receive), marked(other)], [(false, false), (true, false), (false, true), (false, false)]);
    }

    /// A cave's ground and cliffs throw no shadow (its light comes straight down, and the ground's edge shaded every wall); people,
    /// objects and everything out of a cave cast as before, and a piece whose own file says no shadow stays so.
    #[test]
    fn a_cave_s_ground_and_cliffs_throw_no_shadow() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let game = firered_native_prototype::Game::new(&world, "mt_moon_1f");
        let mut app = App::new();
        app.insert_resource(crate::Simulation {
            went_through: false,
            free: firered_native_prototype::free::Controller::new(&game),
            free_vector: [0.; 2],
            free_active: false,
            free_prev: None,
            world: world.clone(),
            game,
            displayed: Vec3::ZERO,
            blend: true,
            ticks: 0,
            accumulator: 0.,
            controls: firered_native_prototype::Input::default(),
            moving: false,
            dirty: false,
        })
        .insert_resource(Indoors(true))
        .add_systems(Update, (shadows, cave_shadows).chain());
        let mesh = |app: &mut App, lg: &str| app.world_mut().spawn(GltfMaterialExtras { value: format!("{{\"lg\":{lg}}}") }).id();
        let ground = mesh(&mut app, "{\"kind\":1}");
        let cliff = mesh(&mut app, "{\"kind\":2}");
        let object = mesh(&mut app, "{\"kind\":0}");
        let own = mesh(&mut app, "{\"kind\":2,\"no_cast\":1}");
        app.update();
        app.update();
        let uncast = |app: &App| [ground, cliff, object, own].map(|e| app.world().get::<NotShadowCaster>(e).is_some());
        assert_eq!(uncast(&app), [true, true, false, true]);
        app.world_mut().resource_mut::<Indoors>().0 = false;
        app.update();
        assert_eq!(uncast(&app), [false, false, false, true]);
    }

    /// A room's light comes straight down: what is over the people throws no shadow, what stands among them does.
    #[test]
    fn a_ceiling_over_a_person_casts_no_shadow_and_a_table_does() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let game = firered_native_prototype::Game::new(&world, "mt_moon_1f");
        let mut app = App::new();
        app.insert_resource(crate::Simulation {
            went_through: false,
            free: firered_native_prototype::free::Controller::new(&game),
            free_vector: [0.; 2],
            free_active: false,
            free_prev: None,
            world: world.clone(),
            game,
            displayed: Vec3::ZERO,
            blend: true,
            ticks: 0,
            accumulator: 0.,
            controls: firered_native_prototype::Input::default(),
            moving: false,
            dirty: false,
        })
        .add_systems(Update, roof_shadows);
        let stage = app.world_mut().spawn((StagePart, Transform::default())).id();
        // (a mesh of the arena by its box's two corners, from the arena's middle)
        let mesh = |app: &mut App, lo: Vec3, hi: Vec3| {
            let (centre, half) = ((lo + hi) / 2., (hi - lo) / 2.);
            app.world_mut().spawn((Mesh3d::default(), Aabb { center: centre.into(), half_extents: half.into() }, GlobalTransform::from_translation(STAGE), ChildOf(stage))).id()
        };
        let ceiling = mesh(&mut app, Vec3::new(-20., 11., -20.), Vec3::new(20., 19., 20.));
        let shell = mesh(&mut app, Vec3::new(-78., -37., -78.), Vec3::new(78., 37., 78.));
        let lamp = mesh(&mut app, Vec3::new(10., 4., 10.), Vec3::new(11., 5., 11.));
        let table = mesh(&mut app, Vec3::new(-1., 0., -1.), Vec3::new(1., 1., 1.));
        let pillar = mesh(&mut app, Vec3::new(9., 0., 9.), Vec3::new(10., 6., 10.));
        app.update();
        let uncast = |app: &App, e: Entity| app.world().get::<NotShadowCaster>(e).is_some();
        assert_eq!([ceiling, shell, lamp, table, pillar].map(|e| uncast(&app, e)), [true, true, true, false, false]);

        // In the field the room's own model holds beams on posts: what of it reaches over head height shades whoever walks
        // under it. Its low walls and the tall things standing in it cast as before.
        let room = app.world_mut().spawn((ZonePiece(1), ZoneShell, Transform::default())).id();
        let statue = app.world_mut().spawn((ZonePiece(1), Transform::default())).id();
        let part = |app: &mut App, parent: Entity, height: f32| {
            app.world_mut().spawn((Mesh3d::default(), Aabb { center: Vec3::new(14., height / 2., 33.).into(), half_extents: Vec3::new(3.5, height / 2., 0.5).into() }, GlobalTransform::default(), ChildOf(parent))).id()
        };
        let gateway = part(&mut app, room, 3.4);
        let wall = part(&mut app, room, 2.4);
        let tall = part(&mut app, statue, 3.4);
        app.update();
        assert_eq!([gateway, wall, tall].map(|e| uncast(&app, e)), [true, false, false]);
    }
}
