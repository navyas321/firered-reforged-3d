//! A motion's own face: the cell a Pokemon's eyes, mouth and cheeks show while a motion plays, from the block `lg_faces` the maker
//! writes into its model (tools/letsgo/lg_motion.py, bdsp_faces.py): for each motion and material, keys [frame, shift u, shift v],
//! each held until the next. A model without the block is drawn as before.
use super::{shifted, Character, Playback, Role, MOTIONS};
use bevy::gltf::{GltfMaterialName, GltfSceneExtras};
use bevy::prelude::*;
use std::sync::Arc;
use std::collections::HashMap;

/// One material's keys in one motion, in frame order.
#[derive(Debug, Default)]
struct Track(Vec<(f32, Vec2)>);
impl Track {
    /// The shift held at `frame`: the last key at or before it, the resting cell before the first.
    fn at(&self, frame: f32) -> Vec2 {
        self.0.iter().take_while(|k| k.0 <= frame).last().map_or(Vec2::ZERO, |k| k.1)
    }
}

struct Motion {
    fps: f32,
    tracks: HashMap<String, Track>,
}

/// One model's block: its face materials, and what each motion shows on them.
#[derive(Default)]
struct Block {
    parts: Vec<String>,
    motions: HashMap<String, Motion>,
    /// The blink's cells in order, each with the frames (at `BLINK_FPS`) it stands.
    blink: Vec<(Vec2, f32)>,
    /// The mouth a cry opens: the file's second numbered mouth, where the kind has a mouth of its own.
    cry: Option<Vec2>,
}

/// The number of the mouth a cry shows (the open one).
const CRY_MOUTH: &str = "2";

/// Who is heard crying.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Crier {
    /// His kind's model key.
    kind: String,
    /// The side the sound comes from (under 0 the player's, over 0 the foe's, 0 neither).
    pan: i32,
    /// The battler, where the battle knows him.
    by: Option<usize>,
}
#[derive(Resource, Default)]
pub(crate) struct CryHeard(pub(crate) Option<Crier>);

/// Takes down who is crying this moment, for the faces.
pub(crate) fn cry_listen(player: Res<super::super::sound_device::SoundPlayer>, session: Option<Res<super::super::persistence::Session>>, mut heard: ResMut<CryHeard>) {
    let now = player.sounds.crying().zip(session).map(|((species, pan, by), session)| Crier { kind: super::species_key(&session.data, species), pan, by });
    if heard.0 != now {
        heard.0 = now;
    }
}

/// Whether the model of `key` in `role` is the one heard: the battler the battle names (whatever picture he wears); with none named,
/// a battler of the kind on the side the sound comes from, or out of a battle any figure of the kind.
fn cries(role: Role, key: &str, heard: Option<&Crier>) -> bool {
    let Some(Crier { kind, pan, by }) = heard else { return false };
    if let Some(battler) = by {
        return matches!(role, Role::Battle(i) if i == *battler);
    }
    let same = key == kind || key.strip_prefix(kind.as_str()).is_some_and(|rest| rest.starts_with(super::SHINY) || rest.starts_with(firered_native_prototype::forms::ALOLAN_SUFFIX));
    same && match role {
        Role::Battle(i) => *pan == 0 || (i & 1 == 0) == (*pan < 0),
        _ => *pan == 0,
    }
}

/// The frames a second the blink's own list counts in.
const BLINK_FPS: f32 = 30.;

/// `lg_faces` of a scene's extras text.
fn block_of(extras: &str) -> Option<Block> {
    let v: serde_json::Value = serde_json::from_str(extras).ok()?;
    let block = v.get("lg_faces")?;
    let key = |k: &serde_json::Value| Some((k.get(0)?.as_f64()? as f32, Vec2::new(k.get(1)?.as_f64()? as f32, k.get(2)?.as_f64()? as f32)));
    let parts = block.get("parts")?.as_object()?.keys().cloned().collect();
    let motions = block.get("clips")?.as_object()?.iter().filter_map(|(name, clip)| {
        let tracks = clip.get("tracks")?.as_object()?.iter().filter_map(|(part, keys)| Some((part.clone(), Track(keys.as_array()?.iter().filter_map(key).collect())))).collect();
        Some((name.clone(), Motion { fps: clip.get("fps")?.as_f64()? as f32, tracks }))
    }).collect();
    let cell = |k: &serde_json::Value| Some((Vec2::new(k.get(0)?.as_f64()? as f32, k.get(1)?.as_f64()? as f32), k.get(2)?.as_f64()? as f32));
    let blink = block.get("blink").and_then(|b| b.as_array()).map_or(Vec::new(), |b| b.iter().filter_map(cell).collect());
    let cry = block.get("expressions").and_then(|e| e.get("mouth")).and_then(|m| m.get(CRY_MOUTH)).and_then(|c| Some(Vec2::new(c.get(0)?.as_f64()? as f32, c.get(1)?.as_f64()? as f32)));
    Some(Block { parts, motions, blink, cry })
}

