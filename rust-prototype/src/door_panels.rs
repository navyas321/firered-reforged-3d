//! The door panels open (row door-opening-animation, lead's D-1005): while a door sequence runs (`Game::door_warp`, door_anim.rs), the
//! panel of that door in the map's door scene turns or slides by the door's `open_amount`; every other panel stands as the importer
//! laid it. A door whose model has a motion file in the player's Let's Go files (the record's `leaves`) is moved as that file moves it: each
//! leaf (a node of the panel, `leaf<n>`) is turned about its own joint and shifted by the file's keys (`door_anim::leaf_pose`), at every frame
//! of the opening (`Door::motion_amount`): the Center's and the Gym's two leaves open from the middle, a house door swings by its file's angle.
//! A record without leaves moves as one piece as before: a normal door turns 90 degrees inward about the vertical edge on its left as seen from
//! outside, a sliding door slides its full width along the wall (`door_anim::pose`).
//!
//! A panel is found by the importer's record: the map's door scene (`LetsGoScene(map, scene)`) has the panels as its top nodes (each a
//! `fill` node, glb_merge), in the order the record's `root` counts them. The loader puts them under one root entity of its own, the child
//! of the scene entity (`top_nodes`). A record whose panel the scene does not have is skipped and said once: never a stop.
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

/// A leaf's node as it stands `pose` from the transform it had laid: shifted by the file's shift, turned about its own origin (its joint).
pub(super) fn leaf_posed(base: &Transform, pose: door_anim::LeafPose) -> Transform {
    Transform {
        translation: base.translation + Vec3::from(pose.shift),
        rotation: Quat::from_rotation_y(pose.turn) * base.rotation,
        scale: base.scale,
    }
}

/// How far open the door that has `cells` (every cell of its record) of `map` is now: the sequence under way is the one door of the map that is
/// moving, and it moves the panel of the record that has the cell it is at (a gate's two cells are one panel).
fn amount(s: &Simulation, held: &Option<(String, Cell, u32)>, map: &str, cells: &[(i32, i32)], motion: bool) -> f32 {
    let has = |c: &Cell| cells.contains(&(c.0, c.1));
    if let Some((m, c, step)) = held {
        // A picture's door (world_shots `door`): held at its step.
        if m == map && has(c) {
            let door = if *step + 1 == door_anim::STEPS { door_anim::Door::Open } else { door_anim::Door::Opening(step * door_anim::STEP_FRAMES) };
            return if motion { door.motion_amount() } else { door.open_amount() };
        }
    }
    let shown = |d: door_anim::Door| if motion { d.motion_amount() } else { d.open_amount() };
    match (&s.game.door_warp, &s.game.door_exit) {
        (Some(w), _) if s.game.map == map && has(&w.cell) => shown(w.entering.door),
        (_, Some(x)) if x.map == map && has(&x.cell) => shown(x.exiting.door),
        _ => 0.0,
    }
}

/// The name glb_merge gives every placed panel's node (`fill`): a node at a record's place that is not called so is not a panel.
const PANEL_NODE: &str = "fill";

/// The scene's top nodes as the game has them: the vendored glTF loader (vendor/bevy_gltf loader/mod.rs, `world_root_id`) spawns every top
/// node of the file under ONE root entity of its own, and bevy_scene makes that root the child of the `SceneRoot` entity (the `LetsGoScene`).
/// So the panels are the children of the scene entity's one child, in the file's order. None while the scene is not made yet; an error when
/// the tree is not that shape.
fn top_nodes<'a>(scene: Entity, children: &'a Query<&Children>) -> Result<Option<&'a Children>, String> {
    let Ok(kids) = children.get(scene) else { return Ok(None) };
    match &kids[..] {
        [] => Ok(None),
        [wrapper] => Ok(children.get(*wrapper).ok().filter(|k| !k.is_empty())),
        more => Err(format!("the scene has {} roots, not the loader's one", more.len())),
    }
}

