//! BUG-24511ded (card crossing-spans): where the time of a map crossing goes, as one line per frame from `BEFORE` frames before the crossing
//! frame F to `AFTER` frames after it (`[XFRAME]`), beside the `[S1]` and `[SPANS]` lines of `presentation::rebuild`. Logging only: nothing
//! here changes what the game does. A line has the frame's wall time, the time of the four systems a crossing runs (`rebuild`, `keep_scenes`,
//! `release_pieces`, the `settle_scene` observer), the scene spawner's own time (scene instantiation: the node trees copied to entities) with
//! the scenes and nodes it made ready, the mesh and image assets held (count and bytes), the render world's upload state (`GpuUploads`) and
//! the drawn set's scene files still loading at the last `keep_scenes` ask. See fixer2-runs/crossing-pause-read.md.
//! A `[LONG]` line also names the three timed systems that took the most of the frame, and the frame's parts beside them: the main
//! world's schedules, what lay outside them, the render world's schedule and its render-graph set (the last frame it finished), the
//! entities with a place made and dropped, and the asset events; each main schedule's time (`sched=`), the meshes and pictures made or changed
//! with their bytes (`taken=`) and the names of the pipelines asked for (`shaders=`). A frame under its limit prints none of it.
//! A way through a door opens the window too, so that the frames around it are named.
//! `rebuild_flush` is the applying of the commands `rebuild` queued (and their observers). A system that runs inside another one is told in
//! brackets behind it (`INSIDE`), never beside it. `post_update` is the time from the scene spawner's end to `Last` (animation, transforms,
//! visibility), with the animation players born in the frame (`new_characters`) beside it.
use bevy::prelude::*;
use bevy::render::{Render, RenderApp, RenderSystems};
use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::Instant;

pub const BEFORE: i64 = 2;
pub const AFTER: i64 = 30;

/// One frame's numbers.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    pub frame_ms: f32,
    pub rebuild: f32,
    pub keep_scenes: f32,
    pub release_pieces: f32,
    pub settle: f32,
    pub spawn_ms: f32,
    pub scenes_ready: usize,
    pub nodes: usize,
    /// Materials the render world has prepared since the frame before (less than 0: it let more go than it made).
    pub prepared: i64,
    pub meshes: usize,
    pub mesh_bytes: u64,
    pub images: usize,
    pub image_bytes: u64,
    pub busy: bool,
    pub held_back: usize,
    pub unprepared: usize,
    pub unmade: usize,
    pub pending: usize,
    /// Every timed system's time of this frame (the ones with a `presentation::Slow` or `letsgo_material::Timed` guard).
    pub systems: Vec<(&'static str, f32)>,
    /// The main world's schedules, `First` to the frame's end.
    pub main_ms: f32,
    /// The render world's whole `Render` schedule, and its `Render` set (the graph, submit and present): the last one that ended.
    pub render_ms: f32,
    pub graph_ms: f32,
    /// The hand-over from the main world to the render world, and the render world's stages ahead of the graph, in ms: the upload of
    /// meshes, pictures and materials; pipeline specialization; queueing and sorting; and the prepare that makes the bind groups.
    pub extract_ms: f32,
    pub stages: [f32; STAGES],
    /// Pipelines asked of the engine's cache since the frame before (each is compiled once).
    pub pipelines_new: usize,
    pub spawned: usize,
    pub despawned: usize,
    /// Asset events of the frame: meshes, images, materials, scenes.
    pub events: [usize; 4],
    /// The main schedules' times in ms, by their names in `SCHEDULES`; `Last`'s is what `main_ms` leaves.
    pub schedules: [f32; SCHEDULES.len()],
    /// Meshes and pictures added or changed this frame (what the render world takes): count and bytes.
    pub taken: [(usize, u64); 2],
    /// The labels of the pipelines asked of the cache since the frame before, each with how many.
    pub shaders: Vec<(String, usize)>,
    /// From the scene spawner's end to `Last`, and the animation players born in the frame.
    pub post_ms: f32,
    pub new_characters: usize,
}

impl Row {
    /// A system's time of this frame, by name (the names `presentation::Slow` gives); other names are not kept.
    pub fn note(&mut self, name: &'static str, ms: f32) {
        match self.systems.iter_mut().find(|(n, _)| *n == name) {
            Some((_, total)) => *total += ms,
            None => self.systems.push((name, ms)),
        }
        match name {
            "rebuild" => self.rebuild += ms,
            "keep_scenes" => self.keep_scenes += ms,
            "release_pieces" => self.release_pieces += ms,
            "settle" => self.settle += ms,
            _ => {}
        }
    }
}