/// A mesh part with a face material: its own mesh, and a copy for every other cell the model's motions show, made as the model arrives.
#[derive(Component)]
pub(crate) struct FacePart {
    block: Arc<Block>,
    name: String,
    open: Handle<Mesh>,
    cells: Vec<(Vec2, Handle<Mesh>)>,
    /// The playing motion keys this part: the motion's face stands, and the blink leaves it alone.
    pub(super) held: bool,
    /// Held by the sleep clip itself: its cell stands while asleep.
    pub(super) sleeps: bool,
}

impl FacePart {
    /// Whether the model brings its own blink.
    pub(super) fn blinks(&self) -> bool {
        !self.block.blink.is_empty()
    }

    /// The part's mesh `since` seconds into its blink; None past the list's end.
    pub(super) fn blink_cell(&self, since: f32) -> Option<&Handle<Mesh>> {
        let mut end = 0.;
        let (shift, _) = self.block.blink.iter().find(|(_, frames)| {
            end += frames;
            since * BLINK_FPS < end
        })?;
        Some(self.cells.iter().find(|(c, _)| c == shift).map_or(&self.open, |(_, h)| h))
    }
}

/// A model's scene looked at once for its block.
#[derive(Component)]
pub(crate) struct FaceScanned;

/// Finds the face parts of every model once, and makes each one's cells.
pub(crate) fn face_scan(mut c: Commands, scenes: Query<(Entity, &GltfSceneExtras), Without<FaceScanned>>, children: Query<&Children>,
    parts: Query<(&GltfMaterialName, &Mesh3d)>, mut meshes: ResMut<Assets<Mesh>>) {
    for (scene, extras) in &scenes {
        c.entity(scene).try_insert(FaceScanned);
        let Some(block) = extras.value.contains("lg_faces").then(|| block_of(&extras.value)).flatten() else { continue };
        let block = Arc::new(block);
        for d in children.iter_descendants(scene) {
            let Ok((name, mesh)) = parts.get(d) else { continue };
            // The maker writes a see-through material's name with `__blend` after it.
            let name = name.0.strip_suffix("__blend").unwrap_or(&name.0);
            if !block.parts.iter().any(|p| p == name) {
                continue;
            }
            let mut cells: Vec<(Vec2, Handle<Mesh>)> = Vec::new();
            let blink = name.to_ascii_lowercase().contains("eye").then_some(&block.blink);
            let cry = block.cry.filter(|_| name.to_ascii_lowercase().contains("mouth"));
            let asked = block.motions.values().filter_map(|m| m.tracks.get(name)).flat_map(|t| t.0.iter().map(|k| k.1)).chain(blink.into_iter().flatten().map(|b| b.0)).chain(cry);
            for shift in asked {
                if shift == Vec2::ZERO || cells.iter().any(|(s, _)| *s == shift) {
                    continue;
                }
                match meshes.get(&mesh.0).and_then(|m| shifted(m, shift)) {
                    Some(copy) => cells.push((shift, meshes.add(copy))),
                    None => eprintln!("models: a face stays at rest: the mesh of {name} is not held in memory as picture coordinates"),
                }
            }
            c.entity(d).try_insert(FacePart { block: block.clone(), name: name.to_string(), open: mesh.0.clone(), cells, held: false, sleeps: false });
        }
    }
}

/// The motions whose face the clip now playing may be listed under, the first the block has.
pub(super) fn playing_names(pb: &Playback) -> [&str; 2] {
    if let Some(name) = &pb.riding {
        return [name, name];
    }
    let node = pb.clips[pb.current];
    if pb.current != 0 && node == pb.clips[0] {
        ["Idle", "Idle"]                       // a pack without that motion plays its idle
    } else if matches!(pb.current, 3 | 6) && pb.clips[3] == pb.clips[6] {
        ["Attack", "Special"]                  // one attack clip stands in for the other
    } else {
        [MOTIONS[pb.current], MOTIONS[pb.current]]
    }
}

/// A model that is played by its own screen's player, with no `Playback` (BILL's cell film): the node it is at and the clip's
/// name in the model's block.
#[derive(Component, Clone, Copy)]
pub(crate) struct FaceClip {
    pub(crate) player: Entity,
    pub(crate) node: AnimationNodeIndex,
    pub(crate) name: &'static str,
}

