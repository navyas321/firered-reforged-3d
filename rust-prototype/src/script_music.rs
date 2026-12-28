//! What a script does to the music and to the screen's brightness: `playbgm`, `savebgm`, `fadenewbgm`, `fadedefaultbgm`,
//! `fadeoutbgm`, `fadeinbgm` (scrcmd.c 920-985) and `fadescreen`, `fadescreenspeed` (scrcmd.c 626-640, field_weather.c 691).
//!
//! The music side follows FireRed's overworld music state (overworld.c, sound.c): the song the map plays is the location's own,
//! or the SAVED song when a script saved one (Overworld_PlaySpecialMapMusic, run on every map load, and on the return from a
//! battle); `playbgm` starts a song at once (PlayNewMapMusic), `fadenewbgm` and `fadedefaultbgm` fade the song out over 128
//! frames (FadeOutAndPlayNewMapMusic(song, 8): m4a's fade takes sixteen steps of `speed` frames) and then play the new one, only
//! when it is not the one playing; `fadeoutbgm` fades the song out for a pause, the script waiting until it is paused, and
//! `fadeinbgm` brings it back. A script's song survives until the next map load or battle, as FireRed's does: nothing ends it
//! when the script does.
//!
//! The saved song is the save's (`State::saved_music`, gSaveBlock1.savedMusic): a new game and a loaded one start with the save's.
//! A map load picks its song AFTER the map's OnTransition script (`settle`), so OAK's lab, whose entry script saves OAK's song,
//! plays it from the entry. After a battle the battle's song fades out for 80 frames (FadeOutMapMusic(5)) before the map's starts
//! from the top. The next song of a fade waits for a fanfare (MapMusicMain's state 6).
//!
//! Not built yet, and where it plugs in (`map_loaded`): the songs of surfing (MUS_SURF) and of the bicycles
//! (Overworld_MusicCanOverrideMapMusic), which wait for surf and the bicycle; FLAG_DONT_TRANSITION_MUSIC (set by the Pallet Town
//! script that walks OAK's player into the lab and by the Cinnabar Pokemon Center's, cleared in the lab and in Cinnabar), which keeps
//! the old map's song from fading out on the way.
//!
//! The screen side is `BeginNormalPaletteFade(all, delay, 0, 16 or 16, 0, black or white)`: the blend steps by two sixteenths
//! (more with a negative delay), a step costs two frames and `delay` waiting frames, and the fade is over five frames after its
//! last step. The script waits for it; a fade TO a colour stays on the screen until a fade FROM it or the script's end.
//!
//! A song that is not in the installed set (no file Setup made for its number) is silent, with ONE line in the log and a count,
//! never a panic.
use bevy::prelude::*;

/// What a script's chooser and the map's cancel use for "no song" (MUS_DUMMY).
pub const NO_SONG: u16 = 0;
/// m4a's fade: sixteen steps of four sixty-fourths.
const FADE_STEPS: f32 = 16.;
/// FadeOutAndPlayNewMapMusic(song, 8) (overworld.c 1093, 1100): the fade-out's speed, in frames a step.
const MAP_FADE_SPEED: f32 = 8.;
/// FadeOutMapMusic(5) at a battle's end (battle_main.c 3851): sixteen steps of five frames.
const BATTLE_FADE_SPEED: f32 = 5.;

/// A music command of a script (the field reads it from the bytes: field.rs).
pub use firered_native_prototype::field::MusicCmd as Cmd;

/// A pause fade (m4aMPlayFadeOutTemporarily / m4aMPlayFadeIn): `out` or in, frames a step, steps done as frames pass.
#[derive(Clone, Copy, Debug)]
struct Temporary {
    out: bool,
    step_frames: f32,
    elapsed: f32,
}

