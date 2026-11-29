//! Windows PCM playback only. The offline renderer is not linked into gameplay.
//!
//! The game's only sound today is this music. Every sound starts through `start_file` or `Stream::start`,
//! which both need a `SoundGate`, and only `SoundGate::check` makes one: no sound in a test run, while the
//! window is hidden, or while it does not have focus, whatever the command line says. A later sound effect
//! has to go through one of the two, so it cannot bypass the rule (the owner streams this PC).
//!
//! A song Setup recorded with its repeat marked (`<name>.loop.json`, MU-15, BL-3051) plays as FireRed plays
//! it: the opening once, then the repeating stretch for as long as the theme lasts, with no gap (`Stream`).
//! A song from an older import has no mark and is played over from its start, as before (`start_file`).
use super::*;
use std::ops::Range;
#[link(name = "winmm")]
unsafe extern "system" {
    fn PlaySoundW(sound: *const u16, module: *mut std::ffi::c_void, flags: u32) -> i32;
    fn waveOutOpen(handle: *mut isize, device: u32, format: *const WaveFormat, callback: usize, instance: usize, flags: u32) -> u32;
    fn waveOutPrepareHeader(handle: isize, header: *mut WaveHeader, size: u32) -> u32;
    fn waveOutWrite(handle: isize, header: *mut WaveHeader, size: u32) -> u32;
    fn waveOutReset(handle: isize) -> u32;
    fn waveOutUnprepareHeader(handle: isize, header: *mut WaveHeader, size: u32) -> u32;
    fn waveOutClose(handle: isize) -> u32;
    fn waveOutPause(handle: isize) -> u32;
    fn waveOutRestart(handle: isize) -> u32;
}
/// Windows' WAVEFORMATEX (18 bytes there; the two bytes of padding here are never read).
#[repr(C)]
struct WaveFormat {
    tag: u16,
    channels: u16,
    rate: u32,
    bytes_per_sec: u32,
    block: u16,
    bits: u16,
    extra: u16,
}
/// Windows' WAVEHDR: one stretch of samples handed to the sound device.
#[repr(C)]
struct WaveHeader {
    data: *mut u8,
    len: u32,
    recorded: u32,
    user: usize,
    flags: u32,
    loops: u32,
    next: *mut WaveHeader,
    reserved: usize,
}
const HEADER_SIZE: u32 = std::mem::size_of::<WaveHeader>() as u32;
/// WAVEHDR flags: the device has finished with the stretch; the stretch has been prepared.
const DONE: u32 = 1;
const PREPARED: u32 = 2;

/// A recorded song with its repeat marked: the file's bytes, its format, and where in the bytes the
/// opening and the repeating stretch are.
#[derive(Debug, PartialEq)]
pub(super) struct Song {
    bytes: Vec<u8>,
    channels: u16,
    rate: u32,
    bits: u16,
    opening: Range<usize>,
    repeat: Range<usize>,
}

/// Reads a .wav file's bytes and the mark Setup wrote beside it (`repeat_start`, `repeat_end` in frames).
/// None for anything that is not plain PCM, or whose mark does not fit the file: the caller then plays the
/// file over from its start, as before.
pub(super) fn marked_song(bytes: Vec<u8>, mark: &str) -> Option<Song> {
    let u16_at = |at: usize| Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?));
    let u32_at = |at: usize| Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
    if bytes.get(0..4)? != b"RIFF" || bytes.get(8..12)? != b"WAVE" {
        return None;
    }
    let (mut at, mut format, mut data) = (12, None, None);
    while let (Some(id), Some(len)) = (bytes.get(at..at + 4), u32_at(at + 4)) {
        let body = at + 8;
        match id {
            b"fmt " => format = Some((u16_at(body)?, u16_at(body + 2)?, u32_at(body + 4)?, u16_at(body + 14)?)),
            b"data" => data = Some(body..(body + len as usize).min(bytes.len())),
            _ => {}
        }
        at = body + len as usize + (len as usize & 1);
    }
    let ((tag, channels, rate, bits), data) = (format?, data?);
    let mark: serde_json::Value = serde_json::from_str(mark).ok()?;
    let (start, end) = (mark["repeat_start"].as_u64()? as usize, mark["repeat_end"].as_u64()? as usize);
    let frame = channels as usize * bits as usize / 8;
    let frames = data.len().checked_div(frame)?;
    // Plain PCM at the rate the mark was measured at, and a repeat of at least a second inside the file.
    let fits = tag == 1 && bits == 16 && (1..=2).contains(&channels) && mark["sample_rate"].as_u64() == Some(rate as u64);
    if !fits || end > frames || start >= end || end - start < rate as usize {
        return None;
    }
    let (opening, repeat) = (data.start..data.start + start * frame, data.start + start * frame..data.start + end * frame);
    Some(Song { bytes, channels, rate, bits, opening, repeat })
}

