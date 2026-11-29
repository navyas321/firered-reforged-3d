//! BL-3081: what goes wrong first when a start dies in its first second. wgpu's own handler for an error nobody
//! captures panics with the message only, and a lost device is told to nobody (Bevy sets neither). Here the
//! device's uncaptured errors and its loss are written down first, with their kind and the milliseconds since the
//! game started, then the error stays fatal as before: this only makes the first cause visible in the log (and
//! so in a report of a problem).
use bevy::prelude::*;
use bevy::render::renderer::RenderDevice;
use std::sync::OnceLock;
use std::time::Instant;

static START: OnceLock<Instant> = OnceLock::new();

/// Marks the game's start; called first thing in main.
pub fn mark_start() {
    let _ = START.set(Instant::now());
}

fn since_start() -> u128 {
    START.get().map_or(0, |s| s.elapsed().as_millis())
}

/// Startup: our handlers on the render device.
pub fn watch(device: Option<Res<RenderDevice>>) {
    let Some(device) = device else { return };
    let device = device.wgpu_device();
    device.set_device_lost_callback(|reason, message| {
        eprintln!("[gpu] device lost at {} ms: {reason:?}: {message}", since_start());
    });
    device.on_uncaptured_error(Box::new(|error| {
        // wgpu::Error's variant (OutOfMemory, Validation, Internal) is the first word of its Debug form.
        let debug = format!("{error:?}");
        let kind = debug.split([' ', '{', '(']).next().unwrap_or("?");
        eprintln!("[gpu] first uncaptured error at {} ms ({kind}): {error}", since_start());
        // As wgpu's default handler does: an uncaptured error is fatal.
        panic!("wgpu error: {error}");
    }));
}