#[derive(Resource, Default)]
pub struct ScriptMusic {
    map: String,
    in_battle: bool,
    /// sCurrentMapMusic: what the overworld thinks it plays (0 while a fade is changing it).
    current: u16,
    /// The song that sounds now (0: none), and whether a script chose it (the map's own song is the importer's business).
    sounding: u16,
    from_script: bool,
    /// gSaveBlock1.savedMusic: kept in the save (`State::saved_music`); `sync` takes it from there every frame and the field
    /// writes it back after each command, so a new game and a loaded one never inherit the last game's.
    saved: u16,
    /// The battle that just ended: its song fades out for FadeOutMapMusic(5)'s 80 frames (battle_main.c 3851) before the map's
    /// (or the saved) song starts from the top. Frames since the battle ended.
    tail: Option<f32>,
    /// The location's own song, as `sync` last saw it (for the end of the battle's fade).
    default: u16,
    /// A song waiting for the fade-out in progress: (song, from the script, frames elapsed in the fade).
    next: Option<(u16, bool, f32)>,
    temporary: Option<Temporary>,
    paused: bool,
    /// Frames since the game began, for the log's time stamps.
    clock: f32,
    /// How far the volume is down, 0 (full) to 1 (none).
    quiet: f32,
    /// Every command and change, as the hidden run prints them.
    pub log: Vec<String>,
    /// The songs a script asked for that no installed file gives (each once), and how many times one was asked.
    pub unrendered: Vec<u16>,
    pub unrendered_asks: u32,
}

impl ScriptMusic {
    pub fn new() -> Self {
        Self::default()
    }

    /// The song that sounds in the field, the way FireRed's overworld would have it: `default` is the location's own song.
    pub fn field_song(&self, default: u16) -> (u16, bool) {
        if self.map.is_empty() { (default, false) } else { (self.sounding, self.from_script) }
    }

    pub fn volume(&self) -> f32 {
        1. - self.quiet
    }

    pub fn saved(&self) -> u16 {
        self.saved
    }

    /// Follows the map and the battle: a new map, or the return from a battle, is a map load (Overworld_PlaySpecialMapMusic):
    /// the saved song if there is one, else the location's.
    ///
    /// `saved` is the save's own (`State::saved_music`): another game (a new one, a loaded one) shows as a different number and is
    /// a map load of its own, so no song of the game before survives into it.
    pub fn sync(&mut self, map: &str, default: u16, in_battle: bool, saved: u16) {
        self.default = default;
        let returned = self.in_battle && !in_battle;
        self.in_battle = in_battle;
        if in_battle {
            return;
        }
        let other_game = self.saved != saved;
        self.saved = saved;
        if returned {
            self.battle_ended();
            return;
        }
        if self.tail.is_some() {
            return;
        }
        if self.map != map || other_game {
            let walked = !other_game && !self.map.is_empty();
            self.map = map.to_string();
            if walked {
                self.map_changed(default);
            } else {
                self.map_loaded(default);
            }
        }
    }

    /// The music's own view of the battle (music.rs asks every frame): the battle's end starts the fade-out of its song in the very
    /// frame the screen says so, however the systems are ordered.
    pub fn note_battle(&mut self, active: bool) {
        if self.in_battle && !active {
            self.battle_ended();
        }
        self.in_battle = active;
    }

    /// The battle's song fades out first (sound.c FadeOutMapMusic: sCurrentMapMusic = 0), then the map's starts.
    fn battle_ended(&mut self) {
        self.tail = Some(0.);
        self.next = None;
        self.temporary = None;
        self.paused = false;
        self.quiet = 0.;
    }

    /// After the map's OnTransition script (RunOnTransitionMapScript comes before Overworld_PlaySpecialMapMusic in a map load):
    /// the song is picked again, so a `savebgm` of the entry script (OAK's lab saves OAK's song) is what plays.
    pub fn settle(&mut self) {
        if self.tail.is_none() && !self.in_battle {
            // (a song that is fading out for a new map's keeps fading: the entry script only changes which song follows)
            if self.next.is_some() {
                self.map_changed(self.default);
            } else {
                self.map_loaded(self.default);
            }
        }
    }

    /// The battle's song still fades out (the music keeps the battle's theme until this ends).
    pub fn battle_fading(&self) -> bool {
        self.tail.is_some()
    }

    /// BUG-11adf03a: from one map to another the old song fades out over sixteen steps of eight frames, then the new one starts
    /// (TryFadeOutOldMapMusic, Overworld_TryMapConnectionMusicTransition); the same song goes on.
    fn map_changed(&mut self, default: u16) {
        let (song, from_script) = if self.saved != 0 { (self.saved, true) } else { (default, false) };
        if self.sounding == 0 {
            return self.map_loaded(default);
        }
        self.temporary = None;
        self.paused = false;
        self.quiet = 0.;
        if song == self.sounding {
            (self.current, self.from_script, self.next) = (song, from_script, None);
        } else if self.next.map(|n| n.0) != Some(song) {
            self.fade_out_and_play(song, from_script);
        }
    }

