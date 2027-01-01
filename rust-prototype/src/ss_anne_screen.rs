//! The S.S. ANNE in Vermilion's harbour, and its leaving, drawn (0.13.0). The ship is a model, never a person's stand-in: Let's
//! Go's own ship of the harbour if the player's models hold it (`LETS_GO_SHIP`, the one place it is named), else a plain hull the
//! game builds itself from a few solid shapes (a hull, two decks, a funnel) until scenery reaches Vermilion. FireRed's own
//! departure (ss_anne_scene.rs: the horn, the ship sliding out a fifth of a pixel a frame with its wake and a puff of smoke every
//! 70 frames, the horn again) moves it; the ship stands at its own cell while the scene has not begun, and is gone with the
//! map's object (the script's `removeobject`). Nothing here decides anything: it shows what the field's `departure` says.
use super::{field_screen::Field, models, Simulation};
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use firered_native_prototype::ss_anne_scene::TILE;

/// The catalog key of Let's Go's own ship, the liner (the demo's ev0440_bg02_ship, made by import_letsgo_things.py): 8 tiles long (the
/// picture's), its middle on its origin, its bow to the west. Named here once; the game's own hull is drawn where the models lack it.
pub(super) const LETS_GO_SHIP: &str = "thing_liner";
/// The map the ship stands in, and FireRed's picture for it (OBJ_EVENT_GFX_SS_ANNE).
const HARBOUR: &str = "ssanne_exterior";
const PICTURE: &str = "OBJ_EVENT_GFX_SS_ANNE";
/// The picture is 128 by 64 pixels (gObjectEventGraphicsInfo_SSAnne), its bottom on the bottom of the object's tile: eight tiles
/// long, four deep. The hull lies in that box, its bow to the west (the way the ship goes).
const LENGTH: f32 = 8.;
const DEPTH: f32 = 4.;
/// Where the plain hull's funnel lies from the ship's middle (FireRed's 49 pixels, its smoke sprite's), in tiles.
const FUNNEL: f32 = 49. / TILE as f32;

#[derive(Component)]
pub(super) struct ShipPart;

#[derive(Resource, Default)]
pub(super) struct ShipDraw {
    /// The ship (its hull is made of children) and the wake, while the harbour has them.
    parts: Option<Parts>,
    /// Let's Go's smoke at her funnel while she sails: the made world's effects draw it (zone_effects.rs).
    pub(super) smoke: Option<firered_native_prototype::world_effects::Placed>,
    /// Let's Go's water at the made ship while she sails, drawn the same way.
    pub(super) water: Option<firered_native_prototype::world_effects::Placed>,
    /// Let's Go's confetti by the quay as she leaves.
    pub(super) confetti: Option<firered_native_prototype::world_effects::Placed>,
    /// Seconds since she began to leave: her smoke and water play from there.
    pub(super) age: f32,
}
struct Parts {
    ship: Entity,
    wake: Entity,
}

fn solid(materials: &mut Assets<StandardMaterial>, c: [f32; 3]) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial { base_color: Color::srgb(c[0], c[1], c[2]), perceptual_roughness: 0.7, ..default() })
}
fn soft(materials: &mut Assets<StandardMaterial>, c: [f32; 3], alpha: f32) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial { base_color: Color::srgba(c[0], c[1], c[2], alpha), alpha_mode: AlphaMode::Blend, unlit: true, ..default() })
}

