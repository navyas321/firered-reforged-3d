//! The game's music: which theme plays, read from the files Setup made, and handed to the sound player.
//!
//! Nothing here touches Windows. A theme is read off the game's thread into a `Song` and given to `SoundPlayer`
//! (`sound_device.rs`), which mixes it with the effects, fanfares and cries and is the only place sound reaches the
//! sound device. That device is opened only through a `SoundGate`, and only `SoundGate::check` makes one: no sound in
//! a test run, while the window is hidden, or while it does not have focus, whatever the command line says (the owner
//! streams this PC). A hidden or unfocused window closes the device and the song keeps its place.
//!
//! A song Setup recorded with its repeat marked (`<name>.loop.json`, MU-15, BL-3051) plays as FireRed plays it: the
//! opening once, then the repeating stretch for as long as the theme lasts, with no gap. A song from an older import
//! has no mark and is played over from its start, as before.
use super::*;
use super::sound_device::SoundPlayer;
use firered_native_prototype::core::FoeRank;
use firered_native_prototype::sound::Clip;
use std::ops::Range;
use std::sync::Arc;

/// A recorded song and where it repeats (frames; the opening is everything before it).
pub(super) struct Song {
    pub clip: Arc<Clip>,
    pub repeat: Range<usize>,
}

/// Reads a .wav file's bytes and the mark Setup wrote beside it (`repeat_start`, `repeat_end` in frames, or `once`). A song
/// without a mark, or whose mark does not fit the file, is played over from its start. None for anything that is
/// not plain 16-bit PCM.
pub(super) fn read_song(bytes: &[u8], mark: Option<&str>) -> Option<Song> {
    let clip = Clip::from_wav(bytes)?;
    let frames = clip.frames();
    let once = mark.and_then(|m| serde_json::from_str::<serde_json::Value>(m).ok()).is_some_and(|m| m["once"] == true);
    // (an empty stretch is the mixer's "plays once")
    let repeat = if once { 0..0 } else { mark.and_then(|m| marked_repeat(&clip, m)).unwrap_or(0..frames) };
    Some(Song { clip: Arc::new(clip), repeat })
}

/// The repeat a mark names, when it fits: measured at the file's rate, inside the file, at least a second long.
fn marked_repeat(clip: &Clip, mark: &str) -> Option<Range<usize>> {
    let mark: serde_json::Value = serde_json::from_str(mark).ok()?;
    let (start, end) = (mark["repeat_start"].as_u64()? as usize, mark["repeat_end"].as_u64()? as usize);
    let fits = mark["sample_rate"].as_u64() == Some(u64::from(clip.rate)) && end <= clip.frames() && start < end && end - start >= clip.rate as usize;
    fits.then_some(start..end)
}

#[derive(Resource)]
pub(super) struct Music {
    pub silent: bool,
    /// The theme the game wants now (kept even when silent, so tests can check it).
    pub wanted: Option<&'static str>,
    /// The songs the opening (and the controls guide) asked for, in order, whether or not the files are there: the hidden
    /// run checks them against FireRed's (oak_speech.c).
    pub asked: Vec<&'static str>,
    /// The opening is up now (true: a new game's, false: the guide read again from OPTION), as last seen.
    opening: Option<bool>,
    /// OAK's song after the opening ends, fading out as FireRed fades it (oak_speech.c FadeOutBGM(4)): sixtieths left.
    tail: Option<f32>,
    /// The last theme logged, and the trainer's song last logged as asked (the hidden runs read these lines).
    logged: Option<&'static str>,
    logged_encounter: Option<u16>,
    /// The song the battle played last: it fades out after the battle (script_music.rs, battle_fading).
    last_battle: Option<&'static str>,
    /// What the music was asked for and when (seconds): the trainer's song when asked, and each theme as it changed. The hidden
    /// run reads it.
    pub timeline: Vec<(f64, String)>,
    pub base: PathBuf,
    current: Option<String>,
    /// An evolution scene was up on the last frame: when it ends the map's song starts again from the top (FireRed:
    /// StopMapMusic and Overworld_PlaySpecialMapMusic at EVOSTATE_END), whatever was playing (BL-3263).
    evolving: bool,
    /// A song being read from disk off the game's thread: its theme and where the result arrives.
    reading: Option<(String, std::sync::Mutex<std::sync::mpsc::Receiver<Option<Song>>>)>,
    /// The song that was read while the title's cover was up, with its theme: played at the lift (title_gate.rs).
    landed: Option<(String, Option<Song>)>,
}
impl Music {
    /// The song of the first frame is read (or there is none to read): the title waits for it (title_gate.rs, ST-1).
    pub fn read_over(&self) -> bool {
        self.reading.is_none() || self.landed.is_some() || self.current.is_some()
    }
    pub fn new(base: PathBuf, silent: bool) -> Self {
        Self {
            silent,
            wanted: None,
            asked: Vec::new(),
            opening: None,
            tail: None,
            logged: None,
            logged_encounter: None,
            last_battle: None,
            timeline: Vec::new(),
            base,
            landed: None,
            current: None,
            evolving: false,
            reading: None,
        }
    }
    pub fn stop(&mut self, sound: &mut SoundPlayer) {
        sound.sounds.stop_song();
        self.reading = None;
        self.current = None;
    }
}
/// Proof that a sound may start now; only `check` makes one.
pub(super) struct SoundGate(());

/// The gate for the music: `SoundGate::check`, except that a take with `--sound` (reel.rs) hears itself: its mixer is rendered into a file by the
/// take's own step and no device is opened (sound_device::output), so a hidden test window is no reason for silence there.
pub(super) fn music_gate(silent: bool, visible: bool, focused: bool, capturing: bool) -> Option<SoundGate> {
    SoundGate::check(silent && !capturing, visible || capturing, focused || capturing)
}

impl SoundGate {
    /// Sound may start only in a run that is not a test run (`silent`), while the window is visible and
    /// has focus. A hidden window is silent even when its run is missing from the test-run list.
    pub(super) fn check(silent: bool, visible: bool, focused: bool) -> Option<Self> {
        (!silent && visible && focused).then_some(SoundGate(()))
    }
}

