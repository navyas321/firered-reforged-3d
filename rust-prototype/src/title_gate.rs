//! The title screen shows only when it is ready (the owner, 0.17.0: sky behind menu pills with no words, empty bars, and the
//! music already playing).
//!
//! The cause is an ordering fault, not only a slow PC: the launcher was drawn on the first frame it could, and the music
//! started on the first frame of the world, but what the first full frame needs is not there yet. Bevy compiles each kind of
//! UI drawing (text, pictures, gradients, shadows) the first time it is drawn, over several frames, and the world behind the
//! title is built on the first frames too. A slow disk or a busy CPU (builders running) only makes the gap long enough to see.
//!
//! The rule, in one place (design/LAUNCHER-STARTUP-whole-fix.md, ST-1 to ST-9): the title's input and music wait for `TitleGate`,
//! which opens when the fonts and icons exist, the world behind the title is built, every file of the view (scenes, people,
//! Pokemon) is loaded or failed, the title is drawn (under the cover), the song is read and the render side has no pipeline left
//! to compile, for `CALM_FRAMES` frames in a row. Until then a loading screen (the game's name and a bar) covers the window. It
//! never waits for ever: `NO_PROGRESS` seconds without anything new becoming ready opens it, with a line naming what was missing.

use bevy::prelude::*;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Instant;

use super::{
    launcher::Launcher,
    models,
    ui_icons::Icons,
    ui_parts::Kit,
    ui_tokens::{self as t, Fonts},
    Simulation,
};

// ---- The start's own times (design/LAUNCHER-STARTUP-whole-fix.md, ST-11) ------------------------------------------------------

