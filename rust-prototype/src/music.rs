//! Windows PCM playback only. The offline renderer is not linked into gameplay.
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
    if music.silent {
        return;
    }
    if !p.music || !window.focused {
        if music.current.is_some() {
            music.stop();
        }
        return;
    }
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
    use std::os::windows::ffi::OsStrExt;
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    // ASYNC | NODEFAULT | LOOP | FILENAME: playback never blocks the simulation.
    let ok = unsafe { PlaySoundW(wide.as_ptr(), std::ptr::null_mut(), 0x0002000b) };
    if ok != 0 {
        music.current = Some(theme.into());
    } else {
        eprintln!("Cannot play music file {}", path.display());
        music.current = Some(theme.into());
    }
}

#[cfg(test)]
mod tests {
    use super::theme;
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