/// The songs today's maps play, by their number in FireRed's song table, and the file each is rendered to
/// (U1, MUSIC-U0-what-the-file-holds.md): always by number, never by FireRed's name for a song. Pallet Town's
/// and Route 1's keep the names Setup has always used.
pub(super) const MAP_SONGS: [(u16, &str); 47] = [
    (300, "pallet"), (291, "route1"), (264, "song-264"), (273, "song-273"), (274, "song-274"), (275, "song-275"),
    (280, "song-280"), (287, "song-287"), (288, "song-288"), (289, "song-289"), (292, "song-292"), (293, "song-293"),
    (294, "song-294"), (301, "song-301"), (303, "song-303"), (304, "song-304"), (306, "song-306"), (308, "song-308"),
    (309, "song-309"), (313, "song-313"), (314, "song-314"),
    // The songs the scripts of the walked maps ask for by number (playbgm, fadenewbgm, savebgm; recipe 7): MUS_FOLLOW_ME,
    // MUS_JIGGLYPUFF, MUS_ENCOUNTER_ROCKET, MUS_OAK, MUS_SURF, MUS_ENCOUNTER_RIVAL, MUS_RIVAL_EXIT, MUS_ENCOUNTER_GYM_LEADER.
    (272, "song-272"), (276, "song-276"), (283, "song-283"), (302, "song-302"), (305, "song-305"), (315, "song-315"),
    (316, "song-316"), (342, "song-342"), (341, "song-341"),
    // 0.19.0 (recipe 10): MUS_CINNABAR and MUS_SILPH, the songs of Cinnabar Island with its Lab and of Silph Co.
    (279, "song-279"), (307, "song-307"),
    // 0.19.0 (recipe 11): MUS_NET_CENTER, MUS_SEVII_CAVE and MUS_SEVII_123, the songs of One Island's Pokemon Center, of Mt. Ember's caves and of the
    // first three islands.
    (328, "song-328"), (331, "song-331"), (335, "song-335"),
    // 0.23.0 (recipe 11): MUS_SEVII_ROUTE, MUS_SEVII_DUNGEON, MUS_SEVII_45, MUS_SEVII_67 and MUS_TRAINER_TOWER, the songs of the routes and ruins of the
    // Sevii Islands, of Four and Five Island, of Six and Seven Island and of the Trainer Tower.
    (333, "song-333"), (334, "song-334"), (336, "song-336"), (337, "song-337"), (344, "song-344"),
    // 0.24.0 (recipe 11): MUS_ENCOUNTER_DEOXYS, the song DEOXYS rises to on Birth Island (BirthIsland_Exterior_EventScript_Deoxys: playbgm).
    (343, "song-343"),
    // 0.21.0 (recipe 12): MUS_VICTORY_ROAD (Route 23, the Indigo Plateau, Lance's and the Champion's rooms) and MUS_SLOW_PALLET (the Hall of Fame).
    (295, "song-295"), (345, "song-345"),
    // MUS_CREDITS: the credits' scene at the Indigo Plateau's door.
    (290, "song-290"),
    // 0.24.0 (recipe 13): MUS_VS_MEWTWO, the song of the battle with MEWTWO in Cerulean Cave.
    (340, "song-340"),
    // The promo reel's two tunes (reel.rs, D-1266): MUS_TITLE and MUS_VS_GYM_LEADER, asked for by number by the film mode's music take; no map plays them.
    (278, "song-278"), (296, "song-296"),
];

/// The file a song number is rendered to, whatever the number: `song-<n>`, but for Pallet Town's and Route 1's, which keep the names Setup has always used. A script's
/// or the save's song is looked up by this (every rendered file by number), not only in `MAP_SONGS` (audio census, rule 1). The names are made once and kept.
pub(super) fn song_file(song: u16) -> &'static str {
    static NAMES: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<u16, &'static str>>> = std::sync::OnceLock::new();
    match song {
        300 => "pallet",
        291 => "route1",
        n => {
            let mut names = NAMES.get_or_init(Default::default).lock().unwrap();
            names.entry(n).or_insert_with(|| Box::leak(format!("song-{n}").into_boxed_str()))
        }
    }
}

/// MUS_NONE: a map that has no song (Birth Island's outside and harbour); the game is silent there until a script asks for one.
pub const MUS_NONE: u16 = 0xFFFF;

/// A map's song's file name, silence for a map with none (MUS_NONE), or Pallet Town's for a song this game does not render.
pub(super) fn map_song(song: u16) -> &'static str {
    if song == MUS_NONE {
        return NO_SONG;
    }
    MAP_SONGS.iter().find(|(n, _)| *n == song).map_or("pallet", |(_, f)| f)
}

/// FadeOutBGM(4) (oak_speech.c Task_OakSpeech_FadeOutBGM): the song falls by a sixty-fourth every four frames.
pub(super) const OAK_FADE_FRAMES: f32 = 256.;

/// What the opening and the guide make of the song: while one is up, its own (a file Setup has not made is silence, never the
/// map's song); when a NEW GAME's has just ended, OAK's song as it fades out; otherwise the map's own, as before.
pub(super) fn opening_theme(own: Option<&'static str>, fading: bool, map: &'static str, exists: &dyn Fn(&str) -> bool) -> &'static str {
    let pick = |t: &'static str| if exists(t) { t } else { NO_SONG };
    match (own, fading) {
        (Some(t), _) => pick(t),
        (None, true) => pick("song-292"),
        (None, false) => map,
    }
}

/// The files of the songs a trainer plays when he spots the player (PlayTrainerEncounterMusic's MUS_ENCOUNTER_ROCKET, GIRL and
/// BOY: FireRed's numbers 283, 284 and 285), by number as every map song is. Which trainer plays which is FireRed's own table
/// (the imported core data), not a list here.
pub(super) fn encounter_file(song: u16) -> Option<&'static str> {
    match song {
        283 => Some("song-283"),
        284 => Some("song-284"),
        285 => Some("song-285"),
        _ => None,
    }
}

/// No song at all: the silence FireRed makes under the catch's fanfare.
pub(super) const NO_SONG: &str = "";

/// MUS_CYCLING (282, songs.h), by the name the music files carry (`song-<number>`).
pub(super) const BIKE_SONG: &str = "song-282";

/// MUS_VS_LEGEND (341): the song of a legendary battle (battle_setup.c StartLegendaryBattle: ARTICUNO, ZAPDOS, MOLTRES, HO-OH, LUGIA). Setup's music group
/// renders it as `song-341`; an install without it keeps the wild battle's own song.
pub(super) const LEGEND_SONG: &str = "song-341";

/// MUS_VS_MEWTWO (340): the song StartLegendaryBattle plays for MEWTWO (battle_setup.c), recorded in `Battle::legendary_song`.
pub(super) const MEWTWO_SONG: &str = "song-340";
pub(super) const MEWTWO_SONG_NUMBER: u16 = 340;

/// MUS_VS_DEOXYS (339): the song StartLegendaryBattle plays for DEOXYS (battle_setup.c 362-363).
pub(super) const DEOXYS_SONG: &str = "song-339";
pub(super) const DEOXYS_SONG_NUMBER: u16 = 339;

/// The song of a legendary battle: MEWTWO's own, DEOXYS's own, or MUS_VS_LEGEND's (StartLegendaryBattle's switch on the kind).
fn legendary_theme(battle: &firered_native_prototype::battle::Battle) -> &'static str {
    match battle.legendary_song {
        MEWTWO_SONG_NUMBER => MEWTWO_SONG,
        DEOXYS_SONG_NUMBER => DEOXYS_SONG,
        _ => LEGEND_SONG,
    }
}

/// The song number StartLegendaryBattle records for a kind (`Battle::legendary_song`): 340 for MEWTWO, 339 for DEOXYS, 0 (MUS_VS_LEGEND) for the rest.
/// `id_of` finds a species' number by its FireRed name.
pub(super) fn legendary_song_of(id_of: &dyn Fn(&str) -> Option<u16>, species: u16) -> u16 {
    if id_of("SPECIES_MEWTWO") == Some(species) {
        MEWTWO_SONG_NUMBER
    } else if id_of("SPECIES_DEOXYS") == Some(species) {
        DEOXYS_SONG_NUMBER
    } else {
        0
    }
}

/// MUS_TITLE (278): the title screen's song (title_screen.c 389); `exists` finds a rendered file. None where it is not rendered (the title keeps what it had).
pub(super) fn title_theme(title: bool, exists: &dyn Fn(&str) -> bool) -> Option<&'static str> {
    let file = song_file(278);
    (title && exists(file)).then_some(file)
}

/// What travel plays over the map's song: surfing's over cycling's.
pub(super) fn travel_theme(title: bool, cycling: bool, surfing: bool, region_section: &str, exists: &dyn Fn(&str) -> bool) -> Option<&'static str> {
    // (the title keeps its own, whatever the save behind it was doing)
    if title {
        return None;
    }
    surfing_theme(surfing, region_section, exists).or_else(|| cycling_theme(cycling, region_section, exists))
}