/// The lines of this start, each "[start] ...", written to standard error as they come and to `startup-log.txt` at the lift.
static LINES: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// Time spent in named parts of the start before the first frame (name, milliseconds), summed.
static SPANS: Mutex<Vec<(&'static str, u128)>> = Mutex::new(Vec::new());
/// Frames of the start that are over (counted in `Last`); the timed systems below look at it.
static FRAME: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
/// The frames of the start whose systems and schedules are timed: the first three.
const TIMED_FRAMES: u32 = 3;
/// Systems timed in the first frames (frame number from 1, name, milliseconds): the ones that carry a `presentation::Slow` or
/// `letsgo_material::Timed` guard, whatever they took.
static TIMED: Mutex<Vec<(u32, &'static str, f32)>> = Mutex::new(Vec::new());
/// When each schedule of the first frames was entered (frame number from 1, schedule, milliseconds since the start).
static STAGES: Mutex<Vec<(u32, &'static str, u128)>> = Mutex::new(Vec::new());
/// When each file was first asked for (path, milliseconds since the start): the slowest file is read from it.
static ASKED: Mutex<Option<HashMap<String, u128>>> = Mutex::new(None);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// One line of the start's log (the text after "[start] ").
pub fn note(text: impl AsRef<str>) {
    let line = format!("[start] {}", text.as_ref());
    eprintln!("{line}");
    lock(&LINES).push(line);
}

/// A guarded system ran for `ms` milliseconds: kept when it was in one of the first `TIMED_FRAMES` frames, for the start's log, and given
/// to the play test's watcher (the slowest system of a frame is the game's own work in it: story_watch.rs).
pub fn system_time(name: &'static str, ms: f32) {
    super::story_watch::note_system(name, ms);
    super::crossing_log::note_system(name, ms);
    let frame = FRAME.load(std::sync::atomic::Ordering::Relaxed);
    if frame < TIMED_FRAMES {
        lock(&TIMED).push((frame + 1, name, ms));
    }
}

/// A schedule of the main loop is entered (one system in it notes the time; the schedule is entered at or before it).
fn enter(name: &'static str) {
    let frame = FRAME.load(std::sync::atomic::Ordering::Relaxed);
    if frame < TIMED_FRAMES {
        lock(&STAGES).push((frame + 1, name, super::gpu_watch::since_start()));
    }
}

/// Frames of the start that are over. While the cover is up the world is not built in the first one (`world_may_start`).
#[derive(Resource, Default)]
pub struct StartFrames(pub u32);

fn end_frame(mut frames: ResMut<StartFrames>) {
    frames.0 = frames.0.saturating_add(1);
    FRAME.store(frames.0, std::sync::atomic::Ordering::Relaxed);
}

/// Whether the world may be built now: not in the first frame of a start behind the cover. That frame draws the cover and nothing
/// else, so the window shows a picture before the long work begins; the world is built from the second frame (and at once where
/// there is no cover: a test run or a capture).
pub fn may_start(covered: bool, frames_over: u32) -> bool {
    !covered || frames_over >= 1
}

/// `may_start` as a run condition of the systems that begin the world's build (`presentation::keep_scenes`, `presentation::rebuild`).
pub fn world_may_start(gate: Option<Res<TitleGate>>, frames: Option<Res<StartFrames>>) -> bool {
    may_start(gate.is_some_and(|g| g.held), frames.map_or(u32::MAX, |f| f.0))
}

/// The two lines of the start's log about the first frames: every timed system, slowest first, and when each schedule was entered.
fn first_frame_lines(timed: &[(u32, &'static str, f32)], stages: &[(u32, &'static str, u128)]) -> Vec<String> {
    let mut by_time = timed.to_vec();
    by_time.sort_by(|a, b| b.2.total_cmp(&a.2));
    let systems = if by_time.is_empty() { "none".to_string() } else { by_time.iter().map(|(f, n, ms)| format!("{n} {ms:.0} ms (frame {f})")).collect::<Vec<_>>().join(", ") };
    let entered = if stages.is_empty() { "none".to_string() } else { stages.iter().map(|(f, n, at)| format!("{n} {at} (frame {f})")).collect::<Vec<_>>().join(", ") };
    vec![
        format!("systems timed in the first {TIMED_FRAMES} frames, slowest first: {systems}"),
        format!("schedules entered in the first {TIMED_FRAMES} frames (ms since the start): {entered}"),
    ]
}

/// Adds the time since `from` to the part called `name` (a Startup system's own time).
pub fn span(name: &'static str, from: Instant) {
    let ms = from.elapsed().as_millis();
    let mut spans = lock(&SPANS);
    match spans.iter_mut().find(|(n, _)| *n == name) {
        Some((_, total)) => *total += ms,
        None => spans.push((name, ms)),
    }
}

/// A file was asked for (`models::load_glb`): the first ask of each path is kept.
pub fn asked(path: &str) {
    lock(&ASKED).get_or_insert_with(HashMap::new).entry(path.to_string()).or_insert_with(super::gpu_watch::since_start);
}

/// Frames in a row with everything ready before the title is shown (the first full frame is then already drawn behind the veil).
pub const CALM_FRAMES: u32 = 30;
/// Seconds without anything new becoming ready after which the title opens on what is there (ST-6): a file that never lands cannot
/// hold the game, and a slow disk that is still delivering is waited for.
pub const NO_PROGRESS: f64 = 10.;

#[derive(Resource)]
pub struct TitleGate {
    held: bool,
    calm: u32,
    frames: u32,
    /// The bar (ST-8): the most things over so far, the bar's width shown (never goes back), and when the count last rose (seconds).
    best: usize,
    shown: f32,
    last_rise: f64,
    /// Seconds since the lift while the cover fades out (ST-9).
    lifting: Option<f32>,
    /// "Reduced motion" (ST-7): the lift is a cut, the cover goes at once.
    reduced: bool,
}

impl TitleGate {
    /// A player's start: the title waits until it is ready.
    pub fn holding() -> Self {
        Self { held: true, calm: 0, frames: 0, best: 0, shown: 0., last_rise: 0., lifting: None, reduced: reduced_motion() }
    }
    /// A run with no wait (test runs and captures: nothing is shown to a player).
    pub fn released() -> Self {
        Self { held: false, calm: 0, frames: 0, best: 0, shown: 0., last_rise: 0., lifting: None, reduced: reduced_motion() }
    }
    /// The title may be drawn and its music played.
    pub fn open(&self) -> bool {
        !self.held
    }
    /// One frame: `ready` is that the fonts, icons and world are there and no pipeline waits. Opens after `CALM_FRAMES` in a row;
    /// a frame that is not ready starts the count again. Returns whether the gate opened on this frame.
    pub fn step(&mut self, ready: bool) -> bool {
        if !self.held {
            return false;
        }
        self.frames += 1;
        self.calm = if ready { self.calm + 1 } else { 0 };
        if self.calm >= CALM_FRAMES {
            self.held = false;
        }
        !self.held
    }
}

/// Reduced motion: switched on by `FR3D_REDUCED_MOTION=1` (there is no OPTION row for it yet).
fn reduced_motion() -> bool {
    std::env::var("FR3D_REDUCED_MOTION").is_ok_and(|v| v == "1")
}

/// The cover's opacity `t` seconds after the lift: it fades in `fade::LIFT` seconds, or is gone at once with reduced motion.
fn cover_alpha(t: f32, reduced: bool) -> f32 {
    if reduced { 0. } else { (1. - t / super::fade::LIFT).clamp(0., 1.) }
}

/// Whether the title and its music may start: true where there is no gate (a test rig without one).
pub fn allows(gate: Option<&TitleGate>) -> bool {
    gate.is_none_or(TitleGate::open)
}

/// The render side's answer: no pipeline waits to be compiled (Bevy's own loading-screen pattern, examples/games/loading_screen.rs).
#[derive(Resource, Default)]
pub struct PipelinesIdle(pub bool);

pub struct TitleGatePlugin(pub bool);

impl Plugin for TitleGatePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(if self.0 { TitleGate::holding() } else { TitleGate::released() }).insert_resource(PipelinesIdle::default());
        if let Some(render) = app.get_sub_app_mut(bevy::render::RenderApp) {
            render.add_systems(ExtractSchedule, report_pipelines);
        }
        app.init_resource::<StartFrames>()
            .add_systems(First, || enter("First"))
            .add_systems(PreUpdate, || enter("PreUpdate"))
            .add_systems(Update, || enter("Update"))
            .add_systems(PostUpdate, || enter("PostUpdate"))
            .add_systems(Last, (|| enter("Last"), end_frame).chain());
        app.add_systems(Update, show_window).init_resource::<StartLog>().add_systems(PreStartup, || note(format!("app built at {} ms", super::gpu_watch::since_start()))).add_systems(Update, trace.after(super::presentation::rebuild));
        if self.0 {
            app.add_systems(Startup, cover.after(super::style_sheet::setup)).add_systems(Update, (update.after(super::presentation::rebuild), cover_motion.after(update)));
        }
    }
}

fn report_pipelines(mut main: ResMut<bevy::render::MainWorld>, pipelines: Res<bevy::render::render_resource::PipelineCache>) {
    if let Some(mut idle) = main.get_resource_mut::<PipelinesIdle>() {
        idle.0 = pipelines.waiting_pipelines().count() == 0;
    }
}

/// The loading screen's cover (ST-7): full window, over everything, the game's name and one bar. Only plain boxes and text.
#[derive(Component)]
struct Cover;
/// A part of the cover that fades with it.
#[derive(Component)]
struct CoverPart;
/// The bar's fill.
#[derive(Component)]
struct Fill;

const BAR_WIDTH: f32 = 360.;

fn cover(mut c: Commands, fonts: Res<Fonts>) {
    let icons = Icons::default();
    let kit = Kit { fonts: &fonts, icons: &icons, mock: false };
    c.spawn((
        Cover,
        Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, justify_content: JustifyContent::Center, row_gap: px(28.), ..default() },
        BackgroundColor(t::INK),
        GlobalZIndex(i32::MAX),
    ))
    .with_children(|p| {
        p.spawn((kit.text(t::DETAIL_NAME, "FireRed Reforged 3D", t::PAPER), CoverPart));
        p.spawn((Node { width: px(BAR_WIDTH), height: px(8.), ..default() }, BackgroundColor(t::INK_SOFT), CoverPart)).with_children(|bar| {
            bar.spawn((Fill, Node { width: px(0.), height: percent(100.), ..default() }, BackgroundColor(t::FLAME), CoverPart));
        });
    });
}

