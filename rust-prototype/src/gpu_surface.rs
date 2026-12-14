//! The game survives a busy or lost GPU surface (0.18.0, BL-3081, BL-3086; the rules are `surface_guard`'s).
//!
//! Bevy 0.17's `prepare_windows` panics when the swap chain texture cannot be got for any reason but a window that changed (a busy GPU's
//! `Timeout`, a `Lost` surface, whatever else wgpu says): the game ends with a panic text. Here Bevy's own system is switched off and this one
//! runs it inside a guard instead: a panic of the acquire is named (`fault_of_message`), and the frame configures the surface again, draws
//! nothing and tries on the next frame, or (no memory, or a minute of frames with no texture) the game ends cleanly with a line in
//! crash-log.txt. A panic that comes from presenting the texture (wgpu's `Surface::present`, a surface torn down under a frame) is taken by
//! the panic hook (`main`): written down, exit code 3, never an abort.
use bevy::ecs::system::RunSystemOnce;
use bevy::prelude::*;
use bevy::render::view::prepare_view_attachments;
use bevy::render::view::window::{create_surfaces, prepare_windows, ExtractedWindows, WindowSurfaces};
use bevy::render::{Render, RenderApp, RenderSystems};
use firered_native_prototype::surface_guard::{self, Step};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};

/// True while the guard runs Bevy's acquire: the panic hook stays quiet (the guard writes its own line).
static GUARDING: AtomicBool = AtomicBool::new(false);
pub fn guarding() -> bool {
    GUARDING.load(Ordering::SeqCst)
}

/// The text of a panic's payload.
pub fn panic_text(payload: &(dyn std::any::Any + Send)) -> String {
    payload.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| payload.downcast_ref::<String>().cloned()).unwrap_or_default()
}

pub struct SurfaceGuard;
impl Plugin for SurfaceGuard {
    fn build(&self, _app: &mut App) {}
    fn finish(&self, app: &mut App) {
        let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
        // Bevy's own acquire stays in the schedule (the systems that follow are ordered after it), but finds no surface: ours runs first and
        // then lends the surfaces out, so Bevy's loop skips every window; they come back before anything else reads them. (Bevy 0.17 neither
        // removes a system nor lets a function's own set take a run condition: "configuring system type sets is not allowed".)
        render.init_resource::<LentSurfaces>();
        render.add_systems(
            Render,
            (guarded_prepare_windows, lend_surfaces)
                .chain()
                .in_set(RenderSystems::ManageViews)
                .after(create_surfaces)
                .before(prepare_windows),
        );
        render.add_systems(Render, return_surfaces.in_set(RenderSystems::ManageViews).after(prepare_windows).before(prepare_view_attachments));
    }
}

/// The surfaces while Bevy's own `prepare_windows` runs (it then has nothing to acquire: ours already did).
#[derive(Resource, Default)]
struct LentSurfaces(Option<WindowSurfaces>);

fn lend_surfaces(mut surfaces: ResMut<WindowSurfaces>, mut lent: ResMut<LentSurfaces>) {
    lent.0 = Some(std::mem::take(&mut *surfaces));
}

fn return_surfaces(mut surfaces: ResMut<WindowSurfaces>, mut lent: ResMut<LentSurfaces>) {
    if let Some(back) = lent.0.take() {
        *surfaces = back;
    }
}

fn guarded_prepare_windows(world: &mut World, mut missed: Local<u32>) {
    let mut reconfigured = false;
    loop {
        GUARDING.store(true, Ordering::SeqCst);
        let result = catch_unwind(AssertUnwindSafe(|| {
            let _ = world.run_system_once(prepare_windows);
        }));
        GUARDING.store(false, Ordering::SeqCst);
        let Err(payload) = result else {
            *missed = 0;
            return;
        };
        let text = panic_text(payload.as_ref());
        // The uncaptured-error callback can fire inside the acquire: its stop text is the game's stop, not a surface fault to skip or reconfigure.
        if crate::gpu_watch::error_stop() {
            panic!("{text}");
        }
        let fault = surface_guard::fault_of_message(&text);
        match surface_guard::after_fault(fault, reconfigured, *missed) {
            Step::Reconfigure => {
                reconfigured = true;
                eprintln!("[gpu] swap chain texture: {fault:?}; the surface is configured again");
                if let Some(mut windows) = world.get_resource_mut::<ExtractedWindows>() {
                    for window in windows.windows.values_mut() {
                        window.size_changed = true;
                    }
                }
                let _ = world.run_system_once(create_surfaces);
            }
            Step::Skip => {
                *missed += 1;
                if *missed == 1 || *missed % 300 == 0 {
                    eprintln!("[gpu] swap chain texture: {fault:?} ({} frames with none); this frame is skipped: {text}", *missed);
                }
                return;
            }
            Step::End => {
                end(&format!("no swap chain texture: {fault:?} after {} frames: {text}", *missed));
            }
        }
    }
}

/// The game ends cleanly: a line in crash-log.txt and the exit code of a lost device (never an abort).
pub fn end(why: &str) -> ! {
    firered_native_prototype::crash_log::record("graphics surface", why);
    eprintln!("[gpu] {why}");
    firered_native_prototype::log_out::exit(crate::gpu_watch::EXIT_LOST)
}