    fn map_loaded(&mut self, default: u16) {
        // Overworld_PlaySpecialMapMusic (overworld.c 1014): the saved song, else (not built yet: surfing, MUS_SURF; the
        // bicycles' own songs, Overworld_MusicCanOverrideMapMusic) the location's own. Surf and the bicycle plug in here, when
        // the player can surf and ride; `gDisableMapMusicChangeOnMapLoad` too. FLAG_DONT_TRANSITION_MUSIC is not read: it only
        // stops the fade-out of the old map's song (TryFadeOutOldMapMusic), in the two places its scripts set it.
        let (song, from_script) = if self.saved != 0 { (self.saved, true) } else { (default, false) };
        self.tail = None;
        self.current = song;
        self.sounding = song;
        self.from_script = from_script;
        self.next = None;
        self.temporary = None;
        self.paused = false;
        self.quiet = 0.;
    }

    /// One command of a script, with the location's own song for `fadedefaultbgm`.
    pub fn command(&mut self, cmd: Cmd, default: u16) {
        self.log.push(format!("script music [frame {}]: {cmd:?}", self.clock as u32));
        match cmd {
            Cmd::Play { song, save } => {
                if save {
                    self.saved = song;
                }
                self.tail = None;
                // PlayNewMapMusic: at once, whatever was fading.
                self.next = None;
                self.temporary = None;
                self.paused = false;
                self.quiet = 0.;
                self.current = song;
                self.sounding = song;
                self.from_script = true;
            }
            Cmd::Save(song) => self.saved = song,
            Cmd::FadeNew(song) => {
                if self.current != song {
                    self.fade_out_and_play(song, true);
                }
            }
            Cmd::FadeDefault => {
                if self.current != default {
                    self.fade_out_and_play(default, false);
                }
            }
            Cmd::FadeOut(speed) => {
                // FadeOutBGMTemporarily(4 * speed), or 4 for speed 0.
                let step = if speed != 0 { 4. * f32::from(speed) } else { 4. };
                self.temporary = Some(Temporary { out: true, step_frames: step, elapsed: 0. });
            }
            Cmd::FadeIn(speed) => {
                let step = if speed != 0 { 4. * f32::from(speed) } else { 4. };
                // m4aMPlayFadeIn: the volume starts at 0 and the pause ends.
                self.temporary = Some(Temporary { out: false, step_frames: step, elapsed: 0. });
                self.paused = false;
                self.quiet = 1.;
            }
        }
    }

    /// FadeOutAndPlayNewMapMusic(song, 8): the current song fades out over sixteen steps of eight frames, then `song` starts.
    fn fade_out_and_play(&mut self, song: u16, from_script: bool) {
        self.tail = None;
        self.current = 0;
        self.next = Some((song, from_script, 0.));
    }

    /// `fadeoutbgm` waits until this (IsBGMPausedOrStopped): the pause fade has finished, or nothing plays.
    pub fn paused_or_stopped(&self) -> bool {
        self.paused || self.sounding == 0
    }