/// What the title is still waiting for, named (ST-6's line when the cover lifts without it).
#[allow(clippy::too_many_arguments)]
fn missing(
    server: &AssetServer,
    residency: &models::SceneResidency,
    people: &Query<&models::Character>,
    roots: usize,
    state: (bool, bool, bool, bool, bool),
) -> String {
    let (world, drawn, song, pipelines, deferred) = state;
    let mut out = Vec::new();
    if !world {
        out.push("the world".to_string());
    }
    for h in residency.now.iter().filter_map(|id| residency.handles.get(id)).flatten().filter(|h| !models::load_over(server, h)) {
        out.push(h.path().map_or("a scene".to_string(), |p| p.path().to_string_lossy().to_string()));
    }
    for c in people.iter().filter(|c| c.counts_for_title() && !c.load_over()) {
        out.push(format!("model {}", c.key));
    }
    if roots > 0 {
        out.push(format!("{roots} scene roots"));
    }
    for (missing, name) in [(!drawn, "the title's draw"), (!song, "the song"), (!pipelines, "pipelines"), (deferred, "deferred pieces")] {
        if missing {
            out.push(name.to_string());
        }
    }
    out.join(", ")
}

#[allow(clippy::too_many_arguments)]
fn update(
    mut gate: ResMut<TitleGate>,
    idle: Res<PipelinesIdle>,
    (fonts, icons): (Option<Res<Fonts>>, Option<Res<Icons>>),
    s: Res<Simulation>,
    time: Res<Time<Real>>,
    (server, residency, music, launcher): (Res<AssetServer>, Res<models::SceneResidency>, Res<super::music::Music>, Res<Launcher>),
    (roots, people, deferred, later): (Query<&SceneRoot>, Query<&models::Character>, Query<(), With<super::presentation::Deferred>>, Query<(), With<super::zone_scene::ZoneLater>>),
    mut limit: ResMut<bevy::render::render_asset::RenderAssetBytesPerFrame>,
) {
    if !gate.held {
        return;
    }
    // ST-5: a high upload limit while the cover is up (a long frame behind a loading screen is not seen), never none (DARK_ASSET_BYTES_PER_FRAME).
    if limit.max_bytes != Some(super::DARK_ASSET_BYTES_PER_FRAME) {
        limit.max_bytes = Some(super::DARK_ASSET_BYTES_PER_FRAME);
    }
    let snap = snapshot(&server, &residency, &roots, &people).and_waiting(later.iter().count());
    let world = !s.dirty && residency.pending(&s.game.map, &|h| models::load_over(&server, h)) == 0;
    let drawn = !launcher.open || launcher.root().is_some();
    let song = music.read_over();
    let ready = fonts.is_some() && icons.is_some() && world && deferred.is_empty() && snap.pending() == 0 && drawn && song && idle.0;
    // ST-8: the bar. Things over out of things there are; people spawned later cannot move it back.
    let total = 1 + snap.scenes + snap.people + 1 + 1;
    let done = usize::from(world) + snap.scenes_over + snap.people_over + usize::from(idle.0) + usize::from(song);
    gate.shown = gate.shown.max(done as f32 / total as f32);
    let now = time.elapsed_secs_f64();
    if done > gate.best {
        gate.best = done;
        gate.last_rise = now;
    }
    // ST-6: no progress for NO_PROGRESS seconds opens the gate on what is there.
    let timed_out = now - gate.last_rise > NO_PROGRESS;
    if gate.step(ready) || timed_out {
        gate.held = false;
        gate.lifting = Some(0.);
        limit.max_bytes = Some(super::RENDER_ASSET_BYTES_PER_FRAME);
        // The measured wait, in the log, so a slow start is read from numbers (frames, milliseconds since the app started).
        eprintln!("[title] ready after {} frames, {:.0} ms{}", gate.frames, now * 1000., if timed_out { " (no progress: the cover lifts on what is there)" } else { "" });
        if timed_out {
            let what = missing(&server, &residency, &people, snap.roots - snap.roots_over, (world, drawn, song, idle.0, !deferred.is_empty()));
            note(format!("not ready at the lift: {what}"));
        }
    }
}

