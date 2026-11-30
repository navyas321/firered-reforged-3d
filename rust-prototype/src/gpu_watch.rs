//! BL-3081: the graphics device lost in the first second of a start (on this PC: nvlddmkm 13 "SKEDCHECK05_LOCAL_
//! MEMORY_TOTAL_SIZE failed" in the same second, under load). wgpu tells nobody of a lost device and its default
//! handler for an uncaptured error panics with the message only (Bevy sets neither): here both are written down
//! first, with their kind and the milliseconds since the game started.
//!
//! D-216, what a loss does:
//! - in the first ten seconds of a player's game (nothing played, nothing unsaved): the game ends at once without
//!   panic text and starts itself again, once, with the same arguments and a marker on its command line;
//! - a game that carries the marker and loses the device again ends with the plain line and starts nothing;
//! - a test run or a game in a hidden window never starts anything: it ends at once with the plain line and exit
//!   code 3, which the runner reads;
//! - a loss later in play ends as it always has (a restart could hide unsaved progress).
use bevy::prelude::*;
use bevy::render::renderer::RenderDevice;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

/// The marker a restarted game carries.
pub const MARKER: &str = "--restarted-after-device-loss";
/// The hidden test switch: fire the lost-device path at this many milliseconds after start (a test flag).
pub const FORCE: &str = "--force-device-loss-at-ms";
/// Losses later than this are not restarted.
const EARLY_MS: u128 = 10_000;
/// The exit code of a game ended by a lost device.
pub const EXIT_LOST: i32 = 3;

struct Start {
    at: Instant,
    args: Vec<String>,
    test_or_hidden: bool,
    restarted: bool,
}
static START: OnceLock<Start> = OnceLock::new();
/// Set once a loss is being handled: other threads' panics stay quiet while this one ends the game.
static ENDING: AtomicBool = AtomicBool::new(false);

/// Marks the game's start, first thing in main: its arguments (without the program), whether it is a test run
/// (main's `test_run`), and whether its window was started hidden.
pub fn mark_start(args: &[String], test: bool) {
    let args: Vec<String> = args.iter().skip(1).cloned().collect();
    let restarted = args.iter().any(|a| a == MARKER);
    let _ = START.set(Start { at: Instant::now(), args, test_or_hidden: test || started_hidden(), restarted });
}

fn since_start() -> u128 {
    START.get().map_or(0, |s| s.at.elapsed().as_millis())
}

/// What a lost device does (D-216).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnLoss {
    /// A player's game in its first seconds: end and start again, once.
    Restart,
    /// A test run or a hidden window: end, start nothing.
    EndTest,
    /// Already restarted once: end, start nothing.
    EndAgain,
    /// Later in play: as it always was (the errors that follow end the game).
    AsBefore,
}

/// The decision as a pure function: the milliseconds since start, whether this game is a restart, whether it is
/// a test run or hidden.
pub fn decide(ms: u128, restarted: bool, test_or_hidden: bool) -> OnLoss {
    if ms > EARLY_MS {
        OnLoss::AsBefore
    } else if test_or_hidden {
        OnLoss::EndTest
    } else if restarted {
        OnLoss::EndAgain
    } else {
        OnLoss::Restart
    }
}

/// Whether another thread is ending the game for a lost device (main's panic hook stays quiet then).
pub fn ending() -> bool {
    ENDING.load(Ordering::SeqCst)
}

/// A lost device (or the test switch): log it, then do what `decide` says.
fn on_loss(reason: &str, forced: bool) {
    let ms = since_start();
    eprintln!("[gpu] device lost at {ms} ms: {reason}");
    let Some(start) = START.get() else { return };
    let decision = decide(ms, start.restarted, start.test_or_hidden);
    let exe = std::env::current_exe().ok();
    let mut again = start.args.clone();
    again.push(MARKER.into());
    if forced {
        // The test switch shows the command line a player's game would start.
        eprintln!("BL-3081: would start: {} {}", exe.as_ref().map_or(String::new(), |e| e.display().to_string()), again.join(" "));
    }
    match decision {
        OnLoss::AsBefore => {}
        OnLoss::EndTest => end(&format!("BL-3081: device lost at {ms} ms; ended, nothing restarted (test run)")),
        OnLoss::EndAgain => end(&format!("BL-3081: device lost at {ms} ms; ended (already restarted once)")),
        OnLoss::Restart => {
            ENDING.store(true, Ordering::SeqCst);
            eprintln!("BL-3081: device lost at {ms} ms; restarting once");
            if let Some(exe) = exe {
                let _ = std::process::Command::new(exe).args(&again).spawn();
            }
            // This one ends now, before the new one has a window.
            std::process::exit(EXIT_LOST);
        }
    }
}

fn end(line: &str) {
    ENDING.store(true, Ordering::SeqCst);
    eprintln!("{line}");
    std::process::exit(EXIT_LOST);
}

/// Startup: our handlers on the render device.
pub fn watch(device: Option<Res<RenderDevice>>) {
    let Some(device) = device else { return };
    let device = device.wgpu_device();
    device.set_device_lost_callback(|reason, message| on_loss(&format!("{reason:?}: {message}"), false));
    device.on_uncaptured_error(Box::new(|error| {
        // wgpu::Error's variant (OutOfMemory, Validation, Internal) is the first word of its Debug form.
        let debug = format!("{error:?}");
        let kind = debug.split([' ', '{', '(']).next().unwrap_or("?");
        eprintln!("[gpu] first uncaptured error at {} ms ({kind}): {error}", since_start());
        // In the first seconds the loss callback may be about to end the game: give it a moment.
        if since_start() <= EARLY_MS {
            std::thread::sleep(std::time::Duration::from_millis(300));
            if ending() {
                loop {
                    std::thread::park();
                }
            }
        }
        // As wgpu's default handler does: an uncaptured error is fatal.
        panic!("wgpu error: {error}");
    }));
}