/// A song playing on the sound device: the opening once, then the repeat, handed over twice and handed
/// over again each time the device finishes one, so the next is always waiting behind the one playing and
/// the repeat never has a gap.
struct Stream {
    handle: isize,
    /// The file's bytes and the three stretches (the opening, the repeat twice) the device reads them by.
    /// Both stay where they are until the device is closed.
    bytes: *mut [u8],
    parts: *mut [WaveHeader; 3],
    /// Held where it is while the window is hidden or not in front (`pause`).
    paused: bool,
}
// Only `Music` holds one, and only the music system touches it.
unsafe impl Send for Stream {}
unsafe impl Sync for Stream {}

impl Stream {
    /// The second place a sound starts (see the top of this file): needs the gate like `start_file`.
    fn start(_gate: &SoundGate, song: Song) -> Option<Self> {
        let block = song.channels * song.bits / 8;
        let format = WaveFormat { tag: 1, channels: song.channels, rate: song.rate, bytes_per_sec: song.rate * block as u32, block, bits: song.bits, extra: 0 };
        let mut handle = 0;
        // The default device, no callback.
        if unsafe { waveOutOpen(&mut handle, u32::MAX, &format, 0, 0, 0) } != 0 {
            return None;
        }
        let bytes = Box::into_raw(song.bytes.into_boxed_slice());
        let part = |r: &Range<usize>| WaveHeader {
            data: unsafe { (bytes as *mut u8).add(r.start) },
            len: (r.end - r.start) as u32,
            recorded: 0,
            user: 0,
            flags: 0,
            loops: 0,
            next: std::ptr::null_mut(),
            reserved: 0,
        };
        let parts = Box::into_raw(Box::new([part(&song.opening), part(&song.repeat), part(&song.repeat)]));
        // From here `Drop` closes the device and frees both, also when a step below fails.
        let stream = Stream { handle, bytes, parts, paused: false };
        for i in 0..3 {
            let header = stream.part(i);
            if unsafe { (*header).len } == 0 {
                continue; // a song without an opening
            }
            if unsafe { waveOutPrepareHeader(handle, header, HEADER_SIZE) != 0 || waveOutWrite(handle, header, HEADER_SIZE) != 0 } {
                return None;
            }
        }
        Some(stream)
    }
    fn part(&self, i: usize) -> *mut WaveHeader {
        unsafe { (self.parts as *mut WaveHeader).add(i) }
    }
    /// The window went to the back or was hidden: the song stops sounding and keeps its place.
    fn pause(&mut self) {
        if !self.paused && unsafe { waveOutPause(self.handle) } == 0 {
            self.paused = true;
        }
    }
    /// The song goes on from where `pause` held it. Sound starts again, so this needs the gate too.
    fn resume(&mut self, _gate: &SoundGate) {
        if self.paused && unsafe { waveOutRestart(self.handle) } == 0 {
            self.paused = false;
        }
    }
    /// Hands a finished repeat back to the device, behind the one now playing; says how many it handed.
    fn feed(&mut self) -> usize {
        let mut handed = 0;
        for i in 1..3 {
            let header = self.part(i);
            // The device sets the flag from its own thread.
            if unsafe { std::ptr::read_volatile(&raw const (*header).flags) } & DONE != 0 && unsafe { waveOutWrite(self.handle, header, HEADER_SIZE) } == 0 {
                handed += 1;
            }
        }
        handed
    }
}
impl Drop for Stream {
    fn drop(&mut self) {
        unsafe {
            // Reset stops the sound at once and hands every stretch back.
            waveOutReset(self.handle);
            for i in 0..3 {
                let header = self.part(i);
                if std::ptr::read_volatile(&raw const (*header).flags) & PREPARED != 0 {
                    waveOutUnprepareHeader(self.handle, header, HEADER_SIZE);
                }
            }
            waveOutClose(self.handle);
            drop(Box::from_raw(self.parts));
            drop(Box::from_raw(self.bytes));
        }
    }
}
#[derive(Resource)]
pub(super) struct Music {
    pub silent: bool,
    /// The theme the game wants now (kept even when silent, so tests can check it).
    pub wanted: Option<&'static str>,
    pub base: PathBuf,
    current: Option<String>,
    /// The song playing with its repeat (none for a song played over from its start).
    stream: Option<Stream>,
    /// A song being read from disk off the game's thread: its theme and where the result arrives.
    reading: Option<(String, std::sync::Mutex<std::sync::mpsc::Receiver<Option<Song>>>)>,
}
impl Music {
    pub fn new(base: PathBuf, silent: bool) -> Self {
        Self {
            silent,
            wanted: None,
            base,
            current: None,
            stream: None,
            reading: None,
        }
    }
    pub fn stop(&mut self) {
        self.stream = None;
        self.reading = None;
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
        // Music switched off, or a test run: silence. The window hidden or behind another: a song with its
        // repeat is held where it is, to go on from there when the player comes back; any other stops.
        let waiting = p.music && !music.silent && music.current.as_deref() == Some(theme);
        let active = music.current.is_some() || music.reading.is_some();
        match &mut music.stream {
            Some(stream) if waiting => stream.pause(),
            _ if active => music.stop(),
            _ => {}
        }
        return;
    };
    if music.current.as_deref() == Some(theme) {
        if let Some(stream) = &mut music.stream {
            stream.resume(&gate);
            stream.feed();
        }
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
    let mark = path.with_extension("loop.json");
    // A song with its repeat marked is read off the game's thread (the largest is 27 MB), so changing
    // theme never holds a frame up; the song before it stops now, as it always has.
    let mut marked = None;
    if mark.exists() {
        if music.reading.as_ref().is_none_or(|(name, _)| name != theme) {
            if music.current.is_some() {
                music.stop();
            }
            let (send, receive) = std::sync::mpsc::channel();
            let wav = path.clone();
            std::thread::spawn(move || {
                let read = std::fs::read(&wav).ok().zip(std::fs::read_to_string(&mark).ok());
                let _ = send.send(read.and_then(|(bytes, mark)| marked_song(bytes, &mark)));
            });
            music.reading = Some((theme.into(), std::sync::Mutex::new(receive)));
            return;
        }
        // Still reading: wait. A reader that died without an answer counts as "no mark" (played as before).
        let arrived = music.reading.as_ref().and_then(|(_, r)| r.lock().ok().map(|r| r.try_recv()));
        marked = match arrived {
            Some(Err(std::sync::mpsc::TryRecvError::Empty)) => return,
            Some(Ok(read)) => read,
            _ => None,
        };
    }
    music.stop();
    music.stream = marked.and_then(|song| Stream::start(&gate, song));
    // No mark, a mark that does not fit, or no device for the stream: the file over from its start.
    if music.stream.is_none() && !start_file(&gate, &path, true) {
        eprintln!("Cannot play music file {}", path.display());
    }
    music.current = Some(theme.into());
}

#[cfg(test)]
mod tests {
    use super::{SoundGate, Stream, marked_song as song, theme};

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

