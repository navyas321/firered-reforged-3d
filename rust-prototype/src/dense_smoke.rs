//! `--dense-smoke <dir>` (0.11.0 L7, ML-9), hidden and silent: the frame-time counts of the dense particles and a still of
//! each kind. A wild battle against Pidgey on the battle stage (the player's Pokémon and the foe: two models), the menu
//! up; then, in turn,
//! 1. the row DENSE PARTICLES off: five seconds of frames (nothing is emitted: `spawn_dense` answers None),
//! 2. the row on: four emitters of each kind (fire, smoke, spray, sparks: sixteen, or `--dense-emitters N`), alternately on the two models; a
//!    second to let the library build its pipelines (its own mean and worst), then five seconds of frames,
//! 3. one emitter of each kind alone, a second to fill, and a still of the scene (`dense-<kind>.png` in `<dir>`).
//! The battle is really going: the hidden run presses A through the opening's text pages as a player does and the counts begin
//! once the menu is up, the models on the stage. The row is on from the start of the run (the battle's opening draws the
//! warm-up, dense::warm_up), off for the plain run, on again for the emitters.
//! The result (`dense-smoke-result.json`, next to the exe, with the build's stamp): mean, 95th percentile and worst frame
//! time of each segment in milliseconds, the difference, and the default the counts allow (on only if no frame costs more
//! than 8 ms over the plain run). Pictures stay local: never committed.
use super::dense::{self, Dense, DenseKind, DenseSpec};
use super::{Simulation, battle_director, battle_screen, display, field_screen, models, persistence};
use bevy::prelude::*;
use bevy::render::renderer::RenderAdapterInfo;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use bevy_hanabi::ParticleEffect;
use firered_native_prototype::Cell;
use std::path::PathBuf;

/// `--dense-emitters N` (O4, MO-29, MO-35): how many emitters the run puts up at once, four kinds in turn (default 16); tools/move_dense_measure.py
/// runs the smoke at several counts and prints the table the default is chosen from.
fn emitters() -> usize {
    let args: Vec<String> = std::env::args().collect();
    args.iter().position(|a| a == "--dense-emitters").and_then(|i| args.get(i + 1)).and_then(|v| v.parse().ok()).filter(|n| (1..=256).contains(n)).unwrap_or(16)
}

const SEGMENT: f32 = 5.0;
const WARM: f32 = 1.0;
const KINDS: [(DenseKind, &str); 4] = [(DenseKind::Fire, "fire"), (DenseKind::Smoke, "smoke"), (DenseKind::Spray, "spray"), (DenseKind::Sparks, "sparks")];
/// The most a frame may cost over the plain run for dense particles to be on by default (milliseconds).
const BUDGET_MS: f32 = 8.;

#[derive(Clone, Copy, Debug, PartialEq, Default)]
enum Stage {
    #[default]
    Starter,
    Battle,
    Off,
    EnableOn,
    OnWarm,
    On,
    /// The plain run again after the dense one (a cut look: the emitters are gone): the machine's own noise in the same minutes.
    OffAfter,
    Stills,
    Done,
}

#[derive(Resource, Default)]
pub(super) struct DenseSmoke {
    dir: Option<PathBuf>,
    result: PathBuf,
    stage: Stage,
    sub: u8,
    since: f32,
    /// The frames in which nothing was loading: `frames` counts these only (smoke_clock.rs, D-946).
    clock: super::smoke_clock::Frames,
    frames: u32,
    /// The wait the run is in, named once to the log when it starts (a true hang is the runner's to end, and its log says what it waited for).
    waiting: String,
    ms: Vec<f32>,
    off: Option<serde_json::Value>,
    warm: Option<serde_json::Value>,
    on: Option<serde_json::Value>,
    emitters: Vec<Entity>,
    index: usize,
    pictures: Vec<String>,
    notes: Vec<String>,
    /// The worst frame in the first second of each still's emitter (a spec the library has not built yet, at rate times two).
    still_worst: Vec<f32>,
    still_peak: f32,
    /// (mean, worst) of the plain and the dense run, milliseconds.
    plain: (f32, f32),
    off_after: Option<serde_json::Value>,
    plain_after: (f32, f32),
    dense: (f32, f32),
    /// The same for the first second after the emitters started.
    warm_m: (f32, f32),
    warm_worst_at_ms: f32,
    warm_worst_frame: usize,
    menu_up: bool,
}

