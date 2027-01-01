//! BILL's cell separator on the made cottage, drawn: the camera, models and particles of Let's Go's ev0330_masaki by
//! `cell_scene`'s rules, while FireRed's script runs its own lines and flags. It starts with the first machine's task
//! (`teleporter_scene`) where Setup made the scene (`letsgo_effects/cell/cell.json`), and ends with its own frames; the
//! player keeps the field's camera in every other case. The script does not wait for it yet.
use super::made_material::{Bend, TwoColour};
use super::made_play::{self, InWorld, MadeBend, MadeSprite, MadeTwo};
use super::{field_screen::Field, SceneCamera, Simulation};
use bevy::camera::visibility::NoFrustumCulling;
use bevy::gltf::{GltfAssetLabel, GltfMaterialName};
use bevy::prelude::*;
use firered_native_prototype::cell_scene::{Cell as Scene, Clip, Partner};
use firered_native_prototype::made_move::Made;

/// The map the scene plays on, when it is a made one.
const COTTAGE: &str = "route25_sea_cottage";

#[derive(Component, Clone)]
pub(super) struct InCell;

/// One model of the scene and the clip it is playing.
#[derive(Component)]
pub(super) struct CellModel {
    /// The motion's name: one track carries several people's.
    name: String,
    track: u32,
    began: u32,
    node: Option<(Entity, Vec<AnimationNodeIndex>)>,
    /// The scene's one motion; a model walked by a path: its standing and its walking motions.
    clips: Vec<Handle<AnimationClip>>,
    /// How often its player has been gone and looked for again.
    lost: u8,
    /// Frames since its player was found.
    age: u8,
}

#[derive(Resource, Default)]
pub(super) struct CellPlay {
    read: bool,
    scene: Option<(Scene, Made)>,
    /// Frames into the scene, at 60 a second.
    at: Option<f32>,
    /// The frame whose cues have sounded.
    heard: Option<u32>,
    /// The scene has played since the machines last stood idle: one run of them plays it once.
    played: bool,
    /// Frames in the cottage with the scene not yet played: how long its first models have had.
    waited: u8,
}

/// What the made room of the zone `zone` lies off Let's Go's own room, x and z: what its `origin` takes away from Let's Go's places.
fn room_of(folder: &std::path::Path, zone: &str) -> [f32; 2] {
    firered_native_prototype::world_zone::origin(folder, zone).map(|v| -v as f32)
}

/// Whether the scene starts now: on the made cottage, the machines at work, with its file there, and not played yet.
fn starts(map: &str, made: bool, working: bool, there: bool, played: bool, ready: &[bool], waited: u8) -> bool {
    map == COTTAGE && made && working && there && !played && (waited >= WAIT || ready.iter().all(|r| *r))
}

/// The clips whose models are made at `frame`: those playing and, unseen until their frame, all those to come.
fn wanted(scene: &Scene, frame: u32, girl: bool, partner: Partner) -> Vec<&Clip> {
    let mut all = scene.clips_at(frame);
    all.extend(scene.clips.iter().filter(|w| w.start > frame));
    all.retain(|w| drawn(&w.name, girl, partner));
    all
}

/// How far under the floor the models stand while the scene has not started: out of sight, yet drawn once, so that all they are
/// drawn with is ready when it does.
const UNDER: f32 = -100.;

/// The count of `Play::waited` one frame on.
fn counted(map: &str, waited: u8) -> u8 {
    if map == COTTAGE { waited.saturating_add(1) } else { 0 }
}

/// The model file a clip moves: `ev0330_pm0033.gfbanmcfg` is `cell/models/ev0330_pm0033.glb`.
fn model_of(clip: &str) -> String {
    format!("letsgo_effects/cell/models/{}.glb", clip.trim_end_matches(".gfbanmcfg"))
}

/// The model's file as the partner's game moves it: Let's Go, Eevee's own where Setup made one (`has`).
fn version(file: &str, partner: Partner, has: impl Fn(&str) -> bool) -> String {
    let other = file.replace(".glb", "_e.glb");
    if partner == Partner::Eevee && has(&other) {
        other
    } else {
        file.to_string()
    }
}