/// The render world's timed stages (`Row::stages`), by their names in the line: each runs from its own mark to the next one's.
const STAGE_NAMES: [&str; 4] = ["assets", "specialize", "queue", "prepare"];
pub const STAGES: usize = STAGE_NAMES.len();

/// The main schedules timed on a long frame's line, in the order they run.
const SCHEDULES: [&str; 6] = ["first", "pre_update", "fixed", "update", "spawn_scene", "post_update_all"];

/// The mark that closes the schedule `SCHEDULES[.0]`.
#[derive(bevy::ecs::schedule::ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
struct Mark(usize);

/// The text of one `[XFRAME]` line: `k` is the frame's place against the crossing (-2 .. 30; 0 is the frame that changed the map).
pub fn line(map: &str, k: i64, r: &Row) -> String {
    let k = if k == 0 { "0".to_string() } else { format!("{k:+}") };
    format!(
        "[XFRAME] {map} k={k} frame={:.2} rebuild={:.2} keep_scenes={:.2} release_pieces={:.2} settle={:.2} other={} spawn={:.2} scenes_ready={} nodes={} \
         meshes={}/{}B images={}/{}B upload_busy={} held_back={} unprepared={} unmade={} pending={} prepared={}",
        r.frame_ms, r.rebuild, r.keep_scenes, r.release_pieces, r.settle, other(r), r.spawn_ms, r.scenes_ready, r.nodes, r.meshes, r.mesh_bytes, r.images,
        r.image_bytes, u8::from(r.busy), r.held_back, r.unprepared, r.unmade, r.pending, r.prepared
    )
}

/// The timed systems that run inside another one: (the inner one, the one it runs in).
const INSIDE: [(&str, &str); 1] = [("zone_spawn", "rebuild")];
fn outer(name: &str) -> Option<&'static str> {
    INSIDE.iter().find(|(inner, _)| *inner == name).map(|(_, o)| *o)
}

/// The two slowest timed systems that have no column of their own on an `[XFRAME]` line, `name:ms`.
fn other(r: &Row) -> String {
    let mut rest: Vec<_> = r.systems.iter().filter(|(n, _)| !["rebuild", "keep_scenes", "release_pieces", "settle"].contains(n)).collect();
    rest.sort_by(|a, b| b.1.total_cmp(&a.1));
    let top: Vec<String> = rest.iter().take(2).map(|(n, ms)| outer(n).map_or_else(|| format!("{n}:{ms:.1}"), |o| format!("in_{o}/{n}:{ms:.1}"))).collect();
    if top.is_empty() { "none".to_string() } else { top.join(",") }
}

/// A frame at or over this many milliseconds is told wherever it falls: the long frames of a walk came seconds after a crossing,
/// past its window, while the neighbours' maps were still being prepared.
pub const LONG_FRAME_MS: f32 = 100.0;

/// In a crossing's or a door's window a frame at or over this has its parts told: the stutter after a border is 37 to 60 ms.
pub const WINDOW_LONG_MS: f32 = 33.0;

/// The text of one `[LONG]` line: what stood in a long frame's way.
pub fn long_line(r: &Row) -> String {
    format!(
        "[LONG] frame={:.2} rebuild={:.2} spawn={:.2} scenes_ready={} nodes={} upload_busy={} held_back={} unprepared={} unmade={} pending={} prepared={}",
        r.frame_ms, r.rebuild, r.spawn_ms, r.scenes_ready, r.nodes, u8::from(r.busy), r.held_back, r.unprepared, r.unmade, r.pending, r.prepared
    ) + &parts(r)
}

