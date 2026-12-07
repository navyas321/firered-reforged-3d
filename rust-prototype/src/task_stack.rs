//! The asset threads' stack (the stack overflow of the battle pictures, 2026-12-07).
//!
//! Bevy builds its task pools with the thread default of Windows' std, 2 MiB. The asset loaders (a glTF's whole load is one big future
//! polled on the thread, a PNG's decode, the effect models and pictures of Let's Go) run on the IO pool's threads and, depending on which of
//! them one thread meets together, overflowed it: "thread 'IO Task Pool (3)' has overflowed its stack", exit 0xC00000FD, from the install's
//! own folder, in one launch of two and never in the other (`--dense-smoke`, `--battle-looks-pictures`). The cause is the stack, not a
//! walk of our own: the deepest model of the install is 24 nodes deep.
//! The rule: the IO pool and the async-compute pool (the mip builder of letsgo_material) are made here, with ONE stack size, before the
//! App builds its default plugins (the plugin's `get_or_init` then leaves them alone). Threads, names and counts are Bevy's own defaults.

use bevy::tasks::{AsyncComputeTaskPool, IoTaskPool, TaskPool, TaskPoolBuilder, available_parallelism};

/// The stack of every IO and async-compute thread: 32 MiB (address space, committed only as a thread uses it).
pub const STACK: usize = 32 * 1024 * 1024;

/// A quarter of the cores for a pool, at least one, at most four: Bevy's own default for the IO and the async-compute pool.
fn threads(total: usize) -> usize {
    ((total as f32 * 0.25).round() as usize).clamp(1, 4)
}

/// A pool of `threads` threads named `name`, each with `STACK`.
fn pool(name: &str, threads: usize) -> TaskPool {
    TaskPoolBuilder::default().num_threads(threads).thread_name(name.to_string()).stack_size(STACK).build()
}

/// Make the IO and async-compute pools with `STACK`. Call it first thing in `main`; a second call changes nothing.
pub fn init() {
    let total = available_parallelism().max(1);
    let io = threads(total);
    IoTaskPool::get_or_init(|| pool("IO Task Pool", io));
    let compute = threads(total.saturating_sub(io).max(1));
    AsyncComputeTaskPool::get_or_init(|| pool("Async Compute Task Pool", compute));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame of 64 KiB held for real, `depth` deep: `depth` x 64 KiB of stack in use at the bottom.
    #[inline(never)]
    fn deep(depth: usize) -> u8 {
        let mut frame = [0u8; 64 * 1024];
        frame[depth % 1024] = depth as u8;
        let below = if depth == 0 { 0 } else { deep(depth - 1) };
        std::hint::black_box(&mut frame);
        below.wrapping_add(frame[depth % 1024])
    }

    #[test]
    fn a_pool_thread_holds_far_more_than_the_two_mib_that_overflowed() {
        // The pools `init` makes, built by the same function (the global pools are first come in a test process: another test's plugin may have made
        // them already). 6 MiB in use (96 frames of 64 KiB; a debug build holds up to three times that): three times the old 2 MiB, well inside STACK.
        let pool = pool("test pool", 1);
        let task = pool.spawn(async { deep(96) });
        let _ = bevy::tasks::block_on(task);
    }

    #[test]
    fn a_pool_gets_a_quarter_of_the_cores_between_one_and_four() {
        assert_eq!([threads(1), threads(4), threads(8), threads(16), threads(64)], [1, 1, 2, 4, 4]);
    }
}