/// The theme with the intro film's say: `film` is None while no film plays, else the song the film has asked for (`intro_film::song_at`).
pub(super) fn with_film(theme: &'static str, film: Option<Option<u16>>, exists: &dyn Fn(&str) -> bool) -> &'static str {
    match film {
        None => theme,
        Some(song) => song.and_then(|n| script_song_file(n, exists)).unwrap_or(NO_SONG),
    }
}

/// A song a script or the save asked for: its rendered file by number, or None where no file is installed.
pub(super) fn script_song_file(song: u16, exists: &dyn Fn(&str) -> bool) -> Option<&'static str> {
    let file = song_file(song);
    exists(file).then_some(file)
}

/// MUS_VS_GYM_LEADER (296): the battle song against a Gym Leader or one of the Elite Four (pokemon.c GetBattleBGM, by trainer class). Setup's music group
/// renders it as `song-296`; an install without it keeps the ordinary trainer battle's own song.
pub(super) const GYM_LEADER_SONG: &str = "song-296";
/// MUS_VS_CHAMPION (299): the battle song against the Champion (GetBattleBGM). An install without `song-299` keeps the ordinary trainer battle's song.
pub(super) const CHAMPION_SONG: &str = "song-299";
/// MUS_VICTORY_GYM_LEADER (312): the song after beating a Gym Leader or the Champion (battle_main.c, the win's switch on the trainer class; the Elite Four's
/// win has the ordinary trainer's). An install without `song-312` keeps the ordinary trainer victory song.
pub(super) const GYM_LEADER_VICTORY_SONG: &str = "song-312";

/// The song of a trainer battle by the trainer's class: GetBattleBGM's switch (CHAMPION; LEADER and ELITE_FOUR; every other class MUS_VS_TRAINER).
fn trainer_battle_song(rank: FoeRank) -> &'static str {
    match rank {
        FoeRank::Champion => CHAMPION_SONG,
        FoeRank::Leader | FoeRank::EliteFour => GYM_LEADER_SONG,
        FoeRank::Ordinary => "battle_trainer",
    }
}

/// The song after winning a trainer battle by the trainer's class: LEADER and CHAMPION play MUS_VICTORY_GYM_LEADER, every other class (the Elite Four too)
/// MUS_VICTORY_TRAINER.
fn trainer_victory_song(rank: FoeRank) -> &'static str {
    match rank {
        FoeRank::Champion | FoeRank::Leader => GYM_LEADER_VICTORY_SONG,
        FoeRank::EliteFour | FoeRank::Ordinary => "victory_trainer",
    }
}

/// A class's song for an install that has not rendered it (Setup's music group, recipe row "boss-battle-songs"): the ordinary trainer's song of the same
/// moment (battle or victory), as before; every other theme unchanged. `exists` says whether a song's file is there.
pub(super) fn without_file(theme: &'static str, exists: &dyn Fn(&str) -> bool) -> &'static str {
    match theme {
        GYM_LEADER_SONG | CHAMPION_SONG if !exists(theme) => "battle_trainer",
        GYM_LEADER_VICTORY_SONG if !exists(theme) => "victory_trainer",
        _ => theme,
    }
}

/// The song while riding (bike.c GetOnOffBike: the bike song replaces the map's where Overworld_MusicCanOverrideMapMusic allows):
/// the bike's song, or silence when Setup has not made it (the music group does not render it yet); None when not riding or the
/// map keeps its own.
pub(super) fn cycling_theme(mounted: bool, region_section: &str, exists: &dyn Fn(&str) -> bool) -> Option<&'static str> {
    if !mounted || !firered_native_prototype::riding::bike_song_allowed(region_section) {
        return None;
    }
    Some(if exists(BIKE_SONG) { BIKE_SONG } else { NO_SONG })
}

/// MUS_SURF (305, songs.h), by the name the music files carry.
pub(super) const SURF_SONG: &str = "song-305";

/// The song while surfing (overworld.c Overworld_PlaySpecialMapMusic, FldEff_UseSurf: MUS_SURF replaces the map's where
/// Overworld_MusicCanOverrideMapMusic allows, the same sections as the bicycle's): the surf song, or silence when Setup has not made
/// it; None when not on the water or the map keeps its own. On land again the map's own song returns (the next frame's theme).
pub(super) fn surfing_theme(surfing: bool, region_section: &str, exists: &dyn Fn(&str) -> bool) -> Option<&'static str> {
    if !surfing || !firered_native_prototype::riding::bike_song_allowed(region_section) {
        return None;
    }
    Some(if exists(SURF_SONG) { SURF_SONG } else { NO_SONG })
}

/// The theme for what is on screen: the map's own song on the field; in battle the wild or trainer battle
/// theme, then the matching victory theme once you win, until you return. `ball_in_play`: a ball
/// is still flying or rocking, so a catch the battle already knows about has not been seen yet and the
/// battle theme goes on (owner, 2026-11-29: the catch music played during the ball's animation).
///
/// A catch has its own music (BL-3203; FireRed never plays the wild victory theme for one, which starts only with
/// the experience, battle_script_commands.c 3219): the battle's song until the click stops every song
/// (`songs_stopped`: SpriteCB_ThrowBall_DoClick's m4aMPlayAllStop, with the fanfare MUS_CAUGHT_INTRO over the
/// silence), then, once the ball is done, the song under "Gotcha!" and the lines after it (battle_message.c 475,
/// PLAY_BGM MUS_CAUGHT) until you return.
pub(super) fn theme(song: u16, battle_active: bool, battle: &firered_native_prototype::battle::Battle, ball_in_play: bool, win_reached: bool, songs_stopped: bool) -> &'static str {
    if battle_active && battle.caught {
        return match (ball_in_play, songs_stopped) {
            (false, _) => "caught",
            (true, true) => NO_SONG,
            (true, false) if battle.is_wild && battle.legendary => legendary_theme(battle),
            (true, false) if battle.is_wild => "battle_wild",
            (true, false) => "battle_trainer",
        };
    }
    if battle_active {
        // The win music is an event of the show at FireRed's own place in its script (the director's `win_music`), not the
        // battle's state: the engine knows the win while the screen still shows the last turn.
        let won = battle.winner == Some(0) && win_reached && !ball_in_play;
        return match (battle.is_wild, won) {
            (true, false) if battle.legendary => legendary_theme(battle),
            (true, false) => "battle_wild",
            (true, true) => "victory_wild",
            (false, false) => trainer_battle_song(battle.foe_rank),
            (false, true) => trainer_victory_song(battle.foe_rank),
        };
    }
    map_song(song)
}

