//! Going through a door or a stair is seen (BL-2859 V-6, V-12, step W2): the screen goes dark at the
//! moment the player arrives, stays dark while the new place is built (the scenery hitch of BL-2940 is
//! paid here, unseen), then lifts over a quarter of a second. A made zone lifts as soon as it is drawn;
//! another place once two frames have drawn at a normal pace, or after 0.6 s. The player can move at
//! once; the fade only draws.
use bevy::prelude::*;

/// The longest the screen stays dark waiting for the new place (s).
pub const HOLD_MAX: f32 = 0.6;
/// How long the lift takes (s), at game speed 1x.
pub const LIFT: f32 = 0.25;
/// The longest the screen stays dark for the arriving people's models and the arriving map's Let's Go scenes (s, from the arrival). The code cannot tell a disk's speed:
/// what it knows is that the place itself is held 0.6 s at most, that a model of a person is one small file, and that a model that
/// cannot load is marked failed (`models::watch_loads`) so nothing waits for it. Two seconds covers a cold disk, and a slow
/// one never traps the player: the lift starts, and the person appears when ready (no block stands in for it).
pub const MODELS_HOLD_MAX: f32 = 2.0;
/// Outdoors, the people this near the player (cells) are in the picture and held for; indoors every person is.
pub(super) const VIEW_CELLS: f32 = 14.;
/// A frame slower than this is still the new place being built.
const SLOW_FRAME: f32 = 0.025;
/// Frames drawn at a normal pace before the lift starts.
const CALM_FRAMES: u32 = 2;

#[derive(Resource, Default)]
pub(super) struct Fade {
    root: Option<Entity>,
    /// Seconds since the arrival, and since the lift began.
    dark: f32,
    lift: Option<f32>,
    calm: u32,
    /// The way through comes from a screen a script held white: the new place lifts from white.
    white: bool,
    /// Ways through seen so far (for the smokes).
    pub count: u32,
    /// The darkness was started this frame and has not been drawn yet: the new place is not built before it has been (`drawn`).
    pub fresh: bool,
    /// The extract number (`GpuUploads::extracts`) of the first frame every drawn map's Let's Go scene was placed in the world
    /// (`SceneInstance`); None while one is not (held-map-set-door-lift).
    placed_at: Option<u64>,
    /// The "Loading" word on the darkness, while a made zone's model is slow to come.
    word: Option<Entity>,
    /// The darkness's age when each of `WAITS` last held it (s).
    waited: [f32; WAITS.len()],
    /// The wait that held latest, with what it named in that frame.
    last: Option<(usize, String)>,
    /// The room's own lines the darkness last saw (`SceneryLoaded::own_lines`), and its age then (s). The upload counters that
    /// every lift ends on (two extracts after the last line clears) say nothing of what the room waited for.
    named: Option<(f32, String)>,
}

/// What the darkness can wait for, as the `[fade]` line names them.
const WAITS: [&str; 5] = ["people", "scene_files", "meshes", "placing", "zone"];

/// One `[fade]` line when the darkness starts to lift: how long the screen was dark and the age at which each wait last held it
/// (0 = it never did), then the wait that held latest and what it waited for.
fn dark_line(dark: f32, waited: [f32; WAITS.len()], last: Option<(usize, &str)>, named: Option<(f32, &str)>) -> String {
    let all: String = WAITS.iter().zip(waited).map(|(name, at)| format!(" {name}={at:.2}")).collect();
    let last = last.map_or(String::new(), |(i, what)| {
        let what = if what.is_empty() { String::new() } else { format!(" ({what})") };
        format!("; last: {}{what} to {:.2} s", WAITS[i], waited[i])
    });
    let named = named.map_or(String::new(), |(at, what)| format!("; waits for: {what} to {at:.2} s"));
    format!("[fade] dark={dark:.2} s, held until:{all}{last}{named}")
}

#[cfg(test)]
impl Fade {
    /// A darkness that stands full.
    pub(super) fn full() -> Self {
        Self { root: Some(Entity::PLACEHOLDER), ..default() }
    }
}