#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    mut c: Commands,
    mut draw: ResMut<ShipDraw>,
    field: Res<Field>,
    s: Res<Simulation>,
    scenery: Res<models::Scenery>,
    catalog: Res<models::Catalog>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut placed: Query<(&mut Transform, &mut Visibility), With<ShipPart>>,
    mut berthed: Query<(Entity, &super::presentation::LetsGoScene, &mut Transform), Without<ShipPart>>,
    mut zone_ships: Query<(&super::zone_scene::ZoneShip, &mut Transform, &mut Visibility), (Without<ShipPart>, Without<super::presentation::LetsGoScene>)>,
    session: Res<super::persistence::Session>,
    preferences: Res<super::Preferences>,
    mut applied: Local<std::collections::HashMap<Entity, (f32, f32)>>,
    time: Res<Time>,
) {
    // The ship is there while its object is: on the harbour's map, with its hide flag clear.
    // The berth's ship is there while her scene is (rebuild takes it away with her hide flag, or with the scenery off): the camera's boom
    // is cut short by her hull only then.
    let berth_scene = scenery.berths.get(HARBOUR).map(|b| b.scene);
    let mut present = berthed.iter().any(|(_, scene, _)| scene.0 == HARBOUR && Some(scene.1) == berth_scene);
    // The made harbour's ship: she slides with the departure, and is gone for good once her object's hide flag is set.
    let gone = preferences.actor_scenes && preferences.field_scripts
        && field.actor_data.maps.get(HARBOUR).is_some_and(|m| m.objects.iter().any(|o| o.graphics == PICTURE && o.flag != 0 && session.state.events.flag_get(o.flag)));
    let slid = scenery.berths.get(HARBOUR).filter(|_| field.departure.begun()).map_or(0., |b| field.departure.boat_offset() as f32 / TILE as f32 * b.length / LENGTH);
    draw.smoke = None;
    draw.water = None;
    draw.confetti = None;
    draw.age = if field.departure.active() { draw.age + time.delta_secs() } else { 0. };
    for (ship, mut t, mut visibility) in &mut zone_ships {
        let shown = !gone || field.departure.active();
        t.translation.x = ship.0 + slid;
        *visibility = if shown { Visibility::Inherited } else { Visibility::Hidden };
        present |= shown;
        if shown && field.departure.active() {
            let sea = scenery.zones.get(HARBOUR).and_then(|m| firered_native_prototype::world_zone::float_level(m, t.translation.x, t.translation.z));
            let turn = t.rotation.to_euler(EulerRot::YXZ).0;
            let sea = sea.unwrap_or(t.translation.y);
            let k = scenery.berths.get(HARBOUR).map_or(1., |b| b.length / LENGTH);
            let even = [ship.0 + field.departure.even_offset() / TILE as f32 * k, t.translation.y, t.translation.z];
            let wake = firered_native_prototype::ss_anne_scene::wake_effect(even, turn, sea);
            let mut water = firered_native_prototype::ss_anne_scene::trailing(wake, turn, k);
            // (it begins when she begins to move, after FireRed's wait)
            water.later = -(firered_native_prototype::ss_anne_scene::INIT_FRAMES as f32) / 60.;
            draw.water = Some(water);
            let rest = [ship.0, t.translation.y, t.translation.z];
            draw.confetti = Some(firered_native_prototype::ss_anne_scene::confetti_effect(rest, turn, sea, s.game.position.1 as f32));
            draw.smoke = ship.1.map(|funnel| firered_native_prototype::ss_anne_scene::smoke_effect(t.transform_point(funnel).to_array()));
        }
    }
    scenery.hull_gone.store(!present, std::sync::atomic::Ordering::Relaxed);
    let boat = (s.game.map == HARBOUR).then(|| field.actors.actors.iter().find(|a| a.present && a.object.graphics == PICTURE)).flatten();
    let Some(boat) = boat else {
        applied.clear();
        if let Some(old) = draw.parts.take() {
            for e in [old.ship, old.wake] {
                c.entity(e).despawn();
            }
        }
        return;
    };
    if draw.parts.is_none() {
        let hidden = || (ShipPart, NotShadowCaster, NotShadowReceiver, Visibility::Hidden);
        let cube = meshes.add(Cuboid::new(1., 1., 1.));
        let ship = c.spawn((Transform::default(), Visibility::Inherited, ShipPart)).id();
        if catalog.has(LETS_GO_SHIP) {
            let scene = catalog.scene(LETS_GO_SHIP);
            let model = c.spawn((SceneRoot(scene), Transform::default())).id();
            c.entity(ship).add_child(model);
        } else {
            let (navy, white, red) = (solid(&mut materials, [0.13, 0.17, 0.30]), solid(&mut materials, [0.92, 0.92, 0.88]), solid(&mut materials, [0.78, 0.2, 0.14]));
            let funnel = meshes.add(Cylinder::new(0.3, 1.));
            // The hull, the lower deck, the upper deck, the funnel: (shape, material, middle, size) in the ship's own place,
            // x along the ship (the bow to the west), z across, y up from the water.
            let pieces: [(Handle<Mesh>, Handle<StandardMaterial>, Vec3, Vec3); 4] = [
                (cube.clone(), navy, Vec3::new(0., 0.4, 0.), Vec3::new(LENGTH, 0.8, DEPTH * 0.6)),
                (cube.clone(), white.clone(), Vec3::new(0.4, 1.1, 0.), Vec3::new(LENGTH * 0.62, 0.6, DEPTH * 0.45)),
                (cube.clone(), white, Vec3::new(0.2, 1.65, 0.), Vec3::new(LENGTH * 0.38, 0.5, DEPTH * 0.34)),
                (funnel, red, Vec3::new(FUNNEL, 1.95, 0.), Vec3::new(1., 0.9, 1.)),
            ];
            c.entity(ship).with_children(|p| {
                for (mesh, material, at, size) in pieces {
                    p.spawn((Mesh3d(mesh), MeshMaterial3d(material), Transform::from_translation(at).with_scale(size)));
                }
            });
        }
        let wake = c.spawn((Mesh3d(cube.clone()), MeshMaterial3d(soft(&mut materials, [1., 1., 1.], 0.5)), Transform::default(), hidden())).id();
        draw.parts = Some(Parts { ship, wake });
    }
    let Some(parts) = &draw.parts else { return };
    let d = &field.departure;
    // Pixels are FireRed's; a tile is 16 of them. The ship's object stands on its cell, its picture's bottom on the cell's bottom edge.
    // S9: with the ship of the scenery at her berth (one ship, Let's Go's own scale), she is the one that sails: the picture's offsets are
    // multiplied by her length over the picture's eight tiles, the scene's entity moves, and the small ship is not drawn at all.
    let berth = scenery.berths.get(HARBOUR).copied();
    let k = berth.map_or(1., |b| b.length / LENGTH);
    let along = |px: i32| px as f32 / TILE as f32 * k;
    let (middle, z) = match berth {
        Some(b) => (b.at[0], b.at[1] + b.depth / 2.),
        None => (boat.at.0 as f32, boat.at.1 as f32 + 0.5 - DEPTH / 2.),
    };
    if let Some(b) = berth {
        let want = if d.begun() { along(d.boat_offset()) } else { 0. };
        // What was moved is remembered per scene with the x it left: a rebuild (presentation::rebuild, after a Continue, a New Game or
        // a border) puts the scene back to its absolute place, so an x that is not the one left means nothing of the move is applied.
        let mut seen = Vec::new();
        for (e, scene, mut t) in &mut berthed {
            if scene.0 == HARBOUR && (scene.1 == b.scene || scenery.rides_ship.get(HARBOUR).is_some_and(|r| r.contains(&scene.1))) {
                let done = applied.get(&e).filter(|(_, x)| (t.translation.x - x).abs() < 1e-4).map_or(0., |(a, _)| *a);
                t.translation.x += want - done;
                applied.insert(e, (want, t.translation.x));
                seen.push(e);
            }
        }
        applied.retain(|e, _| seen.contains(e));
    }
    let mut place = |e: Entity, at: Vec3, scale: Option<Vec3>, shown: bool| {
        if let Ok((mut t, mut v)) = placed.get_mut(e) {
            t.translation = at;
            if let Some(scale) = scale {
                t.scale = scale;
            }
            *v = if shown { Visibility::Inherited } else { Visibility::Hidden };
        }
    };
    // The harbour's own scenery draws a ship at the berth, the one whose gangway meets the dock's warp: this model shows only while the
    // ship sails (the scenery's ship is then taken away, presentation::scene_gone), so the harbour never holds two.
    let shown = own_ship_shown(scenery.sails(HARBOUR), scenery.berths_ship(HARBOUR), d.begun(), !zone_ships.is_empty());
    place(parts.ship, Vec3::new(middle + along(d.boat_offset()), 0., z), None, shown);
    // the plain box is the wake of a ship that is no made one: hers has Let's Go's water (above)
    match d.wake_offset().filter(|_| zone_ships.is_empty()) {
        Some(px) => place(parts.wake, Vec3::new(middle + along(px), 0.03, z), Some(Vec3::new(2.4, 0.02, DEPTH * 0.6) * k), true),
        None => place(parts.wake, Vec3::ZERO, None, false),
    }
}

/// Whether this screen's own ship is drawn: never beside the scenery's ship that sails.
fn own_ship_shown(sails: bool, berths_ship: bool, begun: bool, made: bool) -> bool {
    !made && !sails && (begun || !berths_ship)
}

/// S10: the hull's middle (x, z) while the departure runs, for the camera (`presentation::camera`); None when no ship stands at the berth or
/// the departure is not running.
pub(super) fn camera_ship(scenery: &models::Scenery, field: &Field, map: &str) -> Option<(f32, f32)> {
    let d = &field.departure;
    let b = scenery.berths.get(HARBOUR)?;
    (map == HARBOUR && d.active()).then(|| (firered_native_prototype::ss_anne_scene::hull_middle_x(b.at[0], b.length / LENGTH, d.boat_offset()), b.at[1] + b.depth / 2.))
}

#[cfg(test)]
mod made_ship_tests {
    #[test]
    fn the_made_harbour_s_ship_is_the_only_one_that_sails() {
        assert!(!super::own_ship_shown(false, false, true, true), "the zone's own ship is leaving: no second one");
        assert!(!super::own_ship_shown(false, false, false, true));
        assert!(super::own_ship_shown(false, false, true, false));
    }
}