pub(super) fn update(
    s: Res<Simulation>,
    p: Res<Preferences>,
    mut music: ResMut<Music>,
    mut sound: ResMut<SoundPlayer>,
    window: Single<&Window, With<PrimaryWindow>>,
    battle: Res<super::battle_screen::Screen>,
    director: Res<super::battle_director::Director>,
    evolution: Res<super::evolution_screen::Evolution>,
    welcome: Res<super::welcome_screen::WelcomeScreen>,
    field: Res<super::field_screen::Field>,
    time: Res<Time>,
    mut told: Local<bool>,
    mut script: ResMut<super::script_music::ScriptMusic>,
    gate: Option<Res<super::title_gate::TitleGate>>,
    capture: Option<Res<super::reel::SoundCapture>>,
    film: Option<Res<super::intro_film_play::Film>>,
) {
    // The song is read while the title's cover is up and played at the lift, not before (title_gate.rs, ST-4).
    let held = !super::title_gate::allows(gate.as_deref());
    if held && music.landed.is_some() {
        return;
    }
    if !held {
        if let Some((name, song)) = music.landed.take() {
            music.stop(&mut sound);
            match song {
                Some(song) => sound.sounds.start_song(song.clip, song.repeat),
                None => eprintln!("Cannot play music file for {name}"),
            }
            music.current = Some(name);
            return;
        }
    }
    // The map's own song, or the one a script asked for and FireRed's overworld keeps (script_music.rs).
    let default = s.world.map(&s.game.map).music;
    script.note_battle(battle.active);
    let (song, from_script) = script.field_song(default);
    // A battle the director does not direct (the old screen) has no show to wait for: its win starts the music.
    let mut theme = theme(song, battle.active, &battle.battle, director.player.ball_in_play(), director.win_music() || !battle.integrated, director.player.songs_stopped);
    // An import from before the catch had its own song (FireRed music recipe 5 and older, when the player's file has
    // moved and the update could not add it): the wild victory theme, as before.
    if theme == "caught" && !music.base.join("music").join("caught.wav").exists() {
        theme = "victory_wild";
    }
    // An install whose music group has not rendered MEWTWO's song yet (recipe 13): the legendary battles' song.
    if theme == MEWTWO_SONG && !music.base.join("music").join(format!("{MEWTWO_SONG}.wav")).exists() {
        theme = LEGEND_SONG;
    }
    // The same for DEOXYS's (339).
    if theme == DEOXYS_SONG && !music.base.join("music").join(format!("{DEOXYS_SONG}.wav")).exists() {
        theme = LEGEND_SONG;
    }
    // An install whose music group has not rendered the legendary battle's song yet: the wild battle's own.
    if theme == LEGEND_SONG && !music.base.join("music").join(format!("{LEGEND_SONG}.wav")).exists() {
        theme = "battle_wild";
    }
    // An install whose music group has not rendered the Gym Leaders', the Champion's or their victory song yet: the ordinary trainer's.
    theme = without_file(theme, &|f| music.base.join("music").join(format!("{f}.wav")).exists());
    // An import from before every map had its song (FireRed music recipe 2) has Pallet Town's and Route 1's
    // only: Route 1's song on Route 1, Pallet Town's everywhere else, as before.
    if !battle.active && !from_script && theme != NO_SONG && !music.base.join("music").join(format!("{theme}.wav")).exists() {
        theme = if song == 291 { "route1" } else { "pallet" };
    }
    // A song a script asked for: through the same file names every song has; a song with no file in the installed set is
    // silence, with one line in the log and a count (never Pallet Town's song in its place, never a panic).
    if !battle.active && from_script {
        let file = script_song_file(song, &|f: &str| music.base.join("music").join(format!("{f}.wav")).exists());
        theme = match file {
            Some(f) => f,
            None => {
                if song != super::script_music::NO_SONG {
                    script.note_unrendered(song);
                }
                NO_SONG
            }
        };
    }
    // The title screen: FireRed's title song, not the save's map song behind it (title_screen.c 389).
    if p.title {
        if let Some(t) = title_theme(true, &|f: &str| music.base.join("music").join(format!("{f}.wav")).exists()) {
            theme = t;
        }
    }
    // The battle's song fades out after the battle (FadeOutMapMusic(5)) before the map's starts from the top; the volume is the
    // script music's (the fade's steps).
    if battle.active {
        music.last_battle = Some(theme);
    } else if script.battle_fading() {
        if let Some(t) = music.last_battle {
            theme = t;
        }
    } else {
        music.last_battle = None;
    }
    // Riding and surfing: MUS_CYCLING, MUS_SURF (a file Setup has not made is silence, the bike's said once in the log).
    if !battle.active && !from_script {
        let cycling = s.game.mount.is_some_and(|m| !(s.game.sky_pass.modern && firered_native_prototype::flight::is_flyer(m.species)));
        if let Some(t) = travel_theme(p.title, cycling, s.game.surf.is_some(), &s.world.map(&s.game.map).region_section, &|t: &str| music.base.join("music").join(format!("{t}.wav")).exists()) {
            if t == NO_SONG && cycling && s.game.surf.is_none() && !*told {
                *told = true;
                eprintln!("[music] riding: MUS_CYCLING ({BIKE_SONG}) is not in the installed music set: silent while riding");
            }
            theme = t;
        }
    }
    // When the scene ends the map's song starts again from the top, whatever the scene left playing (BL-3263).
    if music.evolving && evolution.run.is_none() && evolution.hatch.is_none() {
        music.stop(&mut sound);
    }
    music.evolving = evolution.run.is_some() || evolution.hatch.is_some();
    // The evolution scene's own music: silence, then FireRed's evolution song (a missing file leaves the map's song as it is).
    if let Some(own) = evolution.theme().filter(|t| *t == NO_SONG || music.base.join("music").join(format!("{t}.wav")).exists()) {
        theme = own;
    }
    // The opening's own songs (FireRed's, by step: Welcome::theme), never the map's under it; a file Setup has not made is
    // silence, not Pallet Town's song.
    // A trainer who has spotted the player (or been talked to) plays his own song until the battle's takes over. An install whose
    // music set is older than the songs is silent for it (one line in the log), never the map's song nor a failure.
    if let (Some(n), false) = (field.encounter, battle.active) {
        if let Some(file) = encounter_file(n) {
            if music.logged_encounter != Some(n) {
                music.logged_encounter = Some(n);
                eprintln!("[music] {:.2}s a trainer spots the player: {file}", time.elapsed_secs_f64());
                music.timeline.push((time.elapsed_secs_f64(), format!("encounter {file}")));
            }
            if music.base.join("music").join(format!("{file}.wav")).exists() {
                theme = file;
            } else {
                if music.logged != Some(NO_SONG) {
                    eprintln!("[music] {file}.wav is not in this install's music (Setup's music group is older): silence");
                }
                theme = NO_SONG;
            }
        }
    } else {
        music.logged_encounter = None;
    }
    let own = welcome.welcome.as_ref().map(|w| (w.theme(), w.guide_only));
    match own {
        Some((t, guide)) => {
            if music.asked.last() != Some(&t) {
                music.asked.push(t);
            }
            music.opening = Some(guide);
            music.tail = None;
        }
        None => {
            // A new game's opening has just ended: OAK's song goes on and fades out (the guide read again leaves no tail).
            if music.opening == Some(false) {
                music.tail = Some(OAK_FADE_FRAMES);
            }
            music.opening = None;
        }
    }
    if let Some(left) = music.tail {
        let left = left - time.delta_secs() * 60.;
        music.tail = (left > 0.).then_some(left);
    }
    let fade = music.tail.map_or(1., |l| l / OAK_FADE_FRAMES);
    sound.sounds.set_music_fade(fade * script.volume());
    {
        let base = music.base.clone();
        let exists = |t: &str| base.join("music").join(format!("{t}.wav")).exists();
        if own.is_some() || music.tail.is_some() {
            theme = opening_theme(own.map(|o| o.0), music.tail.is_some(), theme, &exists);
        }
    }
    // The intro film's own song, over whatever the launcher or a battle of its own asks for.
    let film = film.and_then(|f| f.frame()).map(firered_native_prototype::intro_film::song_at);
    theme = with_film(theme, film, &|t: &str| music.base.join("music").join(format!("{t}.wav")).exists());
    music.wanted = Some(theme);
    if music.logged != Some(theme) {
        eprintln!("[music] {:.2}s the field's music is {}", time.elapsed_secs_f64(), if theme.is_empty() { "silence" } else { theme });
        music.logged = Some(theme);
        music.timeline.push((time.elapsed_secs_f64(), format!("theme {theme}")));
    }
    if theme == NO_SONG {
        // Every song stops (the catch's fanfare plays over the silence; it is an effect, sound_hooks.rs).
        if music.current.is_some() || music.reading.is_some() {
            music.stop(&mut sound);
        }
        return;
    }
    let Some(_gate) = music_gate(music.silent, window.visible, window.focused, capture.as_ref().is_some_and(|c| c.active())).filter(|_| p.music) else {
        // Music switched off, or a test run: silence. The window hidden or behind another: the song is kept where
        // it is (the sound device is closed, so nothing of it is played), to go on from there when the player
        // comes back; any other song is dropped.
        let waiting = p.music && !music.silent && music.current.as_deref() == Some(theme);
        let active = music.current.is_some() || music.reading.is_some();
        if !waiting && active {
            music.stop(&mut sound);
        }
        return;
    };
    if music.current.as_deref() == Some(theme) {
        return;
    }
    // Battle themes come from importing FireRed with setup 0.3.0 or later; an older import has only
    // the field themes, so battles stay quiet as before.
    if !music.base.join("music").join(format!("{theme}.wav")).exists() && theme.starts_with(['b', 'v']) {
        music.stop(&mut sound);
        music.current = Some(theme.into());
        return;
    }
    let path = music.base.join("music").join(format!("{theme}.wav"));
    let mark = path.with_extension("loop.json");
    // A song is read off the game's thread (the largest is 27 MB), so changing theme never holds a frame up; the
    // song before it stops now, as it always has.
    if music.reading.as_ref().is_none_or(|(name, _)| name != theme) {
        if music.current.is_some() {
            music.stop(&mut sound);
        }
        let (send, receive) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let song = std::fs::read(&path).ok().and_then(|bytes| read_song(&bytes, std::fs::read_to_string(&mark).ok().as_deref()));
            let _ = send.send(song);
        });
        music.reading = Some((theme.into(), std::sync::Mutex::new(receive)));
        return;
    }
    // Still reading: wait. A reader that died without an answer counts as no song.
    let arrived = music.reading.as_ref().and_then(|(_, r)| r.lock().ok().map(|r| r.try_recv()));
    let song = match arrived {
        Some(Err(std::sync::mpsc::TryRecvError::Empty)) => return,
        Some(Ok(song)) => song,
        _ => None,
    };
    // Read: kept until the lift, then played (the read is done; the title is not).
    if held {
        music.landed = Some((theme.to_string(), song));
        return;
    }
    music.stop(&mut sound);
    match song {
        Some(song) => sound.sounds.start_song(song.clip, song.repeat),
        None => eprintln!("Cannot play music file for {theme}"),
    }
    music.current = Some(theme.into());
}

