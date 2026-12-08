//! A softlock watch inside the game (0.19.0, crash-and-softlock-watch): when the game holds the player (a script runs, a map is being
//! taken in, a trainer's sighting plays, a script has the controls) and has made no progress for `SECONDS` (no script step, no new
//! text, no battle turn, no fade changing), it writes ONE line to the game's log with the map, the script's label and the frame. The F8 report
//! carries the game's last log lines, so it carries that line. In a test run (a smoke) the same stall also ends the run as a fault.
//! A game that waits for a button (text on screen, a list, a battle's choice, a menu or screen up) is not stuck: it waits for the player.
//! A script that ends early on a command the game does not have writes its own line already (`field_screen::end_early`, crash-log.txt).
use super::*;

/// Seconds without progress while the player is held before a stall is reported.
pub(super) const SECONDS: f64 = 60.;

/// The pure part: given the clock, whether the game is holding the player with nobody to answer, and a fingerprint of what could move
/// (the script's place, the text, the battle's turn, the fade), says once per stall that it has lasted `SECONDS`.
#[derive(Default)]
pub(super) struct Detector {
    since: f64,
    last: u64,
    reported: bool,
}

impl Detector {
    /// One look at the game at `now` seconds. True exactly once for each stall, on the first look at or after `SECONDS` of it.
    pub fn observe(&mut self, now: f64, stuck_if_still: bool, fingerprint: u64) -> bool {
        if !stuck_if_still || fingerprint != self.last {
            self.since = now;
            self.last = fingerprint;
            self.reported = false;
            return false;
        }
        if !self.reported && now - self.since >= SECONDS {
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
    time: Res<Time<Real>>,
    mode: Res<Mode>,
    s: Res<Simulation>,
    field: Res<field_screen::Field>,
    battle: Res<battle_screen::Screen>,
    up: Res<screens_up::ScreensUp>,
    mut detector: Local<Detector>,
    mut frames: Local<u64>,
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
    if detector.observe(time.elapsed_secs_f64(), held && !waits_for_player, h.finish()) {
        let line = format!(
            "[softlock] no progress for {SECONDS} s while the game holds the player: map {} cell {:?} script {} waiting on {} frame {}",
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

    /// The detector with a fake clock: it stays quiet while the fingerprint moves, while the player is not held or has something to answer,
    /// says once at `SECONDS` of a still, held game, not again for the same stall, and again for a new one.
    #[test]
    fn a_stall_of_sixty_seconds_is_said_once_and_progress_or_a_waiting_player_is_not_a_stall() {
        let mut d = Detector::default();
        // Progress: the fingerprint moves every ten seconds for two minutes.
        for n in 0..13 {
            assert!(!d.observe(f64::from(n) * 10., true, u64::from(n as u32)), "progress at {n}");
        }
        // A still game, held: quiet for 59.9 s, said at 60 s, once.
        let t0 = 130.;
        assert!(!d.observe(t0, true, 99));
        assert!(!d.observe(t0 + SECONDS - 0.1, true, 99));
        assert!(d.observe(t0 + SECONDS, true, 99), "said at the sixtieth second");
        assert!(!d.observe(t0 + SECONDS + 30., true, 99), "not again for the same stall");
        // The player is given something to answer: the clock starts over, so a still game is quiet for another minute.
        assert!(!d.observe(t0 + 100., false, 99));
        assert!(!d.observe(t0 + 100. + SECONDS - 1., true, 99));
        assert!(d.observe(t0 + 100. + SECONDS + 1., true, 99), "a new stall is said again");
        // Not held, however long: never.
        let mut idle = Detector::default();
        for n in 0..100 {
            assert!(!idle.observe(f64::from(n) * 10., false, 1));
        }
    }
}
