//! A softlock watch inside the game (0.19.0, crash-and-softlock-watch): when the game holds the player (a script runs, a map is being
//! taken in, a trainer's sighting plays, a script has the controls) and has made no progress for `SECONDS` of game time (60; no script step, no new
//! text, no battle turn, no fade changing), it writes ONE line to the game's log with the map, the script's label and the frame. The F8 report
//! carries the game's last log lines, so it carries that line. In a test run (a smoke) the same stall also ends the run as a fault.
//! A game that waits for a button (text on screen, a list, a battle's choice, a menu or screen up) is not stuck: it waits for the player.
//! A script that ends early on a command the game does not have writes its own line already (`field_screen::end_early`, crash-log.txt).
use super::*;

/// Seconds of GAME time without progress while the player is held before a stall is reported. Game time runs as the field's own clock does
/// (`advance`: the frame's delta, at most a quarter second, times the game speed; one tick's worth per frame in a replay), so a 144 Hz screen,
/// a no-vsync smoke run or a busy PC does not reach it sooner or later than the game itself would.
pub(super) const SECONDS: f64 = 60.;

/// The pure part: given the game clock, whether the game is holding the player with nobody to answer, and a fingerprint of what could move
/// (the script's place, the text, the battle's turn, the fade), says once per stall that it has lasted `SECONDS`.
#[derive(Default)]
pub(super) struct Detector {
    since: f64,
    last: u64,
    reported: bool,
}

impl Detector {
    /// One look at the game at `now` game seconds. True exactly once for each stall, on the first look at or after `SECONDS` of it.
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
    mode: Res<Mode>,
    time: Res<Time>,
    prefs: Res<Preferences>,
    replay: Res<smoke::Replay>,
    s: Res<Simulation>,
    field: Res<field_screen::Field>,
    battle: Res<battle_screen::Screen>,
    director: Res<battle_director::Director>,
    up: Res<screens_up::ScreensUp>,
    mut detector: Local<Detector>,
    mut frames: Local<u64>,
    mut clock: Local<f64>,
    meshes: Res<Assets<Mesh>>,
    images: Res<Assets<Image>>,
    materials: Res<Assets<StandardMaterial>>,
    mut exit: MessageWriter<AppExit>,
) {
    *frames += 1;
    // The game's own clock (see SECONDS).
    *clock += if replay.enabled { 1. / firered_native_prototype::TICK_HZ } else { time.delta_secs_f64().min(0.25) * f64::from(prefs.game_speed) };
    // Held: the game, not the player, is what the next step waits for. Waiting for a button is not held.
    let held = field.active() || field.entering() || field.sighting() || s.game.script_locked;
    // A battle is watched like the rest: only one waiting for the player (a choice, the team chooser, a page for a button, a question, the
    // after-catch screen) is exempt; one stuck in the middle of a beat is held.
    // The old (not integrated) battle screen is watched too: its buttons are up whenever it is not playing a scripted battle (`demo`, which
    // takes no input from the player and is held like any scene), so it is exempt on exactly those terms.
    let battle_waits = battle.active
        && battle.demo.is_none()
        && (director.choosing()
            || director.player.waiting_for_button()
            || battle.team.is_some()
            || battle.use_next.is_some()
            || !battle.learn.is_empty()
            || battle.after.is_some()
            || !battle.integrated);
    let held = held || battle.active;
    let waits_for_player = s.game.dialogue.is_some() || field.wants_choice() || battle_waits || up.0;
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.game.map.hash(&mut h);
    field.waiting_on().hash(&mut h);
    field.vm_place().hash(&mut h);
    field.in_transition().hash(&mut h);
    battle.battle.turn.hash(&mut h);
    if battle.active {
        director.player.standing_at().hash(&mut h);
    }
    // Only while a map is being taken in: what has finished loading moves while a slow load is still going, so it is not a stall.
    if field.entering() {
        (meshes.len(), images.len(), materials.len()).hash(&mut h);
    }
    if detector.observe(*clock, held && !waits_for_player, h.finish()) {
        let line = format!(
            "[softlock] no progress for {SECONDS} game seconds while the game holds the player: map {} cell {:?} script {} waiting on {} frame {}",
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

    /// The detector with a game clock: it stays quiet while the fingerprint moves, while the player is not held or has something to answer,
    /// says once at `SECONDS` of a still, held game, not again for the same stall, and again for a new one.
    #[test]
    fn a_stall_of_sixty_game_seconds_is_said_once_and_progress_or_a_waiting_player_is_not_a_stall() {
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