impl DenseSmoke {
    pub fn new(dir: Option<PathBuf>, result: PathBuf) -> Self {
        Self { dir, result, ..default() }
    }
    fn next(&mut self, stage: Stage) {
        self.stage = stage;
        self.sub = 0;
        self.since = 0.;
        self.ms.clear();
        self.waiting.clear();
    }
    /// The run waits for `what` (its work's own done signal): named once when the wait starts.
    fn wait_for(&mut self, what: &str) {
        if self.waiting != what {
            eprintln!("[smoke] waiting for {what}");
            self.waiting = what.to_string();
        }
    }
    /// A failure with its name: the run ends here and the result says what failed.
    fn fail(&mut self, what: String) {
        self.notes.push(what);
        self.next(Stage::Done);
    }
}

/// Mean, 95th percentile and worst of the frame times in `ms`, as JSON, and (mean, worst).
fn stats(ms: &[f32]) -> (serde_json::Value, (f32, f32)) {
    let mut v = ms.to_vec();
    v.sort_by(f32::total_cmp);
    let n = v.len().max(1) as f32;
    let mean = v.iter().sum::<f32>() / n;
    let p95 = v.get(((v.len() as f32 - 1.).max(0.) * 0.95).round() as usize).copied().unwrap_or(0.);
    let worst = v.last().copied().unwrap_or(0.);
    (serde_json::json!({"frames": v.len(), "mean_ms": mean, "p95_ms": p95, "worst_ms": worst}), (mean, worst))
}