/// `on`: hide what is shown of these; off: show again what this hid.
fn cover<F: bevy::ecs::query::QueryFilter>(on: bool, covered: &mut Vec<Entity>, them: &mut Query<(Entity, &mut Visibility), F>) {
    if on {
        for (e, mut seen) in them.iter_mut() {
            if *seen != Visibility::Hidden {
                *seen = Visibility::Hidden;
                if !covered.contains(&e) {
                    covered.push(e);
                }
            }
        }
    } else {
        for e in covered.drain(..) {
            if let Ok((_, mut seen)) = them.get_mut(e) {
                *seen = Visibility::Inherited;
            }
        }
    }
}

/// PIKACHU's number.
const PIKACHU: u16 = 25;
const EEVEE: u16 = 133;

/// Where a node the stage moved stood before.
#[derive(Component)]
pub(super) struct Shifted(Vec3);

/// Moves what the stage's motion carries off (the made room's cup, lamp, shelf and sofa set, the added parts) by the frame's
/// offset, and puts it back after the scene.
#[allow(clippy::type_complexity)]
pub(super) fn shift_moved(mut c: Commands, play: Res<CellPlay>, mut nodes: Query<(Entity, &Name, &mut Transform, Option<&Shifted>, Option<&ChildOf>)>, above: Query<&GlobalTransform>) {
    let now = play.scene.as_ref().zip(play.at).map(|((scene, _), at)| scene.moved_at(at as u32).collect::<Vec<_>>());
    for (e, name, mut place, shifted, parent) in &mut nodes {
        let off = now.as_ref().and_then(|moved| moved.iter().find(|(names, _)| names.iter().any(|n| n == name.as_str())));
        let Some((_, off)) = off else {
            if let Some(was) = shifted {
                place.translation = was.0;
                c.entity(e).remove::<Shifted>();
            }
            continue;
        };
        let rest = shifted.map_or(place.translation, |s| s.0);
        if shifted.is_none() {
            c.entity(e).try_insert(Shifted(rest));
        }
        let mut by = Vec3::from(*off);
        if let Some(over) = parent.and_then(|p| above.get(p.parent()).ok()) {
            by = over.affine().inverse().transform_vector3(by);
        }
        place.translation = rest + by;
    }
}

/// Whether this motion's model is drawn: of the two players' only the chosen one's, of the two partners' only PIKACHU when it follows.
fn drawn(clip: &str, girl: bool, partner: Partner) -> bool {
    if clip.starts_with("ev0330_bd") {
        return match partner {
            Partner::None => false,
            Partner::Pikachu => clip.starts_with("ev0330_bd0001"),
            Partner::Eevee => clip.starts_with("ev0330_bd0002"),
        };
    }
    !clip.starts_with(if girl { "ev0330_tr0001" } else { "ev0330_tr0002" })
}

/// The longest the scene's start waits for its first models.
const WAIT: u8 = 90;

/// Whether a model is drawn at `frame`: its clip has started and it stands in its motion's pose (`ready`).
fn shows(frame: u32, began: u32, ready: bool) -> bool {
    ready && frame >= began
}

/// A model stands in its motion's pose: its player is found and has played a frame.
fn posed(model: &CellModel) -> bool {
    model.node.is_some() && model.age >= 2
}