/// The hidden measurement switch of BL-3081's arm C: GPU preprocessing stays on, but every camera draws without
/// indirect draws (`NoIndirectDrawing`, bevy_render view/mod.rs 722: GpuPreprocessingMode::PreprocessingOnly, no
/// GPU culling), to see whether the fault needs the culling pass or the whole preprocessing pass.
pub const NO_INDIRECT: &str = "--no-indirect-drawing";
/// PostUpdate, with NO_INDIRECT only: each new camera gets NoIndirectDrawing before its first extraction.
pub fn no_indirect_drawing(mut commands: Commands, cameras: Query<Entity, Added<Camera>>) {
    for camera in &cameras {
        commands.entity(camera).insert(bevy::render::view::NoIndirectDrawing);
    }
}

/// The hidden measurement switch `--log-pipelines` (BL-3081): one error-output line per compute pipeline when the
/// pipeline cache first holds it ("queued") and when its GPU object exists ("made"), with the milliseconds since
/// start, its index and label. A lead names a driver fault where a second compute pipeline makes a dispatch of the
/// first lose the device; this counts how many there are and when, in every arm.
pub const LOG_PIPELINES: &str = "--log-pipelines";
pub struct PipelineLog;
impl Plugin for PipelineLog {
    fn build(&self, app: &mut App) {
        if !std::env::args().any(|a| a == LOG_PIPELINES) {
            return;
        }
        if let Some(render) = app.get_sub_app_mut(bevy::render::RenderApp) {
            render.add_systems(bevy::render::Render, log_compute_pipelines);
        }
    }
}
fn log_compute_pipelines(cache: Res<bevy::render::render_resource::PipelineCache>, mut seen: Local<Vec<u8>>) {
    use bevy::render::render_resource::{CachedPipelineState, PipelineDescriptor};
    for (i, pipeline) in cache.pipelines().enumerate() {
        let PipelineDescriptor::ComputePipelineDescriptor(descriptor) = &pipeline.descriptor else { continue };
        if seen.len() <= i {
            seen.resize(i + 1, 0);
        }
        let made = matches!(pipeline.state, CachedPipelineState::Ok(_));
        let label = descriptor.label.as_deref().unwrap_or("?");
        if seen[i] == 0 {
            seen[i] = 1;
            eprintln!("[gpu] compute pipeline {i} queued at {} ms: {label}", since_start());
        }
        if seen[i] == 1 && made {
            seen[i] = 2;
            eprintln!("[gpu] compute pipeline {i} made at {} ms: {label}", since_start());
        }
        if let CachedPipelineState::Err(e) = &pipeline.state {
            if seen[i] != 3 {
                seen[i] = 3;
                eprintln!("[gpu] compute pipeline {i} failed at {} ms: {label}: {e}", since_start());
            }
        }
    }
}

/// The hidden test switch (`--force-device-loss-at-ms N`): fires the lost-device path once at N ms.
pub fn force(args: Res<Forced>) {
    if let Some(at) = args.0 {
        if since_start() >= at && !ending() {
            on_loss("forced by --force-device-loss-at-ms", true);
        }
    }
}
/// The moment the test switch fires, if given.
#[derive(Resource, Default)]
pub struct Forced(pub Option<u128>);

/// Whether the game was started with its window hidden (STARTUPINFO's SW_HIDE, as the test runner starts it).
#[cfg(windows)]
fn started_hidden() -> bool {
    #[repr(C)]
    struct StartupInfoW {
        cb: u32,
        reserved: *mut u16,
        desktop: *mut u16,
        title: *mut u16,
        x: u32,
        y: u32,
        x_size: u32,
        y_size: u32,
        x_count_chars: u32,
        y_count_chars: u32,
        fill_attribute: u32,
        flags: u32,
        show_window: u16,
        reserved2_size: u16,
        reserved2: *mut u8,
        std_input: *mut std::ffi::c_void,
        std_output: *mut std::ffi::c_void,
        std_error: *mut std::ffi::c_void,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetStartupInfoW(info: *mut StartupInfoW);
    }
    // SAFETY: GetStartupInfoW fills a caller-owned STARTUPINFOW; every field is plain data or a pointer we never read.
    let mut info: StartupInfoW = unsafe { std::mem::zeroed() };
    info.cb = std::mem::size_of::<StartupInfoW>() as u32;
    unsafe { GetStartupInfoW(&mut info) };
    const STARTF_USESHOWWINDOW: u32 = 1;
    const SW_HIDE: u16 = 0;
    info.flags & STARTF_USESHOWWINDOW != 0 && info.show_window == SW_HIDE
}
#[cfg(not(windows))]
fn started_hidden() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    /// D-216: only in the first ten seconds, once, never in a test run or hidden.
    #[test]
    fn a_lost_device_is_restarted_once_early_and_never_in_a_test() {
        assert_eq!(decide(1_330, false, false), OnLoss::Restart);
        assert_eq!(decide(1_330, true, false), OnLoss::EndAgain);
        assert_eq!(decide(1_330, false, true), OnLoss::EndTest);
        assert_eq!(decide(1_330, true, true), OnLoss::EndTest);
        assert_eq!(decide(10_000, false, false), OnLoss::Restart);
        assert_eq!(decide(10_001, false, false), OnLoss::AsBefore);
        assert_eq!(decide(60_000, false, true), OnLoss::AsBefore);
    }
}