#[cfg(test)]
mod tests {
    use super::{travel_theme, with_film, CHAMPION_SONG, DEOXYS_SONG, FoeRank, GYM_LEADER_SONG, GYM_LEADER_VICTORY_SONG, LEGEND_SONG, MEWTWO_SONG, NO_SONG, SoundGate, legendary_song_of, music_gate, read_song, script_song_file, song_file, theme, title_theme, without_file};

    /// Audio census rule 1: a script's or the save's song is found by its number among every rendered file, not only the maps' songs: the Champion's room's victory
    /// song (312) and the bikers' (285) are in none of the map lists.
    #[test]
    fn a_script_song_is_found_by_its_number_among_every_rendered_file() {
        let all = |f: &str| matches!(f, "song-312" | "song-285" | "song-278" | "pallet");
        assert_eq!(script_song_file(312, &all), Some("song-312"), "the Champion's victory song stays on in the room");
        assert_eq!(script_song_file(285, &all), Some("song-285"), "Three Island's bikers and Two Island's scene");
        assert_eq!(script_song_file(300, &all), Some("pallet"), "Pallet's keeps its old name");
        assert_eq!(script_song_file(291, &|f: &str| f == "route1"), Some("route1"));
        assert_eq!(script_song_file(340, &all), None, "no file installed: no song");
        assert_eq!(song_file(339), "song-339");
    }

    /// Audio census must-fix 14: `playbgm MUS_ENCOUNTER_BOY` (Three Island's bikers, Two Island's scene) asks for song 285; the script's music holds it and the
    /// lookup by number finds its rendered file.
    #[test]
    fn a_script_that_plays_the_boys_encounter_song_asks_for_it_and_gets_its_file() {
        use super::super::script_music::{Cmd, ScriptMusic};
        let number = firered_native_prototype::sound_names::SONG_NAMES.iter().position(|n| *n == "MUS_ENCOUNTER_BOY").unwrap() as u16;
        assert_eq!(number, 285, "the name the script carries is song 285");
        let mut script = ScriptMusic::new();
        script.sync("three_island", 300, false, script.saved());
        script.command(Cmd::Play { song: number, save: false }, 300);
        let (song, from_script) = script.field_song(300);
        assert_eq!((song, from_script), (285, true), "the script's song is the one asked for, not the map's");
        assert_eq!(script_song_file(song, &|f: &str| f == "song-285"), Some("song-285"), "and its rendered file is found");
        assert_eq!(script_song_file(song, &|_: &str| false), None, "with no file installed it is silence, never another map's song");
    }

    /// Audio census must-fix 2: DEOXYS's battle has its own song; MEWTWO's too; the others MUS_VS_LEGEND.
    #[test]
    fn a_legendary_battle_has_the_song_of_its_kind() {
        let ids = |n: &str| match n {
            "SPECIES_MEWTWO" => Some(150),
            "SPECIES_DEOXYS" => Some(386),
            "SPECIES_ARTICUNO" => Some(144),
            _ => None,
        };
        assert_eq!(legendary_song_of(&ids, 150), 340);
        assert_eq!(legendary_song_of(&ids, 386), 339);
        assert_eq!(legendary_song_of(&ids, 144), 0);
        let data = firered_native_prototype::battle::Data::source();
        let mut b = firered_native_prototype::battle::Battle::new(&data, 1);
        b.is_wild = true;
        b.legendary = true;
        b.legendary_song = 339;
        assert_eq!(theme(291, true, &b, false, true, false), DEOXYS_SONG);
        b.legendary_song = 340;
        assert_eq!(theme(291, true, &b, false, true, false), MEWTWO_SONG);
        b.legendary_song = 0;
        assert_eq!(theme(291, true, &b, false, true, false), LEGEND_SONG);
    }

    /// Audio census must-fix 8: the title plays MUS_TITLE where it is rendered, nothing of its own where it is not.
    #[test]
    fn the_title_plays_its_own_song_where_it_is_rendered() {
        assert_eq!(title_theme(true, &|f: &str| f == "song-278"), Some("song-278"));
        assert_eq!(title_theme(false, &|f: &str| f == "song-278"), None, "off the title: the map's");
        assert_eq!(title_theme(true, &|_: &str| false), None, "not rendered: the title keeps what it had");
    }

    /// The launcher opens on the newest save: one made on a bicycle or on the water must not take the title's song away.
    #[test]
    fn a_save_made_riding_or_surfing_leaves_the_title_s_song() {
        for (cycling, surfing) in [(true, false), (false, true)] {
            assert_eq!(travel_theme(true, cycling, surfing, "MAPSEC_ROUTE_1", &|_| true), None);
            assert!(travel_theme(false, cycling, surfing, "MAPSEC_ROUTE_1", &|_| true).is_some(), "off the title it plays");
        }
    }

