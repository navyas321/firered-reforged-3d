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

use super::{ui_icons::Icons, ui_tokens::Fonts, Simulation};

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