    /// MU-15: the opening is everything before the mark's start, the repeat is start to end, and a mark
    /// that does not fit the file is refused (the file is then played over from its start).
    #[test]
    fn a_song_s_opening_and_repeat_come_from_setup_s_mark() {
        let mark = |start: usize, end: usize, rate: u32| format!(r#"{{"repeat_start": {start}, "repeat_end": {end}, "sample_rate": {rate}}}"#);
        let s = song(wav(100_000), &mark(20_000, 100_000, 32768)).unwrap();
        assert_eq!((s.channels, s.rate, s.bits), (2, 32768, 16));
        assert_eq!(s.opening, 44..44 + 80_000);
        assert_eq!(s.repeat, 44 + 80_000..44 + 400_000);
        // No opening at all: the repeat is the whole file.
        let s = song(wav(100_000), &mark(0, 100_000, 32768)).unwrap();
        assert!(s.opening.is_empty());
        assert_eq!(s.repeat, 44..44 + 400_000);
        // Past the file's end, backwards, shorter than a second, another rate, not a mark, not a file.
        assert_eq!(song(wav(100_000), &mark(20_000, 100_001, 32768)), None);
        assert_eq!(song(wav(100_000), &mark(60_000, 50_000, 32768)), None);
        assert_eq!(song(wav(100_000), &mark(90_000, 100_000, 32768)), None);
        assert_eq!(song(wav(100_000), &mark(20_000, 100_000, 44100)), None);
        assert_eq!(song(wav(100_000), "{}"), None);
        assert_eq!(song(b"RIFF".to_vec(), &mark(0, 40_000, 32768)), None);
        // Setup's recorder writes this mark, by these names.
        let script = include_str!("../tools/import_music.py");
        for key in ["'repeat_start'", "'repeat_end'", "'sample_rate'", ".loop.json"] {
            assert!(script.contains(key), "import_music.py does not write {key}");
        }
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
    /// Run by hand (`cargo test -- --ignored device`), never in the usual run: it opens the PC's sound
    /// device. What it plays is digital silence (every sample zero), so nothing is heard. A tenth of a
    /// second of opening, then a one-second repeat: over three and a half seconds the device must finish
    /// the repeat about three times and take it back each time, and close cleanly.
    #[test]
    #[ignore = "opens the sound device (it plays silence); run by hand"]
    fn the_device_takes_a_song_and_takes_its_repeat_again() {
        let silence = song(wav(36_045), r#"{"repeat_start": 3277, "repeat_end": 36045, "sample_rate": 32768}"#).unwrap();
        assert!(silence.bytes[44..].iter().all(|b| *b == 0));
        let Some(mut stream) = Stream::start(&SoundGate(()), silence) else {
            eprintln!("no sound device here: nothing checked");
            return;
        };
        let mut handed = 0;
        for _ in 0..70 {
            std::thread::sleep(std::time::Duration::from_millis(50));
            handed += stream.feed();
        }
        drop(stream);
        assert!((2..=4).contains(&handed), "the repeat was handed back {handed} times in 3.5 s");
        // A song without an opening starts with its repeat.
        let silence = song(wav(32_768), r#"{"repeat_start": 0, "repeat_end": 32768, "sample_rate": 32768}"#).unwrap();
        let mut stream = Stream::start(&SoundGate(()), silence).expect("the device was there a moment ago");
        std::thread::sleep(std::time::Duration::from_millis(1300));
        assert_eq!(stream.feed(), 1);
        // Held, the song keeps its place: nothing finishes. Let go, it goes on.
        stream.pause();
        std::thread::sleep(std::time::Duration::from_millis(1600));
        assert_eq!(stream.feed(), 0, "a repeat finished while the song was held");
        stream.resume(&SoundGate(()));
        std::thread::sleep(std::time::Duration::from_millis(1300));
        assert_eq!(stream.feed(), 1, "the song did not go on after being held");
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

