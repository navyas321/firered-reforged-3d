//! The door panels open (row door-opening-animation, lead's D-1005): while a door sequence runs (`Game::door_warp`, door_anim.rs), the
//! panel of that door in the map's door scene turns or slides by the door's `open_amount`; every other panel stands as the importer
//! laid it. A normal door turns 90 degrees inward about the vertical edge on its left as seen from outside; a sliding door slides its
//! full width along the wall (`door_anim::pose`).
//!
//! A panel is found by the importer's record: the map's door scene (`LetsGoScene(map, scene)`) has the panels as its top nodes, in the
//! order the record's `root` counts them, and a loader makes them the scene root's children in that order.
use super::*;
use crate::models::DoorRecord;
use crate::presentation::LetsGoScene;
use firered_native_prototype::{Cell, door_anim};

/// What a panel node was when the scene was made: the pose every frame's turn is worked from.
#[derive(Component)]
pub(super) struct PanelBase(Transform);

/// A panel's node as it stands `amount` open, from the transform it had shut.
pub(super) fn posed(base: &Transform, record: &DoorRecord, amount: f32) -> Transform {
    let p = door_anim::pose(record.sliding, record.facing, &record.panel_box(), (base.translation.x, base.translation.z), amount);
    Transform {
        translation: Vec3::new(p.at.0, base.translation.y, p.at.1),
        rotation: Quat::from_rotation_y(p.yaw) * base.rotation,
        scale: base.scale,
    }
}

/// How far open the door that has `cells` (every cell of its record) of `map` is now: the sequence under way is the one door of the map that is
/// moving, and it moves the panel of the record that has the cell it is at (a gate's two cells are one panel).
fn amount(s: &Simulation, held: &Option<(String, Cell, u32)>, map: &str, cells: &[(i32, i32)]) -> f32 {
    let has = |c: &Cell| cells.contains(&(c.0, c.1));
    if let Some((m, c, step)) = held {
        // A picture's door (world_shots `door`): held at its step.
        if m == map && has(c) {
            let door = if *step + 1 == door_anim::STEPS { door_anim::Door::Open } else { door_anim::Door::Opening(step * door_anim::STEP_FRAMES) };
            return door.open_amount();
        }
    }
    match (&s.game.door_warp, &s.game.door_exit) {
        (Some(w), _) if s.game.map == map && has(&w.cell) => w.entering.door.open_amount(),
        (_, Some(x)) if x.map == map && has(&x.cell) => x.exiting.door.open_amount(),
        _ => 0.0,
    }
}