/// The end of a `[LONG]` line: where else the frame's time may have gone.
fn parts(r: &Row) -> String {
    let held = |name: &str| r.systems.iter().any(|(n, _)| *n == name);
    let mut by_time: Vec<_> = r.systems.iter().filter(|(n, _)| !outer(n).is_some_and(held)).collect();
    by_time.sort_by(|a, b| b.1.total_cmp(&a.1));
    let top: Vec<String> = by_time
        .iter()
        .take(3)
        .map(|(n, ms)| {
            let inner: Vec<String> = r.systems.iter().filter(|(i, _)| outer(i) == Some(*n)).map(|(i, ms)| format!("{i}:{ms:.1}")).collect();
            let inner = if inner.is_empty() { String::new() } else { format!("[{}]", inner.join(",")) };
            format!("{n}:{ms:.1}{inner}")
        })
        .collect();
    let top = if top.is_empty() { "none".to_string() } else { top.join(",") };
    let [mesh, image, material, scene] = r.events;
    let stages: String = STAGE_NAMES.iter().zip(r.stages).map(|(name, ms)| format!(" {name}={ms:.2}")).collect();
    format!(
        " top={top}{}{} main={:.2} outside_main={:.2} render={:.2} render_graph={:.2} entities=+{}/-{} events=mesh:{mesh},image:{image},material:{material},scene:{scene} extract={:.2}{stages} pipelines_new={} post_update={:.2} new_characters={}",
        schedules(r), taken(r), r.main_ms, (r.frame_ms - r.main_ms).max(0.), r.render_ms, r.graph_ms, r.spawned, r.despawned, r.extract_ms, r.pipelines_new, r.post_ms, r.new_characters
    )
}

/// ` sched=name:ms,...`, the main schedules of 1 ms and more, slowest first; `last` is the rest of the main world's time.
fn schedules(r: &Row) -> String {
    let mut all: Vec<(&str, f32)> = SCHEDULES.iter().zip(r.schedules).map(|(n, ms)| (*n, ms)).collect();
    all.push(("last", r.main_ms - r.schedules.iter().sum::<f32>()));
    all.retain(|(_, ms)| *ms >= 1.0);
    all.sort_by(|a, b| b.1.total_cmp(&a.1));
    let all: Vec<String> = all.iter().map(|(n, ms)| format!("{n}:{ms:.1}")).collect();
    format!(" sched={}", if all.is_empty() { "none".to_string() } else { all.join(",") })
}

/// ` taken=meshes:n/KB,images:n/KB shaders=label*n,...`: what the render world was handed to make.
fn taken(r: &Row) -> String {
    let [(meshes, mesh_bytes), (images, image_bytes)] = r.taken;
    let shaders: Vec<String> = r.shaders.iter().map(|(label, n)| format!("{label}*{n}")).collect();
    let shaders = if shaders.is_empty() { "none".to_string() } else { shaders.join(",") };
    format!(" taken=meshes:{meshes}/{}KB,images:{images}/{}KB shaders={shaders}", mesh_bytes / 1024, image_bytes / 1024)
}

/// The last frames, and the crossing window once one is armed.
#[derive(Default)]
pub struct Window {
    before: VecDeque<Row>,
    armed: Option<(String, i64)>,
}

impl Window {
    /// The frame that is over. Returns the lines to print for it.
    pub fn end_frame(&mut self, row: Row) -> Vec<String> {
        let mut out = Vec::new();
        if row.frame_ms >= LONG_FRAME_MS && self.armed.is_none() {
            out.push(long_line(&row));
        }
        if let Some((map, k)) = self.armed.take() {
            if k == 0 {
                // the window opens: the rows kept before the crossing frame, then the crossing frame itself
                let n = self.before.len() as i64;
                for (i, r) in self.before.iter().enumerate() {
                    out.push(line(&map, i as i64 - n, r));
                }
            }
            out.push(line(&map, k, &row));
            // The crossing frame's parts are told however long it took: a pause of 75 ms is under the long frame's line. A long frame
            // after it is told as any other: a picture of 1319 ms in Fuchsia's window said nothing of where its time went.
            if k == 0 || row.frame_ms >= WINDOW_LONG_MS {
                out.push(long_line(&row));
            }
            if k < AFTER {
                self.armed = Some((map, k + 1));
            }
        }
        self.before.push_back(row);
        while self.before.len() > BEFORE as usize {
            self.before.pop_front();
        }
        out
    }
    /// The frame in progress changed the map (a crossing) into `map`: its row and the `BEFORE` rows before it are printed when it ends.
    pub fn arm(&mut self, map: &str) {
        self.armed = Some((map.to_string(), 0));
    }
    pub fn active(&self) -> bool {
        self.armed.is_some()
    }
}

