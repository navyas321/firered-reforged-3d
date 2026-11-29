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
/// The songs today's maps play, by their number in FireRed's song table, and the file each is rendered to
/// (U1, MUSIC-U0-what-the-file-holds.md): always by number, never by FireRed's name for a song. Pallet Town's
/// and Route 1's keep the names Setup has always used.
pub(super) const MAP_SONGS: [(u16, &str); 21] = [
    (300, "pallet"), (291, "route1"), (264, "song-264"), (273, "song-273"), (274, "song-274"), (275, "song-275"),
    (280, "song-280"), (287, "song-287"), (288, "song-288"), (289, "song-289"), (292, "song-292"), (293, "song-293"),
    (294, "song-294"), (301, "song-301"), (303, "song-303"), (304, "song-304"), (306, "song-306"), (308, "song-308"),
    (309, "song-309"), (313, "song-313"), (314, "song-314"),
];

/// A map's song's file name, or Pallet Town's for a song this game does not render.
pub(super) fn map_song(song: u16) -> &'static str {
    MAP_SONGS.iter().find(|(n, _)| *n == song).map_or("pallet", |(_, f)| f)
}

/// The theme for what is on screen: the map's own song on the field; in battle the wild or trainer battle
/// theme, then the matching victory theme once you win or catch, until you return. `ball_in_play`: a ball
/// is still flying or rocking, so a catch the battle already knows about has not been seen yet and the
/// battle theme goes on (owner, 2026-11-29: the catch music played during the ball's animation).
pub(super) fn theme(song: u16, battle_active: bool, battle: &firered_native_prototype::battle::Battle, ball_in_play: bool) -> &'static str {
    if battle_active {
        let won = (battle.winner == Some(0) || battle.caught) && !ball_in_play;
        return match (battle.is_wild, won) {
            (true, false) => "battle_wild",
            (true, true) => "victory_wild",
            (false, false) => "battle_trainer",
            (false, true) => "victory_trainer",
        };
    }
    map_song(song)
}

pub(super) fn update(
    s: Res<Simulation>,
    p: Res<Preferences>,
    mut music: ResMut<Music>,
    window: Single<&Window, With<PrimaryWindow>>,
    battle: Res<super::battle_screen::Screen>,
    director: Res<super::battle_director::Director>,
) {
    let song = s.world.map(&s.game.map).music;
    let mut theme = theme(song, battle.active, &battle.battle, director.player.ball_in_play());
    // An import from before every map had its song (FireRed music recipe 2) has Pallet Town's and Route 1's
    // only: Route 1's song on Route 1, Pallet Town's everywhere else, as before.
    if !battle.active && !music.base.join("music").join(format!("{theme}.wav")).exists() {
        theme = if song == 291 { "route1" } else { "pallet" };
    }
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

    /// U1: every song a map of today's world names is one the game renders and plays, and Setup's renderer
    /// makes the same list (import_music.py), so no map falls back to Pallet Town's song by accident.
    #[test]
    fn every_map_s_song_is_rendered_and_played() {
        let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
        let missing: Vec<(String, u16)> = world.maps.iter().filter(|m| !super::MAP_SONGS.iter().any(|(n, _)| *n == m.music)).map(|m| (m.id.clone(), m.music)).collect();
        assert!(missing.is_empty(), "maps whose song is not rendered: {missing:?}");
        let script = include_str!("../tools/import_music.py");
        for (n, file) in super::MAP_SONGS {
            assert!(script.contains(&n.to_string()), "import_music.py does not render song {n} ({file})");
        }
        assert_eq!(super::map_song(308), "song-308", "Cerulean City's song, by number");
    }

    #[test]
    fn music_follows_the_field_and_battles() {
        let data = Data::source();
        let mut b = Battle::new(&data, 1);
        assert_eq!(theme(300, false, &b, false), "pallet");
        assert_eq!(theme(291, false, &b, false), "route1");
        // Each map's own song by its number: Cerulean City's is the one FireRed calls "Fuchsia" (308).
        assert_eq!(theme(308, false, &b, false), "song-308");
        assert_eq!(theme(9999, false, &b, false), "pallet", "a song this game does not render");
        b.is_wild = true;
        assert_eq!(theme(291, true, &b, false), "battle_wild");
        b.caught = true;
        assert_eq!(theme(291, true, &b, false), "victory_wild", "a catch plays the victory theme");
        assert_eq!(theme(291, true, &b, true), "battle_wild", "not while the ball is still flying or rocking");
        b.caught = false;
        b.winner = Some(2); // ran away
        assert_eq!(theme(291, true, &b, false), "battle_wild");
        b.is_wild = false;
        b.winner = None;
        assert_eq!(theme(300, true, &b, false), "battle_trainer");
        b.winner = Some(0);
        assert_eq!(theme(300, true, &b, false), "victory_trainer");
        assert_eq!(theme(291, false, &b, false), "route1", "back on the field after the battle");
    }
}