pub(super) fn animate(
    mut c: Commands,
    s: Res<Simulation>,
    shots: Res<crate::world_shots::WorldShots>,
    scenery: Res<models::Scenery>,
    scenes: Query<(&LetsGoScene, &Children)>,
    mut nodes: Query<(&mut Transform, Option<&PanelBase>), Without<LetsGoScene>>,
) {
    for (scene, children) in &scenes {
        let Some(panels) = scenery.door_panels.get(scene.0.as_str()).filter(|p| p.scene == scene.1) else { continue };
        if children.is_empty() {
            continue;      // the scene's nodes are not made yet
        }
        for record in &panels.records {
            let Some(&node) = children.get(record.root) else {
                panic!("door panels: {} has no top node {} for its door at {:?}", scene.0, record.root, record.cells);
            };
            let Ok((mut t, base)) = nodes.get_mut(node) else {
                panic!("door panels: {}'s top node {} for its door at {:?} has no transform", scene.0, record.root, record.cells);
            };
            let base = match base {
                Some(b) => b.0,
                None => {
                    c.entity(node).insert(PanelBase(*t));
                    continue;      // posed from the next frame, when the base is on the node
                }
            };
            let want = posed(&base, record, amount(&s, &shots.held_door, &scene.0, &record.cells));
            if *t != want {
                *t = want;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::DoorBox;

    fn record(sliding: bool, facing: (i32, i32), lo: [f32; 3], hi: [f32; 3]) -> DoorRecord {
        DoorRecord { cells: vec![(3, 4)], facing, sliding, root: 0, box_: DoorBox { lo, hi } }
    }

    /// The game's own Pallet Town simulation, as `animate` reads it.
    fn sim() -> Simulation {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let game = firered_native_prototype::Game::new(&world, "pallet");
        Simulation {
            went_through: false,
            free: firered_native_prototype::free::Controller::new(&game),
            free_vector: [0.; 2],
            free_active: false,
            free_prev: None,
            world,
            game,
            displayed: Vec3::ZERO,
            blend: true,
            ticks: 0,
            accumulator: 0.,
            controls: firered_native_prototype::Input::default(),
            moving: false,
            dirty: false,
        }
    }

    /// The system itself, on a scene the importer's record describes: the first frame keeps the panel's shut pose, the next poses it by the
    /// held step of a picture's door (the real `amount`), and a panel of another record stays as it was made.
    #[test]
    fn the_system_keeps_the_shut_pose_and_then_poses_the_panel_of_its_record_by_root() {
        let mut app = App::new();
        app.insert_resource(sim());
        let mut shots = crate::world_shots::WorldShots::default();
        shots.held_door = Some(("m".to_string(), Cell(3, 4), 3));
        let mut scenery = models::Scenery::default();
        scenery.door_panels.insert("m".to_string(), models::DoorPanels { scene: 2, records: vec![record(true, (0, 1), [9.5, 0.5, 4.9], [10.5, 2.5, 5.1])] });
        app.insert_resource(shots).insert_resource(scenery).add_systems(Update, animate);
        let shut = Transform::from_xyz(10.5, 0.5, 5.0);
        let other = Transform::from_xyz(1.0, 2.0, 3.0);
        let panel = app.world_mut().spawn(shut).id();
        let neighbour = app.world_mut().spawn(other).id();
        app.world_mut().spawn((LetsGoScene("m".to_string(), 2), Transform::default())).add_children(&[panel, neighbour]);
        app.update();
        assert_eq!(*app.world().get::<Transform>(panel).unwrap(), shut, "the first frame only keeps the shut pose");
        app.update();
        // step 3 of 4 is the open door: a sliding door's full width to the west
        assert_eq!(*app.world().get::<Transform>(panel).unwrap(), Transform { translation: Vec3::new(9.5, 0.5, 5.0), ..shut });
        assert_eq!(*app.world().get::<Transform>(neighbour).unwrap(), other, "a node no record names stays as it was");
    }

    /// A gate's two cells are ONE record and one panel: the door sequence at either cell poses the panel, the sequence at a cell the record does not
    /// have leaves it shut, and the panel is posed once a frame (one record, so no second record resets it).
    #[test]
    fn either_cell_of_a_gate_poses_its_one_panel_and_a_cell_it_does_not_have_leaves_it_shut() {
        let shut = Transform::from_xyz(10.5, 0.5, 5.0);
        for (held, want) in [(Cell(3, 4), Vec3::new(9.5, 0.5, 5.0)), (Cell(4, 4), Vec3::new(9.5, 0.5, 5.0)), (Cell(5, 4), shut.translation)] {
            let mut app = App::new();
            app.insert_resource(sim());
            let mut shots = crate::world_shots::WorldShots::default();
            shots.held_door = Some(("m".to_string(), held, 3));
            let mut scenery = models::Scenery::default();
            let mut gate = record(true, (0, 1), [9.5, 0.5, 4.9], [10.5, 2.5, 5.1]);
            gate.cells = vec![(3, 4), (4, 4)];
            scenery.door_panels.insert("m".to_string(), models::DoorPanels { scene: 2, records: vec![gate] });
            app.insert_resource(shots).insert_resource(scenery).add_systems(Update, animate);
            let panel = app.world_mut().spawn(shut).id();
            app.world_mut().spawn((LetsGoScene("m".to_string(), 2), Transform::default())).add_children(&[panel]);
            app.update();
            app.update();
            assert_eq!(app.world().get::<Transform>(panel).unwrap().translation, want, "held at {held:?}");
        }
    }

    fn near(a: Vec3, b: Vec3) {
        assert!(a.distance(b) < 1e-5, "{a:?} is not {b:?}");
    }

    /// A panel node of a made scene (a `fill` node at (10.5, 0.5, 5.0), the right-hand hinge of a south door whose box spans x 9.5 to 10.5) read
    /// back from the record the importer would write: shut, half open and open, for a hinged and a sliding door.
    #[test]
    fn a_hinged_and_a_sliding_panel_of_a_made_scene_are_posed_at_0_half_and_1_open() {
        let base = Transform::from_xyz(10.5, 0.5, 5.0);
        let hinged = record(false, (0, 1), [9.5, 0.5, 4.9], [10.5, 2.5, 5.1]);
        let sliding = record(true, (0, 1), [9.5, 0.5, 4.9], [10.5, 2.5, 5.1]);
        // hinged: about the west edge (9.5, 5.0); a quarter turn puts the east edge at (9.5, 4.0), the inside
        let t = posed(&base, &hinged, 0.0);
        assert_eq!((t.translation, t.rotation), (base.translation, Quat::IDENTITY));
        let t = posed(&base, &hinged, 0.5);
        near(t.translation, Vec3::new(9.5 + std::f32::consts::FRAC_1_SQRT_2, 0.5, 5.0 - std::f32::consts::FRAC_1_SQRT_2));
        near(t.rotation * Vec3::X, Quat::from_rotation_y(std::f32::consts::FRAC_PI_4) * Vec3::X);
        let t = posed(&base, &hinged, 1.0);
        assert_eq!(t.translation, Vec3::new(9.5, 0.5, 4.0));
        near(t.rotation * Vec3::X, Quat::from_rotation_y(std::f32::consts::FRAC_PI_2) * Vec3::X);
        // sliding: along the wall to the west by its full width (1.0), never turned, never lifted
        for (amount, x) in [(0.0, 10.5), (0.5, 10.0), (1.0, 9.5)] {
            let t = posed(&base, &sliding, amount);
            assert_eq!((t.translation, t.rotation, t.scale), (Vec3::new(x, 0.5, 5.0), Quat::IDENTITY, Vec3::ONE));
        }
    }

    #[test]
    fn the_node_keeps_its_height_and_scale_and_its_own_turn_whatever_the_door() {
        let base = Transform { translation: Vec3::new(10.0, 0.7, 5.0), rotation: Quat::from_rotation_y(0.3), scale: Vec3::splat(2.0) };
        let t = posed(&base, &record(false, (1, 0), [9.9, 0.7, 4.5], [10.1, 2.7, 5.5]), 1.0);
        assert_eq!((t.translation.y, t.scale), (0.7, Vec3::splat(2.0)));
        assert!(t.rotation.angle_between(Quat::from_rotation_y(0.3 + std::f32::consts::FRAC_PI_2)) < 1e-5);
    }
    /// A record whose top node the scene does not have stops the game, naming the scene, the node and the door.
    #[test]
    #[should_panic(expected = "door panels: m has no top node 5 for its door at [(3, 4)]")]
    fn a_record_whose_top_node_is_not_in_the_scene_stops_by_name() {
        let mut app = App::new();
        app.insert_resource(sim());
        let mut scenery = models::Scenery::default();
        let mut r = record(true, (0, 1), [9.5, 0.5, 4.9], [10.5, 2.5, 5.1]);
        r.root = 5;
        scenery.door_panels.insert("m".to_string(), models::DoorPanels { scene: 2, records: vec![r] });
        app.insert_resource(crate::world_shots::WorldShots::default()).insert_resource(scenery).add_systems(Update, animate);
        let panel = app.world_mut().spawn(Transform::default()).id();
        app.world_mut().spawn((LetsGoScene("m".to_string(), 2), Transform::default())).add_children(&[panel]);
        app.update();
    }

}