// ---- The window of a player's start (ST-10, BUG-09b8d42a) ---------------------------------------------------------------------
//
// A window shown when it is made stands blank (white, or the desktop behind it) for as long as the start's own work runs before the
// first frame (the Startup systems: the scenery's height files, the rooms, the models), and then shows a cover still being compiled.
// So every window is made hidden, and a player's is shown when the loading screen is whole: the cover drawn and nothing left to
// compile for `SHOW_CALM_FRAMES` frames in a row, or `SHOW_LATEST_MS` after the first frame whatever is not ready.

/// Whether the window is visible when it is made: only for a run asked to be fullscreen (`--fullscreen`). A test run's window stays
/// hidden; a player's start is shown by `show_window`.
pub fn made_visible(force_fullscreen: bool) -> bool {
    force_fullscreen
}

/// The hidden window of a player's start, waiting to be shown (`show_window`).
#[derive(Resource)]
pub struct ShowWindow {
    pending: bool,
    calm: u32,
    first_ms: Option<u128>,
    shown_ms: Option<u128>,
    asked: bool,
}

impl ShowWindow {
    /// `pending`: the window was made hidden and waits to be shown (a player's start); a test run's never is.
    pub fn new(pending: bool) -> Self {
        Self { pending, calm: 0, first_ms: None, shown_ms: None, asked: false }
    }
}

/// Frames in a row with the cover there and no pipeline waiting before the hidden window is shown.
const SHOW_CALM_FRAMES: u32 = 3;
/// Milliseconds after the first frame at which the window is shown whatever is not ready.
const SHOW_LATEST_MS: u128 = 1500;
/// Milliseconds after it is shown at which a window that has no focus asks for it, once (a window shown late may not be given it).
const ASK_FOCUS_MS: u128 = 500;

/// Whether the hidden window is shown now: the cover is there (or there is none to wait for) and nothing waits to be compiled for
/// `SHOW_CALM_FRAMES` frames in a row, or `SHOW_LATEST_MS` have passed since the first frame.
fn show_now(calm: u32, waited_ms: u128, cover_ready: bool) -> bool {
    (cover_ready && calm >= SHOW_CALM_FRAMES) || waited_ms >= SHOW_LATEST_MS
}