/// Shows the cell each such model's clip holds at its player's moment. Nothing blinks or cries there.
pub(crate) fn film_faces(shown: Query<(Entity, &FaceClip)>, players: Query<&AnimationPlayer>, children: Query<&Children>, mut parts: Query<(&FacePart, &mut Mesh3d)>) {
    for (root, clip) in &shown {
        let Some(at) = players.get(clip.player).ok().and_then(|p| p.animation(clip.node)).map(|a| a.seek_time()) else { continue };
        for d in children.iter_descendants(root) {
            let Ok((part, mut mesh)) = parts.get_mut(d) else { continue };
            let shift = part.block.motions.get(clip.name).and_then(|m| m.tracks.get(&part.name).map(|t| t.at(at * m.fps + 0.001)));
            let want = shift.and_then(|s| part.cells.iter().find(|(c, _)| *c == s)).map_or(&part.open, |(_, h)| h);
            if mesh.0 != *want {
                mesh.0 = want.clone();
            }
        }
    }
}

/// Shows on every face part the cell the playing motion holds at this moment. A part the motion does not key is left to the blink where
/// it has one (`EyeStep`), and rests otherwise.
pub(crate) fn face_play(players: Query<(&AnimationPlayer, &Playback)>, roots: Query<&Character>, heard: Option<Res<CryHeard>>, children: Query<&Children>,
    mut parts: Query<(&mut FacePart, &mut Mesh3d, Has<super::EyeStep>)>) {
    for (player, pb) in &players {
        let Some(at) = player.animation(pb.clips[pb.current]).map(|a| a.seek_time()) else { continue };
        let names = playing_names(pb);
        let calls = roots.get(pb.owner).is_ok_and(|r| cries(r.role, &r.key, heard.as_ref().and_then(|h| h.0.as_ref())));
        let asleep = roots.get(pb.owner).is_ok_and(|r| r.asleep);
        for d in children.iter_descendants(pb.owner) {
            let Ok((mut part, mut mesh, blinks)) = parts.get_mut(d) else { continue };
            let shift = names.iter().find_map(|n| part.block.motions.get(*n))
                // A frame's own time may fall a hair short of it.
                .and_then(|m| m.tracks.get(&part.name).map(|t| t.at(at * m.fps + 0.001)));
            let sleeps = shift.is_some() && names[0] == "Sleep";
            if part.held != shift.is_some() || part.sleeps != sleeps {
                (part.held, part.sleeps) = (shift.is_some(), sleeps);
            }
            // Asleep under any motion but its sleep clip, the eyes are `sleep_eyes`' to shut (D-2017).
            if asleep && blinks && !sleeps {
                continue;
            }
            // A motion's own mouth wins over the cry's.
            let want = match shift.or_else(|| part.block.cry.filter(|_| calls && part.name.to_ascii_lowercase().contains("mouth"))) {
                Some(s) => part.cells.iter().find(|(c, _)| *c == s).map_or(&part.open, |(_, h)| h),
                None if !blinks => &part.open,
                None => continue,
            };
            if mesh.0 != *want {
                mesh.0 = want.clone();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::animation::graph::AnimationNodeIndex;
    use bevy::mesh::VertexAttributeValues;

    #[test]
    fn the_face_systems_run_in_the_game() {
        let registered = include_str!("../main.rs");
        assert!(registered.contains("models::face_scan, models::cry_listen, models::face_play, models::film_faces, models::sleep_eyes"), "the systems are in the app's Update set");
    }

    /// Over 400 s at 60 frames a second, through the game's own blink: shut 4 frames and half shut 2 in every blink, and not one
    /// frame of it while a motion holds the eyes.
    #[test]
    fn a_blink_has_its_half_shut_frames_and_never_runs_against_a_motion() {
        use super::super::{sleep_eyes, Character, EyeStep, Role};
        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>().init_resource::<Time>().add_systems(Update, sleep_eyes);
        let mut add = || app.world_mut().resource_mut::<Assets<Mesh>>().add(Mesh::from(Rectangle::new(1., 1.)));
        let (open, shut, half) = (add(), add(), add());
        let block = Arc::new(block_of(r#"{"lg_faces":{"parts":{"Eye":{}},"clips":{},"blink":[[0,-0.5,2],[0,-0.25,1]]}}"#).expect("the block"));
        let cells = vec![(Vec2::new(0., -0.5), shut.clone()), (Vec2::new(0., -0.25), half.clone())];
        let face = FacePart { block, name: "Eye".into(), open: open.clone(), cells, held: false, sleeps: false };
        let mut character = Character::new("pikachu", Role::Battle(0));
        character.ready = true;
        let part = app.world_mut().spawn((EyeStep::new(Vec2::new(0., -0.5), open.clone()), face, Mesh3d(open.clone()))).id();
        let root = app.world_mut().spawn(character).id();
        app.world_mut().entity_mut(root).add_child(part);
        let mut shown = Vec::new();
        for _ in 0..400 * 60 {
            app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f64(1. / 60.));
            app.update();
            let mesh = &app.world().get::<Mesh3d>(part).unwrap().0;
            shown.push(if *mesh == shut { 's' } else if *mesh == half { 'h' } else { '.' });
        }
        let shown: String = shown.into_iter().collect();
        let blinks: Vec<&str> = shown.split('.').filter(|b| !b.is_empty()).collect();
        assert!(blinks.len() > 90);
        // A blink's edge may fall on a frame's own moment: a frame more or less there.
        let good = blinks.iter().filter(|b| **b == "sssshh").count();
        assert!(good * 10 > blinks.len() * 9 && blinks.iter().all(|b| b.starts_with("sss") && b.ends_with('h') && (5..=7).contains(&b.len())), "{blinks:?}");
        // In the ball's light, appearing or going back, it never blinks, as at a faint.
        app.world_mut().get_mut::<Character>(root).unwrap().in_light = true;
        for _ in 0..1200 {
            app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f64(1. / 60.));
            app.update();
            assert_eq!(app.world().get::<Mesh3d>(part).unwrap().0, open);
        }
        app.world_mut().get_mut::<Character>(root).unwrap().in_light = false;
        // Posed for a still picture it never blinks.
        app.world_mut().entity_mut(root).insert(super::super::StillPicture);
        for _ in 0..1200 {
            app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f64(1. / 60.));
            app.update();
            assert_eq!(app.world().get::<Mesh3d>(part).unwrap().0, open);
        }
        // While the motion keys the eyes the blink leaves them as the motion put them.
        app.world_mut().get_mut::<FacePart>(part).unwrap().held = true;
        for _ in 0..600 {
            app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f64(1. / 60.));
            app.update();
            assert_eq!(app.world().get::<Mesh3d>(part).unwrap().0, open);
        }
    }

    /// OWNER 12-28 (D-2017): asleep, a Pokemon's eyes are shut for as long as it sleeps: a motion that keys its eyes (the hit, the cry)
    /// does not open them, the one following RED and the one lying on a map as the battler; they open when it wakes.
    #[test]
    fn asleep_the_eyes_stay_shut_whatever_the_motion_keys_and_wherever_it_stands() {
        use super::super::{sleep_eyes, Character, EyeStep, Role};
        for (name, role) in [("battle", Role::Battle(0)), ("follower", Role::Follower), ("placed", Role::Npc(10))] {
            let mut app = App::new();
            app.init_resource::<Assets<Mesh>>().init_resource::<Time>().add_systems(Update, sleep_eyes);
            let open = app.world_mut().resource_mut::<Assets<Mesh>>().add(Mesh::from(Rectangle::new(1., 1.)));
            let block = Arc::new(block_of(r#"{"lg_faces":{"parts":{"Eye":{}},"clips":{},"blink":[]}}"#).expect("the block"));
            let face = FacePart { block, name: "Eye".into(), open: open.clone(), cells: Vec::new(), held: true, sleeps: false };
            let mut character = Character::new("pikachu", role);
            (character.ready, character.asleep) = (true, true);
            let part = app.world_mut().spawn((EyeStep::new(Vec2::new(0., -0.5), open.clone()), face, Mesh3d(open.clone()))).id();
            let root = app.world_mut().spawn(character).id();
            app.world_mut().entity_mut(root).add_child(part);
            app.update();
            assert_ne!(app.world().get::<Mesh3d>(part).unwrap().0, open, "{name}: shut while it sleeps, motion or none");
            // Awake again, the motion's own cell is the face systems' to set; a part no motion holds opens here.
            app.world_mut().get_mut::<Character>(root).unwrap().asleep = false;
            app.world_mut().get_mut::<FacePart>(part).unwrap().held = false;
            app.update();
            assert_eq!(app.world().get::<Mesh3d>(part).unwrap().0, open, "{name}: open when it wakes");
        }
    }

    /// A battler or figure with one eye part whose block holds the blink list [shut 2, half 2's half] and the tracks `clips`, run
    /// through the game's face and blink systems: what its part shows at each of `frames` updates at 60 a second, with the motion
    /// `current` playing. 's' shut, 'h' half, 't' the track's own cell, '.' the open mesh, 'c' a copy made for a closed step.
    fn eyes(role: super::super::Role, asleep: bool, current: usize, clips_json: &str, frames: usize) -> String {
        eyes_of(false, role, asleep, current, clips_json, frames)
    }

    fn eyes_of(posed: bool, role: super::super::Role, asleep: bool, current: usize, clips_json: &str, frames: usize) -> String {
        use super::super::{sleep_eyes, Character, EyeStep, StillPicture};
        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>().init_resource::<Time>().init_resource::<CryHeard>().add_systems(Update, (face_play, sleep_eyes).chain());
        let mut add = || app.world_mut().resource_mut::<Assets<Mesh>>().add(Mesh::from(Rectangle::new(1., 1.)));
        let (open, shut, half, track) = (add(), add(), add(), add());
        let text = format!(r#"{{"lg_faces":{{"parts":{{"Eye":{{}}}},"clips":{clips_json},"blink":[[0,-0.5,2],[0,-0.25,1]]}}}}"#);
        let block = Arc::new(block_of(&text).expect("the block"));
        let cells = vec![(Vec2::new(0., -0.5), shut.clone()), (Vec2::new(0., -0.25), half.clone()), (Vec2::new(0., -0.75), track.clone())];
        let face = FacePart { block, name: "Eye".into(), open: open.clone(), cells, held: false, sleeps: false };
        let mut character = Character::new("pikachu", role);
        // As the game has it, a sleeper's own motion stays 0: the sleep clip is chosen into the player (`sleep_motion`).
        (character.ready, character.asleep, character.motion) = (true, asleep, if asleep { 0 } else { current });
        let part = app.world_mut().spawn((EyeStep::new(Vec2::new(0., -0.5), open.clone()), face, Mesh3d(open.clone()))).id();
        let root = app.world_mut().spawn(character).id();
        app.world_mut().entity_mut(root).add_child(part);
        if posed {
            app.world_mut().entity_mut(root).insert(StillPicture);
        }
        let nodes: [AnimationNodeIndex; 17] = std::array::from_fn(AnimationNodeIndex::new);
        let mut player = AnimationPlayer::default();
        player.play(nodes[current]);
        app.world_mut().spawn((player, Playback { owner: root, clips: nodes, current, named: Vec::new(), riding: None, phase: 0., home: Default::default() }));
        (0..frames)
            .map(|_| {
                app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f64(1. / 60.));
                app.update();
                let mesh = &app.world().get::<Mesh3d>(part).unwrap().0;
                if *mesh == shut { 's' } else if *mesh == half { 'h' } else if *mesh == track { 't' } else if *mesh == open { '.' } else { 'c' }
            })
            .collect()
    }

    /// T3.2: two blinks begin 2 to 6 s apart.
    #[test]
    fn blinks_begin_two_to_six_seconds_apart() {
        let shown = eyes(super::super::Role::Battle(0), false, 0, "{}", 400 * 60);
        let starts: Vec<usize> = shown.char_indices().zip(std::iter::once('.').chain(shown.chars())).filter(|((_, c), before)| *c != '.' && *before == '.').map(|((i, _), _)| i).collect();
        assert!(starts.len() > 90);
        assert!(starts.windows(2).all(|w| (2 * 60 - 1..=6 * 60 + 1).contains(&(w[1] - w[0]))), "{starts:?}");
    }

    /// T3.3: while the playing motion keys the eyes, no frame of the blink's own cells that the motion does not ask for.
    #[test]
    fn a_motion_with_its_own_eyes_is_never_blinked_over() {
        let shown = eyes(super::super::Role::Battle(0), false, 4, r#"{"Hurt":{"fps":30,"tracks":{"Eye":[[0,0,-0.75]]}}}"#, 400 * 60);
        assert_eq!(shown.chars().filter(|c| *c != 't').count(), 0);
    }

    /// A fainted one whose Faint keys no eyes never blinks either: its eyes stay as they rest until it is gone.
    #[test]
    fn a_fainted_one_does_not_blink() {
        let shown = eyes(super::super::Role::Battle(0), false, 5, "{}", 400 * 60);
        assert_eq!(shown.chars().filter(|c| *c != '.').count(), 0);
    }

    /// T3.4: one asleep in the field with a sleep clip keeps that clip's eyes in every one of 600 frames.
    #[test]
    fn a_sleeper_in_the_field_keeps_its_sleep_clip_s_eyes() {
        let shown = eyes(super::super::Role::Npc(1), true, 13, r#"{"Sleep":{"fps":30,"tracks":{"Eye":[[0,0,-0.5]]}}}"#, 600);
        assert_eq!(shown, "s".repeat(600));
    }

    /// One posed for a picture taken once does not blink, but one asleep keeps its eyes shut in it.
    #[test]
    fn a_sleeper_posed_for_a_still_picture_stays_shut() {
        let shown = eyes_of(true, super::super::Role::Battle(0), true, 0, "{}", 60);
        assert_eq!(shown, "c".repeat(60), "the shut copy of the part's own mesh in every frame");
    }

    /// A cry opens the crying side's mouth for as long as it is heard, under the motion's own mouth where it keys one.
    #[test]
    fn a_cry_opens_the_mouth_of_the_one_who_cries() {
        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>().init_resource::<CryHeard>().add_systems(Update, face_play);
        let mut add = || app.world_mut().resource_mut::<Assets<Mesh>>().add(Mesh::from(Rectangle::new(1., 1.)));
        let (open, cry, hurt) = (add(), add(), add());
        let block = Arc::new(block_of(r#"{"lg_faces":{"parts":{"Mouth":{}},"clips":{"Hurt":{"fps":30,"tracks":{"Mouth":[[0,0,-0.75]]}}},"expressions":{"mouth":{"1":[0,0],"2":[0,-0.25]}}}}"#).expect("the block"));
        let mut side = |battler: usize| {
            let mut character = Character::new("pikachu", Role::Battle(battler));
            character.ready = true;
            let root = app.world_mut().spawn(character).id();
            let face = FacePart { block: block.clone(), name: "Mouth".into(), open: open.clone(), cells: vec![(Vec2::new(0., -0.25), cry.clone()), (Vec2::new(0., -0.75), hurt.clone())], held: false, sleeps: false };
            let part = app.world_mut().spawn((face, Mesh3d(open.clone()))).id();
            app.world_mut().entity_mut(root).add_child(part);
            let clips: [AnimationNodeIndex; 17] = std::array::from_fn(AnimationNodeIndex::new);
            let mut player = AnimationPlayer::default();
            player.play(clips[0]);
            let actor = app.world_mut().spawn((player, Playback { owner: root, clips, current: 0, named: Vec::new(), riding: None, phase: 0., home: Default::default() })).id();
            (part, actor, clips[4])
        };
        let (own, foe) = (side(0), side(1));
        let shows = |app: &App, part: Entity| app.world().get::<Mesh3d>(part).unwrap().0.clone();
        app.world_mut().resource_mut::<CryHeard>().0 = Some(Crier { kind: "pikachu".into(), pan: 25, by: None });
        app.update();
        assert_eq!((shows(&app, own.0), shows(&app, foe.0)), (open.clone(), cry.clone()));
        app.world_mut().get_mut::<AnimationPlayer>(foe.1).unwrap().play(foe.2);
        app.world_mut().get_mut::<Playback>(foe.1).unwrap().current = 4;
        app.update();
        assert_eq!(shows(&app, foe.0), hurt, "the motion's own mouth wins");
        app.world_mut().get_mut::<Playback>(foe.1).unwrap().current = 0;
        // Two of a kind on one side: the battler the battle names, not the side.
        let second = Some(Crier { kind: "pikachu".into(), pan: 25, by: Some(3) });
        assert!(cries(Role::Battle(3), "pikachu", second.as_ref()) && !cries(Role::Battle(1), "pikachu", second.as_ref()) && !cries(Role::Follower, "pikachu", second.as_ref()));
        app.world_mut().resource_mut::<CryHeard>().0 = None;
        app.update();
        assert_eq!((shows(&app, own.0), shows(&app, foe.0)), (open.clone(), open.clone()));
        // T4.2: a cry of 0.5 s on the foe's side: its mouth open for those 30 frames, at rest on the 31st; the player's side never.
        for frame in 1..=31 {
            app.world_mut().resource_mut::<CryHeard>().0 = (frame <= 30).then(|| Crier { kind: "pikachu".into(), pan: 25, by: None });
            app.update();
            assert_eq!(shows(&app, foe.0), if frame <= 30 { cry.clone() } else { open.clone() }, "frame {frame}");
            assert_eq!(shows(&app, own.0), open);
        }
    }

    /// T4.4: a kind with no mouth layer: nothing is asked of its parts.
    #[test]
    fn a_kind_with_no_mouth_opens_nothing() {
        let block = block_of(r#"{"lg_faces":{"parts":{"Eye":{}},"clips":{},"expressions":{"eye":{"2":[0,-0.25]}}}}"#).expect("the block");
        assert_eq!(block.cry, None);
    }

    #[test]
    fn a_film_s_model_wears_the_cell_of_its_clip() {
        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>().add_systems(Update, film_faces);
        let mut add = || app.world_mut().resource_mut::<Assets<Mesh>>().add(Mesh::from(Rectangle::new(1., 1.)));
        let (open, shut) = (add(), add());
        let block = Arc::new(block_of(r#"{"lg_faces":{"parts":{"Eye":{}},"clips":{"Play":{"fps":30,"tracks":{"Eye":[[2,0,-0.5]]}}}}}"#).expect("the block"));
        let face = FacePart { block, name: "Eye".into(), open: open.clone(), cells: vec![(Vec2::new(0., -0.5), shut.clone())], held: false, sleeps: false };
        let part = app.world_mut().spawn((face, Mesh3d(open.clone()))).id();
        let mut player = AnimationPlayer::default();
        let node = AnimationNodeIndex::new(1);
        player.play(node).pause();
        let actor = app.world_mut().spawn(player).id();
        let root = app.world_mut().spawn(FaceClip { player: actor, node, name: "Play" }).id();
        app.world_mut().entity_mut(root).add_child(part);
        for (frame, want) in [(0., &open), (2., &shut), (9., &shut), (1., &open)] {
            app.world_mut().get_mut::<AnimationPlayer>(actor).unwrap().animation_mut(node).unwrap().seek_to(frame / 30.);
            app.update();
            assert_eq!(&app.world().get::<Mesh3d>(part).unwrap().0, want, "frame {frame}");
        }
    }

    #[test]
    fn a_key_holds_until_the_next() {
        let (a, b) = (Vec2::new(0., -0.75), Vec2::new(0., -0.5));
        let t = Track(vec![(0., a), (16., b)]);
        assert_eq!((t.at(15.9), t.at(16.0), t.at(40.)), (a, b, b));
        assert_eq!(Track(vec![(4., a)]).at(3.9), Vec2::ZERO);
    }

    /// A model file as the maker writes it: one part of the material Eye, the block saying its Hurt motion shows the cell 0.75 down
    /// the sheet for the first 16 frames of 21.
    fn model() -> Vec<u8> {
        model_of("[[0,0.0,-0.75],[16,0.0,0.0]]")
    }

    fn model_of(keys: &str) -> Vec<u8> {
        let floats: Vec<f32> = vec![0., 0., 0., 1., 0., 0., 0., 1., 0., /* uv */ 0., 0., 0.5, 0., 0., 0.25];
        let bin: Vec<u8> = floats.iter().flat_map(|f| f.to_le_bytes()).collect();
        let json = r#"{"asset":{"version":"2.0"},"scene":0,
          "scenes":[{"nodes":[0],"extras":{"lg_faces":{"version":1,"parts":{"Eye":{"rest":[0,0],"scale":[2,1]}},
            "clips":{"Hurt":{"frames":21,"fps":30,"tracks":{"Eye":KEYS}}}}}}],
          "nodes":[{"mesh":0}],
          "meshes":[{"primitives":[{"attributes":{"POSITION":0,"TEXCOORD_0":1},"material":0}]}],
          "materials":[{"name":"Eye"}],
          "buffers":[{"byteLength":60}],
          "bufferViews":[{"buffer":0,"byteOffset":0,"byteLength":36},{"buffer":0,"byteOffset":36,"byteLength":24}],
          "accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]},
            {"bufferView":1,"componentType":5126,"count":3,"type":"VEC2"}]}"#;
        let mut json = json.replace("KEYS", keys).into_bytes();
        while json.len() % 4 != 0 {
            json.push(b' ');
        }
        let mut glb = b"glTF".to_vec();
        glb.extend(2u32.to_le_bytes());
        glb.extend(((12 + 8 + json.len() + 8 + bin.len()) as u32).to_le_bytes());
        glb.extend((json.len() as u32).to_le_bytes());
        glb.extend(b"JSON");
        glb.extend(json);
        glb.extend((bin.len() as u32).to_le_bytes());
        glb.extend(b"BIN\0");
        glb.extend(bin);
        glb
    }

    fn uvs(app: &App, mesh: &Handle<Mesh>) -> Vec<[f32; 2]> {
        match app.world().resource::<Assets<Mesh>>().get(mesh).and_then(|m| m.attribute(Mesh::ATTRIBUTE_UV_0)) {
            Some(VertexAttributeValues::Float32x2(uv)) => uv.clone(),
            _ => panic!("no picture coordinates"),
        }
    }

    /// `bytes` written to a file and read by the game's own glTF reader into an App that runs the two systems: the app, the model's
    /// root, its face part, and the file's folder (kept for as long as the app reads it).
    fn read(bytes: Vec<u8>) -> (App, Entity, Entity, firered_native_prototype::TestPath) {
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-faces-{}", firered_native_prototype::test_run_id()));
        std::fs::create_dir_all(&dir).expect("the test makes its own folder");
        std::fs::write(dir.join("m.glb"), bytes).expect("the test writes its file");
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin { file_path: dir.to_string_lossy().into(), ..default() }, TransformPlugin, bevy::scene::ScenePlugin, bevy::gltf::GltfPlugin::default()))
            .init_asset::<Mesh>()
            .init_asset::<Image>()
            .init_asset::<StandardMaterial>()
            .register_type::<Transform>()
            .register_type::<GlobalTransform>()
            .register_type::<bevy::transform::components::TransformTreeChanged>()
            .register_type::<Visibility>()
            .register_type::<InheritedVisibility>()
            .register_type::<ViewVisibility>()
            .register_type::<bevy::camera::visibility::VisibilityClass>()
            .register_type::<bevy::camera::primitives::Aabb>()
            .register_type::<Mesh3d>()
            .register_type::<MeshMaterial3d<StandardMaterial>>()
            .register_type::<Name>()
            .register_type::<ChildOf>()
            .register_type::<Children>()
            .register_type::<bevy::gltf::GltfExtras>()
            .register_type::<GltfSceneExtras>()
            .register_type::<GltfMaterialName>()
            .register_type::<bevy::gltf::GltfMeshName>()
            .register_type::<bevy::gltf::GltfMaterialExtras>()
            .add_systems(Update, (face_scan, face_play).chain());
        app.finish();
        app.cleanup();
        let scene: Handle<Scene> = app.world().resource::<AssetServer>().load(bevy::gltf::GltfAssetLabel::Scene(0).from_asset("m.glb"));
        let root = app.world_mut().spawn(SceneRoot(scene.clone())).id();
        let mut part = None;
        for _ in 0..600 {
            app.update();
            let mut found = app.world_mut().query_filtered::<Entity, With<FacePart>>();
            part = found.iter(app.world()).next();
            if part.is_some() {
                break;
            }
            assert!(!matches!(app.world().resource::<AssetServer>().load_state(&scene), bevy::asset::LoadState::Failed(_)), "the file is read");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let part = part.expect("the file's eye part is found");
        (app, root, part, dir)
    }

    /// Every cell a model's motions show has its copy one frame after the model is ready, before any motion has asked for one.
    #[test]
    fn the_copies_are_made_as_the_model_arrives() {
        let (app, _, part, _dir) = read(model_of("[[0,0.0,-0.75],[5,0.0,-0.5],[10,0.0,-0.25],[16,0.0,0.0]]"));
        let face = app.world().get::<FacePart>(part).unwrap();
        assert_eq!(face.cells.len(), 3);
        assert_eq!(app.world().get::<Mesh3d>(part).unwrap().0, face.open);
    }

    /// The real path: the file read by the game's own glTF reader, its scene spawned, the two systems run.
    #[test]
    fn a_motion_s_face_is_shown_on_a_model_read_from_its_file() {
        let (mut app, root, part, _dir) = read(model());
        let cells = app.world().get::<FacePart>(part).unwrap().cells.len();
        assert_eq!(cells, 1, "its copy is made before any motion asks for it");
        let open = app.world().get::<Mesh3d>(part).unwrap().0.clone();
        let mut player = AnimationPlayer::default();
        let clips: [AnimationNodeIndex; 17] = std::array::from_fn(AnimationNodeIndex::new);
        player.play(clips[4]).seek_to(2. / 30.);
        let playback = Playback { owner: root, clips, current: 4, named: Vec::new(), riding: None, phase: 0., home: Default::default() };
        let actor = app.world_mut().spawn((player, playback)).id();
        app.update();
        let shown = app.world().get::<Mesh3d>(part).unwrap().0.clone();
        assert_ne!(shown, open);
        assert_eq!(uvs(&app, &shown), uvs(&app, &open).iter().map(|p| [p[0], p[1] - 0.75]).collect::<Vec<_>>());
        // Frame 20: the motion's own eyes are the resting ones again.
        app.world_mut().get_mut::<AnimationPlayer>(actor).unwrap().animation_mut(clips[4]).unwrap().seek_to(20. / 30.);
        app.update();
        assert_eq!(app.world().get::<Mesh3d>(part).unwrap().0, open);
        // Idle keys nothing here: a part left on a cell comes back to rest.
        app.world_mut().get_mut::<Mesh3d>(part).unwrap().0 = shown.clone();
        {
            let mut player = app.world_mut().get_mut::<AnimationPlayer>(actor).unwrap();
            player.stop_all();
            player.play(clips[0]);
        }
        app.world_mut().get_mut::<Playback>(actor).unwrap().current = 0;
        app.update();
        assert_eq!(app.world().get::<Mesh3d>(part).unwrap().0, open);
    }
}