    /// The launcher is up while the intro film plays, and its fight is a battle: the film's own song plays over both.
    #[test]
    fn the_film_s_song_wins_over_the_title_s_and_over_a_battle_s() {
        let all = |_: &str| true;
        assert_eq!(with_film("song-278", Some(Some(321)), &all), "song-321");
        assert_eq!(with_film("battle_trainer", Some(Some(277)), &all), "song-277");
        assert_eq!(with_film("song-278", Some(None), &all), NO_SONG, "silent before the star");
        assert_eq!(with_film("song-278", Some(Some(277)), &|_| false), NO_SONG, "a song Setup has not made is silence, not the title's");
        assert_eq!(with_film("song-278", None, &all), "song-278", "no film");
    }

    /// A two-channel, 16-bit file of `frames` frames at 32768 a second, as Setup records them.
    fn wav(frames: usize) -> Vec<u8> {
        let data = frames * 4;
        let mut b = Vec::new();
        b.extend(b"RIFF");
        b.extend((36 + data as u32).to_le_bytes());
        b.extend(b"WAVEfmt ");
        b.extend(16u32.to_le_bytes());
        b.extend(1u16.to_le_bytes());
        b.extend(2u16.to_le_bytes());
        b.extend(32768u32.to_le_bytes());
        b.extend((32768u32 * 4).to_le_bytes());
        b.extend(4u16.to_le_bytes());
        b.extend(16u16.to_le_bytes());
        b.extend(b"data");
        b.extend((data as u32).to_le_bytes());
        b.resize(44 + data, 0);
        b
    }