impl Fade {
    /// No fade is on the screen (its darkness was removed).
    pub fn lifted(&self) -> bool {
        self.root.is_none()
    }
    /// The darkness now, 0 to 1 (0 when no fade is running).
    pub fn alpha(&self) -> f32 {
        match (self.root, self.lift) {
            (None, _) => 0.,
            (Some(_), None) => 1.,
            (Some(_), Some(t)) => (1. - t / LIFT).clamp(0., 1.),
        }
    }
}

/// The darkness over everything: started by a way through (`Simulation::went_through`), held while the
/// new place is built, lifted, removed.
pub(super) fn update(mut c: Commands, mut fade: ResMut<Fade>, mut s: ResMut<super::Simulation>, mut field: ResMut<super::field_screen::Field>, time: Res<Time<Real>>, p: Res<super::Preferences>, mut fills: Query<&mut BackgroundColor>, people: Query<(&super::models::Character, &Transform)>, (residency, server, hand, uploads, roots, spawner): (Res<super::models::SceneResidency>, Res<AssetServer>, Res<super::models::MeshHandover>, Res<super::gpu_uploads::GpuUploads>, Query<(&super::presentation::LetsGoScene, Option<&bevy::scene::SceneInstance>)>, Res<bevy::scene::SceneSpawner>), zone_pieces: Query<(&super::zone_scene::ZonePiece, Option<&bevy::scene::SceneInstance>, Has<super::zone_scene::GivenUp>)>, fonts: Option<Res<super::ui_tokens::Fonts>>, (plain, parents, drawn): (super::scenery_loaded::UnswappedMeshes, Query<&ChildOf>, Option<Res<super::scenery_loaded::SceneryLoaded>>)) {
    let dt = time.delta_secs();
    if std::mem::take(&mut s.went_through) {
        fade.count += 1;
        fade.dark = 0.;
        fade.lift = None;
        fade.calm = 0;
        fade.placed_at = None;
        fade.waited = [0.; WAITS.len()];
        fade.last = None;
        fade.named = None;
        super::crossing_log::arm(&s.game.map);
        fade.white = field.fade.take_white();
        fade.fresh = true;
        if let Some(root) = fade.root {
            c.entity(root).try_insert(GlobalZIndex(field.fade.cover_z()));
        } else {
            let root = c
                .spawn((
                    Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
                    BackgroundColor(if fade.white { Color::WHITE } else { Color::BLACK }),
                    // Over the scene and the field's HUD, under the menus; under the text box while a line is said on black.
                    GlobalZIndex(field.fade.cover_z()),
                ))
                .id();
            fade.root = Some(root);
        }
        return;
    }
    let Some(root) = fade.root else { return };
    match fade.lift {
        None => {
            fade.dark += dt;
            fade.calm = if dt < SLOW_FRAME { fade.calm + 1 } else { 0 };
            // The arriving map's Let's Go scenes count like a person's model: waited for, no longer than the same hold.
            // A made zone is drawn by its own model and pieces, whatever the setting; the old map's scenes are not drawn on it.
            let zone = !s.world.map(&s.game.map).heights.is_empty();
            let scenes = if p.letsgo_scenery && !zone && !s.world.map(&s.game.map).indoor { residency.pending(&s.game.map, &|h| server.is_loaded_with_dependencies(h)) } else { 0 };
            // ... and so do their meshes, handed to the render world all at once in the dark (`models::give_meshes`, with no upload limit
            // while it is dark: `upload_limit`), until they are on the GPU: a map file that landed as the darkness lifted made a 514 ms frame
            // in the light (hms-stutter4, Route 2's door, 12-09).
            let meshes = usize::from(p.letsgo_scenery && hand.on_the_way(&uploads));
            // ... and so do their scenes, placed in the world and what they use on the GPU: placed after the lift, the Viridian Center's
            // exit made a 109 ms frame in the light (hms-stutter7f, 12-09; held-map-set-door-lift).
            let zone_left = if zone { super::zone_scene::not_placed(&zone_pieces, &plain, &parents, &spawner, super::presentation::map_tag(&s.game.map)) } else { 0 };
            let not_placed = zone_left + if scenes == 0 { scenes_not_placed(&roots, &spawner, &residency.now) } else { 1 };
            let placing = usize::from((p.letsgo_scenery || zone) && !placed_and_up(not_placed, &mut fade.placed_at, &uploads));
            let people_left = people_waiting(&people, &s, VIEW_CELLS);
            let waiting = people_left + scenes + meshes + placing;
            // (made is not yet drawn: what was placed may still be on its way to the GPU)
            let room_up = !zone || (placing == 0 && drawn.as_ref().is_none_or(|d| d.room_up(&s.game.map)));
            let (hold, says_loading) = zone_holds(fade.dark, zone_left, room_up);
            if says_loading && fade.word.is_none() {
                let font = TextFont { font: fonts.as_ref().map(|f| f.bold.clone()).unwrap_or_default(), font_size: 28., ..default() };
                let ink = if fade.white { super::ui_tokens::INK } else { super::ui_tokens::ON_ACCENT };
                let word = c.spawn((ChildOf(root), Text::new("Loading"), font, TextColor(ink))).id();
                fade.word = Some(word);
            }
            for (i, left) in [people_left, scenes, meshes, placing, usize::from(hold)].into_iter().enumerate() {
                if left == 0 {
                    continue;
                }
                fade.waited[i] = fade.dark;
                let lines = drawn.as_ref().map(|d| d.own_lines(&s.game.map).join(", ")).unwrap_or_default();
                if WAITS[i] == "zone" && !lines.is_empty() {
                    fade.named = Some((fade.dark, lines.clone()));
                }
                let what = match WAITS[i] {
                    "people" => format!("{left} people"),
                    "placing" if not_placed > 0 => format!("{not_placed} pieces not placed"),
                    "zone" if !room_up && !lines.is_empty() => lines,
                    "zone" if zone_left > 0 => format!("{zone_left} pieces not placed"),
                    "scene_files" => String::new(),
                    // (nothing of the place left to name: the render side's report)
                    _ => uploads.upload_words(),
                };
                fade.last = Some((i, what));
            }
            // A made zone is drawn when it says so (`room_up`): no frames of a normal pace are asked of it besides.
            if !hold && lifts(if zone { CALM_FRAMES } else { fade.calm }, fade.dark, waiting) {
                eprintln!("{}", dark_line(fade.dark, fade.waited, fade.last.as_ref().map(|(i, what)| (*i, what.as_str())), fade.named.as_ref().map(|(at, what)| (*at, what.as_str()))));
                if let Some(word) = fade.word.take() {
                    c.entity(word).try_despawn();
                }
                if waiting > 0 {
                    eprintln!("[fade] lifted at the {MODELS_HOLD_MAX} s hold, {:.2} s dark, still waiting: {people_left} people, {scenes} scene files, meshes on the way: {}, scenes being placed: {}",
                        fade.dark, meshes > 0, placing > 0);
                }
                fade.lift = Some(0.);
            }
        }
        Some(t) => {
            // Faster at a higher game speed, as everything else is.
            let t = t + dt * f32::from(p.game_speed.max(1));
            fade.lift = Some(t);
            if t >= LIFT {
                c.entity(root).despawn();
                fade.root = None;
                fade.lift = None;
                return;
            }
        }
    }
    let a = fade.alpha();
    if let Ok(mut fill) = fills.get_mut(root) {
        fill.0 = (if fade.white { Color::WHITE } else { Color::BLACK }).with_alpha(a);
    }
}