    /// Frames pass.
    ///
    /// `fanfare` is a fanfare still playing: the next song waits for it (MapMusicMain's state 6, IsFanfareTaskInactive).
    pub fn tick(&mut self, frames: f32, fanfare: bool) {
        self.clock += frames;
        if let Some(t) = self.tail {
            let t = t + frames;
            let steps = (t / BATTLE_FADE_SPEED).floor().min(FADE_STEPS);
            if steps >= FADE_STEPS {
                let default = self.default;
                self.map_loaded(default);
                self.log.push(format!("script music [frame {}]: the battle's song has faded out, the map's starts", self.clock as u32));
            } else {
                self.tail = Some(t);
                self.quiet = steps / FADE_STEPS;
            }
            return;
        }
        if let Some((song, from_script, elapsed)) = self.next {
            let elapsed = elapsed + frames;
            let steps = (elapsed / MAP_FADE_SPEED).floor().min(FADE_STEPS);
            if steps >= FADE_STEPS && fanfare {
                // Stopped, and the fanfare plays out first: silence until it is over.
                self.next = Some((song, from_script, elapsed));
                self.sounding = 0;
                self.quiet = 0.;
            } else if steps >= FADE_STEPS {
                // The fade is over; the new song starts (sMapMusicState 6: PlayBGM when the old one has stopped).
                self.next = None;
                self.current = song;
                self.sounding = song;
                self.from_script = from_script;
                self.quiet = 0.;
                self.log.push(format!("script music [frame {}]: the fade is over, {song} sounds", self.clock as u32));
                eprintln!("{}", self.log.last().map_or("", String::as_str));
            } else {
                self.next = Some((song, from_script, elapsed));
                self.quiet = steps / FADE_STEPS;
            }
            return;
        }
        if let Some(t) = self.temporary.as_mut() {
            t.elapsed += frames;
            let steps = (t.elapsed / t.step_frames).floor().min(FADE_STEPS);
            let (out, done) = (t.out, steps >= FADE_STEPS);
            self.quiet = if out { steps / FADE_STEPS } else { 1. - steps / FADE_STEPS };
            if done {
                self.temporary = None;
                if out {
                    self.paused = true;
                }
            }
        }
    }

    /// A song a script asked for has no file here: silent, one line the first time, a count every time.
    pub fn note_unrendered(&mut self, song: u16) {
        self.unrendered_asks += 1;
        if !self.unrendered.contains(&song) {
            self.unrendered.push(song);
            eprintln!("script music: song {song} is not in the installed set (no file made for it): silence");
        }
    }
}

/// FADE_FROM_BLACK, FADE_TO_BLACK, FADE_FROM_WHITE, FADE_TO_WHITE (field_weather.h).
pub const FADE_FROM_BLACK: u8 = 0;
pub const FADE_TO_BLACK: u8 = 1;
pub const FADE_FROM_WHITE: u8 = 2;
pub const FADE_TO_WHITE: u8 = 3;

/// BeginNormalPaletteFade's length in frames: blends at y = 0, deltaY, 2 deltaY .. 16 (deltaY 2, plus the size of a negative
/// delay), each costing two frames after `delay` waits (the first has none), then five frames before the fade reads as over.
pub fn fade_frames(delay: i8) -> f32 {
    let (step, wait) = fade_steps(delay);
    let n = (16. / step).ceil();
    2. * (n + 1.) + n * wait + 5.
}

fn fade_steps(delay: i8) -> (f32, f32) {
    if delay < 0 { (2. - f32::from(delay), 0.) } else { (2., f32::from(delay)) }
}

/// The screen's fade a script asked for.
#[derive(Resource, Default)]
pub struct ScriptFade {
    mode: u8,
    delay: i8,
    /// Frames since the fade began; None when none runs.
    elapsed: Option<f32>,
    /// A fade TO a colour that has finished: the screen stays that colour.
    held: Option<u8>,
    clock: f32,
    pub log: Vec<String>,
    /// Fades begun (the runs' count).
    pub count: u32,
    /// A script warped away from a screen held white: the new map lifts from white (fade.rs takes this once).
    carry_white: bool,
    /// A line is said on the held black (the whiteout's "scurried back home"): the covers lie under the text box until the next fade.
    words: bool,
}

impl ScriptFade {
    /// `fadescreen mode` / `fadescreenspeed mode, delay`.
    pub fn start(&mut self, mode: u8, delay: i8) {
        if mode > FADE_TO_WHITE {
            return;
        }
        self.log.push(format!("script fade [frame {}]: mode {mode} delay {delay}, {} frames", self.clock as u32, fade_frames(delay)));
        self.mode = mode;
        self.delay = delay;
        self.elapsed = Some(0.);
        self.held = None;
        self.words = false;
        self.count += 1;
    }

    /// The screen is black at once and stays so until a fade from black (a whiteout's way home, BUG-5e1a7bd4).
    pub fn hold_black(&mut self) {
        self.mode = FADE_TO_BLACK;
        self.elapsed = None;
        self.held = Some(FADE_TO_BLACK);
        self.words = true;
    }

