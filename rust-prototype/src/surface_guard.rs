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

/// What the game does about an error wgpu reports that no one asked for (`Device::on_uncaptured_error`): the kind is the first word of its
/// Debug form (`OutOfMemory`, `Validation`, `Internal`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reaction {
    /// Write it down and go on: the one draw or pass it was about is skipped by wgpu (a first DX12 pass that a driver finds fault with, BL-3086).
    Log,
    /// End the game cleanly, after it is written down.
    End,
}

pub fn on_uncaptured(kind: &str) -> Reaction {
    if kind.starts_with("OutOfMemory") { Reaction::End } else { Reaction::Log }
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

    /// An uncaptured validation or internal error is written down and the game goes on; only no memory ends it.
    #[test]
    fn an_uncaptured_error_ends_the_game_only_for_no_memory() {
        assert_eq!(on_uncaptured("Validation"), Reaction::Log);
        assert_eq!(on_uncaptured("Internal"), Reaction::Log);
        assert_eq!(on_uncaptured("OutOfMemory"), Reaction::End);
    }
}