/// The panel node of `record`: the record's `root`-th top node, called `fill`; why not, when the scene does not have it.
fn panel_node(top: &Children, record: &DoorRecord, names: &Query<&Name>) -> Result<Entity, String> {
    let &node = top.get(record.root).ok_or_else(|| format!("it has {} top nodes, no node {}", top.len(), record.root))?;
    match names.get(node) {
        Ok(n) if n.as_str() == PANEL_NODE => Ok(node),
        Ok(n) => Err(format!("its top node {} is {:?}, not a panel ({PANEL_NODE:?})", record.root, n.as_str())),
        Err(_) => Err(format!("its top node {} has no name, not a panel ({PANEL_NODE:?})", record.root)),
    }
}

pub(super) fn animate(
    mut c: Commands,
    s: Res<Simulation>,
    shots: Res<crate::world_shots::WorldShots>,
    scenery: Res<models::Scenery>,
    scenes: Query<(Entity, &LetsGoScene)>,
    children: Query<&Children>,
    names: Query<&Name>,
    mut nodes: Query<(&mut Transform, Option<&PanelBase>), Without<LetsGoScene>>,
    mut told: Local<std::collections::HashSet<(String, usize, usize)>>,
) {
    // A door whose panel the scene does not have is skipped (its panel stands shut as the importer laid it), said once per door.
    let mut skip = |scene: &LetsGoScene, root: usize, why: String| {
        if told.insert((scene.0.clone(), scene.1, root)) {
            bevy::log::warn!("door panels: {} scene {}: the door of record root {root} is skipped: {why}", scene.0, scene.1);
        }
    };
    for (entity, scene) in &scenes {
        let Some(panels) = scenery.door_panels.get(scene.0.as_str()).filter(|p| p.scene == scene.1) else { continue };
        let top = match top_nodes(entity, &children) {
            Ok(Some(top)) => top,
            Ok(None) => continue,      // the scene's nodes are not made yet
            Err(why) => {
                for record in &panels.records {
                    skip(scene, record.root, why.clone());
                }
                continue;
            }
        };
        for record in &panels.records {
            let node = match panel_node(top, record, &names) {
                Ok(node) => node,
                Err(why) => {
                    skip(scene, record.root, format!("{why} (its door at {:?})", record.cells));
                    continue;
                }
            };
            if !record.leaves.is_empty() {
                // The door's own motion: the panel's node stays where the importer laid it, each leaf is posed by its keys.
                let kids = children.get(node).ok();
                for leaf in &record.leaves {
                    let found = kids.and_then(|k| k.iter().find(|e| names.get(*e).is_ok_and(|n| n.as_str() == leaf.node)));
                    let Some(leaf_node) = found else {
                        skip(scene, record.root, format!("its leaf {:?} is not under the panel (its door at {:?})", leaf.node, record.cells));
                        continue;
                    };
                    let Ok((mut t, base)) = nodes.get_mut(leaf_node) else {
                        skip(scene, record.root, format!("its leaf {:?} has no transform (its door at {:?})", leaf.node, record.cells));
                        continue;
                    };
                    let Some(base) = base.map(|b| b.0) else {
                        c.entity(leaf_node).try_insert(PanelBase(*t));
                        continue;      // posed from the next frame, when the base is on the node
                    };
                    let want = leaf_posed(&base, door_anim::leaf_pose(&leaf.keys, record.length, amount(&s, &shots.held_door, &scene.0, &record.cells, true)));
                    if *t != want {
                        *t = want;
                    }
                }
                continue;
            }
            let Ok((mut t, base)) = nodes.get_mut(node) else {
                skip(scene, record.root, format!("its node has no transform (its door at {:?})", record.cells));
                continue;
            };
            let base = match base {
                Some(b) => b.0,
                None => {
                    c.entity(node).try_insert(PanelBase(*t));
                    continue;      // posed from the next frame, when the base is on the node
                }
            };
            let want = posed(&base, record, amount(&s, &shots.held_door, &scene.0, &record.cells, false));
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
        DoorRecord { cells: vec![(3, 4)], facing, sliding, root: 0, box_: DoorBox { lo, hi }, leaves: vec![], length: 0.0 }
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

    /// A made door scene as the game has it: the `SceneRoot` entity (`LetsGoScene(map, scene)`), the vendored loader's one root entity under it
    /// (Transform and Visibility, no name: loader/mod.rs `world_root_id`), and under that the file's top nodes in order, each a panel's `fill`
    /// node (glb_merge) at its transform, with a mesh part below it as the loader spawns one. Returns (wrapper, top nodes).
    fn door_scene(app: &mut App, map: &str, scene: usize, tops: &[(&str, Transform)]) -> (Entity, Vec<Entity>) {
        let w = app.world_mut();
        let root = w.spawn((LetsGoScene(map.to_string(), scene), Transform::default())).id();
        let wrapper = w.spawn((Transform::default(), Visibility::default(), ChildOf(root))).id();
        let nodes: Vec<Entity> = tops
            .iter()
            .map(|(name, t)| {
                let node = w.spawn((*t, Visibility::default(), Name::new(name.to_string()), ChildOf(wrapper))).id();
                w.spawn((Transform::default(), Visibility::default(), Name::new("door_mesh"), ChildOf(node)));
                node
            })
            .collect();
        (wrapper, nodes)
    }

    fn app_with(held: Option<(&str, Cell, u32)>, map: &str, panels: models::DoorPanels) -> App {
        let mut app = App::new();
        app.insert_resource(sim());
        let mut shots = crate::world_shots::WorldShots::default();
        shots.held_door = held.map(|(m, c, s)| (m.to_string(), c, s));
        let mut scenery = models::Scenery::default();
        scenery.door_panels.insert(map.to_string(), panels);
        app.insert_resource(shots).insert_resource(scenery).add_systems(Update, animate);
        app
    }

    /// The system itself, on a scene the importer's record describes: the first frame keeps the panel's shut pose, the next poses it by the
    /// held step of a picture's door (the real `amount`), and a panel of another record stays as it was made.
    #[test]
    fn the_system_keeps_the_shut_pose_and_then_poses_the_panel_of_its_record_by_root() {
        let mut app = app_with(Some(("m", Cell(3, 4), 3)), "m", models::DoorPanels { scene: 2, records: vec![record(true, (0, 1), [9.5, 0.5, 4.9], [10.5, 2.5, 5.1])] });
        let shut = Transform::from_xyz(10.5, 0.5, 5.0);
        let other = Transform::from_xyz(1.0, 2.0, 3.0);
        let (wrapper, nodes) = door_scene(&mut app, "m", 2, &[("fill", shut), ("fill", other)]);
        let (panel, neighbour) = (nodes[0], nodes[1]);
        app.update();
        assert_eq!(*app.world().get::<Transform>(panel).unwrap(), shut, "the first frame only keeps the shut pose");
        app.update();
        // step 3 of 4 is the open door: a sliding door's full width to the west
        assert_eq!(*app.world().get::<Transform>(panel).unwrap(), Transform { translation: Vec3::new(9.5, 0.5, 5.0), ..shut });
        assert_eq!(*app.world().get::<Transform>(neighbour).unwrap(), other, "a node no record names stays as it was");
        assert_eq!(*app.world().get::<Transform>(wrapper).unwrap(), Transform::default(), "the loader's root entity is never moved");
    }

    /// The review's case (12-14): a map with two door records, built as the real loader builds the scene (scene entity, the loader's one root,
    /// then the panels). The door held open is record root 1's: only its panel moves; root 0's panel, the loader's root and the scene stay.
    #[test]
    fn with_two_records_under_the_loaders_root_only_the_asked_doors_panel_moves() {
        let first = DoorRecord { cells: vec![(3, 4)], facing: (0, 1), sliding: true, root: 0, box_: DoorBox { lo: [2.5, 0.5, 4.9], hi: [3.5, 2.5, 5.1] }, leaves: vec![], length: 0.0 };
        let second = DoorRecord { cells: vec![(8, 4)], facing: (0, 1), sliding: true, root: 1, box_: DoorBox { lo: [7.5, 0.5, 4.9], hi: [8.5, 2.5, 5.1] }, leaves: vec![], length: 0.0 };
        let mut app = app_with(Some(("m", Cell(8, 4), 3)), "m", models::DoorPanels { scene: 1, records: vec![first, second] });
        let (a, b) = (Transform::from_xyz(3.5, 0.5, 5.0), Transform::from_xyz(8.5, 0.5, 5.0));
        let (wrapper, nodes) = door_scene(&mut app, "m", 1, &[("fill", a), ("fill", b)]);
        let scene = app.world().get::<ChildOf>(wrapper).unwrap().parent();
        app.update();
        app.update();
        assert_eq!(*app.world().get::<Transform>(nodes[0]).unwrap(), a, "root 0's door is not the one held: its panel stays shut");
        assert_eq!(*app.world().get::<Transform>(nodes[1]).unwrap(), Transform { translation: Vec3::new(7.5, 0.5, 5.0), ..b }, "root 1's panel slides open");
        assert_eq!(*app.world().get::<Transform>(wrapper).unwrap(), Transform::default(), "the loader's root entity stays");
        assert_eq!(*app.world().get::<Transform>(scene).unwrap(), Transform::default(), "the scene entity stays");
    }

    /// A record whose panel the scene does not have (a root past its top nodes, a top node that is no `fill`, or a scene not of the loader's
    /// shape) never stops the game: that door is skipped and its node left as it was, the scene's other door still opens.
    #[test]
    fn a_record_whose_panel_is_not_in_the_scene_is_skipped_and_the_other_door_still_opens() {
        let mut missing = record(true, (0, 1), [9.5, 0.5, 4.9], [10.5, 2.5, 5.1]);
        missing.root = 5;
        let mut not_fill = record(true, (0, 1), [9.5, 0.5, 4.9], [10.5, 2.5, 5.1]);
        not_fill.root = 1;
        let good = record(true, (0, 1), [9.5, 0.5, 4.9], [10.5, 2.5, 5.1]);
        let mut app = app_with(Some(("m", Cell(3, 4), 3)), "m", models::DoorPanels { scene: 2, records: vec![missing, not_fill, good] });
        let shut = Transform::from_xyz(10.5, 0.5, 5.0);
        let other = Transform::from_xyz(1.0, 2.0, 3.0);
        let (_, nodes) = door_scene(&mut app, "m", 2, &[("fill", shut), ("GltfNode7", other)]);
        for _ in 0..3 {
            app.update();
        }
        assert_eq!(*app.world().get::<Transform>(nodes[1]).unwrap(), other, "a node that is no panel is never moved");
        assert_eq!(app.world().get::<Transform>(nodes[0]).unwrap().translation, Vec3::new(9.5, 0.5, 5.0), "the record whose panel is there opens");
        // The panels straight under the scene entity (two roots: not the loader's shape): nothing moves, nothing stops.
        let mut app = app_with(Some(("m", Cell(3, 4), 3)), "m", models::DoorPanels { scene: 2, records: vec![record(true, (0, 1), [9.5, 0.5, 4.9], [10.5, 2.5, 5.1])] });
        let panel = app.world_mut().spawn((shut, Name::new("fill"))).id();
        let neighbour = app.world_mut().spawn((other, Name::new("fill"))).id();
        app.world_mut().spawn((LetsGoScene("m".to_string(), 2), Transform::default())).add_children(&[panel, neighbour]);
        for _ in 0..3 {
            app.update();
        }
        assert_eq!((*app.world().get::<Transform>(panel).unwrap(), *app.world().get::<Transform>(neighbour).unwrap()), (shut, other));
    }

    /// A gate's two cells are ONE record and one panel: the door sequence at either cell poses the panel, the sequence at a cell the record does not
    /// have leaves it shut, and the panel is posed once a frame (one record, so no second record resets it).
    #[test]
    fn either_cell_of_a_gate_poses_its_one_panel_and_a_cell_it_does_not_have_leaves_it_shut() {
        let shut = Transform::from_xyz(10.5, 0.5, 5.0);
        for (held, want) in [(Cell(3, 4), Vec3::new(9.5, 0.5, 5.0)), (Cell(4, 4), Vec3::new(9.5, 0.5, 5.0)), (Cell(5, 4), shut.translation)] {
            let mut gate = record(true, (0, 1), [9.5, 0.5, 4.9], [10.5, 2.5, 5.1]);
            gate.cells = vec![(3, 4), (4, 4)];
            let mut app = app_with(Some(("m", held, 3)), "m", models::DoorPanels { scene: 2, records: vec![gate] });
            let panel = door_scene(&mut app, "m", 2, &[("fill", shut)]).1[0];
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
    /// The scene entity before the loader's nodes are under it (no child, or the loader's root with no node yet): nothing is posed, nothing stops.
    #[test]
    fn a_scene_not_made_yet_is_waited_for() {
        let mut app = app_with(Some(("m", Cell(3, 4), 3)), "m", models::DoorPanels { scene: 2, records: vec![record(true, (0, 1), [9.5, 0.5, 4.9], [10.5, 2.5, 5.1])] });
        let root = app.world_mut().spawn((LetsGoScene("m".to_string(), 2), Transform::default())).id();
        app.update();
        let wrapper = app.world_mut().spawn((Transform::default(), ChildOf(root))).id();
        app.update();
        assert_eq!(*app.world().get::<Transform>(wrapper).unwrap(), Transform::default());
    }

    /// A made door of two leaves under its panel's `fill` node, as the importer writes it for the Center: leaf0 turns -60 degrees about y and leaf1 +60,
    /// both standing at their joint behind the doorway.
    fn two_leaves(held_step: u32) -> (App, Entity, [Entity; 2]) {
        let keys = |turn: f32| vec![(0.0, 0.0, [0.0; 3]), (10.0, turn, [0.0; 3])];
        let mut rec = record(true, (0, 1), [9.5, 0.5, 4.9], [10.5, 2.5, 5.1]);
        rec.leaves = vec![
            models::DoorLeaf { node: "leaf0".into(), keys: keys(-std::f32::consts::FRAC_PI_3) },
            models::DoorLeaf { node: "leaf1".into(), keys: keys(std::f32::consts::FRAC_PI_3) },
        ];
        rec.length = 10.0;
        let mut app = app_with(Some(("m", Cell(3, 4), held_step)), "m", models::DoorPanels { scene: 2, records: vec![rec] });
        let panel_at = Transform::from_xyz(10.0, 0.5, 5.0);
        let (_, nodes) = door_scene(&mut app, "m", 2, &[("fill", panel_at)]);
        let joint = Transform::from_xyz(0.0, 0.0, -0.6);
        let w = app.world_mut();
        let leaves = ["leaf0", "leaf1"].map(|n| w.spawn((joint, Visibility::default(), Name::new(n), ChildOf(nodes[0]))).id());
        (app, nodes[0], leaves)
    }

    /// The Center's door: shut, the leaves stand as laid; open, the one has turned to -60 degrees and the other to +60 about its own joint, the panel
    /// node itself never moved (a leaf's node is posed, not the door's whole).
    #[test]
    fn the_two_leaves_of_a_door_turn_about_their_own_joints_as_the_file_says_and_the_panel_stays() {
        for (step, turn) in [(0, 0.0), (3, std::f32::consts::FRAC_PI_3)] {
            let (mut app, panel, leaves) = two_leaves(step);
            for _ in 0..3 {
                app.update();
            }
            let at = |e: Entity| *app.world().get::<Transform>(e).unwrap();
            assert_eq!(at(panel), Transform::from_xyz(10.0, 0.5, 5.0), "the panel's own node stays where the importer laid it");
            assert_eq!(at(leaves[0]).translation, Vec3::new(0.0, 0.0, -0.6), "turned about its joint, not moved");
            assert!(at(leaves[0]).rotation.angle_between(Quat::from_rotation_y(-turn)) < 1e-5, "leaf0 at step {step}");
            assert!(at(leaves[1]).rotation.angle_between(Quat::from_rotation_y(turn)) < 1e-5, "leaf1 at step {step}");
        }
    }

    /// Between FireRed's steps the leaves are drawn evenly: a picture held at step 1 (a quarter of the opening) shows a quarter of the turn.
    #[test]
    fn a_door_with_a_motion_is_drawn_between_the_steps_not_in_four_jumps() {
        let (mut app, _, leaves) = two_leaves(1);
        for _ in 0..3 {
            app.update();
        }
        let turned = app.world().get::<Transform>(leaves[1]).unwrap().rotation;
        assert!(turned.angle_between(Quat::from_rotation_y(std::f32::consts::FRAC_PI_3 * 0.25)) < 1e-5);
    }

    /// A leaf the panel does not have is said once and skipped; the other leaf still moves and nothing stops.
    #[test]
    fn a_leaf_the_panel_does_not_have_is_skipped_and_the_other_leaf_still_opens() {
        let (mut app, panel, leaves) = two_leaves(3);
        app.world_mut().entity_mut(leaves[0]).insert(Name::new("renamed"));
        for _ in 0..3 {
            app.update();
        }
        assert_eq!(*app.world().get::<Transform>(leaves[0]).unwrap(), Transform::from_xyz(0.0, 0.0, -0.6), "its node is not called leaf0 now: it stands");
        assert!(app.world().get::<Transform>(leaves[1]).unwrap().rotation.angle_between(Quat::from_rotation_y(std::f32::consts::FRAC_PI_3)) < 1e-5);
        assert_eq!(*app.world().get::<Transform>(panel).unwrap(), Transform::from_xyz(10.0, 0.5, 5.0));
    }

    /// A one-leaf slide: the leaf is shifted by the file's shift along the wall, not turned; a manifest record without `leaves` is read as before.
    #[test]
    fn a_one_leaf_slide_is_the_files_shift_and_a_record_without_keys_reads_as_before() {
        let mut rec = record(true, (0, 1), [9.5, 0.5, 4.9], [10.5, 2.5, 5.1]);
        rec.leaves = vec![models::DoorLeaf { node: "leaf0".into(), keys: vec![(0.0, 0.0, [0.0; 3]), (10.0, 0.0, [1.02, 0.0, 0.0])] }];
        rec.length = 10.0;
        let mut app = app_with(Some(("m", Cell(3, 4), 3)), "m", models::DoorPanels { scene: 2, records: vec![rec] });
        let (_, nodes) = door_scene(&mut app, "m", 2, &[("fill", Transform::from_xyz(10.0, 0.5, 5.0))]);
        let leaf = app.world_mut().spawn((Transform::default(), Visibility::default(), Name::new("leaf0"), ChildOf(nodes[0]))).id();
        for _ in 0..3 {
            app.update();
        }
        assert_eq!(*app.world().get::<Transform>(leaf).unwrap(), Transform::from_xyz(1.02, 0.0, 0.0));
        let json = serde_json::json!({"cells": [[3, 4]], "facing": [0, 1], "sliding": true, "root": 0, "box": {"lo": [9.5, 0.5, 4.9], "hi": [10.5, 2.5, 5.1]}});
        let read: DoorRecord = serde_json::from_value(json).unwrap();
        assert!(read.leaves.is_empty() && read.length == 0.0, "a manifest from before has no keys: the door moves as it did");
    }
}