/// `update`'s place in the frame (BUG-80b43610): after every system that can start a way through, so the darkness is up from the warp's own
/// frame. A step onto a door or a stair warps in `advance`; a script's `warp` (the S.S. ANNE's exit into Vermilion City), its `setwarp` and a
/// teleport warp in `field_screen::update`. Ordered after `advance` alone, `update` and the field's update (both change the game's state, so one
/// runs before the other, and nothing said which) ran in the order the scheduler picked each frame: when `update` went first, a script's warp
/// frame was drawn with no darkness and the new map not built, and the darkness began a frame late. The play test's look on the next frame saw
/// that lit screen and asked for its way picture, which was then taken in the darkness: K06.4's way-008 came out black, 0 ground parts drawn.
pub(super) fn update_after_every_warp() -> bevy::ecs::schedule::ScheduleConfigs<bevy::ecs::system::ScheduleSystem> {
    update.after(super::advance).after(super::field_screen::update)
}

/// What the game is told of the screen each frame: a player just through any warp is held (`Game::door_held`), its frames waiting while the
/// screen is dark for the new place (a way through begun, or its darkness full and held), and its last step waits for the screen to be lit
/// (FieldFadeTransitionBackgroundEffectIsFinished).
pub(super) fn tell_the_game(fade: Res<Fade>, mut s: ResMut<super::Simulation>) {
    let held = s.went_through || (!fade.lifted() && fade.lift.is_none());
    let done = fade.lifted() && !s.went_through;
    if s.game.screen_held != held || s.game.fade_done != done {
        s.game.screen_held = held;
        s.game.fade_done = done;
    }
}