/// Whether a shown window that is not focused asks for focus now (once).
fn ask_focus(since_shown_ms: u128, focused: bool, asked: bool) -> bool {
    !asked && !focused && since_shown_ms >= ASK_FOCUS_MS
}

fn show_window(
    show: Option<ResMut<ShowWindow>>,
    idle: Res<PipelinesIdle>,
    gate: Option<Res<TitleGate>>,
    covers: Query<(), With<Cover>>,
    mut windows: Query<&mut Window, With<bevy::window::PrimaryWindow>>,
) {
    let Some(mut show) = show else { return };
    let now = super::gpu_watch::since_start();
    let Ok(mut window) = windows.single_mut() else { return };
    if show.pending {
        let first = *show.first_ms.get_or_insert(now);
        show.calm = if idle.0 { show.calm + 1 } else { 0 };
        // A start with no cover (the gate does not hold: `--launcher`) has none to wait for.
        let cover_ready = !covers.is_empty() || gate.is_none_or(|g| !g.held);
        if show_now(show.calm, now - first, cover_ready) {
            window.visible = true;
            show.pending = false;
            show.shown_ms = Some(now);
            note(format!("window shown at {now} ms"));
        }
    } else if let Some(at) = show.shown_ms {
        if ask_focus(now - at, window.focused, show.asked) {
            window.focused = true;
            show.asked = true;
            note(format!("window asked for focus at {now} ms"));
        }
    }
}

/// The bar fills as things become ready; after the lift the cover fades out in `fade::LIFT` seconds and goes (ST-9).
fn cover_motion(
    mut gate: ResMut<TitleGate>,
    time: Res<Time<Real>>,
    mut fill: Query<&mut Node, With<Fill>>,
    mut colours: Query<&mut BackgroundColor, Or<(With<Cover>, With<CoverPart>)>>,
    mut texts: Query<&mut TextColor, With<CoverPart>>,
    covers: Query<Entity, With<Cover>>,
    mut c: Commands,
) {
    use bevy::color::Alpha;
    if gate.held {
        for mut n in &mut fill {
            n.width = px(BAR_WIDTH * gate.shown.clamp(0., 1.));
        }
        return;
    }
    let Some(t0) = gate.lifting else { return };
    let t1 = t0 + time.delta_secs();
    gate.lifting = Some(t1);
    let alpha = cover_alpha(t1, gate.reduced);
    for mut b in &mut colours {
        b.0.set_alpha(alpha);
    }
    for mut tc in &mut texts {
        tc.0.set_alpha(alpha);
    }
    if gate.reduced || t1 >= super::fade::LIFT {
        for e in &covers {
            c.entity(e).despawn();
        }
        gate.lifting = None;
    }
}

/// What the view's files and people stand at: how many there are and how many are over (loaded, or failed: nothing waits for a file
/// that is not coming).
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub(super) struct Snap {
    pub scenes: usize,
    pub scenes_over: usize,
    pub people: usize,
    pub people_over: usize,
    pub roots: usize,
    pub roots_over: usize,
    /// Zone pieces not yet given their files (zone_scene `ZoneLater`, a few a frame): they have no scene root to be counted by yet.
    pub later: usize,
}

impl Snap {
    /// Files and people not over yet.
    pub fn pending(&self) -> usize {
        (self.scenes - self.scenes_over) + (self.people - self.people_over) + (self.roots - self.roots_over) + self.later
    }
    /// With `later` zone pieces still to be asked for: they are waited for too (BUG-5e1a7c19: the S.S. ANNE's dock was uncovered
    /// with its foam rings on the water and the sea's rocks, a neighbour zone's pieces, still to come).
    pub fn and_waiting(self, later: usize) -> Snap {
        Snap { later, ..self }
    }
    /// Everything that is over, counted: only ever grows while the same things are held.
    pub fn over(&self) -> usize {
        self.scenes_over + self.people_over + self.roots_over
    }
}

/// The files and people of the view, counted: the scene files of the drawn maps, the people and Pokemon (not the warm-up's or the look
/// report's), and every scene root in the world.
pub(super) fn snapshot(server: &AssetServer, residency: &models::SceneResidency, roots: &Query<&SceneRoot>, people: &Query<&models::Character>) -> Snap {
    let mut snap = Snap::default();
    for h in residency.now.iter().filter_map(|id| residency.handles.get(id)).flatten() {
        snap.scenes += 1;
        snap.scenes_over += usize::from(models::load_over(server, h));
    }
    for r in roots {
        snap.roots += 1;
        snap.roots_over += usize::from(models::load_over(server, &r.0));
    }
    for c in people.iter().filter(|c| c.counts_for_title()) {
        snap.people += 1;
        snap.people_over += usize::from(c.load_over());
    }
    snap
}

