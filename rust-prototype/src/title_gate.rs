//! The title screen shows only when it is ready (the owner, 0.17.0: sky behind menu pills with no words, empty bars, and the
//! music already playing).
//!
//! The cause is an ordering fault, not only a slow PC: the launcher was drawn on the first frame it could, and the music
//! started on the first frame of the world, but what the first full frame needs is not there yet. Bevy compiles each kind of
//! UI drawing (text, pictures, gradients, shadows) the first time it is drawn, over several frames, and the world behind the
//! title is built on the first frames too. A slow disk or a busy CPU (builders running) only makes the gap long enough to see.
//!
//! The rule, in one place: the title (its draw, and the music) waits for `TitleGate`, which opens when the fonts and icons
//! exist, the world behind the title is built, and the render side has no pipeline left to compile, for `CALM_FRAMES` frames in
//! a row. Until then a plain veil covers the window. It never waits for ever: after `LONGEST` seconds it opens.

use bevy::prelude::*;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Instant;

use super::{models, ui_icons::Icons, ui_tokens::Fonts, Simulation};

// ---- The start's own times (design/LAUNCHER-STARTUP-whole-fix.md, ST-11) ------------------------------------------------------

/// The lines of this start, each "[start] ...", written to standard error as they come and to `startup-log.txt` at the lift.
static LINES: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// Time spent in named parts of the start before the first frame (name, milliseconds), summed.
static SPANS: Mutex<Vec<(&'static str, u128)>> = Mutex::new(Vec::new());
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
pub const CALM_FRAMES: u32 = 3;
/// The longest the title waits (seconds): a pipeline that never reports ready cannot hold the game.
pub const LONGEST: f64 = 10.;

#[derive(Resource)]
pub struct TitleGate {
    held: bool,
    calm: u32,
    frames: u32,
}

impl TitleGate {
    /// A player's start: the title waits until it is ready.
    pub fn holding() -> Self {
        Self { held: true, calm: 0, frames: 0 }
    }
    /// A run with no wait (test runs and captures: nothing is shown to a player).
    pub fn released() -> Self {
        Self { held: false, calm: 0, frames: 0 }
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
    /// Opens at once (the longest wait ran out).
    fn force(&mut self) {
        self.held = false;
    }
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
        app.init_resource::<StartLog>().add_systems(PreStartup, || note(format!("app built at {} ms", super::gpu_watch::since_start()))).add_systems(Update, trace.after(super::presentation::rebuild));
        if self.0 {
            app.add_systems(Startup, cover).add_systems(Update, update.after(super::presentation::rebuild));
        }
    }
}

fn report_pipelines(mut main: ResMut<bevy::render::MainWorld>, pipelines: Res<bevy::render::render_resource::PipelineCache>) {
    if let Some(mut idle) = main.get_resource_mut::<PipelinesIdle>() {
        idle.0 = pipelines.waiting_pipelines().count() == 0;
    }
}

/// The veil: a plain full-window colour, over everything, with no words (nothing it needs can be missing).
#[derive(Component)]
struct Veil;

fn cover(mut c: Commands) {
    c.spawn((
        Veil,
        Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), ..default() },
        BackgroundColor(Color::srgb(0.05, 0.06, 0.09)),
        GlobalZIndex(i32::MAX),
    ));
}

fn update(
    mut gate: ResMut<TitleGate>,
    idle: Res<PipelinesIdle>,
    fonts: Option<Res<Fonts>>,
    icons: Option<Res<Icons>>,
    s: Res<Simulation>,
    time: Res<Time<Real>>,
    veil: Query<Entity, With<Veil>>,
    mut c: Commands,
) {
    if !gate.held {
        return;
    }
    let ready = fonts.is_some() && icons.is_some() && !s.dirty && idle.0;
    let timed_out = time.elapsed_secs_f64() > LONGEST;
    if timed_out {
        gate.force();
    }
    if gate.step(ready) || timed_out {
        // The measured wait, in the log, so a slow start is read from numbers (frames, milliseconds since the app started).
        eprintln!("[title] ready after {} frames, {:.0} ms{}", gate.frames, time.elapsed_secs_f64() * 1000., if timed_out { " (the longest wait ran out)" } else { "" });
        for e in &veil {
            c.entity(e).despawn();
        }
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
}

impl Snap {
    /// Files and people not over yet.
    pub fn pending(&self) -> usize {
        (self.scenes - self.scenes_over) + (self.people - self.people_over) + (self.roots - self.roots_over)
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
        let focused = windows.single().is_ok_and(|w| w.focused);
        note(format!("window visible at {now} ms (focused {})", if focused { "yes" } else { "no" }));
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
    }
    if let Some((at, then, drawn_then)) = log.lift {
        if !idle.0 {
            log.pipelines_after += 1;
        }
        if log.frames >= at + AFTER_FRAMES {
            let files = snap.over().saturating_sub(then.over());
            note(format!("after the lift: {files} files, {} frames with a pipeline waiting, drawn {drawn_then} then {drawn}", log.pipelines_after));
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

    /// The gate opens only after CALM_FRAMES frames in a row with everything ready; a frame that is not ready starts again.
    #[test]
    fn the_gate_opens_after_calm_frames_in_a_row() {
        let mut g = TitleGate::holding();
        assert!(!g.step(true) && !g.step(true));
        assert!(!g.step(false), "a busy frame starts the count again");
        assert!(!g.step(true) && !g.step(true));
        assert!(g.step(true) && g.open());
    }

    /// The title draws no frame before its text is ready, and the music does not start before that frame: through the
    /// launcher's own draw, with a gate held, then opened.
    #[test]
    fn the_title_draws_nothing_and_no_music_plays_before_it_is_ready() {
        use super::super::{launcher::Launcher, ui_icons::Icons, ui_tokens::Fonts};
        let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
        let mut app = App::new();
        let mut launcher = Launcher::default();
        launcher.open_on(std::env::temp_dir().join(format!("fr3d-title-gate-{}", std::process::id())), &world);
        app.insert_resource(launcher)
            .insert_resource(TitleGate::holding())
            .init_resource::<super::super::gamepad::Pad>()
            .add_systems(Update, super::super::launcher::draw);
        // The fonts and icons are there, but the gate is held: nothing of the title is drawn, and no music may start.
        app.insert_resource(Fonts { bold: Handle::default(), medium: Handle::default() }).insert_resource(Icons::default());
        for _ in 0..4 {
            app.update();
        }
        assert!(app.world().resource::<Launcher>().root().is_none(), "the title was drawn before it was ready");
        assert!(!allows(app.world().get_resource::<TitleGate>()), "the music may not start before the first full frame");
        // Ready for CALM_FRAMES frames: the gate opens, the next frame draws the title, and the music may start with it.
        for _ in 0..CALM_FRAMES {
            app.world_mut().resource_mut::<TitleGate>().step(true);
        }
        assert!(allows(app.world().get_resource::<TitleGate>()));
        app.update();
        assert!(app.world().resource::<Launcher>().root().is_some(), "the title is drawn once the gate is open");
    }
}