    /// The layer of a cover over the field (this fade's and the way-through's, fade.rs): over the scene and the HUD, under the menus;
    /// while a line is said on black, under the text box (BUG-5e1a7bd4: the line was drawn behind the black and never seen).
    pub fn cover_z(&self) -> i32 {
        if self.words { super::ui_tokens::WORDS_COVER_Z } else { super::ui_tokens::MENU_Z - 1 }
    }

    /// The fade is under way (IsPaletteNotActive is false): the script waits.
    pub fn active(&self) -> bool {
        self.elapsed.is_some()
    }

    pub fn tick(&mut self, frames: f32) {
        self.clock += frames;
        let Some(e) = self.elapsed.as_mut() else { return };
        *e += frames;
        if *e >= fade_frames(self.delay) {
            self.elapsed = None;
            // A fade out leaves the screen coloured until the script fades it in or ends.
            if matches!(self.mode, FADE_TO_BLACK | FADE_TO_WHITE) {
                self.held = Some(self.mode);
            }
        }
    }

    /// The script ended (or was abandoned) while a fade ran: it stops at once, and no colour is held.
    pub fn abandon(&mut self) {
        self.elapsed = None;
        self.held = None;
    }

    /// The screen is held white, or is fading to white.
    pub fn white_now(&self) -> bool {
        self.held == Some(FADE_TO_WHITE) || (self.elapsed.is_some() && self.mode == FADE_TO_WHITE)
    }

    /// A warp the script made while the screen was white: the map it enters lifts from white, not from black.
    pub fn hand_white_to_warp(&mut self, white: bool) {
        self.carry_white = white;
    }

    pub fn take_white(&mut self) -> bool {
        std::mem::take(&mut self.carry_white)
    }

    /// The script is over or the map was loaded: the screen is not held coloured any more.
    pub fn release(&mut self) {
        if self.elapsed.is_none() {
            self.held = None;
        }
    }

    pub fn is_held(&self) -> bool {
        self.held.is_some()
    }

    /// The colour over the screen now and how strongly: (white?, alpha 0 to 1).
    pub fn overlay(&self) -> (bool, f32) {
        let white = matches!(self.mode, FADE_TO_WHITE | FADE_FROM_WHITE);
        if let Some(e) = self.elapsed {
            let (step, wait) = fade_steps(self.delay);
            // The blend at pass k is y = k * deltaY (at most 16), pass k at call k * (2 + wait).
            let k = (e / (2. + wait)).floor();
            let y = (k * step).min(16.);
            let out = matches!(self.mode, FADE_TO_BLACK | FADE_TO_WHITE);
            return (white, if out { y / 16. } else { 1. - y / 16. });
        }
        match self.held {
            Some(m) => (matches!(m, FADE_TO_WHITE), 1.),
            None => (false, 0.),
        }
    }
}

impl ScriptFade {
    /// What of it is drawn: the ferry's scene draws itself (`ferry_frames` frames of it are left).
    pub fn shown(&self, ferry_frames: u32) -> (bool, f32) {
        if ferry_frames > 0 && self.elapsed.is_none() {
            return (false, 0.);
        }
        self.overlay()
    }
}

#[derive(Component)]
pub struct FadeOverlay;

/// The colour over everything while a fade runs or holds: over the scene and the field's HUD, under the menus (as the way-through
/// fade of fade.rs), so no layer changes its order.
pub fn draw(mut c: Commands, field: Res<super::field_screen::Field>, mut overlay: Query<(Entity, &mut BackgroundColor, &mut GlobalZIndex), With<FadeOverlay>>) {
    let (white, alpha) = field.fade.shown(field.ferry_frames);
    match overlay.single_mut() {
        Ok((entity, mut fill, mut layer)) => {
            if alpha <= 0. {
                c.entity(entity).despawn();
            } else {
                fill.0 = overlay_color(white, alpha);
                layer.0 = field.fade.cover_z();
            }
        }
        Err(_) => {
            if alpha > 0. {
                c.spawn((
                    FadeOverlay,
                    Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), ..default() },
                    BackgroundColor(overlay_color(white, alpha)),
                    GlobalZIndex(field.fade.cover_z()),
                ));
            }
        }
    }
}