    /// MU-15: the repeat is what the mark names (the opening is everything before it); a mark that does not fit
    /// the file, or no mark, plays the whole file over from its start.
    #[test]
    fn a_song_s_opening_and_repeat_come_from_setup_s_mark() {
        let mark = |start: usize, end: usize, rate: u32| format!(r#"{{"repeat_start": {start}, "repeat_end": {end}, "sample_rate": {rate}}}"#);
        let repeat = |bytes: Vec<u8>, m: Option<String>| read_song(&bytes, m.as_deref()).map(|s| s.repeat);
        assert_eq!(repeat(wav(100_000), Some(mark(20_000, 100_000, 32768))), Some(20_000..100_000));
        // No opening at all: the repeat is the whole file.
        assert_eq!(repeat(wav(100_000), Some(mark(0, 100_000, 32768))), Some(0..100_000));
        // Past the file's end, backwards, shorter than a second, another rate, not a mark, no mark: the whole file over.
        for bad in [mark(20_000, 100_001, 32768), mark(60_000, 50_000, 32768), mark(90_000, 100_000, 32768), mark(20_000, 100_000, 44100), "{}".to_string()] {
            assert_eq!(repeat(wav(100_000), Some(bad.clone())), Some(0..100_000), "{bad}");
        }
        assert_eq!(repeat(wav(100_000), None), Some(0..100_000));
        // Not a file at all.
        assert!(read_song(b"RIFF", None).is_none());
        // Setup's recorder writes this mark, by these names.
        let script = include_str!("../tools/import_music.py");
        for key in ["'repeat_start'", "'repeat_end'", "'sample_rate'", ".loop.json"] {
            assert!(script.contains(key), "import_music.py does not write {key}");
        }
    }

    /// The intro film's two songs end on their own in FireRed (no repeat mark in their .mid files): Setup says so, and they are not begun again.
    #[test]
    fn a_song_setup_marks_once_plays_once_and_stops() {
        let song = read_song(&wav(100_000), Some(r#"{"once": true}"#)).unwrap();
        assert!(song.repeat.is_empty(), "{:?}", song.repeat);
        let script = include_str!("../tools/import_music.py");
        assert!(script.contains("'once'"), "import_music.py does not write the mark");
    }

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
    /// A take with `--sound` hears its music (it goes into the file, no device is opened); a test run without it, a hidden window and a
    /// window behind another stay silent, as before.
    #[test]
    fn a_take_with_sound_hears_its_music_and_nothing_else_changes() {
        assert!(music_gate(true, false, false, true).is_some());
        assert!(music_gate(true, true, true, false).is_none());
        assert!(music_gate(false, false, true, false).is_none());
        assert!(music_gate(false, true, false, false).is_none());
        assert!(music_gate(false, true, true, false).is_some());
    }
    use firered_native_prototype::battle::{Battle, Data};

    /// U1: every song a map of today's world names is one the game renders and plays, and Setup's renderer
    /// makes the same list (import_music.py), so no map falls back to Pallet Town's song by accident.
    #[test]
    fn every_map_s_song_is_rendered_and_played() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let missing: Vec<(String, u16)> = world.maps.iter().filter(|m| m.music != super::MUS_NONE && !super::MAP_SONGS.iter().any(|(n, _)| *n == m.music)).map(|m| (m.id.clone(), m.music)).collect();
        assert!(missing.is_empty(), "maps whose song is not rendered: {missing:?}");
        let script = include_str!("../tools/import_music.py");
        for (n, file) in super::MAP_SONGS {
            assert!(script.contains(&n.to_string()), "import_music.py does not render song {n} ({file})");
        }
        assert_eq!(super::map_song(308), "song-308", "Cerulean City's song, by number");
    }

    /// RD-5: Setup renders MUS_CYCLING (282) as the file the riding song is looked up by (recipe 9), and the song plays only where FireRed's rule allows.
    #[test]
    fn setup_renders_the_bike_song_the_riding_rule_asks_for() {
        let script = include_str!("../tools/import_music.py");
        assert!(script.contains("MAP_SONGS+=[282]"), "import_music.py does not render MUS_CYCLING (282)");
        assert_eq!(super::BIKE_SONG, format!("song-{}", 282));
        assert_eq!(super::cycling_theme(true, "MAPSEC_ROUTE_1", &|t| t == super::BIKE_SONG), Some(super::BIKE_SONG));
        assert_eq!(super::cycling_theme(false, "MAPSEC_ROUTE_1", &|_| true), None, "on foot the map's own song plays");
    }

    #[test]
    fn music_follows_the_field_and_battles() {
        let data = Data::source();
        let mut b = Battle::new(&data, 1);
        assert_eq!(theme(300, false, &b, false, true, false), "pallet");
        assert_eq!(theme(291, false, &b, false, true, false), "route1");
        // Each map's own song by its number: Cerulean City's is the one FireRed calls "Fuchsia" (308).
        assert_eq!(theme(308, false, &b, false, true, false), "song-308");
        assert_eq!(theme(9999, false, &b, false, true, false), "pallet", "a song this game does not render");
        b.is_wild = true;
        assert_eq!(theme(291, true, &b, false, true, false), "battle_wild");
        // StartLegendaryBattle: MUS_VS_LEGEND until the win (the wild victory theme after it, as FireRed's).
        b.legendary = true;
        assert_eq!(theme(291, true, &b, false, true, false), LEGEND_SONG);
        b.winner = Some(0);
        assert_eq!(theme(291, true, &b, false, true, false), "victory_wild");
        b.winner = None;
        // MEWTWO's own song (MUS_VS_MEWTWO, 340), recorded by StartLegendaryBattle; the import renders it (recipe 13).
        b.legendary_song = 340;
        assert_eq!(theme(291, true, &b, false, true, false), MEWTWO_SONG);
        assert!(include_str!("../tools/import_music.py").contains("MAP_SONGS+=[340]"));
        b.legendary_song = 0;
        b.legendary = false;
        // BL-3203, a catch as FireRed plays it: the battle's song while the ball flies and rocks; silence from the
        // click's fanfare on; the catch's own song once the ball is done, never the wild victory theme.
        b.caught = true;
        assert_eq!(theme(291, true, &b, true, true, false), "battle_wild", "the ball is still flying or rocking");
        assert_eq!(theme(291, true, &b, true, true, true), NO_SONG, "the click has stopped every song: the fanfare plays over silence");
        assert_eq!(theme(291, true, &b, false, true, true), "caught", "the ball is done: the catch's own song");
        assert_eq!(theme(291, true, &b, false, true, false), "caught", "a battle with no show of the ball: the catch's song at once");
        b.caught = false;
        assert_eq!(theme(291, true, &b, true, true, true), "battle_wild", "no catch: nothing stops the battle's song");
        b.winner = Some(0);
        assert_eq!(theme(291, true, &b, false, true, false), "victory_wild", "a win by the experience line");
        assert_eq!(theme(291, true, &b, false, false, false), "battle_wild", "not before the show reaches it");
        b.winner = Some(2); // ran away
        assert_eq!(theme(291, true, &b, false, true, false), "battle_wild");
        b.is_wild = false;
        b.winner = None;
        assert_eq!(theme(300, true, &b, false, true, false), "battle_trainer");
        b.winner = Some(0);
        assert_eq!(theme(300, true, &b, false, true, false), "victory_trainer");
        assert_eq!(theme(291, false, &b, false, true, false), "route1", "back on the field after the battle");
    }

    /// FireRed picks a trainer battle's song by the trainer's class (pokemon.c GetBattleBGM): MUS_VS_GYM_LEADER (296) for a LEADER and an ELITE_FOUR,
    /// MUS_VS_CHAMPION (299) for the CHAMPION, MUS_VS_TRAINER (297) for every other class; after the win MUS_VICTORY_GYM_LEADER (312) for a LEADER and the
    /// CHAMPION, MUS_VICTORY_TRAINER (310) for the rest (battle_main.c 3742-3750). The class is the one the imported trainer data holds.
    #[test]
    fn a_trainer_battle_plays_the_song_of_the_trainer_s_class() {
        let core = firered_native_prototype::core::Data::source();
        let data = Data::source();
        let by_key = |key: &str| core.trainers.values().find(|t| t.key == key).unwrap_or_else(|| panic!("no trainer {key}"));
        let mut b = Battle::new(&data, 1);
        b.is_wild = false;
        let heard = |b: &mut Battle, key: &str| -> (&'static str, &'static str) {
            b.foe_rank = by_key(key).rank();
            b.winner = None;
            let fight = theme(300, true, b, false, true, false);
            b.winner = Some(0);
            let win = theme(300, true, b, false, true, false);
            (fight, win)
        };
        // A Gym Leader: song 296, the win 312.
        assert_eq!(heard(&mut b, "TRAINER_LEADER_BROCK"), ("song-296", "song-312"));
        assert_eq!(heard(&mut b, "TRAINER_LEADER_GIOVANNI"), ("song-296", "song-312"));
        // The Elite Four: song 296, and the ordinary trainer's win (310).
        for key in ["TRAINER_ELITE_FOUR_LORELEI", "TRAINER_ELITE_FOUR_BRUNO", "TRAINER_ELITE_FOUR_AGATHA", "TRAINER_ELITE_FOUR_LANCE", "TRAINER_ELITE_FOUR_LORELEI_2"] {
            assert_eq!(heard(&mut b, key), ("song-296", "victory_trainer"), "{key}");
        }
        // The Champion, the first fight and the rematches: song 299, the win 312.
        for key in ["TRAINER_CHAMPION_FIRST_SQUIRTLE", "TRAINER_CHAMPION_FIRST_BULBASAUR", "TRAINER_CHAMPION_FIRST_CHARMANDER", "TRAINER_CHAMPION_REMATCH_SQUIRTLE"] {
            assert_eq!(heard(&mut b, key), ("song-299", "song-312"), "{key}");
        }
        // Every other class, the rival in the lab and a Rocket included: song 297 and the win 310.
        for t in core.trainers.values().filter(|t| !t.key.starts_with("TRAINER_LEADER_") && !t.key.starts_with("TRAINER_ELITE_FOUR_") && !t.key.starts_with("TRAINER_CHAMPION_")) {
            assert_eq!(t.rank(), FoeRank::Ordinary, "{} ({})", t.key, t.cls);
        }
        let ordinary = core.trainers.values().find(|t| t.cls == "BUG CATCHER").unwrap().key.clone();
        assert_eq!(heard(&mut b, &ordinary), ("battle_trainer", "victory_trainer"));
        // Every trainer of a Gym Leader's, an Elite Four's and a Champion's name is that rank, none of the others is (FireRed's class table, not a list of names).
        for t in core.trainers.values() {
            let named = [("TRAINER_LEADER_", FoeRank::Leader), ("TRAINER_ELITE_FOUR_", FoeRank::EliteFour), ("TRAINER_CHAMPION_", FoeRank::Champion)];
            if let Some((_, rank)) = named.iter().find(|(p, _)| t.key.starts_with(p)) {
                assert_eq!(t.rank(), *rank, "{}", t.key);
            }
        }
        // A battle that was not started from a trainer (no rank set) is an ordinary one.
        let fresh = Battle::new(&data, 1);
        assert_eq!(fresh.foe_rank, FoeRank::Ordinary);
    }

    /// An install whose music group has not rendered the three songs yet (Setup's row "boss-battle-songs") keeps the ordinary trainer's songs, each in its
    /// own place (the battle's and the win's); a song that is there plays; nothing else changes.
    #[test]
    fn a_song_setup_has_not_made_keeps_the_ordinary_trainer_song() {
        let none = |_: &str| false;
        assert_eq!(without_file(GYM_LEADER_SONG, &none), "battle_trainer");
        assert_eq!(without_file(CHAMPION_SONG, &none), "battle_trainer");
        assert_eq!(without_file(GYM_LEADER_VICTORY_SONG, &none), "victory_trainer");
        let all = |_: &str| true;
        for s in [GYM_LEADER_SONG, CHAMPION_SONG, GYM_LEADER_VICTORY_SONG] {
            assert_eq!(without_file(s, &all), s);
        }
        // Only the missing one falls back.
        let battle_only = |f: &str| f != "song-312";
        assert_eq!(without_file(GYM_LEADER_SONG, &battle_only), GYM_LEADER_SONG);
        assert_eq!(without_file(GYM_LEADER_VICTORY_SONG, &battle_only), "victory_trainer");
        for other in ["battle_trainer", "battle_wild", "victory_trainer", LEGEND_SONG, MEWTWO_SONG, "caught", NO_SONG, "song-308"] {
            assert_eq!(without_file(other, &none), other);
        }
    }

    /// Setup renders the three songs by number, as `song-<number>`, the names the game looks them up by.
    #[test]
    fn setup_renders_the_gym_leader_champion_and_victory_songs() {
        let script = include_str!("../tools/import_music.py");
        assert!(script.contains("MAP_SONGS+=[296,299,312]"), "import_music.py does not render 296, 299 and 312");
        assert_eq!(firered_native_prototype::sound::song_number("MUS_VS_GYM_LEADER"), Some(296));
        assert_eq!(firered_native_prototype::sound::song_number("MUS_VS_CHAMPION"), Some(299));
        assert_eq!(firered_native_prototype::sound::song_number("MUS_VICTORY_GYM_LEADER"), Some(312));
        assert_eq!((GYM_LEADER_SONG, CHAMPION_SONG, GYM_LEADER_VICTORY_SONG), ("song-296", "song-299", "song-312"));
    }

    /// Setup's recorder renders the catch's song under the name the game asks for (BL-3203).
    #[test]
    fn the_catch_s_song_is_rendered_under_its_name() {
        let script = include_str!("../tools/import_music.py");
        assert!(script.contains("(322,'caught','mus_caught',3)"), "import_music.py does not render MUS_CAUGHT (322) as caught.wav");
        assert_eq!(firered_native_prototype::sound::song_number("MUS_CAUGHT"), Some(322));
        assert_eq!(firered_native_prototype::sound::song_number("MUS_CAUGHT_INTRO"), Some(319));
    }
}


#[cfg(test)]
mod opening_tests {
    use super::*;

    const ALL: &dyn Fn(&str) -> bool = &|_| true;

    /// The guide read again from OPTION gives the map's song back when it is closed, and takes none of its own from a file
    /// Setup has not made.
    #[test]
    fn the_guide_from_option_gives_the_maps_song_back() {
        assert_eq!(opening_theme(Some("new_game_instruct"), false, "song-300", ALL), "new_game_instruct");
        assert_eq!(opening_theme(None, false, "song-300", ALL), "song-300");
        assert_eq!(opening_theme(Some("new_game_instruct"), false, "song-300", &|t| t != "new_game_instruct"), NO_SONG);
    }

    /// OAK's song goes on and fades after the opening, and then the bedroom's own song plays: the map a NEW GAME starts in,
    /// by its own number (never Pallet Town's for want of a file).
    #[test]
    fn the_opening_ends_in_the_bedrooms_song() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let intro = firered_native_prototype::intro::Intro::load(&firered_native_prototype::game_data("intro.json")).unwrap();
        let (room, _) = intro.start_in(&world).unwrap();
        let bedroom = map_song(world.map(&room).music);
        assert_eq!(opening_theme(None, true, bedroom, ALL), "song-292", "OAK's song fades first");
        assert_eq!(opening_theme(None, true, bedroom, &|_| false), NO_SONG, "a missing file is silence");
        assert_eq!(opening_theme(None, false, bedroom, ALL), bedroom);
        assert!(MAP_SONGS.iter().any(|(n, _)| *n == world.map(&room).music), "the bedroom's song is rendered by Setup");
    }
}

/// The real update path (the system the game runs each frame) on a minimal world: what it asks the music player for.
#[cfg(test)]
mod real_path_tests {
    use super::*;
    use super::super::welcome::Key;
    use super::super::name_entry::Press;

