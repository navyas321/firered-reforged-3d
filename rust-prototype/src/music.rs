//! Windows PCM playback only. The offline renderer is not linked into gameplay.
//!
//! The game's only sound today is this music. Every sound starts through `start_file`, which needs a
//! `SoundGate`, and only `SoundGate::check` makes one: no sound in a test run, while the window is hidden,
//! or while it does not have focus, whatever the command line says. A later sound effect has to go through
//! the same function, so it cannot bypass the rule (the owner streams this PC).
use super::*;
#[link(name = "winmm")]
unsafe extern "system" {
    fn PlaySoundW(sound: *const u16, module: *mut std::ffi::c_void, flags: u32) -> i32;
}
#[derive(Resource)]
pub(super) struct Music {
    pub silent: bool,
    /// The theme the game wants now (kept even when silent, so tests can check it).
    pub wanted: Option<&'static str>,
    pub base: PathBuf,
    current: Option<String>,
}
impl Music {
    pub fn new(base: PathBuf, silent: bool) -> Self {
        Self {
            silent,
            wanted: None,
            base,
            current: None,
        }
    }
    pub fn stop(&mut self) {
        unsafe {
            PlaySoundW(std::ptr::null(), std::ptr::null_mut(), 0);
        }
        self.current = None;
    }
}
/// Proof that a sound may start now; only `check` makes one.
pub(super) struct SoundGate(());

impl SoundGate {
    /// Sound may start only in a run that is not a test run (`silent`), while the window is visible and
    /// has focus. A hidden window is silent even when its run is missing from the test-run list.
    pub(super) fn check(silent: bool, visible: bool, focused: bool) -> Option<Self> {
        (!silent && visible && focused).then_some(SoundGate(()))
    }
}

/// The one place a sound starts: a .wav file, looping or once, never blocking the simulation.
fn start_file(_gate: &SoundGate, path: &std::path::Path, looped: bool) -> bool {
    use std::os::windows::ffi::OsStrExt;
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    // ASYNC | NODEFAULT | FILENAME (+ LOOP).
    let flags = 0x0002_0003 | if looped { 0x8 } else { 0 };
    unsafe { PlaySoundW(wide.as_ptr(), std::ptr::null_mut(), flags) != 0 }
}

impl Drop for Music {
    fn drop(&mut self) {
        self.stop();
    }
}
/// The theme for what is on screen: the area's music on the field; in battle the wild or trainer
/// battle theme, then the matching victory theme once you win or catch, until you return.
pub(super) fn theme(map: &str, battle_active: bool, battle: &firered_native_prototype::battle::Battle) -> &'static str {
    if battle_active {
        let won = battle.winner == Some(0) || battle.caught;
        return match (battle.is_wild, won) {
            (true, false) => "battle_wild",
            (true, true) => "victory_wild",
            (false, false) => "battle_trainer",
            (false, true) => "victory_trainer",
        };
    }
    if map == "route1" { "route1" } else { "pallet" }
}

pub(super) fn update(
    s: Res<Simulation>,
    p: Res<Preferences>,
    mut music: ResMut<Music>,
    window: Single<&Window, With<PrimaryWindow>>,
    battle: Res<super::battle_screen::Screen>,
) {
    let theme = theme(&s.game.map, battle.active, &battle.battle);
    music.wanted = Some(theme);
    let Some(gate) = SoundGate::check(music.silent, window.visible, window.focused).filter(|_| p.music) else {
        if music.current.is_some() {
            music.stop();
        }
        return;
    };
    if music.current.as_deref() == Some(theme) {
        return;
    }
    // Battle themes come from importing FireRed with setup 0.3.0 or later; an older import has only
    // the field themes, so battles stay quiet as before.
    if !music.base.join("music").join(format!("{theme}.wav")).exists() && theme.starts_with(['b', 'v']) {
        music.stop();
        music.current = Some(theme.into());
        return;
    }
    let path = music.base.join("music").join(format!("{theme}.wav"));
    if start_file(&gate, &path, true) {
        music.current = Some(theme.into());
    } else {
        eprintln!("Cannot play music file {}", path.display());
        music.current = Some(theme.into());
    }
}

#[cfg(test)]
mod tests {
    use super::{SoundGate, theme};

    #[test]
    fn no_sound_starts_in_a_test_run_a_hidden_window_or_one_without_focus() {
        // A run whose flag is missing from the test-run list but whose window is hidden: still silent.
        assert!(SoundGate::check(false, false, true).is_none());
        assert!(SoundGate::check(false, false, false).is_none());
        // A test run, even with a visible, focused window.
        assert!(SoundGate::check(true, true, true).is_none());
        // A player's window in the background.
        assert!(SoundGate::check(false, true, false).is_none());
        // A player's window in front.
        assert!(SoundGate::check(false, true, true).is_some());
    }
    use firered_native_prototype::battle::{Battle, Data};

    #[test]
    fn music_follows_the_field_and_battles() {
        let data = Data::source();
        let mut b = Battle::new(&data, 1);
        assert_eq!(theme("pallet_town", false, &b), "pallet");
        assert_eq!(theme("route1", false, &b), "route1");
        b.is_wild = true;
        assert_eq!(theme("route1", true, &b), "battle_wild");
        b.caught = true;
        assert_eq!(theme("route1", true, &b), "victory_wild", "a catch plays the victory theme");
        b.caught = false;
        b.winner = Some(2); // ran away
        assert_eq!(theme("route1", true, &b), "battle_wild");
        b.is_wild = false;
        b.winner = None;
        assert_eq!(theme("pallet_town", true, &b), "battle_trainer");
        b.winner = Some(0);
        assert_eq!(theme("pallet_town", true, &b), "victory_trainer");
        assert_eq!(theme("route1", false, &b), "route1", "back on the field after the battle");
    }
}