fn overlay_color(white: bool, alpha: f32) -> Color {
    (if white { Color::WHITE } else { Color::BLACK }).with_alpha(alpha)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(m: &mut ScriptMusic, frames: u32) {
        for _ in 0..frames {
            m.tick(1., false);
        }
    }

    /// `playbgm` is at once; `fadedefaultbgm` fades the song out over sixteen steps of eight frames and then the map's own song
    /// returns, FireRed's moment (a song that is already the default is left alone).
    #[test]
    fn a_played_song_is_at_once_and_the_default_returns_after_its_fade() {
        let mut m = ScriptMusic::new();
        m.sync("lab", 300, false, m.saved());
        assert_eq!(m.field_song(300), (300, false));
        m.command(Cmd::Play { song: 315, save: false }, 300);
        assert_eq!((m.field_song(300), m.volume()), ((315, true), 1.));
        m.command(Cmd::FadeDefault, 300);
        run(&mut m, 127);
        assert_eq!(m.field_song(300), (315, true), "still the rival's song at frame 127");
        assert!(m.volume() < 0.2);
        run(&mut m, 1);
        assert_eq!((m.field_song(300), m.volume()), ((300, false), 1.), "the map's song at frame 128");
        // Nothing to fade when the default already sounds.
        m.command(Cmd::FadeDefault, 300);
        run(&mut m, 200);
        assert_eq!(m.field_song(300), (300, false));
    }

    /// A saved song comes back on every map load and after a battle; `savebgm 0` clears it.
    #[test]
    fn a_saved_song_is_the_maps_until_it_is_cleared() {
        let mut m = ScriptMusic::new();
        m.sync("lab", 300, false, m.saved());
        m.command(Cmd::Save(302), 300);
        assert_eq!(m.field_song(300), (300, false), "saving plays nothing yet");
        m.sync("route", 291, false, m.saved());
        run(&mut m, 128);
        assert_eq!(m.field_song(291), (302, true));
        m.sync("route", 291, true, m.saved());
        m.sync("route", 291, false, m.saved());
        run(&mut m, 80);
        assert_eq!(m.field_song(291), (302, true), "after a battle too");
        m.command(Cmd::Save(0), 291);
        m.sync("home", 300, false, m.saved());
        run(&mut m, 128);
        assert_eq!(m.field_song(300), (300, false));
    }

    /// BUG-11adf03a: walking to a map with another song fades the old one out first; the same song goes on untouched.
    #[test]
    fn a_new_maps_song_comes_after_the_old_one_has_faded() {
        let mut m = ScriptMusic::new();
        m.sync("town", 300, false, 0);
        m.sync("route", 291, false, 0);
        run(&mut m, 64);
        assert_eq!(m.field_song(291), (300, false), "the town's song is still fading");
        assert!(m.volume() < 0.6 && m.volume() > 0.4, "{}", m.volume());
        m.settle();
        run(&mut m, 64);
        assert_eq!((m.field_song(291), m.volume()), ((291, false), 1.), "128 frames");
        m.sync("route2", 291, false, 0);
        assert_eq!((m.field_song(291), m.volume()), ((291, false), 1.), "the same song goes on");
    }

    /// `fadeoutbgm` pauses the song after sixteen steps of 4 x speed frames (4 for speed 0) and the script waits for that;
    /// `fadeinbgm` brings it back.
    #[test]
    fn a_fade_out_pauses_and_the_script_waits_for_it() {
        let mut m = ScriptMusic::new();
        m.sync("lab", 300, false, m.saved());
        m.command(Cmd::FadeOut(0), 300);
        run(&mut m, 63);
        assert!(!m.paused_or_stopped());
        run(&mut m, 1);
        assert!(m.paused_or_stopped() && m.volume() == 0., "64 frames");
        m.command(Cmd::FadeIn(0), 300);
        assert!(!m.paused_or_stopped() && m.volume() == 0.);
        run(&mut m, 64);
        assert_eq!(m.volume(), 1.);
        m.command(Cmd::FadeOut(2), 300);
        run(&mut m, 127);
        assert!(!m.paused_or_stopped());
        run(&mut m, 1);
        assert!(m.paused_or_stopped(), "speed 2: 16 steps of 8 frames");
    }

    /// A battle's end fades the battle's song out over 80 frames (FadeOutMapMusic(5)); then the map's song starts from the top.
    #[test]
    fn the_battles_song_fades_out_before_the_maps_starts() {
        let mut m = ScriptMusic::new();
        m.sync("route", 291, false, 0);
        m.sync("route", 291, true, 0);
        m.sync("route", 291, false, 0);
        assert!(m.battle_fading());
        run(&mut m, 79);
        assert!(m.battle_fading() && m.volume() < 0.1, "still fading at frame 79: {}", m.volume());
        run(&mut m, 1);
        assert!(!m.battle_fading() && m.volume() == 1.);
        assert_eq!(m.field_song(291), (291, false), "the map's own song, from the top");
    }

    /// The song a fade waits to start holds for a fanfare (MapMusicMain state 6).
    #[test]
    fn the_next_song_waits_for_a_fanfare() {
        let mut m = ScriptMusic::new();
        m.sync("lab", 300, false, 0);
        m.command(Cmd::Play { song: 315, save: false }, 300);
        m.command(Cmd::FadeDefault, 300);
        for _ in 0..200 {
            m.tick(1., true);
        }
        assert_eq!(m.field_song(300).0, 0, "the fanfare plays over silence");
        m.tick(1., false);
        assert_eq!(m.field_song(300), (300, false));
    }

    /// The saved song is the save's: another game (a different number in the save) is a new load, nothing carries over.
    #[test]
    fn the_saved_song_belongs_to_the_save() {
        let mut m = ScriptMusic::new();
        m.sync("lab", 300, false, 0);
        m.command(Cmd::Save(302), 300);
        m.sync("lab", 300, false, 302);
        m.settle();
        assert_eq!(m.field_song(300), (302, true), "the entry script's savebgm decides the song after OnTransition");
        m.sync("lab", 300, false, 0);
        assert_eq!(m.field_song(300), (300, false), "a new game or a loaded save with none: the map's own");
    }

    #[test]
    fn a_missing_song_is_silence_once_in_the_log_and_always_in_the_count() {
        let mut m = ScriptMusic::new();
        m.note_unrendered(315);
        m.note_unrendered(315);
        m.note_unrendered(316);
        assert_eq!((m.unrendered.clone(), m.unrendered_asks), (vec![315, 316], 3));
    }

    /// `fadescreen` is BeginNormalPaletteFade at FireRed's length: 23 frames at delay 0, longer with a delay, shorter with a
    /// negative one; a fade out holds the screen until the fade in, or the script's end.
    #[test]
    fn a_screen_fade_takes_firereds_frames_and_a_fade_out_holds() {
        assert_eq!((fade_frames(0), fade_frames(1), fade_frames(-2)), (23., 31., 15.));
        // A whiteout's line is said on the held black: the covers lie under the text box (z 100), back over it at the next fade.
        let mut f = ScriptFade::default();
        assert!(f.cover_z() > 100);
        f.hold_black();
        assert!(f.is_held() && f.cover_z() < 100 && f.cover_z() > crate::ui_tokens::FIELD_HUD_Z, "{}", f.cover_z());
        f.start(FADE_FROM_BLACK, 0);
        assert!(f.cover_z() > 100);
        let mut f = ScriptFade::default();
        f.start(FADE_TO_BLACK, 0);
        f.tick(22.);
        assert!(f.active());
        assert_eq!(f.overlay(), (false, 1.), "black by its last blend");
        f.tick(1.);
        assert!(!f.active() && f.is_held() && f.overlay() == (false, 1.));
        f.start(FADE_FROM_BLACK, 0);
        assert_eq!(f.overlay(), (false, 1.));
        f.tick(23.);
        assert!(!f.active() && !f.is_held() && f.overlay().1 == 0.);
        // The ferry's crossing (12-26): the script fades to black and runs DoSeagallopFerryScene under it; FireRed's scene sets its
        // own palettes, so the held black is not drawn while it runs and is held again after it.
        f.start(FADE_TO_BLACK, 0);
        f.tick(23.);
        assert_eq!(f.shown(400), (false, 0.), "the crossing is seen");
        assert_eq!(f.shown(0), (false, 1.), "black again until the arrival fades in");
        f.start(FADE_FROM_BLACK, 0);
        f.tick(23.);
        // A fade out that the script's end releases.
        f.start(FADE_TO_WHITE, 0);
        f.tick(30.);
        assert!(f.is_held());
        f.release();
        assert!(!f.is_held() && f.overlay().1 == 0.);
    }
}