struct State {
    window: Window,
    cur: Row,
    last: Option<Instant>,
    spawn_from: Option<Instant>,
    main_from: Option<Instant>,
    post_from: Option<Instant>,
    flush_from: Option<Instant>,
    render_from: Option<Instant>,
    graph_from: Option<Instant>,
    render_ms: f32,
    graph_ms: f32,
    extract_ms: f32,
    /// The mark the stage in hand began at, the stages of the render frame in hand, and those of the last one that ended.
    mark: Option<Instant>,
    stages_now: [f32; STAGES],
    stages: [f32; STAGES],
    pipelines_new: usize,
    pipelines: usize,
    shaders: Vec<(String, usize)>,
    /// The last mark of the main schedules.
    sched_from: Option<Instant>,
    /// The render world's count of prepared materials at the last frame's end.
    materials: usize,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> {
    let mut g = STATE.lock().ok()?;
    let s = g.get_or_insert_with(|| State { window: Window::default(), cur: Row::default(), last: None, spawn_from: None, main_from: None, post_from: None, flush_from: None, render_from: None, graph_from: None, render_ms: 0., graph_ms: 0., extract_ms: 0., mark: None, stages_now: [0.; STAGES], stages: [0.; STAGES], pipelines_new: 0, pipelines: 0, shaders: Vec::new(), sched_from: None, materials: 0 });
    Some(f(s))
}

/// A guarded system ran for `ms` (called from `title_gate::system_time`, and for `settle_scene`).
pub fn note_system(name: &'static str, ms: f32) {
    with(|s| s.cur.note(name, ms));
}
/// `keep_scenes` counted the drawn set's scene files still on their way.
pub fn note_pending(n: usize) {
    with(|s| s.cur.pending = n);
}
/// A scene's instance is ready (`settle_scene`): its entities.
pub fn note_scene_ready(nodes: usize) {
    with(|s| {
        s.cur.scenes_ready += 1;
        s.cur.nodes += nodes;
    });
}
/// `rebuild` changed the map by a border crossing.
pub fn arm(map: &str) {
    with(|s| s.window.arm(map));
}
pub fn active() -> bool {
    with(|s| s.window.active()).unwrap_or(false)
}
/// The scene spawner's schedule is about to run / has run: its time is the frame's scene instantiation.
pub fn spawn_start() {
    with(|s| s.spawn_from = Some(Instant::now()));
}
pub fn spawn_end() {
    with(|s| {
        if let Some(t) = s.spawn_from.take() {
            s.cur.spawn_ms += t.elapsed().as_secs_f32() * 1000.;
        }
        s.post_from = Some(Instant::now());
    });
}
fn post_end() {
    with(|s| s.post_from.take().map(|t| s.cur.post_ms = ms_since(t)));
}
/// A stamp among `rebuild`'s own commands: queued ahead of its first and behind its last, so that the two bracket the applying of them
/// all (and their observers), told as `rebuild_flush`.
pub fn flush_from(c: &mut Commands) {
    c.queue(|_: &mut World| {
        with(|s| s.flush_from = Some(Instant::now()));
    });
}
pub fn flush_to(c: &mut Commands) {
    c.queue(|_: &mut World| {
        with(|s| {
            if let Some(t) = s.flush_from.take() {
                s.cur.note("rebuild_flush", ms_since(t));
            }
        });
    });
}

fn ms_since(t: Instant) -> f32 {
    t.elapsed().as_secs_f32() * 1000.
}
fn main_start() {
    with(|s| (s.main_from, s.sched_from) = (Some(Instant::now()), Some(Instant::now())));
}
/// The schedule `SCHEDULES[i]` is over.
fn sched_end(i: usize) {
    with(|s| {
        let now = Instant::now();
        if let Some(from) = s.sched_from.replace(now) {
            s.cur.schedules[i] = now.duration_since(from).as_secs_f32() * 1000.;
        }
    });
}
fn render_start() {
    with(|s| s.render_from = Some(Instant::now()));
}
fn render_end() {
    with(|s| s.render_from.take().map(|t| s.render_ms = ms_since(t)));
}
fn graph_start() {
    with(|s| s.graph_from = Some(Instant::now()));
}
fn graph_end() {
    with(|s| s.graph_from.take().map(|t| s.graph_ms = ms_since(t)));
}
/// The stage `ended` (by its place in `STAGE_NAMES`) is over, or none at the first mark; the next begins here.
fn mark(ended: Option<usize>) {
    with(|s| {
        let now = Instant::now();
        if let (Some(i), Some(from)) = (ended, s.mark) {
            s.stages_now[i] = now.duration_since(from).as_secs_f32() * 1000.;
        }
        s.mark = Some(now);
    });
}
fn stage_assets() {
    mark(None);
}
fn stage_specialize() {
    mark(Some(0));
}
fn stage_views() {
    mark(Some(1));
}
fn stage_queue() {
    mark(None);
}
fn stage_prepare() {
    mark(Some(2));
}
fn stage_graph() {
    mark(Some(3));
    with(|s| s.stages = s.stages_now);
}
fn count_pipelines(cache: Res<bevy::render::render_resource::PipelineCache>) {
    let held = cache.pipelines().count();
    with(|s| {
        // (summed until the main world's frame takes it)
        s.pipelines_new += held.saturating_sub(s.pipelines);
        for p in cache.pipelines().skip(s.pipelines) {
            use bevy::render::render_resource::PipelineDescriptor as D;
            let label = match &p.descriptor {
                D::RenderPipelineDescriptor(d) => d.label.as_deref(),
                D::ComputePipelineDescriptor(d) => d.label.as_deref(),
            };
            let label = label.unwrap_or("unnamed").replace(' ', "_");
            match s.shaders.iter_mut().find(|(l, _)| *l == label) {
                Some((_, n)) => *n += 1,
                None => s.shaders.push((label, 1)),
            }
        }
        s.pipelines = held;
    });
}
/// What the frame made, dropped and was told about its assets.
fn count_changes(
    spawned: Query<(), Added<Transform>>,
    characters: Query<(), Added<AnimationPlayer>>,
    mut despawned: RemovedComponents<Transform>,
    mut meshes: MessageReader<AssetEvent<Mesh>>,
    mut images: MessageReader<AssetEvent<Image>>,
    mut materials: MessageReader<AssetEvent<StandardMaterial>>,
    mut scenes: MessageReader<AssetEvent<Scene>>,
    held: (Res<Assets<Mesh>>, Res<Assets<Image>>),
) {
    let (made, gone) = (spawned.iter().count(), despawned.read().count());
    let mut taken = [(0usize, 0u64); 2];
    let mut mesh_events = 0;
    for event in meshes.read() {
        mesh_events += 1;
        if let AssetEvent::Added { id } | AssetEvent::Modified { id } = event {
            taken[0].0 += 1;
            taken[0].1 += held.0.get(*id).map_or(0, mesh_bytes);
        }
    }
    let mut image_events = 0;
    for event in images.read() {
        image_events += 1;
        if let AssetEvent::Added { id } | AssetEvent::Modified { id } = event {
            taken[1].0 += 1;
            taken[1].1 += held.1.get(*id).map_or(0, |i| i.data.as_ref().map_or(0, |d| d.len() as u64));
        }
    }
    let events = [mesh_events, image_events, materials.read().count(), scenes.read().count()];
    let born = characters.iter().count();
    with(|s| (s.cur.spawned, s.cur.despawned, s.cur.events, s.cur.new_characters, s.cur.taken) = (made, gone, events, born, taken));
}

/// A mesh's attributes and indices in bytes (0 once the main world has let its data go).
fn mesh_bytes(m: &Mesh) -> u64 {
    m.attributes().map(|(_, v)| v.get_bytes().len() as u64).sum::<u64>() + m.indices().map_or(0, |i| i.len() as u64 * 4)
}

/// The log's systems, in the main world and (where there is one) the render world.
pub fn install(app: &mut App) {
    app.add_systems(First, main_start)
        .add_systems(Last, (post_end, count_changes, frame_end).chain())
        .add_systems(bevy::app::SpawnScene, (spawn_start.before(bevy::scene::scene_spawner), spawn_end.after(bevy::scene::scene_spawner_system)));
    mark_schedules(app);
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render.add_systems(
            Render,
            (
                render_start.before(RenderSystems::ExtractCommands),
                render_end.after(RenderSystems::PostCleanup),
                graph_start.before(RenderSystems::Render).after(RenderSystems::Prepare),
                graph_end.after(RenderSystems::Render).before(RenderSystems::Cleanup),
            ),
        );
        render.add_systems(
            Render,
            (
                stage_assets.after(RenderSystems::ExtractCommands).before(RenderSystems::PrepareAssets),
                stage_specialize.after(RenderSystems::PrepareAssets).before(RenderSystems::PrepareMeshes),
                stage_views.after(RenderSystems::PrepareMeshes).before(RenderSystems::ManageViews),
                stage_queue.after(RenderSystems::ManageViews).before(RenderSystems::Queue),
                stage_prepare.after(RenderSystems::PhaseSort).before(RenderSystems::Prepare),
                stage_graph.after(RenderSystems::Prepare).before(RenderSystems::Render),
                count_pipelines.after(RenderSystems::Render).before(RenderSystems::Cleanup),
            ),
        );
        // The hand-over is no system of either world: the engine's own function is run inside a clock.
        if let Some(mut hand_over) = render.take_extract() {
            render.set_extract(move |main, sub| {
                let from = Instant::now();
                hand_over(main, sub);
                with(|s| s.extract_ms = ms_since(from));
            });
        }
    }
}

