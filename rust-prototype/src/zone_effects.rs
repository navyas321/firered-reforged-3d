//! Draws the made world's environment effects (`world_effects`): those of the zones that are drawn and near the player, with the
//! moves' particle drawing, on entities of their own.

use super::made_material::{Bend, TwoColour};
use super::made_play::{self, InWorld, MadeBend, MadeSprite, MadeTwo};
use super::zone_scene::ZoneScenes;
use super::{SceneCamera, Simulation};
use bevy::prelude::*;
use firered_native_prototype::{made_move, world_effects, Cell};
use std::collections::HashMap;
use std::path::PathBuf;

/// Cells from the player within which an effect is played: what the field's camera sees and a margin (a reading).
const REACH: f32 = 24.;

#[derive(Default)]
pub(super) struct State {
    folder: Option<PathBuf>,
    effects: HashMap<String, made_move::Made>,
    place: String,
    placed: Vec<world_effects::Placed>,
    /// The rock cells of the zones drawn, as they stand.
    rocks: Vec<Cell>,
    secs: f32,
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn draw(
    mut c: Commands,
    s: Res<Simulation>,
    zones: Option<Res<ZoneScenes>>,
    (screen, ship, ferry): (Res<super::battle_screen::Screen>, Option<Res<super::ss_anne_screen::ShipDraw>>, Option<Res<super::ferry_screen::FerryDraw>>),
    time: Res<Time>,
    mut kit: ResMut<super::move_kit::Kit>,
    server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    (mut twos, mut bends): (ResMut<Assets<TwoColour>>, ResMut<Assets<Bend>>),
    (mut made, scene_depth): (Local<made_play::Made>, Option<Res<super::scene_depth::SceneDepth>>),
    mut state: Local<State>,
    camera: Single<&Transform, (With<SceneCamera>, Without<InWorld>)>,
    mut live: Query<(Entity, &mut Transform, &mut MeshMaterial3d<StandardMaterial>, &mut Visibility, &mut Mesh3d), (With<MadeSprite>, Without<MadeTwo>, Without<MadeBend>, With<InWorld>, Without<super::cell_screen::InCell>, Without<super::battle_weather::Weathered>)>,
    mut live_two: Query<(Entity, &mut Transform, &mut MeshMaterial3d<TwoColour>, &mut Visibility, &mut Mesh3d), (With<MadeTwo>, Without<MadeBend>, With<InWorld>, Without<super::cell_screen::InCell>, Without<super::battle_weather::Weathered>)>,
    mut live_bend: Query<(Entity, &mut Transform, &mut MeshMaterial3d<Bend>, &mut Visibility, &mut Mesh3d), (With<MadeBend>, With<InWorld>, Without<super::cell_screen::InCell>, Without<super::battle_weather::Weathered>)>,
) {
    let Some((folder, name)) = zones.as_ref().and_then(|z| z.0.as_ref()) else { return };
    if state.folder.as_ref() != Some(folder) {
        let (effects, unread) = std::fs::read_to_string(folder.join("effects.json")).map(|t| world_effects::read(&t)).unwrap_or_default();
        for (effect, why) in unread {
            warn!("[effects] {effect} is not drawn: {why}");
        }
        *state = State { folder: Some(folder.clone()), effects, ..default() };
    }
    if state.effects.is_empty() {
        return;
    }
    let _slow = super::presentation::Slow::new("zone_effects");
    let map = s.world.map(&s.game.map);
    // (a place whose two grids stand apart draws the one stood on: its own key)
    let part = s.world.laid.as_deref().and_then(|laid| laid.part_on(&map.id, s.game.position)).map_or_else(String::new, |(zone, _)| zone);
    let place = format!("{} {part}", map.id);
    if state.place != place {
        state.place = place;
        let zones: Vec<(String, Cell)> = if map.heights.is_empty() { Vec::new() } else { super::zone_scene::shown(map, s.world.laid.as_deref(), s.game.position).into_iter().collect() };
        state.placed = zones.iter().flat_map(|(zone, offset)| world_effects::placed(folder, zone, *offset)).collect();
        state.rocks = zones.iter().flat_map(|(zone, offset)| world_effects::rocks(folder, zone, *offset)).collect();
        for p in state.placed.iter().filter(|p| !state.effects.contains_key(&p.name)) {
            warn!("[effects] {} is placed here and is not in effects.json: not drawn", p.name);
        }
    }
    state.secs += time.delta_secs();
    let state = &*state;
    let near = |p: &&world_effects::Placed| !screen.active && (p.at[0] - s.displayed.x).hypot(p.at[2] - s.displayed.z) <= REACH;
    // (the S.S. ANNE's smoke moves with her: not a zone's row)
    let ship = ship.as_ref().filter(|_| !screen.active);
    // (her foam is not drawn over a rock's cell)
    let sheen = ship.and_then(|ship| ship.sheen.clone()).map_or_else(Vec::new, |sheen| firered_native_prototype::ss_anne_scene::sheets_held(sheen, &state.rocks));
    let smoke = ship.and_then(|ship| ship.smoke.as_ref()).into_iter().chain(ship.and_then(|ship| ship.water.as_ref())).chain(sheen.iter());
    // (the crossing's water, never at once with the S.S. ANNE's)
    let ferry = ferry.as_ref().filter(|f| !screen.active && !f.wake.is_empty());
    let age = ferry.map_or_else(|| ship.map_or(0., |ship| ship.age), |f| f.age);
    let smoke = smoke.chain(ferry.into_iter().flat_map(|f| f.wake.iter()));
    let timed = world_effects::timed(state.placed.iter().filter(near), smoke, state.secs, age);
    let sprites = timed.filter_map(|(p, secs)| Some((p, secs, state.effects.get(&p.name)?))).flat_map(|(p, secs, effect)| {
        world_effects::sprites(effect, secs, p).into_iter().map(move |sprite| (sprite, &effect.files))
    });
    made_play::lay(&mut c, &mut kit, &server, &mut meshes, &mut materials, (&mut *twos, &mut *bends), &mut made, &format!("{name}/effects"), sprites, &camera, live.iter_mut(), live_two.iter_mut(), live_bend.iter_mut(), InWorld, (&scene_depth.map(|d| d.0.clone()).unwrap_or_default(), true, true));
}