/// No upload limit while a way through's darkness is full (`RenderAssetBytesPerFrame`, the soft limit of every mesh and picture a frame,
/// main.rs `RENDER_ASSET_BYTES_PER_FRAME`): a long frame in the dark is not seen, and the meshes handed over in it are on the GPU before
/// the light comes back (`MeshHandover::on_the_way`). Kept to that limit, a map's meshes took the 2 s hold to prepare (hms-stutter6, 12-09).
/// As the title's cover does (title_gate.rs, ST-5); the limit is put back when the lift starts, by this system only if it took it away.
/// The same rate while a placed picture waits for the uploads (stills-uploads, `flat_check::release_shots`): nobody plays those frames.
pub(super) fn upload_limit(
    fade: Res<Fade>,
    mut limit: ResMut<bevy::render::render_asset::RenderAssetBytesPerFrame>,
    mut lifted: Local<bool>,
    shots: Query<(), With<crate::flat_check::PendingShot>>,
) {
    let dark = fade.alpha() >= 1. || !shots.is_empty();
    if dark && limit.max_bytes == Some(super::RENDER_ASSET_BYTES_PER_FRAME) {
        limit.max_bytes = Some(super::DARK_ASSET_BYTES_PER_FRAME);
        *lifted = true;
    } else if !dark && *lifted {
        limit.max_bytes = Some(super::RENDER_ASSET_BYTES_PER_FRAME);
        *lifted = false;
    }
}

/// How many Let's Go scenes of the drawn maps are not placed in the world yet: Bevy gives a scene root its `SceneInstance` the frame the root
/// is queued, before the scene's entities are made, so a scene counts as placed only once the spawner says its instance is ready
/// (`SceneSpawner::instance_is_ready`, the moment `SceneInstanceReady` is sent).
pub(super) fn scenes_not_placed(
    roots: &Query<(&super::presentation::LetsGoScene, Option<&bevy::scene::SceneInstance>)>,
    spawner: &bevy::scene::SceneSpawner,
    drawn: &[String],
) -> usize {
    roots.iter().filter(|(sc, inst)| drawn.contains(&sc.0) && !inst.is_some_and(|i| spawner.instance_is_ready(**i))).count()
}

/// Whether every drawn map's scene is placed (`not_placed` of them are not) and what they use is on the GPU: the extract of the frame they
/// were all first placed is kept in `placed_at`, and the render side's report two extracts later says nothing waits (`done_since`).
fn placed_and_up(not_placed: usize, placed_at: &mut Option<u64>, uploads: &super::gpu_uploads::GpuUploads) -> bool {
    if not_placed > 0 {
        *placed_at = None;
        return false;
    }
    let at = *placed_at.get_or_insert(uploads.extracts);
    uploads.lifts_since(at)
}

/// The end of the frame that started the darkness: it has been drawn, the new place may be built in the next frame.
pub(super) fn drawn(mut fade: ResMut<Fade>) {
    fade.fresh = false;
}

/// The people of the arriving map in the picture whose models are still loading: indoors all of them, outdoors those within
/// `view` cells of the player.
fn people_waiting(people: &Query<(&super::models::Character, &Transform)>, s: &super::Simulation, view: f32) -> usize {
    let indoors = s.world.map(&s.game.map).indoor;
    people
        .iter()
        .filter(|(c, t)| c.person_pending() && (indoors || t.translation.xz().distance(s.displayed.xz()) <= view))
        .count()
}
/// When the dark lifts: the place has drawn two frames at a normal pace, or it was held its longest; and the people in the
/// picture are loaded (`waiting` 0), or the people's own longest hold has passed.
pub(super) fn lifts(calm: u32, dark: f32, waiting: usize) -> bool {
    (calm >= CALM_FRAMES || dark >= HOLD_MAX) && (waiting == 0 || dark >= MODELS_HOLD_MAX)
}