/// A mark behind each main schedule but `Last`, so a long frame says which one held it.
fn mark_schedules(app: &mut App) {
    use bevy::app::{MainScheduleOrder, PostUpdate, PreUpdate, RunFixedMainLoop, SpawnScene, Update};
    for i in 0..SCHEDULES.len() {
        app.init_schedule(Mark(i));
        app.add_systems(Mark(i), move || sched_end(i));
    }
    let mut order = app.world_mut().resource_mut::<MainScheduleOrder>();
    order.insert_after(First, Mark(0));
    order.insert_after(PreUpdate, Mark(1));
    order.insert_after(RunFixedMainLoop, Mark(2));
    order.insert_after(Update, Mark(3));
    order.insert_after(SpawnScene, Mark(4));
    order.insert_after(PostUpdate, Mark(5));
}

/// The end of every frame (`Last`): the mesh and image assets are counted only while a crossing window is open.
pub fn frame_end(meshes: Res<Assets<Mesh>>, images: Res<Assets<Image>>, uploads: Option<Res<super::gpu_uploads::GpuUploads>>) {
    let Some(lines) = with(|s| {
        let now = Instant::now();
        s.cur.frame_ms = s.last.map_or(0., |t| now.duration_since(t).as_secs_f32() * 1000.);
        s.last = Some(now);
        if s.window.active() {
            s.cur.meshes = meshes.len();
            s.cur.mesh_bytes = meshes.iter().map(|(_, m)| mesh_bytes(m)).sum();
            s.cur.images = images.len();
            s.cur.image_bytes = images.iter().map(|(_, i)| i.data.as_ref().map_or(0, |d| d.len() as u64)).sum();
        }
        if let Some(u) = uploads.as_deref() {
            s.cur.busy = u.busy;
            s.cur.held_back = u.held_back;
            s.cur.unprepared = u.unprepared;
            s.cur.unmade = u.unmade;
            s.cur.prepared = u.prepared as i64 - s.materials as i64;
            s.materials = u.prepared;
        }
        s.cur.main_ms = s.main_from.take().map_or(0., ms_since);
        (s.cur.render_ms, s.cur.graph_ms) = (s.render_ms, s.graph_ms);
        (s.cur.extract_ms, s.cur.stages, s.cur.pipelines_new) = (s.extract_ms, s.stages, std::mem::take(&mut s.pipelines_new));
        s.cur.shaders = std::mem::take(&mut s.shaders);
        let row = std::mem::take(&mut s.cur);
        s.window.end_frame(row)
    }) else {
        return;
    };
    for l in lines {
        eprintln!("{l}");
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_frame_names_its_three_slowest_systems_and_the_parts_beside_them() {
        let mut r = Row { frame_ms: 200.0, main_ms: 40.0, render_ms: 150.0, graph_ms: 140.0, spawned: 3, despawned: 1, events: [2, 0, 4, 1], schedules: [0.5, 0.0, 0.0, 25.0, 0.0, 4.0], taken: [(3, 2048), (1, 4 * 1024 * 1024)], shaders: vec![("opaque".to_string(), 2)], extract_ms: 4.0, stages: [12.0, 30.0, 2.0, 7.5], pipelines_new: 3, prepared: 16, post_ms: 21.0, new_characters: 14, ..Default::default() };
        for (name, ms) in [("zone_spawn", 6.0), ("rebuild", 9.0), ("hold_textures", 1.0), ("zone_spawn", 5.0), ("settle", 2.0)] {
            r.note(name, ms);
        }
        let line = long_line(&r);
        assert!(line.ends_with(" top=rebuild:9.0[zone_spawn:11.0],settle:2.0,hold_textures:1.0 sched=update:25.0,last:10.5,post_update_all:4.0 taken=meshes:3/2KB,images:1/4096KB shaders=opaque*2 main=40.00 outside_main=160.00 render=150.00 render_graph=140.00 entities=+3/-1 events=mesh:2,image:0,material:4,scene:1 extract=4.00 assets=12.00 specialize=30.00 queue=2.00 prepare=7.50 pipelines_new=3 post_update=21.00 new_characters=14"), "{line}");
        assert!(long_line(&Row::default()).contains(" top=none "));
        assert!(Window::default().end_frame(Row { frame_ms: LONG_FRAME_MS - 1.0, ..r }).is_empty());
    }

    #[test]
    fn a_long_frame_outside_a_crossing_says_how_many_materials_were_prepared() {
        let mut w = Window::default();
        assert!(w.end_frame(Row { frame_ms: LONG_FRAME_MS - 1.0, ..Default::default() }).is_empty());
        let lines = w.end_frame(Row { frame_ms: 140.0, prepared: 37, unprepared: 240, ..Default::default() });
        assert_eq!(lines.len(), 1);
        assert!(lines[0].starts_with("[LONG] frame=140.00 ") && lines[0].contains("unprepared=240 unmade=0 pending=0 prepared=37 top="), "{}", lines[0]);
        assert!(line("route1", 1, &Row { prepared: -3, ..Default::default() }).ends_with("pending=0 prepared=-3"));
    }
    #[test]
    fn the_crossing_frame_s_parts_are_told_however_long_it_took() {
        let mut w = Window::default();
        w.arm("vermilion");
        let lines = w.end_frame(Row { frame_ms: 75.0, ..Default::default() });
        assert!(lines.len() == 2 && lines[0].starts_with("[XFRAME] vermilion k=0 ") && lines[1].starts_with("[LONG] frame=75.00 "), "{lines:?}");
        assert_eq!(w.end_frame(Row { frame_ms: WINDOW_LONG_MS - 1.0, ..Default::default() }).len(), 1, "a short frame after it: its own line alone");
        let long = w.end_frame(Row { frame_ms: 1319.0, ..Default::default() });
        assert!(long.len() == 2 && long[0].starts_with("[XFRAME] vermilion k=+2 ") && long[1].starts_with("[LONG] frame=1319.00 "), "{long:?}");
    }

    #[test]
    fn the_main_schedules_are_marked_one_after_the_other() {
        let mut app = App::new();
        mark_schedules(&mut app);
        app.add_systems(First, main_start).add_systems(Update, || std::thread::sleep(std::time::Duration::from_millis(20)));
        app.update();
        let update = with(|s| s.cur.schedules[3]).unwrap_or(0.);
        assert!(update >= 19.0, "{update}");
    }

    #[test]
    fn the_applying_of_the_commands_between_the_two_stamps_is_timed() {
        let mut app = App::new();
        app.add_systems(Update, |mut c: Commands| {
            flush_from(&mut c);
            c.queue(|_: &mut World| std::thread::sleep(std::time::Duration::from_millis(20)));
            flush_to(&mut c);
        });
        app.update();
        let timed = with(|s| s.cur.systems.iter().find(|(n, _)| *n == "rebuild_flush").map(|(_, ms)| *ms)).flatten();
        assert!(timed.is_some_and(|ms| ms >= 19.0), "{timed:?}");
    }

    #[test]
    fn a_crossing_line_names_the_two_slowest_systems_without_a_column() {
        let mut r = Row::default();
        for (name, ms) in [("rebuild", 30.0), ("zone_spawn", 6.0), ("own_ground", 1.0), ("zones_ahead", 9.0), ("zone_spawn", 5.0)] {
            r.note(name, ms);
        }
        assert!(line("vermilion", 0, &r).contains(" settle=0.00 other=in_rebuild/zone_spawn:11.0,zones_ahead:9.0 spawn="), "{}", line("vermilion", 0, &r));
        assert!(line("vermilion", 0, &Row::default()).contains(" other=none "));
    }
}