/// The marks of this start, kept until the log is written.
#[derive(Resource, Default)]
pub struct StartLog {
    frames: u32,
    world_at: Option<u128>,
    files_at: Option<u128>,
    pipelines_at: Option<u128>,
    /// When each scene file was seen over (milliseconds since the start), for the slowest.
    over_at: HashMap<String, u128>,
    /// The lift: its frame, and what stood then.
    lift: Option<(u32, Snap, usize)>,
    /// Frames since the lift in which a pipeline waited.
    pipelines_after: u32,
    written: bool,
    /// The "after the lift" numbers, once measured (the launcher smoke checks them).
    pub(super) outcome: Option<AfterLift>,
}

/// What the start looked like AFTER_FRAMES frames after the lift: it must be 0 files, 0 frames with a pipeline waiting, and the same
/// drawn count as at the lift ("nothing arrives after the lift").
#[derive(Clone, Copy, Debug)]
pub(super) struct AfterLift {
    /// Files and people not over at the lift.
    pub pending_at_lift: usize,
    /// Files and people that became over since the lift.
    pub files: usize,
    pub pipeline_frames: u32,
    pub drawn_then: usize,
    pub drawn_now: usize,
}

#[allow(clippy::too_many_arguments)]
fn trace(
    mut log: ResMut<StartLog>,
    gate: Res<TitleGate>,
    idle: Res<PipelinesIdle>,
    s: Res<Simulation>,
    server: Res<AssetServer>,
    residency: Res<models::SceneResidency>,
    roots: Query<&SceneRoot>,
    people: Query<&models::Character>,
    visible: Query<&ViewVisibility>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
) {
    if log.written {
        return;
    }
    let now = super::gpu_watch::since_start();
    log.frames += 1;
    if log.frames == 1 {
        let startup: Vec<String> = lock(&SPANS).iter().map(|(n, ms)| format!("{n} {ms}")).collect();
        note(format!("first frame at {now} ms (startup systems: {})", startup.join(", ")));
        let (shown, focused) = windows.single().map_or((false, false), |w| (w.visible, w.focused));
        if shown {
            note(format!("window visible at {now} ms (focused {})", if focused { "yes" } else { "no" }));
        } else {
            note(format!("window hidden at {now} ms (shown when the loading screen is whole)"));
        }
    }
    let snap = snapshot(&server, &residency, &roots, &people);
    if log.world_at.is_none() && !s.dirty {
        log.world_at = Some(now);
        note(format!("world built at {now} ms ({} maps drawn)", residency.now.len()));
    }
    for h in residency.now.iter().filter_map(|id| residency.handles.get(id)).flatten() {
        if let Some(path) = h.path().map(|p| p.path().to_string_lossy().to_string()) {
            if !log.over_at.contains_key(&path) && models::load_over(&server, h) {
                log.over_at.insert(path, now);
            }
        }
    }
    if log.files_at.is_none() && log.world_at.is_some() && snap.pending() == 0 && snap.scenes + snap.people > 0 {
        log.files_at = Some(now);
        let asked = lock(&ASKED).clone().unwrap_or_default();
        let slowest = log.over_at.iter().filter_map(|(p, over)| asked.get(p).map(|a| (p.clone(), over.saturating_sub(*a)))).max_by_key(|(_, ms)| *ms);
        let slowest = slowest.map_or(String::new(), |(p, ms)| format!("; slowest {p} {ms} ms"));
        note(format!("files over at {now} ms (scenes {} of {}, people {} of {}, scene roots {} of {}{slowest})", snap.scenes_over, snap.scenes, snap.people_over, snap.people, snap.roots_over, snap.roots));
    }
    if log.pipelines_at.is_none() && idle.0 && log.world_at.is_some() {
        log.pipelines_at = Some(now);
        note(format!("pipelines idle at {now} ms"));
    }
    let drawn = visible.iter().filter(|v| v.get()).count();
    if log.lift.is_none() && gate.open() {
        let frames = log.frames;
        log.lift = Some((frames, snap, drawn));
        note(format!("title shown at {now} ms ({frames} frames; {} files and people not over, {} things drawn)", snap.pending(), drawn));
        for line in first_frame_lines(&lock(&TIMED), &lock(&STAGES)) {
            note(line);
        }
    }
    if let Some((at, then, drawn_then)) = log.lift {
        if !idle.0 {
            log.pipelines_after += 1;
        }
        if log.frames >= at + AFTER_FRAMES {
            let files = snap.over().saturating_sub(then.over());
            note(format!("after the lift: {files} files, {} frames with a pipeline waiting, drawn {drawn_then} then {drawn}", log.pipelines_after));
            log.outcome = Some(AfterLift { pending_at_lift: then.pending(), files, pipeline_frames: log.pipelines_after, drawn_then, drawn_now: drawn });
            let lines = lock(&LINES).clone();
            firered_native_prototype::crash_log::record_start(&lines);
            log.written = true;
        }
    }
}