/// Plays the keys and the stages (PreUpdate, after the controller translation).
#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
    mut c: Commands,
    mut smoke: ResMut<DenseSmoke>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut s: ResMut<Simulation>,
    mut session: ResMut<persistence::Session>,
    mut field: ResMut<field_screen::Field>,
    mut battle: ResMut<battle_screen::Screen>,
    (director, target, time, mut prefs): (Res<battle_director::Director>, Res<display::SceneTarget>, Res<Time<Real>>, ResMut<super::Preferences>),
    mut dense: Dense,
    models_q: Query<(Entity, &models::Character)>,
    (mut exit, effects, info): (MessageWriter<AppExit>, Query<Entity, With<ParticleEffect>>, Option<Res<RenderAdapterInfo>>),
    loading: super::smoke_clock::Loading,
) {
    let smoke = &mut *smoke;
    let Some(dir) = smoke.dir.clone() else { return };
    if smoke.stage == Stage::Done {
        return;
    }
    // The frame counts and the measured seconds are the game's own: a frame with scene files or people still loading is not one (the load's done
    // or failed signal is the title cover's own, smoke_clock.rs, D-946).
    if !smoke.clock.counts(loading.pending(), "scene files and people") {
        return;
    }
    smoke.frames = smoke.clock.counted;
    let dt = time.delta_secs();
    smoke.since += dt;
    for k in [KeyCode::Digit1, KeyCode::Digit5, KeyCode::Space] {
        keys.release(k);
    }
    match smoke.stage {
        Stage::Starter => {
            if session.state.party.is_empty() {
                smoke.wait_for("the first Pokemon to be chosen (the opening's key presses)");
                if smoke.frames > 10 {
                    keys.press(KeyCode::Digit1);
                }
                return;
            }
            std::fs::create_dir_all(&dir).ok();
            s.place("route1", Cell(11, 6), Some(Cell(11, 5)));
            smoke.next(Stage::Battle);
        }
        // A wild Pidgey, the same each run; the menu up and the two models loaded.
        Stage::Battle => match smoke.sub {
            // The placement is built (`dirty` is the simulation's own "not yet drawn" flag) and the stage is at rest.
            0 if s.dirty || battle.active || !director.player.idle_or_done() => smoke.wait_for("the placed map to be built and the stage to be at rest"),
            0 => {
                if let Err(e) = field_screen::begin_wild_battle("PIDGEY", 5, 0, &mut field, &mut s, &mut session, &mut battle) {
                    smoke.fail(format!("the battle did not start: {e}"));
                    finish(smoke, dense.usable(), info.as_deref(), &mut exit);
                    return;
                }
                smoke.sub = 1;
                smoke.since = 0.;
            }
            // The wild battle's text pages wait for A (Space or Enter) as for a player; its menu comes up after them. Done: the menu is up.
            // Failed: the battle is over before its menu came up (named).
            1 if !director.choosing() => {
                if !battle.active {
                    smoke.fail("the battle ended before its menu came up".into());
                    finish(smoke, dense.usable(), info.as_deref(), &mut exit);
                    return;
                }
                smoke.wait_for("the battle's menu (A is pressed through its text pages)");
                if smoke.frames % 15 == 0 {
                    keys.press(KeyCode::Space);
                }
            }
            // The two models are on the stage (no failed signal exists for a model that never comes: the runner ends it, and the log names it).
            1 if models_q.iter().filter(|(_, m)| m.is_battle(0) || m.is_battle(1)).count() < 2 => smoke.wait_for("the two battle models on the stage"),
            1 => {
                smoke.menu_up = true;
                smoke.next(Stage::Off);
            }
            _ => {}
        },
        // The row off: the plain run.
        Stage::Off => {
            // The row is on from the start (the battle's opening drew the warm-up); it goes off for the plain run.
            if smoke.sub == 0 {
                prefs.dense_particles = false;
                smoke.sub = 1;
                smoke.since = 0.;
                return;
            }
            // A moment for the warm-up's own emitters to go and the menu's models to settle.
            if smoke.since < 2.0 {
                return;
            }
            smoke.ms.push(dt * 1000.);
            if smoke.since >= 2.0 + SEGMENT {
                let (j, m) = stats(&smoke.ms);
                smoke.off = Some(j);
                smoke.plain = m;
                if !dense.usable() {
                    smoke.notes.push("this GPU cannot run the library: spawn_dense answers None, the dense segments are skipped".into());
                    smoke.next(Stage::Stills);
                } else {
                    smoke.next(Stage::EnableOn);
                }
            }
        }
        // Row on; four emitters of each kind, alternately on the two models.
        Stage::EnableOn => match smoke.sub {
            0 => {
                // dense::follow_option (Update) carries the row to the setting before the next PreUpdate.
                prefs.dense_particles = true;
                smoke.sub = 1;
            }
            _ => {
                let mut spots: Vec<Entity> = models_q.iter().filter(|(_, m)| m.is_battle(0) || m.is_battle(1)).map(|(e, _)| e).collect();
                spots.sort();
                if spots.is_empty() {
                    smoke.notes.push("no model to attach the emitters to".into());
                    smoke.next(Stage::Stills);
                    return;
                }
                for i in 0..emitters() {
                    let (kind, _) = KINDS[i % 4];
                    let mut spec = DenseSpec::of(kind);
                    spec.offset = Vec3::new((i / 8) as f32 * 0.15 - 0.1, 0.35 + (i / 4 % 2) as f32 * 0.25, 0.);
                    match dense.spawn(&mut c, &spec, spots[i % spots.len()]) {
                        Some(e) => smoke.emitters.push(e),
                        None => smoke.notes.push(format!("emitter {i}: spawn_dense answered None with the row on")),
                    }
                }
                smoke.next(Stage::OnWarm);
            }
        },
        // A second for the library to make its pipelines, kept apart; then the counted five seconds.
        Stage::OnWarm => {
            smoke.ms.push(dt * 1000.);
            if smoke.since >= WARM {
                let (j, m) = stats(&smoke.ms);
                // Where in the first second the worst frame fell (a stall at the first frames is the emitters' own making; later, the library's).
                let worst_at = smoke.ms.iter().position(|v| *v == m.1).unwrap_or(0);
                smoke.warm_worst_at_ms = smoke.ms[..worst_at].iter().sum::<f32>();
                smoke.warm_worst_frame = worst_at;
                smoke.warm = Some(j);
                smoke.warm_m = m;
                smoke.next(Stage::On);
            }
        }
        Stage::On => {
            smoke.ms.push(dt * 1000.);
            if smoke.since >= SEGMENT {
                let (j, m) = stats(&smoke.ms);
                smoke.on = Some(j);
                smoke.dense = m;
                let seen = effects.iter().count();
                if seen != smoke.emitters.len() {
                    smoke.notes.push(format!("{} emitters spawned, {seen} in the world at the end", smoke.emitters.len()));
                }
                // The look is cut: the emitters go at once (dense::cut_dense).
                for e in smoke.emitters.drain(..) {
                    dense::cut_dense(&mut c, e);
                }
                smoke.next(Stage::OffAfter);
            }
        }
        Stage::OffAfter => {
            smoke.ms.push(dt * 1000.);
            if smoke.since >= SEGMENT {
                let (j, m) = stats(&smoke.ms);
                smoke.off_after = Some(j);
                smoke.plain_after = m;
                smoke.next(Stage::Stills);
            }
        }
        // One emitter of each kind alone on the foe, a second to fill, a still.
        Stage::Stills => {
            let Some((kind, name)) = KINDS.get(smoke.index).copied() else {
                smoke.next(Stage::Done);
                finish(smoke, dense.usable(), info.as_deref(), &mut exit);
                return;
            };
            match smoke.sub {
                0 => {
                    if !dense.usable() {
                        smoke.index = KINDS.len();
                        return;
                    }
                    let foe = models_q.iter().find(|(_, m)| m.is_battle(1)).map(|(e, _)| e);
                    let Some(foe) = foe else {
                        smoke.notes.push(format!("{name}: no foe model for the still"));
                        smoke.index += 1;
                        return;
                    };
                    let mut spec = DenseSpec::of(kind);
                    spec.offset = Vec3::new(0., 0.35, 0.);
                    spec.rate *= 2.;
                    if let Some(e) = dense.spawn(&mut c, &spec, foe) {
                        smoke.emitters.push(e);
                    }
                    smoke.sub = 1;
                    smoke.since = 0.;
                }
                1 if smoke.since <= 1.0 => smoke.still_peak = smoke.still_peak.max(dt * 1000.),
                1 if smoke.since > 1.6 => {
                    smoke.still_worst.push(std::mem::take(&mut smoke.still_peak));
                    let file = format!("dense-{name}.png");
                    crate::flat_check::shoot_image(&mut c, target.0.clone(), dir.join(&file));
                    smoke.pictures.push(file);
                    smoke.sub = 2;
                    smoke.since = 0.;
                }
                // The picture is saved (flat_check ends the run, naming the picture, when its write fails).
                2 if !smoke.pictures.last().is_some_and(|f| crate::flat_check::captured(&dir.join(f))) => smoke.wait_for("the still's picture to be saved"),
                2 => {
                    smoke.waiting.clear();
                    for e in smoke.emitters.drain(..) {
                        c.entity(e).despawn();
                    }
                    smoke.index += 1;
                    smoke.sub = 0;
                    smoke.since = 0.;
                }
                _ => {}
            }
        }
        Stage::Done => {}
    }
}

