//! A softlock watch inside the game (0.19.0, crash-and-softlock-watch): when the game holds the player (a script runs, a map is being
//! taken in, a trainer's sighting plays, a script has the controls) and has made no progress for `FRAMES` game frames (60 s at 60 a second; no script step, no new
//! text, no battle turn, no fade changing), it writes ONE line to the game's log with the map, the script's label and the frame. The F8 report
//! carries the game's last log lines, so it carries that line. In a test run (a smoke) the same stall also ends the run as a fault.
//! A game that waits for a button (text on screen, a list, a battle's choice, a menu or screen up) is not stuck: it waits for the player.
//! A script that ends early on a command the game does not have writes its own line already (`field_screen::end_early`, crash-log.txt).
use super::*;

/// Game frames without progress while the player is held before a stall is reported (60 s at 60 a second). Frames, not wall time, so a busy
/// PC that draws slowly does not reach it sooner.
pub(super) const FRAMES: u64 = 3600;

/// The pure part: given the frame count, whether the game is holding the player with nobody to answer, and a fingerprint of what could move
/// (the script's place, the text, the battle's turn, the fade), says once per stall that it has lasted `FRAMES`.
#[derive(Default)]
pub(super) struct Detector {
    since: u64,
    last: u64,
    reported: bool,
}

impl Detector {
    /// One look at the game on frame `now`. True exactly once for each stall, on the first look at or after `FRAMES` of it.
    pub fn observe(&mut self, now: u64, stuck_if_still: bool, fingerprint: u64) -> bool {
        if !stuck_if_still || fingerprint != self.last {
            self.since = now;
            self.last = fingerprint;
            self.reported = false;
            return false;
        }
        if !self.reported && now - self.since >= FRAMES {
            self.reported = true;
            return true;
        }
        false
    }
}

/// Whether this run ends on a stall (a smoke run) or only says it.
#[derive(Resource, Default)]
pub(super) struct Mode {
    pub fault_run: bool,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn watch(
    mode: Res<Mode>,
    s: Res<Simulation>,
    field: Res<field_screen::Field>,
    battle: Res<battle_screen::Screen>,
    up: Res<screens_up::ScreensUp>,
    mut detector: Local<Detector>,
    mut frames: Local<u64>,
    meshes: Res<Assets<Mesh>>,
    images: Res<Assets<Image>>,
    materials: Res<Assets<StandardMaterial>>,
    mut exit: MessageWriter<AppExit>,
) {
    *frames += 1;
    // Held: the game, not the player, is what the next step waits for. Waiting for a button is not held.
    let held = field.active() || field.entering() || field.sighting() || s.game.script_locked;
    let waits_for_player = s.game.dialogue.is_some() || field.wants_choice() || battle.active || up.0;
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.game.map.hash(&mut h);
    field.waiting_on().hash(&mut h);
    field.vm_place().hash(&mut h);
    field.in_transition().hash(&mut h);
    battle.battle.turn.hash(&mut h);
    // A map being taken in: what has finished loading moves while a slow load is still going, so it is not a stall.
    (meshes.len(), images.len(), materials.len()).hash(&mut h);
    if detector.observe(*frames, held && !waits_for_player, h.finish()) {
        let line = format!(
            "[softlock] no progress for {FRAMES} game frames while the game holds the player: map {} cell {:?} script {} waiting on {} frame {}",
            s.game.map,
            s.game.position,
            field.vm_label(),
            field.waiting_on(),
            *frames
        );
        eprintln!("{line}");
        firered_native_prototype::crash_log::record("softlock", &line);
        if mode.fault_run {
            exit.write(AppExit::error());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The detector with a frame count: it stays quiet while the fingerprint moves, while the player is not held or has something to answer,
    /// says once at `FRAMES` of a still, held game, not again for the same stall, and again for a new one.
    #[test]
    fn a_stall_of_sixty_seconds_of_frames_is_said_once_and_progress_or_a_waiting_player_is_not_a_stall() {
        let mut d = Detector::default();
        // Progress: the fingerprint moves every 600 frames for two minutes.
        for n in 0..13u64 {
            assert!(!d.observe(n * 600, true, n), "progress at {n}");
        }
        // A still game, held: quiet until one frame short, said at FRAMES, once.
        let t0 = 7800;
        assert!(!d.observe(t0, true, 99));
        assert!(!d.observe(t0 + FRAMES - 1, true, 99));
        assert!(d.observe(t0 + FRAMES, true, 99), "said at the 3600th frame");
        assert!(!d.observe(t0 + FRAMES + 1800, true, 99), "not again for the same stall");
        // The player is given something to answer: the count starts over.
        assert!(!d.observe(t0 + 6000, false, 99));
        assert!(!d.observe(t0 + 6000 + FRAMES - 60, true, 99));
        assert!(d.observe(t0 + 6000 + FRAMES + 60, true, 99), "a new stall is said again");
        // A slow load that still moves (its fingerprint changes now and then) is never a stall, however long.
        let mut load = Detector::default();
        for n in 0..100u64 {
            assert!(!load.observe(n * 3000, true, n), "a moving load at {n}");
        }
        // Not held, however long: never.
        let mut idle = Detector::default();
        for n in 0..100u64 {
            assert!(!idle.observe(n * 600, false, 1));
        }
    }
}