/// Frames after the lift that the "after the lift" line looks at (the pop-in number).
pub const AFTER_FRAMES: u32 = 120;

#[cfg(test)]
mod tests {
    use super::*;

    /// BUG-09b8d42a: a player's start makes its window hidden (only a run asked to be fullscreen is shown when it is made), and
    /// `show_window` shows it once the cover is there and nothing waits to be compiled for SHOW_CALM_FRAMES frames in a row, or
    /// SHOW_LATEST_MS after the first frame. A test run's window is never shown. A shown window with no focus asks for it once.
    #[test]
    fn a_players_window_is_made_hidden_and_shown_when_the_loading_screen_is_whole() {
        assert!(!made_visible(false), "a player's start is made hidden, not shown blank while the start's work runs");
        assert!(made_visible(true), "a run asked to be fullscreen is shown when it is made");
        fn visible(app: &mut App) -> bool {
            let world = app.world_mut();
            world.query::<&Window>().single(world).unwrap().visible
        }
        for player in [true, false] {
            let mut app = App::new();
            app.insert_resource(ShowWindow::new(player)).insert_resource(PipelinesIdle(false)).insert_resource(TitleGate::holding()).add_systems(Update, show_window);
            app.world_mut().spawn((Window { visible: made_visible(false), ..default() }, bevy::window::PrimaryWindow));
            app.world_mut().spawn(Cover);
            for _ in 0..5 {
                app.update();
            }
            assert!(!visible(&mut app), "pipelines still compile: the window stays hidden");
            app.insert_resource(PipelinesIdle(true));
            for _ in 0..SHOW_CALM_FRAMES - 1 {
                app.update();
                assert!(!visible(&mut app), "not yet SHOW_CALM_FRAMES calm frames");
            }
            app.update();
            assert_eq!(visible(&mut app), player, "a player's window is shown once the loading screen is whole; a test run's never");
        }
        assert!(!show_now(SHOW_CALM_FRAMES, 100, false), "no cover there yet");
        assert!(!show_now(SHOW_CALM_FRAMES - 1, 100, true), "a pipeline waited a frame ago");
        assert!(show_now(0, SHOW_LATEST_MS, false), "never later than SHOW_LATEST_MS after the first frame");
        assert!(ask_focus(ASK_FOCUS_MS, false, false) && !ask_focus(ASK_FOCUS_MS, false, true) && !ask_focus(ASK_FOCUS_MS, true, false) && !ask_focus(100, false, false), "focus is asked once, ASK_FOCUS_MS on, only if missing");
    }

    /// The gate opens only after CALM_FRAMES frames in a row with everything ready; a frame that is not ready starts again.
    #[test]
    fn with_reduced_motion_the_lift_is_a_cut() {
        assert!(cover_alpha(0.01, true) == 0., "gone on the first frame");
        assert!(cover_alpha(0.01, false) > 0.9 && cover_alpha(super::super::fade::LIFT, false) == 0., "else it fades out");
    }

    /// The first frame of a start behind the cover draws the cover and nothing else: the world's build (`keep_scenes`, `rebuild`)
    /// starts from the second frame. Where there is no cover the first frame builds, as before.
    #[test]
    fn behind_the_cover_the_first_frame_builds_nothing_and_the_second_does() {
        fn probe(mut ran: ResMut<Ran>, frames: Res<StartFrames>) {
            ran.0.push(frames.0);
        }
        #[derive(Resource, Default)]
        struct Ran(Vec<u32>);
        for (gate, expect) in [(TitleGate::holding(), vec![1, 2]), (TitleGate::released(), vec![0, 1, 2])] {
            let mut app = App::new();
            app.add_plugins(MinimalPlugins)
                .insert_resource(gate)
                .init_resource::<StartFrames>()
                .init_resource::<Ran>()
                .add_systems(Update, probe.run_if(world_may_start))
                .add_systems(Last, end_frame);
            for _ in 0..3 {
                app.update();
            }
            assert_eq!(app.world().resource::<Ran>().0, expect, "the frames (counted over) in which the build ran");
        }
        assert!(!may_start(true, 0) && may_start(true, 1) && may_start(false, 0));
        assert!(world_may_start_without_gate_or_count(), "a rig with neither builds at once");
    }