    fn app(map: &str, dir: &std::path::Path) -> App {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let intro = firered_native_prototype::intro::Intro::load(&firered_native_prototype::game_data("intro.json")).unwrap();
        let game = firered_native_prototype::Game::new(&world, map);
        let mut files: Vec<String> = MAP_SONGS.iter().map(|(_, f)| f.to_string()).collect();
        files.extend(["new_game_instruct", "new_game_intro", "new_game_exit"].map(String::from));
        std::fs::create_dir_all(dir.join("music")).unwrap();
        for f in files {
            std::fs::write(dir.join("music").join(format!("{f}.wav")), b"").unwrap();
        }
        let mut app = App::new();
        app.insert_resource(Simulation {
            went_through: false,
            free: firered_native_prototype::free::Controller::new(&game),
            free_vector: [0.; 2],
            free_active: false,
            free_prev: None,
            world,
            game,
            displayed: Vec3::ZERO,
            blend: true,
            ticks: 0,
            accumulator: 0.,
            controls: Input::default(),
            moving: false,
            dirty: false,
        })
        .insert_resource(Preferences::load(Default::default()))
        .insert_resource(Music::new(dir.to_path_buf(), true))
        .insert_resource(SoundPlayer::new(std::path::PathBuf::from("no-such-folder"), true))
        .insert_resource(super::super::battle_screen::Screen::new(false))
        .init_resource::<super::super::battle_director::Director>()
        .init_resource::<super::super::evolution_screen::Evolution>()
        .insert_resource(super::super::welcome_screen::WelcomeScreen::new(intro))
        .insert_resource(super::super::field_screen::Field::new(0))
        .init_resource::<Time>()
        .init_resource::<super::super::script_music::ScriptMusic>()
        .add_systems(Update, update);
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        app
    }
    fn wanted(app: &App) -> Option<&'static str> {
        app.world().resource::<Music>().wanted
    }
    fn dir(name: &str) -> firered_native_prototype::TestPath {
        firered_native_prototype::TestPath::new(format!("fr3d-music-{name}-{}", firered_native_prototype::test_run_id()))
    }

    /// While surfing MUS_SURF plays (the file Setup made), the map's own song returns on land, and Victory Road keeps its own.
    #[test]
    fn the_surf_song_plays_on_the_water_and_the_map_s_song_returns_on_land() {
        let d = dir("surf");
        let mut a = app("pallet", &d);
        a.update();
        assert_eq!(wanted(&a), Some("pallet"));
        a.world_mut().resource_mut::<Simulation>().game.surf = Some(firered_native_prototype::surf::Surfer { species: 131, slot: 6, pid: 0 });
        a.update();
        assert_eq!(wanted(&a), Some(SURF_SONG));
        a.world_mut().resource_mut::<Simulation>().game.surf = None;
        a.update();
        assert_eq!(wanted(&a), Some("pallet"), "back on land: the map's own song");
        assert_eq!(surfing_theme(true, "MAPSEC_KANTO_VICTORY_ROAD", &|_| true), None, "Victory Road keeps its own");
        let _ = std::fs::remove_dir_all(d);
    }

    /// A NEW GAME's opening asks for FireRed's songs in its order, keeps OAK's as it fades after the opening, and then the
    /// bedroom's own song is asked for; the guide read again from HELP, on a route, gives that route's song back.
    #[test]
    fn the_opening_and_the_help_pages_ask_the_songs_they_should() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let intro = firered_native_prototype::intro::Intro::load(&firered_native_prototype::game_data("intro.json")).unwrap();
        let (room, _) = intro.start_in(&world).unwrap();
        // The opening, to its end and into the bedroom.
        let d = dir("opening");
        let mut a = app(&room, &d);
        a.world_mut().resource_mut::<super::super::welcome_screen::WelcomeScreen>().open(false, 0);
        a.update();
        assert_eq!(wanted(&a), Some("new_game_instruct"));
        for _ in 0..600 {
            let mut screen = a.world_mut().resource_mut::<super::super::welcome_screen::WelcomeScreen>();
            let w = screen.welcome.as_mut().unwrap();
            w.tick(200).unwrap();
            if w.done() {
                break;
            }
            let press = if w.entry.is_some() { Key::Name(Press::Finish) } else { Key::A };
            w.press(press).unwrap();
            a.update();
        }
        a.world_mut().resource_mut::<super::super::welcome_screen::WelcomeScreen>().welcome = None;
        a.update();
        assert_eq!(wanted(&a), Some("song-292"), "OAK's song goes on, fading, as the bedroom begins");
        a.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_secs(5));
        a.update();
        assert_eq!(wanted(&a), Some(map_song(world.map(&room).music)), "then the bedroom's own song");
        assert_eq!(a.world().resource::<Music>().asked, ["new_game_instruct", "new_game_intro", "new_game_exit", "song-292"]);
        // The guide from HELP on Route 1 and closed.
        let d2 = dir("help");
        let mut b = app("route1", &d2);
        b.world_mut().resource_mut::<super::super::welcome_screen::WelcomeScreen>().open_guide();
        b.update();
        assert_eq!(wanted(&b), Some("new_game_instruct"));
        b.world_mut().resource_mut::<super::super::welcome_screen::WelcomeScreen>().welcome = None;
        b.update();
        assert_eq!(wanted(&b), Some(map_song(world.map("route1").music)), "the route's song is back");
        assert_eq!(b.world().resource::<Music>().asked, ["new_game_instruct"]);
        let _ = std::fs::remove_dir_all(d);
        let _ = std::fs::remove_dir_all(d2);
    }
}