/// The scene's file and its particle files, as a made move for the drawer.
fn read(assets: &std::path::Path) -> Option<(Scene, Made)> {
    let scene = Scene::parse(&std::fs::read_to_string(assets.join("letsgo_effects/cell/cell.json")).ok()?).ok()?;
    let made = scene.particles().ok()?;
    Some((scene, made))
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn update(
    mut c: Commands,
    mut play: ResMut<CellPlay>,
    mut field: ResMut<Field>,
    mut sound: ResMut<super::sound_device::SoundPlayer>,
    (s, session, time, zones): (Res<Simulation>, Option<Res<super::persistence::Session>>, Res<Time>, Option<Res<super::zone_scene::ZoneScenes>>),
    mut kit: ResMut<super::move_kit::Kit>,
    server: Res<AssetServer>,
    (mut meshes, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    (mut twos, mut bends): (ResMut<Assets<TwoColour>>, ResMut<Assets<Bend>>),
    (mut made, scene_depth): (Local<made_play::Made>, Option<Res<super::scene_depth::SceneDepth>>),
    (mut people, mut covered): (Query<(Entity, &mut Visibility), (With<super::models::Character>, Without<InCell>)>, Local<Vec<Entity>>),
    motions: Res<Assets<AnimationClip>>,
    mut camera: Single<(&mut Transform, &mut Projection), (With<SceneCamera>, Without<InWorld>, Without<CellModel>, Without<InCell>)>,
    (mut models, mut players): (Query<(Entity, &mut CellModel, &mut Transform, &mut Visibility), (With<InCell>, Without<MadeSprite>, Without<MadeTwo>, Without<MadeBend>)>, Query<&mut AnimationPlayer>),
    (mut live, mut live_two, mut live_bend): (
        Query<(Entity, &mut Transform, &mut MeshMaterial3d<StandardMaterial>, &mut Visibility, &mut Mesh3d), (With<MadeSprite>, Without<MadeTwo>, Without<MadeBend>, With<InCell>)>,
        Query<(Entity, &mut Transform, &mut MeshMaterial3d<TwoColour>, &mut Visibility, &mut Mesh3d), (With<MadeTwo>, Without<MadeBend>, With<InCell>)>,
        Query<(Entity, &mut Transform, &mut MeshMaterial3d<Bend>, &mut Visibility, &mut Mesh3d), (With<MadeBend>, With<InCell>)>,
    ),
) {
    let play = &mut *play;
    let map = s.world.map(&s.game.map);
    if !play.read {
        play.read = true;
        play.scene = read(&super::models::asset_root());
    }
    // The machines' own work, not a door: BILL's way in and his way out each open one.
    let working = field.teleporter.separating();
    if !working {
        play.played &= play.at.is_some();
    }
    // Who walks behind RED and which player: told before the start, for the models that are made as the room is entered.
    let girl = session.as_ref().is_some_and(|x| x.state.girl);
    let follows = session.as_ref().and_then(|x| firered_native_prototype::field_move::follower_slot(&x.state).map(|i| x.state.party[i].species));
    if let Some((scene, _)) = play.scene.as_mut().filter(|_| play.at.is_none()) {
        scene.partner = match follows {
            Some(PIKACHU) => Partner::Pikachu,
            // Where Setup made no Eevee version, the scene is as it is with nobody behind RED.
            Some(EEVEE) if scene.camera_eevee.is_some() => Partner::Eevee,
            _ => Partner::None,
        };
    }
    let there = |w: &&Clip| super::models::asset_root().join(model_of(&w.name)).exists();
    let ready: Vec<bool> = play.scene.as_ref().map_or_else(Vec::new, |(scene, _)| {
        wanted(scene, 0, girl, scene.partner).into_iter().filter(|w| w.start == 0).filter(there)
            .map(|w| models.iter().any(|(_, m, ..)| m.name == w.name && m.began == w.start && posed(m))).collect()
    });
    play.waited = counted(&s.game.map, play.waited);
    if starts(&s.game.map, !map.heights.is_empty(), working, play.scene.is_some(), play.played, &ready, play.waited) {
        (play.at, play.played, play.heard) = (Some(0.), true, None);
        if let (Some((folder, _)), Some((scene, _))) = (zones.as_deref().and_then(|z| z.0.as_ref()), &mut play.scene) {
            if let Some((zone, _)) = super::zone_scene::shown(map, s.world.laid.as_deref(), s.game.position).first() {
                scene.room = room_of(folder, zone);
            }
        }
    }
    // Leaving the room ends it.
    if s.game.map != COTTAGE {
        play.at = None;
    }
    let over = play.scene.as_ref().zip(play.at).is_some_and(|((scene, _), at)| at >= scene.frames as f32);
    if over {
        play.at = None;
    }
    // Let's Go's cues are heard, and FireRed's script sounds of the same span are not; where Setup made none, FireRed's are.
    let ours = play.scene.as_ref().is_some_and(|(scene, _)| !scene.waves.is_empty());
    sound.sounds.hush_effects(play.at.is_some() && ours);
    // The script holds its exit door for what is left of the scene, and the field's own people are out of it meanwhile.
    field.teleporter.replica_left = play.scene.as_ref().zip(play.at).map_or(0, |((scene, _), at)| (scene.frames as f32 - at).ceil() as u32);
    cover(play.at.is_some(), &mut covered, &mut people);
    let Some((scene, particles)) = play.scene.as_ref().filter(|_| s.game.map == COTTAGE) else {
        for e in models.iter().map(|m| m.0).chain(live.iter().map(|q| q.0)).chain(live_two.iter().map(|q| q.0)).chain(live_bend.iter().map(|q| q.0)) {
            c.entity(e).despawn();
        }
        return;
    };
    let at = play.at.unwrap_or(0.);
    let frame = at as u32;
    if play.at.is_some() {
        for wave in scene.waves_in(play.heard, frame) {
            sound.sounds.wave_at(&super::models::asset_root().join("letsgo_effects/cell").join(wave).to_string_lossy(), firered_native_prototype::sound::SCENE_WAVE_LEVEL);
        }
        play.heard = Some(frame);
        let shot = scene.shot(at);
        *camera.0 = Transform { translation: Vec3::from(shot.pos), rotation: Quat::from_array(shot.turn), scale: Vec3::ONE };
        *camera.1 = Projection::Perspective(PerspectiveProjection { fov: shot.fov, near: shot.near, far: shot.far, ..default() });
        play.at = Some(at + time.delta_secs() * 60.);
    } else {
        for e in live.iter().map(|q| q.0).chain(live_two.iter().map(|q| q.0)).chain(live_bend.iter().map(|q| q.0)) {
            c.entity(e).despawn();
        }
    }

    // One model a track, the one its latest motion moves; its motion held at the scene's frame.
    let wanted: Vec<&Clip> = wanted(scene, frame, girl, scene.partner).into_iter().filter(there).collect();
    for (e, model, ..) in &models {
        if !wanted.iter().any(|w| w.name == model.name && w.start == model.began) {
            c.entity(e).despawn();
        }
    }
    for clip in &wanted {
        if models.iter().any(|(_, m, ..)| m.name == clip.name && m.began == clip.start) {
            continue;
        }
        let file = version(&model_of(&clip.name), scene.partner, |f| super::models::asset_root().join(f).exists());
        let many = if scene.paths.contains_key(&clip.name) { 2 } else { 1 };
        let clips = (0..many).map(|n| server.load(GltfAssetLabel::Animation(n).from_asset(file.clone()))).collect();
        let body: Handle<bevy::scene::Scene> = server.load(GltfAssetLabel::Scene(0).from_asset(file));
        let stand = Transform::from_translation(Vec3::from(scene.stand([0., UNDER, 0.])));
        c.spawn((CellModel { name: clip.name.clone(), track: clip.track, began: clip.start, node: None, clips, lost: 0, age: 0 }, SceneRoot(body), stand, Visibility::Inherited, InCell));
    }
    for (entity, mut model, mut place, mut seen) in &mut models {
        let visible = if play.at.is_none() || shows(frame, model.began, posed(&model)) { Visibility::Inherited } else { Visibility::Hidden };
        seen.set_if_neq(visible);
        if model.node.is_some() {
            model.age = model.age.saturating_add(1);
        }
        // A model on a path is put there each frame, walking or standing; past the path's end it is gone.
        let frames_in = (at - model.began as f32).max(0.);
        let mut walking = 0;
        let mut spot = Transform::from_translation(Vec3::from(scene.stand([0.; 3])));
        if scene.paths.contains_key(&model.name) {
            let Some((pos, yaw, goes)) = scene.stands(&model.name, frames_in as u32) else {
                seen.set_if_neq(Visibility::Hidden);
                continue;
            };
            (spot, walking) = (Transform { translation: Vec3::from(pos), rotation: Quat::from_rotation_y(yaw), scale: Vec3::ONE }, usize::from(goes));
        }
        if play.at.is_none() {
            spot.translation.y += UNDER;
        }
        place.set_if_neq(spot);
        if let Some((player, nodes)) = &model.node {
            if let Ok(mut p) = players.get_mut(*player) {
                let node = nodes[walking.min(nodes.len() - 1)];
                if !p.is_playing_animation(node) {
                    p.stop_all();
                    p.play(node).pause();
                }
                // its own motions go round; the scene's one motion is as long as its part
                let long = motions.get(&model.clips[walking.min(model.clips.len() - 1)]).map_or(f32::MAX, AnimationClip::duration);
                let seconds = frames_in / 60.;
                if let Some(a) = p.animation_mut(node) {
                    a.seek_to(if model.clips.len() > 1 { seconds % long.max(0.001) } else { seconds });
                }
                // Its face goes with that clip (`import_letsgo_trade`: the scene's motion is "Play", a walked model's own are Idle and Walk).
                let name = if model.clips.len() > 1 { ["Idle", "Walk"][walking.min(1)] } else { "Play" };
                c.entity(entity).try_insert(super::models::FaceClip { player: *player, node, name });
            }
        }
    }

    if play.at.is_none() {
        return;
    }
    let files = &particles.files;
    let sprites = particles.sprites(at, scene.anchor()).into_iter().map(move |sprite| (sprite, files));
    made_play::lay(&mut c, &mut kit, &server, &mut meshes, &mut materials, (&mut *twos, &mut *bends), &mut made, "letsgo_effects/cell", sprites, &camera.0, live.iter_mut(), live_two.iter_mut(), live_bend.iter_mut(), (InWorld, InCell), (&scene_depth.map(|d| d.0.clone()).unwrap_or_default(), true, false));
}

/// How often a model's player is looked for again.
const FINDS: u8 = 8;

/// Each model's motion player, found under its scene and given the model's motions.
pub(super) fn find_players(mut c: Commands, mut graphs: ResMut<Assets<AnimationGraph>>, mut models: Query<(Entity, &mut CellModel)>, children: Query<&Children>, players: Query<(), With<AnimationPlayer>>) {
    for (e, mut model) in &mut models {
        // A scene built again takes its player with it (its file is read a second time when the scene begins): look for the new one.
        if model.node.as_ref().is_some_and(|(player, _)| !players.contains(*player)) && model.lost < FINDS {
            eprintln!("[cell] {} (from frame {}): the player its motion was given to is gone, and is looked for again", model.name, model.began);
            (model.node, model.lost, model.age) = (None, model.lost + 1, 0);
        }
        if model.node.is_none() {
            if let Some(player) = children.iter_descendants(e).find(|d| players.get(*d).is_ok()) {
                let (graph, nodes) = AnimationGraph::from_clips(model.clips.clone());
                c.entity(player).try_insert(AnimationGraphHandle(graphs.add(graph)));
                model.node = Some((player, nodes));
            }
        }
    }
}

/// The scene's people are never culled: their models stand at the room's corner and their bones carry them metres away, so the box Bevy
/// culls them by stays behind (BILL walked out of the smoke unseen).
pub(super) fn seen_where_they_go(mut c: Commands, models: Query<Entity, With<CellModel>>, children: Query<&Children>, meshes: Query<(), (With<Mesh3d>, Without<NoFrustumCulling>)>, extras: Query<&bevy::gltf::GltfExtras>) {
    // A part the model's maker marked as not worn (the partner's hairstyles) is not drawn.
    for part in models.iter().flat_map(|e| children.iter_descendants(e)).filter(|d| extras.get(*d).is_ok_and(|x| x.value.contains("lg_hidden"))) {
        c.entity(part).try_insert(Visibility::Hidden);
    }
    for part in models.iter().flat_map(|e| children.iter_descendants(e)).filter(|d| meshes.contains(*d)) {
        c.entity(part).try_insert(NoFrustumCulling);
    }
}

/// BUG-5e1a7ca8: the scene's stage is a whole room with its own south wall and door, and its camera looks at them: while it is up
/// (the scene plays) the wall the maker adds to the room is not drawn, whole and with the cut, and it stands again when the stage goes.
pub(super) fn wall_behind_stage(play: Res<CellPlay>, mut walls: Query<(&GltfMaterialName, &mut Visibility)>, mut was: Local<bool>) {
    let up = play.at.is_some();
    if up || *was {
        let seen = if up { Visibility::Hidden } else { Visibility::Inherited };
        for (name, mut visibility) in &mut walls {
            if name.0.ends_with(firered_native_prototype::near_side::FOURTH) {
                visibility.set_if_neq(seen);
            }
        }
    }
    *was = up;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scenes_room_is_read_from_the_made_zones_origin() {
        let dir = std::env::temp_dir().join(format!("fr3d-cell-room-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("zones")).expect("folder");
        std::fs::write(dir.join("zones").join("r025r0101.json"), r#"{"origin":[-1,-1]}"#).expect("written");
        std::fs::write(dir.join("zones").join("at_zero.json"), "{}").expect("written");
        assert_eq!((room_of(&dir, "r025r0101"), room_of(&dir, "at_zero"), room_of(&dir, "not_made")), ([1., 1.], [0., 0.], [0., 0.]));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The scene is read a second time when it begins and is built again, its player with it: the body then stood unmoved at the room's corner.
    #[test]
    fn a_model_whose_player_is_gone_takes_the_new_one_below_it() {
        let mut app = App::new();
        app.init_resource::<Assets<AnimationGraph>>().add_systems(Update, find_players);
        let gone = app.world_mut().spawn(AnimationPlayer::default()).id();
        app.world_mut().despawn(gone);
        let new = app.world_mut().spawn(AnimationPlayer::default()).id();
        let model = CellModel { name: "ev0330_tr0001.gfbanmcfg".into(), track: 1, began: 0, node: Some((gone, Vec::new())), clips: Vec::new(), lost: 0, age: 0 };
        let e = app.world_mut().spawn(model).add_child(new).id();
        app.update();
        assert_eq!(app.world().get::<CellModel>(e).and_then(|m| m.node.as_ref()).map(|(p, _)| *p), Some(new));
    }

    #[test]
    fn every_part_of_the_scenes_people_is_drawn_wherever_their_bones_take_them() {
        let mut app = App::new();
        app.add_systems(Update, seen_where_they_go);
        let model = CellModel { name: "ev0330_tr0006.gfbanmcfg".into(), track: 6, began: 1054, node: None, clips: Vec::new(), lost: 0, age: 0 };
        let part = app.world_mut().spawn(Mesh3d(Handle::default())).id();
        let joint = app.world_mut().spawn_empty().add_child(part).id();
        app.world_mut().spawn((model, InCell)).add_child(joint);
        let other = app.world_mut().spawn(Mesh3d(Handle::default())).id();
        app.update();
        assert!(app.world().get::<NoFrustumCulling>(part).is_some() && app.world().get::<NoFrustumCulling>(other).is_none());
    }

    #[test]
    fn the_scene_starts_once_with_the_machines_on_the_made_cottage_only() {
        assert!(starts(COTTAGE, true, true, true, false, &[true], 0));
        for (map, made, working, there, played) in [("pallet", true, true, true, false), (COTTAGE, false, true, true, false),
            (COTTAGE, true, false, true, false), (COTTAGE, true, true, false, false), (COTTAGE, true, true, true, true)] {
            assert!(!starts(map, made, working, there, played, &[true], 0), "{map} {made} {working} {there} {played}");
        }
    }

    #[test]
    fn of_the_two_players_the_chosen_one_is_drawn() {
        let none = Partner::None;
        assert!(drawn("ev0330_tr0001.gfbanmcfg", false, none) && !drawn("ev0330_tr0002.gfbanmcfg", false, none));
        assert!(drawn("ev0330_tr0002.gfbanmcfg", true, none) && !drawn("ev0330_tr0001.gfbanmcfg", true, none));
        assert!(drawn("ev0330_tr0006.gfbanmcfg", true, none) && drawn("ev0330_BG01.gfbanmcfg", false, none));
    }

    /// BUG-5e1a7ca8: the wall the maker adds stood between the scene's camera and the stage's own south wall and door, its
    /// doorway's black over a third of the picture. It is away exactly while the stage is up, whole, with the cut.
    #[test]
    fn the_added_wall_is_away_exactly_while_the_stage_is_up() {
        let mut app = App::new();
        app.init_resource::<CellPlay>().add_systems(Update, wall_behind_stage);
        let added = app.world_mut().spawn((GltfMaterialName("wall01_r025r01_fourthwall".into()), Visibility::Inherited)).id();
        let own = app.world_mut().spawn((GltfMaterialName("wall01_r025r01".into()), Visibility::Inherited)).id();
        for (at, seen) in [(None, Visibility::Inherited), (Some(0.), Visibility::Hidden), (Some(700.), Visibility::Hidden), (None, Visibility::Inherited)] {
            app.world_mut().resource_mut::<CellPlay>().at = at;
            app.update();
            let of = |e| *app.world().get::<Visibility>(e).expect("has one");
            assert_eq!((of(added), of(own)), (seen, Visibility::Inherited), "at {at:?}");
        }
    }

    #[test]
    fn the_partner_drawn_is_the_one_following() {
        let drawn_with = |partner| (drawn("ev0330_bd0001.gfbanmcfg", false, partner), drawn("ev0330_bd0002.gfbanmcfg", false, partner));
        assert_eq!([drawn_with(Partner::None), drawn_with(Partner::Pikachu), drawn_with(Partner::Eevee)], [(false, false), (true, false), (false, true)]);
    }

    /// Let's Go, Eevee moves the player its own way.
    #[test]
    fn with_eevee_the_player_moves_as_in_lets_go_eevee() {
        let has = |f: &str| f.ends_with("tr0001_e.glb");
        assert_eq!(version("a/ev0330_tr0001.glb", Partner::Eevee, has), "a/ev0330_tr0001_e.glb");
        assert_eq!(version("a/ev0330_tr0001.glb", Partner::Pikachu, has), "a/ev0330_tr0001.glb");
        // Where Setup made none, the one there is.
        assert_eq!(version("a/ev0330_tr0006.glb", Partner::Eevee, has), "a/ev0330_tr0006.glb");
    }

    #[test]
    fn a_thing_the_stage_moves_goes_off_and_comes_back() {
        let mut app = App::new();
        let mut scene = Scene::parse(r#"{"frames":200,"camera":{"position":[[0,0,0]],"rotation":[[0,0,0,1]],"fov":1,"near":1,"far":9},"effects":[],"clips":[],"cues":[]}"#).expect("scene");
        scene.moved = serde_json::from_str(r#"[{"nodes":["cup01_01"],"keys":[[0,8,0,0],[136,0,0,0]]}]"#).expect("moved");
        app.insert_resource(CellPlay { scene: Some((scene, Made::parse(r#"{"format":1,"move":{"rate":60,"end":1,"steps":[]},"files":{}}"#).expect("made"))), at: Some(60.), ..default() });
        app.add_systems(Update, shift_moved);
        let cup = app.world_mut().spawn((Name::new("cup01_01"), Transform::from_xyz(1., 2., 3.), GlobalTransform::default())).id();
        app.update();
        assert_eq!(app.world().get::<Transform>(cup).map(|t| t.translation), Some(Vec3::new(9., 2., 3.)));
        app.world_mut().resource_mut::<CellPlay>().at = None;
        app.update();
        assert_eq!(app.world().get::<Transform>(cup).map(|t| t.translation), Some(Vec3::new(1., 2., 3.)));
    }

    #[derive(Component)]
    struct Person;

    #[derive(Resource)]
    struct Playing(bool);

    #[test]
    fn the_fields_people_are_out_of_the_scene_and_back_after_it() {
        let mut app = App::new();
        app.insert_resource(Playing(true)).add_systems(Update, |on: Res<Playing>, mut covered: Local<Vec<Entity>>, mut them: Query<(Entity, &mut Visibility), With<Person>>| cover(on.0, &mut covered, &mut them));
        let shown = app.world_mut().spawn((Person, Visibility::Inherited, Transform::from_xyz(3., 0., 4.))).id();
        let gone = app.world_mut().spawn((Person, Visibility::Hidden)).id();
        app.update();
        assert_eq!(app.world().get::<Visibility>(shown), Some(&Visibility::Hidden));
        app.world_mut().resource_mut::<Playing>().0 = false;
        app.update();
        assert_eq!(app.world().get::<Visibility>(shown), Some(&Visibility::Inherited));
        assert_eq!(app.world().get::<Transform>(shown), Some(&Transform::from_xyz(3., 0., 4.)), "where the script left him");
        assert_eq!(app.world().get::<Visibility>(gone), Some(&Visibility::Hidden), "one the field had hidden stays so");
    }

    /// The first shot opened without RED, and BILL came in for one frame with no arms: their models were still being loaded and posed.
    #[test]
    fn a_model_is_drawn_only_posed_and_from_its_clips_start() {
        assert_eq!([shows(10, 0, true), shows(10, 0, false), shows(1053, 1054, true), shows(1054, 1054, true)], [true, false, false, true]);
    }

    /// The wait is for a model that never loads: it is counted from the cottage's door, so the machine's start is not held again.
    #[test]
    fn the_ninety_frames_are_counted_from_entering_the_cottage() {
        let in_room = (0..WAIT).fold(0, |waited, _| counted(COTTAGE, waited));
        assert!(starts(COTTAGE, true, true, true, false, &[false], in_room));
        assert!(!starts(COTTAGE, true, true, true, false, &[false], counted(COTTAGE, 0)));
        assert_eq!(counted("route25", in_room), 0);
    }

    /// RED was missing from the first frames: his model was first asked for when the scene started.
    #[test]
    fn the_scene_starts_only_with_every_model_of_its_first_frame_ready_and_never_waits_for_ever() {
        let of = |ready: &[bool], waited| starts(COTTAGE, true, true, true, false, ready, waited);
        assert_eq!([of(&[true; 5], 0), of(&[true, true, true, true, false], 0), of(&[true, false], WAIT)], [true, false, true]);
    }

    #[test]
    fn the_models_of_the_whole_scene_are_asked_for_ahead() {
        let c = Scene::parse(r#"{"frames":9,"camera":{"position":[[0,0,0]],"rotation":[[0,0,0,1]],"fov":1,"near":1,"far":9},"effects":[],"cues":[],
            "clips":[{"name":"ev0330_tr0001.gfbanmcfg","start":0,"track":23},{"name":"ev0330_tr0002.gfbanmcfg","start":0,"track":23},{"name":"ev0330_tr0006.gfbanmcfg","start":1054,"track":6}]}"#).expect("reads");
        let names = |frame| wanted(&c, frame, false, Partner::None).iter().map(|w| w.start).collect::<Vec<_>>();
        assert_eq!((names(0), names(1054)), (vec![0, 1054], vec![0, 1054]));
    }

    /// PIKACHU wore a woolly wig: a part the converter marked as not worn was drawn.
    #[test]
    fn a_part_marked_not_worn_is_not_drawn() {
        let mut app = App::new();
        app.add_systems(Update, seen_where_they_go);
        let model = CellModel { name: "ev0330_bd0001.gfbanmcfg".into(), track: 23, began: 0, node: None, clips: Vec::new(), lost: 0, age: 0 };
        let wig = app.world_mut().spawn(bevy::gltf::GltfExtras { value: r#"{"lg_hidden":true}"#.into() }).id();
        let body = app.world_mut().spawn(Visibility::Inherited).id();
        app.world_mut().spawn((model, InCell)).add_child(wig).add_child(body);
        app.update();
        assert_eq!((app.world().get::<Visibility>(wig), app.world().get::<Visibility>(body)), (Some(&Visibility::Hidden), Some(&Visibility::Inherited)));
    }

    #[test]
    fn a_clip_names_its_model() {
        assert_eq!(model_of("ev0330_pm0033.gfbanmcfg"), "letsgo_effects/cell/models/ev0330_pm0033.glb");
    }

    #[test]
    fn without_the_file_there_is_no_scene() {
        assert!(read(std::path::Path::new("no-such-folder")).is_none());
    }
}