    /// A rig with no gate and no frame count (most test rigs) is never held back.
    fn world_may_start_without_gate_or_count() -> bool {
        let mut app = App::new();
        app.init_resource::<Flag>().add_systems(Update, (|mut f: ResMut<Flag>| f.0 += 1).run_if(world_may_start));
        app.update();
        app.world().resource::<Flag>().0 == 1
    }
    #[derive(Resource, Default)]
    struct Flag(u32);

    /// The log names every timed system of the first frames, slowest first, and the schedules' entry times.
    #[test]
    fn the_start_log_names_the_slowest_system_first() {
        let lines = first_frame_lines(&[(1, "rebuild", 29000.), (1, "keep_scenes", 12.5), (2, "hold_textures", 400.)], &[(1, "First", 3825), (1, "Update", 9000)]);
        assert_eq!(lines[0], format!("systems timed in the first {TIMED_FRAMES} frames, slowest first: rebuild 29000 ms (frame 1), hold_textures 400 ms (frame 2), keep_scenes 12 ms (frame 1)"));
        assert!(lines[1].ends_with("First 3825 (frame 1), Update 9000 (frame 1)"));
        assert!(first_frame_lines(&[], &[])[0].ends_with("none"));
    }

    #[test]
    fn the_gate_opens_after_calm_frames_in_a_row() {
        let mut g = TitleGate::holding();
        for _ in 0..CALM_FRAMES - 1 {
            assert!(!g.step(true));
        }
        assert!(!g.step(false), "a busy frame starts the count again");
        for _ in 0..CALM_FRAMES - 1 {
            assert!(!g.step(true), "the count began again");
        }
        assert!(g.step(true) && g.open());
    }

    /// The title is drawn under the cover (what is warmed is what will be shown), while the gate is held: its input and music still wait
    /// for the lift, which opens after CALM_FRAMES calm frames.
    #[test]
    fn the_title_is_drawn_under_the_cover_and_input_and_music_wait_for_the_lift() {
        use super::super::{launcher::Launcher, ui_icons::Icons, ui_tokens::Fonts};
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut app = App::new();
        let mut launcher = Launcher::default();
        let _folder = firered_native_prototype::TestPath::new(format!("fr3d-title-gate-{}", firered_native_prototype::test_run_id()));
        launcher.open_on(_folder.to_path_buf(), &world);
        app.insert_resource(launcher)
            .insert_resource(TitleGate::holding())
            .init_resource::<super::super::gamepad::Pad>()
            .add_systems(Update, super::super::launcher::draw);
        app.insert_resource(Fonts { bold: Handle::default(), medium: Handle::default() }).insert_resource(Icons::default());
        for _ in 0..4 {
            app.update();
        }
        assert!(app.world().resource::<Launcher>().root().is_some(), "the title is drawn under the cover");
        assert!(!allows(app.world().get_resource::<TitleGate>()), "no input and no music while the cover is up");
        for _ in 0..CALM_FRAMES {
            app.world_mut().resource_mut::<TitleGate>().step(true);
        }
        assert!(allows(app.world().get_resource::<TitleGate>()), "the lift lets input and the music through");
    }

    /// BUG-5e1a7c19: a zone piece not yet given its file (the sea's rocks of a neighbour zone) is among what the cover waits for.
    #[test]
    fn a_zone_piece_not_yet_asked_for_keeps_the_cover_up() {
        use super::super::zone_scene::{ZoneLater, held_back};
        let mut world = World::new();
        world.spawn(held_back());
        let mut waiting = world.query_filtered::<(), With<ZoneLater>>();
        assert_eq!(Snap::default().and_waiting(waiting.iter(&world).count()).pending(), 1);
    }

    /// The no-progress cap and the bar: a start that stops getting anything new opens after NO_PROGRESS seconds, and the bar never goes back.
    #[test]
    fn the_bar_never_goes_back_and_the_start_log_is_trimmed_to_ten() {
        let mut g = TitleGate::holding();
        g.shown = g.shown.max(0.6);
        g.shown = g.shown.max(0.4);
        assert!((g.shown - 0.6).abs() < 1e-6);
        let mut text = String::new();
        for i in 0..13 {
            text = firered_native_prototype::crash_log::start_entries(&text, &format!("t{i}"), &["[start] line".to_string()]);
        }
        assert_eq!(text.matches("==== start ====").count(), firered_native_prototype::crash_log::START_KEEP);
        assert!(text.contains("t12") && !text.contains("t2 "));
    }
}
