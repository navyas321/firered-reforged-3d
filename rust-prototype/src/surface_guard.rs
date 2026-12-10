//! The game survives a busy or lost GPU surface (0.18.0, BL-3081, BL-3086). The rules, as pure functions the render thread's guard and the
//! panic hook ask (`gpu_surface.rs`, `gpu_watch.rs`): what to do when the swap chain texture cannot be got, when wgpu reports an error
//! nobody caught, and which panic is a surface fault.

/// Why the next frame's texture could not be got (wgpu's `SurfaceError`, or a panic of the acquire that names it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// The GPU is busy: nothing to draw into yet.
    Timeout,
    /// The window changed under the swap chain: it must be configured again.
    Outdated,
    /// The surface is gone: it must be configured again.
    Lost,
    /// No memory: nothing to be done.
    OutOfMemory,
    /// Anything else wgpu reports.
    Other,
}

/// What the frame does about it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Configure the surface again and try once more in this frame.
    Reconfigure,
    /// Draw nothing this frame; the next one tries again.
    Skip,
    /// Nothing more can be done: write it down and end the game cleanly.
    End,
}

/// Frames in a row with no texture after which the game ends (a minute at 60 frames a second: a window that is minimised or covered for
/// a moment never gets here, a surface that is gone for good does).
pub const GIVE_UP_FRAMES: u32 = 3600;

/// The step for a fault: `reconfigured` whether this frame has already configured the surface again, `in_a_row` the frames with no texture
/// before this one.
pub fn after_fault(fault: Fault, reconfigured: bool, in_a_row: u32) -> Step {
    if in_a_row >= GIVE_UP_FRAMES || fault == Fault::OutOfMemory {
        return Step::End;
    }
    match fault {
        Fault::Outdated | Fault::Lost if !reconfigured => Step::Reconfigure,
        _ => Step::Skip,
    }
}

/// The fault a panic message of the acquire names (`Couldn't get swap chain texture, operation unrecoverable: <SurfaceError>`).
pub fn fault_of_message(message: &str) -> Fault {
    let m = message.to_ascii_lowercase();
    if m.contains("timeout") || m.contains("timed out") {
        Fault::Timeout
    } else if m.contains("outdated") || m.contains("has changed") {
        Fault::Outdated
    } else if m.contains("lost") {
        Fault::Lost
    } else if m.contains("memory") {
        Fault::OutOfMemory
    } else {
        Fault::Other
    }
}

/// Whether a panic message comes from getting or presenting the swap chain texture (wgpu's `Surface::present`, the acquire, a surface torn
/// down under a frame): the guard of the acquire has dealt with it, or the game ends cleanly (never an abort).
pub fn is_surface_panic(message: &str) -> bool {
    let m = message.to_ascii_lowercase();
    m.contains("swap chain texture") || m.contains("surface::present") || m.contains("surface::get_current_texture") || (m.contains("surface") && (m.contains("lost") || m.contains("outdated") || m.contains("not configured")))
}

/// The text the game stops with for an error wgpu reports that no one asked for (`Device::on_uncaptured_error`): any such error ends the
/// game at the first one, by name. `kind` is the first word of its Debug form (`OutOfMemory`, `Validation`, `Internal`). wgpu's own text of the
/// error already holds its whole cause tree (the command, the pass or encoder label, the pipeline or bind group and the sizes), so it is kept as it is.
pub fn uncaptured_stop_text(kind: &str, ms: u128, error: &dyn std::fmt::Display) -> String {
    format!("wgpu {kind} error {ms} ms after the start: {error}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A busy GPU skips the frame; a window that changed or a surface that was lost is configured again once, then the frame is skipped;
    /// no memory ends the game; a surface that stays gone for a minute ends it.
    #[test]
    fn a_busy_or_lost_surface_skips_or_reconfigures_and_never_panics() {
        assert_eq!(after_fault(Fault::Timeout, false, 0), Step::Skip);
        assert_eq!(after_fault(Fault::Outdated, false, 0), Step::Reconfigure);
        assert_eq!(after_fault(Fault::Outdated, true, 0), Step::Skip);
        assert_eq!(after_fault(Fault::Lost, false, 3), Step::Reconfigure);
        assert_eq!(after_fault(Fault::Lost, true, 3), Step::Skip);
        assert_eq!(after_fault(Fault::Other, false, 0), Step::Skip);
        assert_eq!(after_fault(Fault::OutOfMemory, false, 0), Step::End);
        assert_eq!(after_fault(Fault::Timeout, false, GIVE_UP_FRAMES), Step::End);
        assert_eq!(after_fault(Fault::Timeout, false, GIVE_UP_FRAMES - 1), Step::Skip);
    }

    /// The acquire's panic message names its fault; the present's and the teardown's are surface panics; others are not.
    #[test]
    fn the_messages_of_the_surface_are_known() {
        let acquire = |e: &str| format!("Couldn't get swap chain texture, operation unrecoverable: {e}");
        assert_eq!(fault_of_message(&acquire("A timeout was encountered while trying to acquire the next frame")), Fault::Timeout);
        assert_eq!(fault_of_message(&acquire("The underlying surface has changed, and therefore the swap chain must be updated")), Fault::Outdated);
        assert_eq!(fault_of_message(&acquire("Outdated")), Fault::Outdated);
        assert_eq!(fault_of_message(&acquire("The surface has been lost and needs to be recreated")), Fault::Lost);
        assert_eq!(fault_of_message(&acquire("There is no more memory left to allocate a new frame")), Fault::OutOfMemory);
        assert!(is_surface_panic(&acquire("x")));
        assert!(is_surface_panic("Error in Surface::present: Surface is not configured for presentation"));
        assert!(is_surface_panic("Surface lost"));
        assert!(!is_surface_panic("index out of bounds: the len is 3 but the index is 7"));
    }

    /// A validation error stops the game with its kind, the time and wgpu's whole text (here the text wgpu 26 writes for a binding that is
    /// smaller than the shader expects: the command, the pass and the sizes).
    #[test]
    fn an_uncaptured_validation_error_stops_the_game_with_wgpus_whole_text() {
        let error = "Validation Error

Caused by:
  In a draw command, kind: Draw
    In render pass `main_opaque_pass_3d`
      Buffer is bound with size 96 where the shader expects 112 in group[3] compact index 0
";
        assert_eq!(
            uncaptured_stop_text("Validation", 1234, &error),
            "wgpu Validation error 1234 ms after the start: Validation Error

Caused by:
  In a draw command, kind: Draw
    In render pass `main_opaque_pass_3d`
      Buffer is bound with size 96 where the shader expects 112 in group[3] compact index 0
"
        );
    }
}