/// The longest the darkness holds for a made zone's own model (s).
pub const ZONE_HOLD_MAX: f32 = 30.0;
/// Whether the darkness, `dark` seconds old, holds for `zone_left` models and pieces of a made zone still on their way or for its
/// room not yet drawn (`room_up`), and whether it says "Loading" while it does.
pub(super) fn zone_holds(dark: f32, zone_left: usize, room_up: bool) -> (bool, bool) {
    let hold = (zone_left > 0 || !room_up) && dark < ZONE_HOLD_MAX;
    (hold, hold && dark >= MODELS_HOLD_MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dark_line_names_each_wait_and_when_it_last_held() {
        assert_eq!(dark_line(0.9, [0.0, 0.0, 0.25, 0.8, 0.0], None, None), "[fade] dark=0.90 s, held until: people=0.00 scene_files=0.00 meshes=0.25 placing=0.80 zone=0.00");
    }

    /// The gate house's black (BUG-5e1a7c74): the line ended on "upload: unmade 0, held_back 0", which names nothing.
    #[test]
    fn the_dark_line_keeps_what_the_room_waited_for_past_the_upload_counters() {
        assert_eq!(dark_line(1.30, [0.0, 0.0, 0.0, 0.2, 1.27], Some((4, "upload: unmade 0, held_back 0")), Some((1.21, "the render pipelines are still compiling"))),
            "[fade] dark=1.30 s, held until: people=0.00 scene_files=0.00 meshes=0.00 placing=0.20 zone=1.27; last: zone (upload: unmade 0, held_back 0) to 1.27 s; waits for: the render pipelines are still compiling to 1.21 s");
    }

    #[test]
    fn the_dark_line_names_the_last_wait() {
        assert_eq!(dark_line(0.42, [0.0, 0.0, 0.0, 0.31, 0.38], Some((4, "forest001: 2 pieces not instanced")), None),
            "[fade] dark=0.42 s, held until: people=0.00 scene_files=0.00 meshes=0.00 placing=0.31 zone=0.38; last: zone (forest001: 2 pieces not instanced) to 0.38 s");
        assert_eq!(dark_line(0.42, [0.0, 0.0, 0.38, 0.0, 0.0], Some((2, "")), None),
            "[fade] dark=0.42 s, held until: people=0.00 scene_files=0.00 meshes=0.38 placing=0.00 zone=0.00; last: meshes to 0.38 s");
    }

    /// A made zone without its model is black: the darkness holds for it past the people's two seconds, and says it is loading.
    #[test]
    fn the_darkness_holds_for_a_made_zone_s_model_and_says_loading() {
        assert_eq!(zone_holds(1., 1, true), (true, false), "a short wait says nothing");
        assert_eq!(zone_holds(MODELS_HOLD_MAX + 1., 1, true), (true, true));
        assert_eq!(zone_holds(MODELS_HOLD_MAX + 1., 0, true), (false, false), "nothing on its way");
        assert_eq!(zone_holds(ZONE_HOLD_MAX + 1., 1, true), (false, false), "and a player is never held for good");
    }

    /// BILL's cottage: every piece was made, the darkness lifted at 2 s and the room was not on the GPU: black round the people.
    #[test]
    fn the_darkness_holds_until_a_made_zone_s_room_is_drawn_and_not_for_good() {
        assert_eq!(zone_holds(1., 0, false), (true, false));
        assert_eq!(zone_holds(MODELS_HOLD_MAX + 1., 0, false), (true, true), "made, not drawn: it holds and says so");
        assert_eq!(zone_holds(ZONE_HOLD_MAX - 0.1, 0, false), (true, true));
        assert_eq!(zone_holds(ZONE_HOLD_MAX + 0.1, 0, false), (false, false), "a room that never settles still opens");
    }

    /// held-map-set-door-lift: a scene counts as placed only once Bevy's own scene spawner has made it, not when its root is queued: on a
    /// real app with the scene spawner, a root whose scene file has not arrived is not placed (it has its `SceneInstance` already), one whose
    /// scene arrived is, and a map not drawn is not counted.
    #[test]
    fn a_scene_is_placed_once_the_spawner_has_made_it() {
        use bevy::ecs::system::RunSystemOnce;
        use bevy::scene::{Scene, SceneRoot, ScenePlugin, SceneSpawner};
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default(), ScenePlugin));
        let ready = app.world_mut().resource_mut::<Assets<Scene>>().add(Scene::new(World::new()));
        let waiting = app.world_mut().resource_mut::<Assets<Scene>>().reserve_handle();
        let elsewhere = app.world_mut().resource_mut::<Assets<Scene>>().reserve_handle();
        app.world_mut().spawn((SceneRoot(ready), crate::presentation::LetsGoScene("route1".into(), 0)));
        let late = app.world_mut().spawn((SceneRoot(waiting.clone()), crate::presentation::LetsGoScene("route1".into(), 1))).id();
        app.world_mut().spawn((SceneRoot(elsewhere), crate::presentation::LetsGoScene("pewter".into(), 0)));
        let drawn = vec!["route1".to_string()];
        let count = |app: &mut App| {
            let drawn = drawn.clone();
            app.world_mut()
                .run_system_once(move |roots: Query<(&crate::presentation::LetsGoScene, Option<&bevy::scene::SceneInstance>)>, spawner: Res<SceneSpawner>| scenes_not_placed(&roots, &spawner, &drawn))
                .unwrap()
        };
        app.update();
        assert!(app.world().get::<bevy::scene::SceneInstance>(late).is_some(), "the root has its SceneInstance before its scene is made");
        assert_eq!(count(&mut app), 1, "route1's second scene has not arrived: not placed; pewter is not drawn");
        app.world_mut().resource_mut::<Assets<Scene>>().insert(waiting.id(), Scene::new(World::new())).unwrap();
        app.update();
        app.update();
        assert_eq!(count(&mut app), 0, "both of route1's scenes are made");
    }

    /// held-map-set-door-lift: the darkness waits while a drawn map's scene is not placed, then until the render side's report two extracts
    /// after the frame they were all placed says nothing waits; a scene not placed again starts it over.
    #[test]
    fn the_darkness_waits_for_the_scenes_placed_and_on_the_gpu() {
        use crate::gpu_uploads::GpuUploads;
        let at = |extracts, busy| GpuUploads { render_side: true, extracts, busy, ..Default::default() };
        let mut placed = None;
        assert!(!placed_and_up(2, &mut placed, &at(10, false)) && placed.is_none(), "two scenes not placed");
        assert!(!placed_and_up(0, &mut placed, &at(11, false)) && placed == Some(11), "all placed this frame: not on the GPU yet");
        assert!(!placed_and_up(0, &mut placed, &at(12, false)), "extracted, not prepared yet");
        assert!(!placed_and_up(0, &mut placed, &at(13, true)), "the prepare used its whole budget");
        assert!(placed_and_up(0, &mut placed, &at(13, false)), "on the GPU");
        assert!(!placed_and_up(1, &mut placed, &at(14, false)) && placed.is_none(), "a scene not placed again");
    }

    /// held-map-set (hms-stutter6, 12-09): no upload limit while the darkness is full, put back when the lift starts; a limit someone
    /// else took away (the title's cover) is not put back by the fade.
    #[test]
    fn the_upload_limit_is_off_while_the_darkness_is_full_and_back_when_it_lifts() {
        use bevy::render::render_asset::RenderAssetBytesPerFrame;
        let mut app = App::new();
        app.insert_resource(Fade { root: Some(Entity::PLACEHOLDER), ..default() });
        app.insert_resource(RenderAssetBytesPerFrame::new(crate::RENDER_ASSET_BYTES_PER_FRAME));
        app.add_systems(Update, upload_limit);
        app.update();
        assert_eq!(app.world().resource::<RenderAssetBytesPerFrame>().max_bytes, Some(crate::DARK_ASSET_BYTES_PER_FRAME), "dark: a high limit, never none (the device was lost on a map's whole load in one frame)");
        // (the lift's first frame is still full dark, alpha 1: the limit comes back once the light starts to show)
        app.world_mut().resource_mut::<Fade>().lift = Some(LIFT / 2.);
        app.update();
        assert_eq!(app.world().resource::<RenderAssetBytesPerFrame>().max_bytes, Some(crate::RENDER_ASSET_BYTES_PER_FRAME), "lifting: the limit is back");
        // The cover took the limit away: a fade that starts and ends under it leaves it away.
        app.world_mut().resource_mut::<RenderAssetBytesPerFrame>().max_bytes = Some(crate::DARK_ASSET_BYTES_PER_FRAME);
        app.world_mut().resource_mut::<Fade>().lift = None;
        app.update();
        app.world_mut().resource_mut::<Fade>().lift = Some(LIFT / 2.);
        app.update();
        assert_eq!(app.world().resource::<RenderAssetBytesPerFrame>().max_bytes, Some(crate::DARK_ASSET_BYTES_PER_FRAME));
    }

    /// stills-uploads: a placed picture is held until everything is uploaded (`release_shots`), so the dark rate holds while one waits, with the screen
    /// light too: at 4 MiB a frame a camera at Cerulean waited some 100 s. The limit is back once the picture is taken.
    #[test]
    fn the_upload_limit_takes_the_dark_rate_while_a_picture_waits() {
        use bevy::render::render_asset::RenderAssetBytesPerFrame;
        let mut app = App::new();
        app.insert_resource(Fade { root: Some(Entity::PLACEHOLDER), lift: Some(LIFT * 2.), ..default() });
        app.insert_resource(RenderAssetBytesPerFrame::new(crate::RENDER_ASSET_BYTES_PER_FRAME));
        app.add_systems(Update, upload_limit);
        app.update();
        assert_eq!(app.world().resource::<RenderAssetBytesPerFrame>().max_bytes, Some(crate::RENDER_ASSET_BYTES_PER_FRAME), "light, no picture");
        crate::flat_check::shoot_screen(&mut app.world_mut().commands(), "unused.png");
        app.world_mut().flush();
        app.update();
        assert_eq!(app.world().resource::<RenderAssetBytesPerFrame>().max_bytes, Some(crate::DARK_ASSET_BYTES_PER_FRAME), "a picture waits");
        let world = app.world_mut();
        let asked: Vec<Entity> = world.query_filtered::<Entity, With<crate::flat_check::PendingShot>>().iter(world).collect();
        asked.into_iter().for_each(|e| {
            world.despawn(e);
        });
        app.update();
        assert_eq!(app.world().resource::<RenderAssetBytesPerFrame>().max_bytes, Some(crate::RENDER_ASSET_BYTES_PER_FRAME), "taken: the limit is back");
    }

    /// The number put into one frame while hidden: finite (a whole map's 1.5 GB in one frame ended a run), over the usual limit, and room for the
    /// biggest single picture (a 2048 x 2048 chain, 21 MB: an asset is never cut).
    #[test]
    fn the_hidden_frames_upload_limit_is_finite_and_holds_the_biggest_picture() {
        assert!(crate::DARK_ASSET_BYTES_PER_FRAME < (256 << 20), "a bounded burst");
        assert!(crate::DARK_ASSET_BYTES_PER_FRAME > crate::RENDER_ASSET_BYTES_PER_FRAME);
        assert!(crate::DARK_ASSET_BYTES_PER_FRAME >= 21 << 20);
    }

    #[test]
    fn the_fade_is_dark_then_lifts_within_its_times() {
        let mut f = Fade { root: Some(Entity::PLACEHOLDER), ..default() };
        assert_eq!(f.alpha(), 1., "dark while the new place is built");
        f.lift = Some(LIFT / 2.);
        assert!((f.alpha() - 0.5).abs() < 1e-6);
        f.lift = Some(LIFT * 2.);
        assert_eq!(f.alpha(), 0.);
        assert!(HOLD_MAX + LIFT <= 0.85, "never a wait: dark at most 0.6 s, then a quarter-second lift");
    }
}