/// Writes the result and ends the run (after a moment for the last picture to be saved).
fn finish(smoke: &mut DenseSmoke, usable: bool, info: Option<&RenderAdapterInfo>, exit: &mut MessageWriter<AppExit>) {
    let measured = smoke.off.is_some() && (smoke.on.is_some() || !usable);
    // The plain run is measured before and after the dense one, and the dense run is held against the worse of the two: the
    // machine is shared (other builds, imports and games run on it), and its own noise in those minutes is not dense's cost.
    let (pm, pw) = (smoke.plain.0.max(smoke.plain_after.0), smoke.plain.1.max(smoke.plain_after.1));
    let (dm, dw) = smoke.dense;
    // On by default only if no frame costs more than the budget over the plain run: the worst frame of the dense run (its first
    // second, when the library builds what it needs, and the five counted seconds) against the plain run's worst, and the mean
    // frame no more than a millisecond over the plain mean (a mean that moved would be a cost on every frame).
    let worst_dense = dw.max(smoke.warm_m.1);
    let over_worst = worst_dense - pw;
    let over_mean = dm - pm;
    let first_over = smoke.warm_m.1 - pw;
    let steady_over = dw - pw;
    // THE CHECK (0.11.0 L7, ML-9): no frame of the first second after the emitters start, nor of the five seconds after it, costs
    // more than 8 ms over the row-off run's worst, and the mean frame no more than a millisecond over its mean. The run FAILS
    // when it does not hold; DENSE_DEFAULT is on only after two runs in a row pass.
    let rule_holds = !usable || (smoke.on.is_some() && first_over <= BUDGET_MS && steady_over <= BUDGET_MS && over_mean <= 1.0);
    if !rule_holds {
        smoke.notes.push(format!("THE 8 ms RULE FAILS: first second {first_over:.1} ms over the plain run's worst, the five seconds after {steady_over:.1}, mean {over_mean:.2}"));
    }
    let allows = usable && rule_holds;
    let json = serde_json::json!({
        "passed": measured && rule_holds && smoke.notes.iter().all(|n| !n.contains("answered None") && !n.contains("fewer than two") && !n.contains("no model")),
        "usable": usable,
        "gpu": info.map(|i| i.name.clone()),
        "emitters": emitters(),
        "off": smoke.off,
        "off_after": smoke.off_after,
        "on_warmup_second": smoke.warm,
        "on": smoke.on,
        "mean_over_plain_ms": over_mean,
        "worst_dense_over_plain_worst_ms": over_worst,
        "worst_dense_over_plain_mean_ms": worst_dense - pm,
        "menu_up": smoke.menu_up,
        "budget_ms": BUDGET_MS,
        "allows_default_on": allows,
        "first_second_over_plain_worst_ms": first_over,
        "steady_over_plain_worst_ms": steady_over,
        "rule_holds": rule_holds,
        "first_second_worst_frame_number": smoke.warm_worst_frame,
        "first_second_worst_frame_at_ms": smoke.warm_worst_at_ms,
        "default_in_code": dense::DENSE_DEFAULT,
        "first_second_of_a_new_spec_worst_ms": smoke.still_worst,
        "pictures": smoke.pictures,
        "notes": smoke.notes,
    });
    let _ = super::smoke_report::write(&smoke.result, serde_json::to_string_pretty(&json).unwrap_or_default());
    println!("dense smoke: {}", serde_json::to_string(&json).unwrap_or_default());
    exit.write(AppExit::Success);
}
