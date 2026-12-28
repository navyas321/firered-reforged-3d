//! FireRed's sounds, without a sound device (W-3: SOUND-effects-fanfares-cries.md Z-1 to Z-10, SOUND-cries.md CR-1 to CR-8).
//!
//! Everything here is plain logic that a test drives on a clock it owns: which sound a name stands for, the fanfare
//! rule (the music is held, the fanfare plays, the music returns, "wait for the fanfare" waits exactly the table's
//! length), the cry's numbers per occasion and the music turned down while one plays, eight sounds at once with the
//! ninth replacing the oldest and a sound asked for twice in one frame played once, and the mixer that turns the
//! voices into samples. The device that plays the samples is the game's (`sound_device.rs`); it needs a
//! `SoundGate`, which no test run, hidden window or window without focus can make, so nothing here can be heard in
//! a test and nothing here opens anything.
//!
//! The sounds are made at Setup from the player's own FireRed file (tools/import_sound.py): `se-<number>.wav` for
//! each effect and fanfare by its number in FireRed's song table, `cry-<number>.wav` for each of the 388 cries.
//! Without them every call is a quiet no-op: no error, no missing-file message.
use crate::sound_names::SONG_NAMES;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The rate the mixer makes (Setup renders effects at the same rate: MP2K_SAMPLE_RATE).
pub const OUT_RATE: u32 = 32_768;
/// Z-8: at most this many sounds at once; a ninth replaces the oldest.
pub const MAX_VOICES: usize = 8;
/// FireRed counts in sixtieths of a second (the fanfares' lengths, a cry's length).
pub const FRAMES_PER_SECOND: u32 = 60;
/// While a cry plays the music is at 85 on a scale where 256 is full (`m4aMPlayVolumeControl(BGM, TRACKS_ALL, 85)`).
pub const CRY_DUCK: f32 = 85.0 / 256.0;
/// Z-7: held confirm shortens a fanfare to its first half second.
pub const SKIPPED_FANFARE_FRAMES: u32 = 30;

/// A song table entry's number from FireRed's own name (`SE_SELECT`, `MUS_LEVEL_UP`).
pub fn song_number(name: &str) -> Option<u16> {
    SONG_NAMES.iter().position(|n| *n == name).map(|i| i as u16)
}
/// The name of a song table entry.
pub fn song_name(number: u16) -> Option<&'static str> {
    SONG_NAMES.get(usize::from(number)).copied()
}

/// `sFanfares` (src/sound.c 50): FireRed's own name of the song and how many sixtieths of a second a script waits.
pub const FANFARES: [(&str, u32); 14] = [
    ("MUS_LEVEL_UP", 80),
    ("MUS_OBTAIN_ITEM", 160),
    ("MUS_EVOLVED", 220),
    ("MUS_OBTAIN_TMHM", 220),
    ("MUS_HEAL", 160),
    ("MUS_OBTAIN_BADGE", 340),
    ("MUS_MOVE_DELETED", 180),
    ("MUS_OBTAIN_BERRY", 120),
    ("MUS_SLOTS_JACKPOT", 250),
    ("MUS_SLOTS_WIN", 150),
    ("MUS_TOO_BAD", 160),
    ("MUS_POKE_FLUTE", 450),
    ("MUS_OBTAIN_KEY_ITEM", 170),
    ("MUS_DEX_RATING", 196),
];
/// MUS_OBTAIN_BADGE's song number (260): the fanfare of the certificate (diploma.c 158). Not its length, 340, which is the table's other column (sound.c 56).
pub fn obtain_badge_song() -> u16 {
    song_number("MUS_OBTAIN_BADGE").unwrap_or(260)
}

/// The fanfare a song is, as `PlayFanfare` finds it: by the song's number; one that is not in the table plays the
/// first (sound.c 243 to 245).
pub fn fanfare_of(song: u16) -> (u16, u32) {
    let found = FANFARES.iter().find(|(n, _)| song_number(n) == Some(song)).unwrap_or(&FANFARES[0]);
    (song_number(found.0).unwrap_or(0), found.1)
}

/// CRY_VOLUME_RS (include/constants/sound.h): the volume of the POKeDEX's cry (CRY_VOLUME, the others', is 120).
pub const CRY_VOLUME_RS: u32 = 125;

/// `CRY_MODE_*` (include/constants/sound.h).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CryMode {
    Normal,
    Doubles,
    Encounter,
    HighPitch,
    EchoStart,
    Faint,
    EchoEnd,
    Roar1,
    Roar2,
    Growl1,
    Growl2,
    Weak,
    WeakDoubles,
}
impl CryMode {
    pub const ALL: [CryMode; 13] = [
        CryMode::Normal, CryMode::Doubles, CryMode::Encounter, CryMode::HighPitch, CryMode::EchoStart, CryMode::Faint, CryMode::EchoEnd,
        CryMode::Roar1, CryMode::Roar2, CryMode::Growl1, CryMode::Growl2, CryMode::Weak, CryMode::WeakDoubles,
    ];
    /// The mode a script names (`playmoncry SPECIES, mode`).
    pub fn from_number(n: u16) -> CryMode {
        Self::ALL.get(usize::from(n)).copied().unwrap_or(CryMode::Normal)
    }
    /// The music is turned down for every mode but DOUBLES (PlayCry_ByMode).
    pub fn ducks(self) -> bool {
        self != CryMode::Doubles
    }
}
/// What `PlayCryInternal` (src/sound.c 374) sets for a mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CryNumbers {
    /// How long the note is held, in sixtieths of a second.
    pub length: u32,
    /// How fast it fades after the hold: the level is multiplied by release/256 every sixtieth; 0 cuts it at once.
    pub release: u32,
    pub pitch: i32,
    /// The second voice's tune step (0: none).
    pub chorus: u32,
    pub volume: u32,
    pub reverse: bool,
}
const fn n(length: u32, release: u32, pitch: i32, chorus: u32, volume: u32, reverse: bool) -> CryNumbers {
    CryNumbers { length, release, pitch, chorus, volume, reverse }
}
/// The table of occasions: the original's own numbers, compared by a test with the decomposition's source.
pub const fn cry_numbers(mode: CryMode) -> CryNumbers {
    match mode {
        CryMode::Normal => n(140, 0, 15360, 0, 120, false),
        CryMode::Doubles => n(20, 225, 15360, 0, 120, false),
        CryMode::Encounter => n(140, 225, 15600, 20, 90, false),
        CryMode::HighPitch => n(50, 200, 15800, 20, 90, false),
        CryMode::EchoStart => n(25, 100, 15600, 192, 90, true),
        CryMode::Faint => n(140, 200, 14440, 0, 120, false),
        CryMode::EchoEnd => n(140, 220, 15555, 192, 90, false),
        CryMode::Roar1 => n(10, 100, 14848, 0, 120, false),
        CryMode::Roar2 => n(60, 225, 15616, 0, 120, false),
        CryMode::Growl1 => n(15, 125, 15200, 0, 120, true),
        CryMode::Growl2 => n(100, 225, 15200, 0, 120, false),
        CryMode::Weak => n(140, 0, 15000, 0, 120, false),
        CryMode::WeakDoubles => n(20, 225, 15000, 0, 120, false),
    }
}
/// The pitch of a note in semitones from the sample's own (key 60). `SetPokemonCryPitch` (m4a.c 1711) turns the pitch
/// number into a note key, (pitch + 128) >> 8, and a tune, ((pitch + 128) >> 1 & 127) - 64; the music player sounds the
/// key plus 4/256 of a semitone for each step of tune (`TrkVolPitSet`, m4a.c 794). This is that arithmetic, not
/// (pitch - 15360) / 256, which differs by up to a semitone. `chorus` is the second voice's tune step.
pub fn cry_semitones(pitch: i32, chorus: Option<u32>) -> f64 {
    let b = pitch + 0x80;
    let key = (b >> 8) & 0x7F;
    let tune_value = (b >> 1) & 0x7F;
    let tune = match chorus {
        Some(step) => ((step as i32 + tune_value) & 0x7F) - 64,
        None => tune_value - 64,
    };
    f64::from((key - 60) * 256 + tune * 4) / 256.0
}
/// How many cry samples FireRed has; numbers from here are Let's Go's, in the folder Setup makes beside its effects.
const FIRERED_CRIES: u16 = 388;
/// The cry sample of an internal species number (1 to 411, the numbers scripts and the engine use), as
/// `SpeciesToCryId` (pokemon.c 5234) finds it.
pub fn cry_id(species: u16) -> Option<u16> {
    let s = species.checked_sub(1)?;
    match s {
        0..=250 => Some(s),
        251..=275 => Some(200),
        276..=410 => HOENN_CRY_IDS.get(usize::from(s - 276)).copied(),
        // MELTAN and MELMETAL (added_species.rs): Let's Go's own voice, made by Setup past FireRed's 388.
        439 => Some(FIRERED_CRIES),
        440 => Some(FIRERED_CRIES + 1),
        _ => None,
    }
}
/// `sHoennSpeciesIdToCryId` (src/data/pokemon/cry_ids.h) for species 277 to 411, by cry number.
pub const HOENN_CRY_IDS: [u16; 135] = [
    273, 274, 275, 270, 271, 272, 276, 277, 278, 359, 360, 378, 375, 290, 291, 292, 293, 294, 283, 284, 285, 286, 287, 288, 301, 302, 303, 266, 267, 374, 373, 269, 280, 279, 310, 311, 377, 381, 312, 313, 251, 329, 330, 306, 253, 362, 318, 319, 368, 320, 321, 333, 334, 289, 260, 324, 325, 326, 304, 305, 254, 255, 316, 317, 338, 339, 340, 327, 328, 383, 307, 331, 332, 262, 322, 323, 308, 309, 363, 336, 337, 263, 264, 258, 256, 361, 252, 298, 299, 300, 314, 315, 376, 382, 380, 379, 341, 342, 343, 335, 282, 281, 259, 261, 367, 364, 365, 366, 356, 357, 358, 344, 345, 346, 347, 295, 296, 297, 351, 352, 372, 348, 349, 350, 353, 354, 355, 370, 369, 371, 257, 384, 385, 386, 387,
];

/// One recorded sound: interleaved samples at its own rate.
#[derive(Debug, PartialEq)]
pub struct Clip {
    pub rate: u32,
    pub channels: u8,
    pub samples: Vec<i16>,
    /// Where a looping effect repeats (frames; WS-8): played on to the end of it, it goes back to its start, until it is stopped. None: plays once.
    pub repeat: Option<std::ops::Range<usize>>,
}
impl Clip {
    pub fn frames(&self) -> usize {
        self.samples.len() / usize::from(self.channels.max(1))
    }
    pub fn seconds(&self) -> f64 {
        self.frames() as f64 / f64::from(self.rate.max(1))
    }
    /// Reads a plain PCM .wav (16-bit, one or two channels); None for anything else.
    pub fn from_wav(bytes: &[u8]) -> Option<Clip> {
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
        if tag != 1 || bits != 16 || !(1..=2).contains(&channels) || rate == 0 {
            return None;
        }
        let samples = bytes[data].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
        Some(Clip { rate, channels: channels as u8, samples, repeat: None })
    }
}

/// The two sides' gains of a pan (-64 left to 63 right): equal power, so the middle is full on both sides.
fn pan_gains(pan: i32) -> (f32, f32) {
    let x = (pan.clamp(-64, 63) + 64) as f32 / 128.0 * std::f32::consts::FRAC_PI_2;
    ((x.cos() * std::f32::consts::SQRT_2).min(1.0), (x.sin() * std::f32::consts::SQRT_2).min(1.0))
}
/// What kind of sound a voice is (the fanfare rule and the music turning down read it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Effect,
    Fanfare,
    Cry,
}
/// A sound to start.
pub struct Play {
    /// Two starts of the same key in one frame are one.
    pub key: u32,
    pub kind: Kind,
    pub clip: Arc<Clip>,
    /// 0 to 1.
    pub gain: f32,
    /// -64 (left) to 63 (right).
    pub pan: i32,
    pub semitones: f64,
    /// A second voice of the same sample, this many semitones from the sample's own.
    pub chorus: Option<f64>,
    /// Held this many sixtieths of a second, then faded by `release` (see `CryNumbers`); None: plays to its end.
    pub hold: Option<u32>,
    pub release: u32,
    pub reverse: bool,
}
struct Head {
    pos: f64,
    step: f64,
}
struct Voice {
    key: u32,
    kind: Kind,
    /// The gain it started with (a pan slide recomputes the two sides from it).
    gain: f32,
    clip: Arc<Clip>,
    heads: Vec<Head>,
    left: f32,
    right: f32,
    /// Output frames left of the hold (None: no hold).
    hold_left: Option<u64>,
    release_per_frame: f32,
    level: f32,
    order: u64,
}
/// What `Mixer::play` did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Played {
    Started,
    /// Z-8: the same sound in the same frame.
    Duplicate,
    /// Z-8: eight were sounding; the oldest was replaced.
    ReplacedOldest,
}
/// The song: its opening once, then the repeating stretch for as long as the theme lasts, with no gap (MU-15). It is
/// not one of the eight voices.
struct Song {
    clip: Arc<Clip>,
    pos: f64,
    step: f64,
    /// The repeat in frames of the clip; an empty one plays the clip once.
    repeat: std::ops::Range<usize>,
}
/// How fast the music's level follows its target: a full change takes 2048 frames (62 ms), so a cry turning it down
/// or a fanfare holding it makes no click.
const MUSIC_SLEW: f32 = 1.0 / 2048.0;
/// Eight voices at most, mixed at `OUT_RATE` into stereo samples; the song besides them.
/// One sound of the place, going round.
struct Ambient {
    key: u32,
    clip: Arc<Clip>,
    gain: f32,
    pos: f64,
}
#[derive(Default)]
pub struct Mixer {
    ambient: Vec<Ambient>,
    voices: Vec<Voice>,
    frame: u64,
    started: u64,
    song: Option<Song>,
    song_level: f32,
    song_target: f32,
    song_held: bool,
}
impl Mixer {
    pub fn new() -> Self {
        Self::default()
    }
    /// A new game frame begins (the frame the duplicate rule counts in).
    /// The sounds of the place, played round and round, each at its gain: (key, clip, gain). One left out stops; one that goes on keeps
    /// its place in its wave. They are not among the eight voices.
    pub fn set_ambient(&mut self, loops: &[(u32, Arc<Clip>, f32)]) {
        let was = std::mem::take(&mut self.ambient);
        self.ambient = loops.iter().filter(|l| l.1.frames() > 0).map(|(key, clip, gain)| {
            let pos = was.iter().find(|a| a.key == *key).map_or(0., |a| a.pos);
            Ambient { key: *key, clip: clip.clone(), gain: *gain, pos }
        }).collect();
    }
    pub fn begin_frame(&mut self) {
        self.frame += 1;
    }
    pub fn active(&self) -> usize {
        self.voices.len()
    }
    pub fn active_of(&self, kind: Kind) -> usize {
        self.voices.iter().filter(|v| v.kind == kind).count()
    }
    /// Stops every effect, fanfare and cry (the song keeps its place).
    pub fn clear(&mut self) {
        self.voices.clear();
    }
    /// The song to play now, from its start; `repeat` is where it repeats from and to (frames), empty to play once.
    pub fn set_song(&mut self, clip: Arc<Clip>, repeat: std::ops::Range<usize>) {
        let step = f64::from(clip.rate) / f64::from(OUT_RATE);
        self.song = Some(Song { clip, pos: 0.0, step, repeat });
        self.song_level = self.song_target;
    }
    pub fn stop_song(&mut self) {
        self.song = None;
    }
    pub fn song_playing(&self) -> bool {
        self.song.is_some()
    }
    /// Where the song is, in frames of its clip.
    pub fn song_position(&self) -> Option<f64> {
        self.song.as_ref().map(|s| s.pos)
    }
    /// How loud the song should be (0 to 1); it gets there smoothly.
    pub fn set_song_level(&mut self, level: f32) {
        self.song_target = level.clamp(0.0, 1.0);
    }
    /// Held: the song stops sounding and keeps its place (a fanfare).
    pub fn hold_song(&mut self, held: bool) {
        self.song_held = held;
    }
    /// Moves every voice of one sound to a pan (-64 left to 63 right), as FireRed's SE12PanpotControl slides a sound across the
    /// stage (the same equal-power law a start uses).
    pub fn set_pan_key(&mut self, key: u32, pan: i32) {
        let (left, right) = pan_gains(pan);
        for v in self.voices.iter_mut().filter(|v| v.key == key) {
            v.left = left * v.gain;
            v.right = right * v.gain;
        }
    }
    /// Stops every voice of one sound (m4aSongNumStop).
    pub fn stop_key(&mut self, key: u32) {
        self.voices.retain(|v| v.key != key);
    }
    pub fn stop_kind(&mut self, kind: Kind) {
        self.voices.retain(|v| v.kind != kind);
    }
    pub fn play(&mut self, p: Play) -> Played {
        if p.clip.frames() == 0 {
            return Played::Duplicate;
        }
        // The same sound started twice in one frame plays once (voices started this frame carry this frame's number).
        if self.voices.iter().any(|v| v.key == p.key && v.order >> 32 == self.frame) {
            return Played::Duplicate;
        }
        let mut result = Played::Started;
        if self.voices.len() >= MAX_VOICES {
            if let Some(oldest) = self.voices.iter().enumerate().min_by_key(|(_, v)| v.order).map(|(i, _)| i) {
                self.voices.remove(oldest);
                result = Played::ReplacedOldest;
            }
        }
        let step_of = |semitones: f64| f64::from(p.clip.rate) / f64::from(OUT_RATE) * 2f64.powf(semitones / 12.0);
        let frames = p.clip.frames() as f64;
        let head = |semitones: f64| {
            let step = step_of(semitones);
            if p.reverse { Head { pos: frames - 1.0, step: -step } } else { Head { pos: 0.0, step } }
        };
        let mut heads = vec![head(p.semitones)];
        if let Some(c) = p.chorus {
            heads.push(head(c));
        }
        let (left, right) = pan_gains(p.pan);
        let frames_per_sixtieth = f64::from(OUT_RATE) / f64::from(FRAMES_PER_SECOND);
        self.started += 1;
        self.voices.push(Voice {
            key: p.key,
            kind: p.kind,
            gain: p.gain,
            clip: p.clip,
            heads,
            left: left * p.gain,
            right: right * p.gain,
            hold_left: p.hold.map(|h| (f64::from(h) * frames_per_sixtieth) as u64),
            release_per_frame: if p.release == 0 { 0.0 } else { (p.release as f32 / 256.0).powf((1.0 / frames_per_sixtieth) as f32) },
            level: 1.0,
            order: self.frame << 32 | self.started,
        });
        result
    }
    /// Adds the next `out.len() / 2` frames of every voice to `out` (stereo, interleaved, signed 16-bit; saturating).
    pub fn mix(&mut self, out: &mut [i16]) {
        let frames = out.len() / 2;
        let mut sum = vec![0f32; frames * 2];
        for v in &mut self.voices {
            let channels = usize::from(v.clip.channels);
            let length = v.clip.frames();
            for f in 0..frames {
                if v.hold_left == Some(0) {
                    v.level *= v.release_per_frame;
                    if v.level < 1.0 / 1024.0 {
                        v.heads.clear();
                        break;
                    }
                }
                if let Some(h) = &mut v.hold_left {
                    *h = h.saturating_sub(1);
                }
                let mut alive = false;
                for h in &mut v.heads {
                    if h.pos < 0.0 || h.pos >= length as f64 {
                        continue;
                    }
                    alive = true;
                    let i = h.pos as usize;
                    let frac = (h.pos - i as f64) as f32;
                    let at = |idx: usize, c: usize| f32::from(v.clip.samples[idx.min(length - 1) * channels + c.min(channels - 1)]);
                    let (l0, r0) = (at(i, 0), at(i, 1));
                    let (l1, r1) = (at(i + 1, 0), at(i + 1, 1));
                    let (l, r) = (l0 + (l1 - l0) * frac, r0 + (r1 - r0) * frac);
                    sum[f * 2] += l * v.left * v.level;
                    sum[f * 2 + 1] += r * v.right * v.level;
                    h.pos += h.step;
                    // WS-8: an effect whose song loops goes back to the start of its repeat, for as long as it sounds.
                    if let Some(r) = &v.clip.repeat {
                        if h.step > 0.0 && h.pos >= r.end as f64 {
                            h.pos -= (r.end - r.start) as f64;
                        }
                    }
                }
                if !alive {
                    v.heads.clear();
                    break;
                }
            }
            v.heads.retain(|h| h.pos >= 0.0 && h.pos < length as f64);
        }
        self.voices.retain(|v| !v.heads.is_empty());
        for a in &mut self.ambient {
            let (channels, length) = (usize::from(a.clip.channels), a.clip.frames());
            let step = f64::from(a.clip.rate) / f64::from(OUT_RATE);
            for f in 0..frames {
                let i = a.pos as usize % length;
                let frac = a.pos.fract() as f32;
                let at = |idx: usize, c: usize| f32::from(a.clip.samples[(idx % length) * channels + c.min(channels - 1)]);
                sum[f * 2] += (at(i, 0) + (at(i + 1, 0) - at(i, 0)) * frac) * a.gain;
                sum[f * 2 + 1] += (at(i, 1) + (at(i + 1, 1) - at(i, 1)) * frac) * a.gain;
                a.pos = (a.pos + step) % length as f64;
            }
        }
        if let Some(song) = &mut self.song {
            let channels = usize::from(song.clip.channels);
            let length = song.clip.frames();
            let mut ended = false;
            if !self.song_held {
                for f in 0..frames {
                    if song.repeat.end > song.repeat.start && song.pos >= song.repeat.end as f64 {
                        song.pos -= (song.repeat.end - song.repeat.start) as f64;
                    }
                    if song.pos >= length as f64 {
                        ended = true;
                        break;
                    }
                    let delta = self.song_target - self.song_level;
                    self.song_level += delta.clamp(-MUSIC_SLEW, MUSIC_SLEW);
                    let i = song.pos as usize;
                    let frac = (song.pos - i as f64) as f32;
                    let at = |idx: usize, c: usize| f32::from(song.clip.samples[idx.min(length - 1) * channels + c.min(channels - 1)]);
                    sum[f * 2] += (at(i, 0) + (at(i + 1, 0) - at(i, 0)) * frac) * self.song_level;
                    sum[f * 2 + 1] += (at(i, 1) + (at(i + 1, 1) - at(i, 1)) * frac) * self.song_level;
                    song.pos += song.step;
                }
            }
            if ended {
                self.song = None;
            }
        }
        for (o, s) in out.iter_mut().zip(sum) {
            *o = (i32::from(*o) + s.round() as i32).clamp(-32768, 32767) as i16;
        }
    }
}

/// The repeat an effect's mark names (`repeat_start`, `repeat_end` in frames at the file's rate), when it fits the file.
fn marked_repeat(clip: &Clip, mark: &str) -> Option<std::ops::Range<usize>> {
    let mark: serde_json::Value = serde_json::from_str(mark).ok()?;
    let (start, end) = (mark["repeat_start"].as_u64()? as usize, mark["repeat_end"].as_u64()? as usize);
    let fits = mark["sample_rate"].as_u64() == Some(u64::from(clip.rate)) && end <= clip.frames() && start < end;
    fits.then_some(start..end)
}

/// Where the recorded sounds are read from, and the clips already read.
pub struct Bank {
    dir: Option<PathBuf>,
    cache: HashMap<(bool, u16), Option<Arc<Clip>>>,
}
impl Bank {
    /// `dir` is the folder Setup writes (`assets/music/sound`); None or a folder that is not there: silence.
    pub fn new(dir: Option<PathBuf>) -> Self {
        Self { dir, cache: HashMap::new() }
    }
    pub fn effect(&mut self, number: u16) -> Option<Arc<Clip>> {
        self.clip(false, number)
    }
    pub fn cry(&mut self, id: u16) -> Option<Arc<Clip>> {
        self.clip(true, id)
    }
    fn clip(&mut self, cry: bool, number: u16) -> Option<Arc<Clip>> {
        let dir = self.dir.as_deref()?;
        self.cache
            .entry((cry, number))
            .or_insert_with(|| {
                let name = if cry { format!("cry-{number}.wav") } else { format!("se-{number}.wav") };
                let made = (cry && number >= FIRERED_CRIES).then(|| dir.join("../../letsgo_effects/cries"));
                let dir = made.as_deref().unwrap_or(dir);
                let mut clip = std::fs::read(dir.join(&name)).ok().and_then(|b| Clip::from_wav(&b))?;
                // WS-8: Setup marks an effect whose own song loops (`se-N.loop.json`, as a theme's repeat is marked).
                if !cry {
                    let mark = std::fs::read_to_string(dir.join(format!("se-{number}.loop.json"))).ok();
                    clip.repeat = mark.and_then(|m| marked_repeat(&clip, &m));
                }
                Some(Arc::new(clip))
            })
            .clone()
    }
    pub fn has_files(&self) -> bool {
        self.dir.as_deref().is_some_and(Path::is_dir)
    }
}

/// A sound the game asked for, kept for tests and for the hidden runs' reports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Request {
    Effect(u16),
    Fanfare(u16),
    Cry { species: u16, mode: CryMode, pan: i32 },
    /// m4aSongNumStop: an effect stopped.
    Stop(u16),
    /// A made move's own wave, by its file.
    Wave(String),
}

/// Hooks asked for by code that has no sound player at hand (a refusal decided deep inside a screen's own logic): they
/// wait here, in order, and the game hands them to the player on its next frame (`Sounds::hook`). Asking plays nothing and
/// opens nothing.
static ASKED: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(Vec::new());
pub fn ask(hook: &'static str) {
    #[cfg(test)]
    ASKED_HERE.with(|q| q.borrow_mut().push(hook));
    if let Ok(mut q) = ASKED.lock() {
        if q.len() < 64 {
            q.push(hook);
        }
    }
}
#[cfg(test)]
thread_local! {
    static ASKED_HERE: std::cell::RefCell<Vec<&'static str>> = const { std::cell::RefCell::new(Vec::new()) };
}
/// What this test's own thread has asked for (tests run side by side, so the shared queue is not theirs alone).
#[cfg(test)]
pub fn asked_here() -> Vec<&'static str> {
    ASKED_HERE.with(|q| q.borrow().clone())
}
pub fn take_asked() -> Vec<&'static str> {
    ASKED.lock().map(|mut q| std::mem::take(&mut *q)).unwrap_or_default()
}

/// How loud BILL's scene's waves are against a move's: its cues are mastered at full scale and up to two and a bit of them
/// sound at once (their sum read from the files: 2.1).
pub const SCENE_WAVE_LEVEL: f32 = 0.4;

/// The volume rows of OPTION: 0 to 10.
pub fn volume_gain(row: u8) -> f32 {
    f32::from(row.min(10)) / 10.0
}

/// A fanfare's wait as the game's own clock counted it (for the hidden runs' reports and tests).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FanfareWait {
    pub song: u16,
    /// `Sounds::frames60` when it was started and when its wait ended.
    pub started: u64,
    pub ended: u64,
}

/// The sound player's logic, on the game's own clock.
pub struct Sounds {
    bank: Bank,
    /// Made moves' own waves already read, by path.
    waves: HashMap<String, Option<Arc<Clip>>>,
    mixer: Mixer,
    /// Sixtieths of a second not yet stepped (`advance`).
    carry: f64,
    /// Sixtieths of a second since the player began.
    pub frames60: u64,
    fanfare_left: u32,
    /// Sixtieths of a second a one-shot effect still has to sound (what `waitse` waits for: IsSEPlaying).
    effect_left: u32,
    /// FireRed's effects are not heard while this is set (the replayed cell separator has Let's Go's own).
    hushed: bool,
    fanfare_song: u16,
    fanfare_started: u64,
    /// Every fanfare wait that has ended, in order.
    pub waits: Vec<FanfareWait>,
    fanfare_held_music: bool,
    cry_left: u32,
    /// The kind and side of the last cry that had a caller to be seen (not the field's ambient one).
    cry_of: Option<(u16, i32)>,
    /// The battler who gave that cry, where the caller knows him.
    cry_by: Option<usize>,
    ducking: bool,
    /// FadeOutBGM's fall of the song, 1 (full) to 0: set by the game's music (music.rs) while a song fades out.
    music_fade: f32,
    skip: bool,
    pub music_volume: u8,
    pub sound_volume: u8,
    log: Vec<Request>,
    /// The pan of every effect started with `effect_number_at`, in order (the request log keeps none), for the hidden runs' proofs.
    pans: Vec<(u16, i32)>,
    /// The effects asked for whose file is not in the installed set (only counted when the set is there at all), each said once.
    missing: std::collections::BTreeSet<u16>,
    /// Sounds to start later (the Pokemon Center's heal): when, in `frames60`, and what.
    scheduled: Vec<(u64, Request)>,
    heal_active: bool,
    /// `frames60` when the heal effect began.
    heal_started: u64,
}
const LOG_CAP: usize = 4096;
impl Sounds {
    pub fn new(dir: Option<PathBuf>) -> Self {
        Self {
            bank: Bank::new(dir),
            waves: HashMap::new(),
            mixer: Mixer::new(),
            carry: 0.0,
            frames60: 0,
            fanfare_left: 0,
            effect_left: 0,
            hushed: false,
            fanfare_song: 0,
            fanfare_started: 0,
            waits: Vec::new(),
            fanfare_held_music: false,
            cry_left: 0,
            cry_of: None,
            cry_by: None,
            ducking: false,
            music_fade: 1.0,
            skip: false,
            music_volume: 10,
            sound_volume: 10,
            log: Vec::new(),
            pans: Vec::new(),
            missing: std::collections::BTreeSet::new(),
            scheduled: Vec::new(),
            heal_active: false,
            heal_started: 0,
        }
    }
    pub fn mixer(&mut self) -> &mut Mixer {
        &mut self.mixer
    }
    /// The theme to play from its start, its repeat in frames; replaces the song before it.
    pub fn start_song(&mut self, clip: Arc<Clip>, repeat: std::ops::Range<usize>) {
        self.mixer.set_song(clip, repeat);
        self.sync_song();
    }
    pub fn stop_song(&mut self) {
        self.mixer.stop_song();
    }
    pub fn song_playing(&self) -> bool {
        self.mixer.song_playing()
    }
    /// The song's level and hold follow the music row, the cries and the fanfares.
    pub fn sync_song(&mut self) {
        let gain = self.music_gain();
        self.mixer.set_song_level(gain);
        self.mixer.hold_song(self.fanfare_held_music);
    }
    pub fn has_files(&self) -> bool {
        self.bank.has_files()
    }
    fn note(&mut self, r: Request) {
        if self.log.len() < LOG_CAP {
            self.log.push(r);
        }
    }
    /// What was asked for so far, in order.
    pub fn requests(&self) -> &[Request] {
        &self.log
    }
    pub fn take_requests(&mut self) -> Vec<Request> {
        std::mem::take(&mut self.log)
    }
    /// An effect by its number in FireRed's song table.
    pub fn effect_number(&mut self, number: u16) {
        self.effect_number_at(number, 0);
    }
    /// An effect at a pan (-64 left to 63 right): PlaySE12WithPanning, a battle sound on its side.
    pub fn effect_number_at(&mut self, number: u16, pan: i32) {
        self.note(Request::Effect(number));
        if self.pans.len() < LOG_CAP {
            self.pans.push((number, pan));
        }
        if self.hushed {
            return;
        }
        if let Some(clip) = self.bank.effect(number) {
            if clip.repeat.is_none() && clip.rate > 0 {
                let frames = (clip.frames() as u64 * u64::from(FRAMES_PER_SECOND)).div_ceil(u64::from(clip.rate)) as u32;
                self.effect_left = self.effect_left.max(frames);
            }
            let gain = volume_gain(self.sound_volume);
            self.mixer.play(Play { key: u32::from(number), kind: Kind::Effect, clip, gain, pan, semitones: 0.0, chorus: None, hold: None, release: 0, reverse: false });
        } else if self.bank.has_files() && self.missing.insert(number) {
            // The installed sounds are Setup's rendering: one without a file is a gap in it, said once, never a silence nobody hears.
            eprintln!("sound: {} ({number}) is asked for but not in the installed set", song_name(number).unwrap_or("?"));
        }
    }
    /// A made move's own wave (made_move.rs), from its file, at the effects' volume. One that does not read is silence.
    pub fn wave(&mut self, path: &str) {
        self.wave_at(path, 1.0);
    }
    /// The same at `level` of the effects' volume (a scene that lays several waves over one another).
    pub fn wave_at(&mut self, path: &str, level: f32) {
        self.wave_played(path, level, 0);
    }
    /// The same at a pan (-64 left to 63 right): a move's wave heard from one side.
    pub fn wave_panned(&mut self, path: &str, pan: i32) {
        self.wave_played(path, 1.0, pan);
    }
    fn wave_played(&mut self, path: &str, level: f32, pan: i32) {
        self.note(Request::Wave(path.to_string()));
        let Some(clip) = self.waves.entry(path.to_string()).or_insert_with(|| std::fs::read(path).ok().and_then(|b| Clip::from_wav(&b)).map(Arc::new)).clone() else {
            return;
        };
        if clip.rate > 0 {
            let frames = (clip.frames() as u64 * u64::from(FRAMES_PER_SECOND)).div_ceil(u64::from(clip.rate)) as u32;
            self.effect_left = self.effect_left.max(frames);
        }
        // Keys past FireRed's song numbers, one a file.
        let key = path.bytes().fold(0x811c_9dc5u32, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193)) | 0x8000_0000;
        let gain = volume_gain(self.sound_volume) * level;
        self.mixer.play(Play { key, kind: Kind::Effect, clip, gain, pan, semitones: 0.0, chorus: None, hold: None, release: 0, reverse: false });
    }
    /// The sounds of the place the player stands in, each by its wave's file and how loud it is there (`Mixer::set_ambient`), at the
    /// effects' volume. One that does not read is silence.
    pub fn ambient(&mut self, heard: &[(PathBuf, f32)]) {
        let gain = volume_gain(self.sound_volume);
        let loops: Vec<(u32, Arc<Clip>, f32)> = heard.iter().enumerate().filter_map(|(n, (path, loud))| {
            let path = path.to_string_lossy().into_owned();
            let clip = self.waves.entry(path.clone()).or_insert_with(|| std::fs::read(&path).ok().and_then(|b| Clip::from_wav(&b)).map(Arc::new)).clone()?;
            let key = path.bytes().fold(n as u32 ^ 0x811c_9dc5, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193));
            (*loud > 0.).then_some((key, clip, loud * gain))
        }).collect();
        self.mixer.set_ambient(&loops);
    }
    /// The effects asked for whose file is not in the installed set, each once (empty when no set is installed at all).
    pub fn missing_sounds(&self) -> &std::collections::BTreeSet<u16> {
        &self.missing
    }
    /// SE12PanpotControl: a sound already sounding moves to a pan (a move's sound sliding from the user to the target). Asked for
    /// in the pan log only (nothing else changes for the proofs); a sound that is not sounding is left alone.
    pub fn set_effect_pan(&mut self, number: u16, pan: i32) {
        if self.pans.len() < LOG_CAP {
            self.pans.push((number, pan));
        }
        self.mixer.set_pan_key(u32::from(number), pan);
    }
    /// The pan of each effect started at a pan or slid, in order (number, pan).
    pub fn effect_pans(&self) -> &[(u16, i32)] {
        &self.pans
    }
    /// m4aSongNumStop: an effect by FireRed's name stops (the low-HP beep when the HP bar leaves red).
    pub fn stop_effect(&mut self, name: &str) {
        if let Some(n) = song_number(name) {
            self.note(Request::Stop(n));
            self.mixer.stop_key(u32::from(n));
        }
    }
    /// Hushes FireRed's effects (music, fanfares and `wave`'s own files stay): one asked for meanwhile is noted and not played,
    /// so a script's `waitse` goes straight on.
    pub fn hush_effects(&mut self, on: bool) {
        self.hushed = on;
    }
    /// An effect by FireRed's name (`SE_SELECT`); a name FireRed does not have is ignored (a test finds those).
    pub fn effect(&mut self, name: &str) {
        if let Some(n) = song_number(name) {
            self.effect_number(n);
        }
    }
    /// `playfanfare`: the music is held, the fanfare plays, and `fanfare_waiting` is true for the table's length.
    pub fn fanfare(&mut self, song: u16) {
        let (song, frames) = fanfare_of(song);
        self.note(Request::Fanfare(song));
        self.mixer.stop_kind(Kind::Fanfare);
        self.fanfare_left = frames;
        self.fanfare_song = song;
        self.fanfare_started = self.frames60;
        self.fanfare_held_music = true;
        if let Some(clip) = self.bank.effect(song) {
            let gain = volume_gain(self.sound_volume);
            self.mixer.play(Play { key: u32::from(song), kind: Kind::Fanfare, clip, gain, pan: 0, semitones: 0.0, chorus: None, hold: None, release: 0, reverse: false });
        }
    }
    /// FLDEFF_POKECENTER_HEAL (field_effect.c 905 to 935): a ball sound as each of the `mons` Pokemon is placed, 25
    /// sixtieths apart, then 32 sixtieths after the last the heal fanfare. `heal_effect_waiting` is true until the
    /// fanfare's wait is over.
    pub fn heal_effect(&mut self, mons: usize) {
        self.heal_active = true;
        self.heal_started = self.frames60;
        let ball = song_number("SE_BALL").unwrap_or(0);
        let heal = song_number("MUS_HEAL").unwrap_or(0);
        self.effect_number(ball);
        for k in 1..mons as u64 {
            self.scheduled.push((self.frames60 + 25 * k, Request::Effect(ball)));
        }
        let last = 25 * (mons.max(1) as u64 - 1);
        self.scheduled.push((self.frames60 + last + 32, Request::Fanfare(heal)));
    }
    pub fn heal_effect_waiting(&self) -> bool {
        self.heal_active
    }
    /// The sixtieths since the heal effect began while it lasts: the clock the healing scene is drawn on (heal_scene.rs),
    /// so the sight and the sounds cannot part, and nothing a player holds hurries it.
    pub fn heal_frame(&self) -> Option<u64> {
        self.heal_active.then(|| self.frames60 - self.heal_started)
    }
    /// `waitfanfare`: a script waits while this is true.
    /// An effect is still sounding (FireRed's IsSEPlaying, what `waitse` waits for). A looping effect is not waited for.
    pub fn effect_waiting(&self) -> bool {
        self.effect_left > 0
    }
    pub fn fanfare_waiting(&self) -> bool {
        self.fanfare_left > 0
    }
    /// The music is held (not playing, keeping its place) for a fanfare.
    pub fn music_held(&self) -> bool {
        self.fanfare_held_music
    }
    /// How loud the music is now, 0 to 1: the OPTION row, turned down while a cry plays.
    pub fn music_gain(&self) -> f32 {
        volume_gain(self.music_volume) * if self.ducking { CRY_DUCK } else { 1.0 } * self.music_fade
    }
    /// The song fades out (FireRed's FadeOutBGM): 1 is full, 0 is none.
    pub fn set_music_fade(&mut self, fade: f32) {
        self.music_fade = fade.clamp(0., 1.);
    }
    /// Confirm held: a fanfare is shortened to its first half second (Z-7).
    pub fn set_skip(&mut self, skip: bool) {
        self.skip = skip;
    }
    /// A cry by internal species number and occasion. The music is turned down while it plays (not for DOUBLES).
    pub fn cry(&mut self, species: u16, mode: CryMode, pan: i32) {
        (self.cry_of, self.cry_by) = (Some((species, pan)), None);
        self.cry_with(species, mode, pan, None, mode.ducks());
    }
    /// The POKeDEX's cry (PlayCry_NormalNoDucking, pokedex_screen.c 1758: CRY_VOLUME_RS, the music not turned down).
    pub fn cry_no_ducking(&mut self, species: u16) {
        (self.cry_of, self.cry_by) = (Some((species, 0)), None);
        self.cry_with(species, CryMode::Normal, 0, Some(CRY_VOLUME_RS), false);
    }
    /// The ambient cry of the field (PlayCry_NormalNoDucking, overworld.c 1152): from one side, at its own volume.
    pub fn cry_ambient(&mut self, species: u16, pan: i32, volume: u32) {
        self.cry_of = None;      // from nobody seen
        self.cry_with(species, CryMode::Normal, pan, Some(volume), false);
    }
    fn cry_with(&mut self, species: u16, mode: CryMode, pan: i32, volume: Option<u32>, ducks: bool) {
        self.note(Request::Cry { species, mode, pan });
        let Some(id) = cry_id(species) else { return };
        let Some(clip) = self.bank.cry(id) else { return };
        let n = cry_numbers(mode);
        let semitones = cry_semitones(n.pitch, None);
        let chorus = (n.chorus > 0).then(|| cry_semitones(n.pitch, Some(n.chorus)));
        // How long it sounds: to the end of the sample at its pitch, or the hold and the fade that follows it.
        let sample_frames60 = clip.seconds() / 2f64.powf(semitones / 12.0) * f64::from(FRAMES_PER_SECOND);
        // The fade is over when the level is below 1/1024 (the mixer's own threshold): release/256 to the power of the frames.
        let fade_frames60 = if n.release == 0 { 0.0 } else { (1024f64.ln() / (256.0 / f64::from(n.release)).ln()).ceil() };
        let total = (sample_frames60.min(f64::from(n.length) + fade_frames60)).ceil() as u32;
        self.cry_left = total;
        self.ducking = ducks;
        let gain = volume_gain(self.sound_volume) * volume.unwrap_or(n.volume) as f32 / 127.0;
        self.mixer.play(Play {
            key: 10_000 + u32::from(id),
            kind: Kind::Cry,
            clip,
            gain,
            pan,
            semitones,
            chorus,
            hold: Some(n.length),
            release: n.release,
            reverse: n.reverse,
        });
    }
    /// Names the battler who gave the cry just asked for.
    pub fn crier(&mut self, battler: Option<usize>) {
        self.cry_by = battler;
    }
    /// Who is crying, while the sound lasts: the kind, the side it sounds from and the battler where he is known.
    pub fn crying(&self) -> Option<(u16, i32, Option<usize>)> {
        self.cry_of.filter(|_| self.cry_left > 0).map(|(species, pan)| (species, pan, self.cry_by))
    }
    /// `waitmoncry`: a script waits while this is true (the cry is still sounding).
    pub fn cry_waiting(&self) -> bool {
        self.cry_left > 0
    }
    /// The game's clock: a frame of the game, `seconds` long. Steps sixtieths of a second for the timers and starts a
    /// new frame for the duplicate rule.
    pub fn advance(&mut self, seconds: f64) {
        self.mixer.begin_frame();
        self.carry += seconds.max(0.0) * f64::from(FRAMES_PER_SECOND);
        while self.carry >= 1.0 {
            self.carry -= 1.0;
            self.step();
        }
    }
    /// One sixtieth of a second.
    pub fn step(&mut self) {
        self.frames60 += 1;
        if self.fanfare_left > 0 {
            if self.skip {
                self.fanfare_left = self.fanfare_left.min(SKIPPED_FANFARE_FRAMES);
                if self.fanfare_left == SKIPPED_FANFARE_FRAMES {
                    self.mixer.stop_kind(Kind::Fanfare);
                }
            }
            self.fanfare_left -= 1;
            if self.fanfare_left == 0 {
                self.fanfare_held_music = false;
                self.waits.push(FanfareWait { song: self.fanfare_song, started: self.fanfare_started, ended: self.frames60 });
            }
        }
        self.effect_left = self.effect_left.saturating_sub(1);
        if self.cry_left > 0 {
            self.cry_left -= 1;
            if self.cry_left == 0 {
                self.ducking = false;
            }
        }
        let now = self.frames60;
        let (due, later): (Vec<_>, Vec<_>) = std::mem::take(&mut self.scheduled).into_iter().partition(|(at, _)| *at <= now);
        self.scheduled = later;
        for (_, r) in due {
            match r {
                Request::Effect(n) => self.effect_number(n),
                Request::Fanfare(n) => self.fanfare(n),
                Request::Cry { species, mode, pan } => self.cry(species, mode, pan),
                Request::Wave(path) => self.wave(&path),
                Request::Stop(n) => {
                    self.note(Request::Stop(n));
                    self.mixer.stop_key(u32::from(n));
                }
            }
        }
        if self.heal_active && self.scheduled.is_empty() && self.fanfare_left == 0 {
            self.heal_active = false;
        }
    }
    /// The window is hidden, not in front, or there is no device: nothing sounds, and nothing started before
    /// comes back when it is shown.
    pub fn silence(&mut self) {
        self.mixer.clear();
    }
    /// The samples for the next `out.len() / 2` frames (what the device plays).
    pub fn render(&mut self, out: &mut [i16]) {
        self.sync_song();
        self.mixer.mix(out);
    }
}

#[cfg(test)]
mod tests {
    /// Audio census must-fix 16: the certificate's fanfare is MUS_OBTAIN_BADGE by its number (260), never its length in the table (340), which is the level-up
    /// fanfare's number.
    #[test]
    fn the_certificates_fanfare_is_the_badge_fanfare_by_number_not_by_length() {
        assert_eq!(obtain_badge_song(), 260);
        assert_eq!(fanfare_of(obtain_badge_song()), (260, 340), "the badge fanfare, waiting its 340 sixtieths");
        assert_ne!(fanfare_of(340).0, 260, "the length as a number plays another song");
    }

    use super::*;

    fn clip(frames: usize, rate: u32) -> Arc<Clip> {
        Arc::new(Clip { rate, channels: 1, samples: vec![8000; frames], repeat: None })
    }
    fn play(key: u32, clip: &Arc<Clip>) -> Play {
        Play { key, kind: Kind::Effect, clip: clip.clone(), gain: 1.0, pan: 0, semitones: 0.0, chorus: None, hold: None, release: 0, reverse: false }
    }

    #[test]
    fn a_places_sound_goes_round_at_its_gain_and_stops_when_it_is_left() {
        let mut m = Mixer::new();
        let c = clip(4, OUT_RATE);
        m.set_ambient(&[(1, c.clone(), 0.5)]);
        let mut out = vec![0i16; 20];
        m.mix(&mut out);
        assert!(out.iter().all(|&s| s == 4000), "ten frames of a wave of four: {out:?}");
        assert_eq!(m.active(), 0, "no voice of the eight is taken");
        m.set_ambient(&[(1, c, 0.25)]);
        out.fill(0);
        m.mix(&mut out);
        assert!(out.iter().all(|&s| s == 2000), "{out:?}");
        m.set_ambient(&[]);
        out.fill(0);
        m.mix(&mut out);
        assert!(out.iter().all(|&s| s == 0));
    }

    #[test]
    fn names_are_firered_s_and_numbers_are_the_song_table_s() {
        assert_eq!(song_number("SE_SELECT"), Some(5));
        assert_eq!(song_number("MUS_LEVEL_UP"), song_name(song_number("MUS_LEVEL_UP").unwrap()).and_then(song_number));
        assert_eq!(song_number("SE_NOT_A_SOUND"), None);
        assert_eq!(SONG_NAMES.len(), 347);
        let mut unique: Vec<&str> = SONG_NAMES.to_vec();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), 347, "no name twice");
        for (name, _) in FANFARES {
            assert!(song_number(name).is_some(), "{name}");
        }
    }

    /// The names against the decomposition's songs.h, the fanfares against sFanfares, where the reference tree is here.
    #[test]
    fn tables_equal_the_decomposition() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("reference/pokefirered");
        let Ok(songs) = std::fs::read_to_string(root.join("include/constants/songs.h")) else {
            eprintln!("no reference tree: nothing compared");
            return;
        };
        let mut seen = 0;
        for line in songs.lines() {
            let mut w = line.split_whitespace();
            if let (Some("#define"), Some(name), Some(num)) = (w.next(), w.next(), w.next()) {
                if let (true, Ok(n)) = (name.starts_with("SE_") || name.starts_with("MUS_"), num.parse::<usize>()) {
                    assert_eq!(SONG_NAMES[n], name, "song {n}");
                    seen += 1;
                }
            }
        }
        assert_eq!(seen, 347);
        let c = std::fs::read_to_string(root.join("src/sound.c")).unwrap();
        let block = &c[c.find("sFanfares[] = {").unwrap()..];
        let block = &block[..block.find("};").unwrap()];
        let found: Vec<(String, u32)> = block
            .lines()
            .filter_map(|l| {
                let inner = l.split('{').nth(1)?.split('}').next()?;
                let (name, frames) = inner.split_once(',')?;
                Some((name.trim().to_string(), frames.trim().parse().ok()?))
            })
            .collect();
        assert_eq!(found.len(), 14);
        for (i, (name, frames)) in found.iter().enumerate() {
            assert_eq!((FANFARES[i].0, FANFARES[i].1), (name.as_str(), *frames));
        }
        // The cry occasions: PlayCryInternal's own numbers.
        let at = c.find("void PlayCryInternal").unwrap();
        let body = &c[at..at + c[at..].find("species = SpeciesToCryId").unwrap()];
        let modes = ["NORMAL", "DOUBLES", "ENCOUNTER", "HIGH_PITCH", "ECHO_START", "FAINT", "ECHO_END", "ROAR_1", "ROAR_2", "GROWL_1", "GROWL_2", "WEAK", "WEAK_DOUBLES"];
        for (m, mode) in CryMode::ALL.iter().enumerate() {
            let label = format!("case CRY_MODE_{}:", modes[m]);
            let from = body.find(&label).unwrap();
            let mut text = body[from + label.len()..].to_string();
            // A case that falls through to the next (WEAK_DOUBLES into WEAK) has that one's numbers after its own.
            if let Some(cut) = text.find("break;") {
                text.truncate(cut);
            }
            let mut want = CryNumbers { length: 140, release: 0, pitch: 15360, chorus: 0, volume: 120, reverse: false };
            let apply = |text: &str, want: &mut CryNumbers| {
                for stmt in text.split(';') {
                    let s: String = stmt.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join(" ");
                    let Some((k, v)) = s.split_once('=') else { continue };
                    let (k, v) = (k.trim(), v.trim().split("//").next().unwrap().trim());
                    match k {
                        "length" => want.length = v.parse().unwrap(),
                        "release" => want.release = v.parse().unwrap(),
                        "pitch" => want.pitch = v.parse().unwrap(),
                        "chorus" => want.chorus = v.parse().unwrap(),
                        "volume" => want.volume = v.parse().unwrap(),
                        "reverse" => want.reverse = v == "TRUE",
                        _ => {}
                    }
                }
            };
            apply(&text, &mut want);
            if *mode == CryMode::WeakDoubles {
                let weak = body.find("case CRY_MODE_WEAK:").unwrap();
                let mut t = body[weak + "case CRY_MODE_WEAK:".len()..].to_string();
                t.truncate(t.find("break;").unwrap());
                apply(&t, &mut want);
            }
            assert_eq!(cry_numbers(*mode), want, "{mode:?}");
        }
        // SpeciesToCryId: Hoenn's table.
        let species = std::fs::read_to_string(root.join("include/constants/species.h")).unwrap();
        let cries = std::fs::read_to_string(root.join("include/constants/hoenn_cries.h")).unwrap();
        let ids = std::fs::read_to_string(root.join("src/data/pokemon/cry_ids.h")).unwrap();
        let value = |text: &str, name: &str, sep: &str| -> u16 {
            let at = text.find(name).unwrap_or_else(|| panic!("{name}"));
            text[at + name.len()..].trim_start().trim_start_matches(sep).trim_start().split(|c: char| !c.is_ascii_digit()).next().unwrap().parse().unwrap()
        };
        let mut rows = 0;
        for line in ids.lines().filter(|l| l.contains("HOENN_MON_SPECIES_START]")) {
            let sp = line.trim().trim_start_matches('[').split(' ').next().unwrap();
            let cr = line.rsplit('=').next().unwrap().trim().trim_end_matches(',');
            let species_number = value(&species, &format!("#define {sp} "), "");
            let cry = value(&cries, &format!("{cr} "), "=");
            assert_eq!(cry_id(species_number), Some(cry), "{sp}");
            rows += 1;
        }
        assert_eq!(rows, 135);
        assert_eq!(cry_id(1), Some(0));
        assert_eq!(cry_id(251), Some(250));
        assert_eq!(cry_id(260), Some(200), "an old Unown letter has Unown's cry");
        assert_eq!(cry_id(412), None);
    }

    /// reports/sound-census-1225: MELTAN (440) and MELMETAL (441) were silent; their cries are Let's Go's, in the folder
    /// Setup makes beside its effects.
    #[test]
    fn meltan_and_melmetal_cry_from_lets_goes_folder() {
        assert_eq!((cry_id(crate::added_species::MELTAN), cry_id(crate::added_species::MELMETAL)), (Some(388), Some(389)));
        let (_, dir) = sounds_with(&[("cry-388.wav", vec![900; 64], 8000)]);
        let (sounds, cries) = (dir.join("music").join("sound"), dir.join("letsgo_effects").join("cries"));
        std::fs::create_dir_all(&sounds).unwrap();
        std::fs::create_dir_all(&cries).unwrap();
        std::fs::rename(dir.join("cry-388.wav"), cries.join("cry-388.wav")).unwrap();
        let mut s = Sounds::new(Some(sounds));
        assert_eq!(s.bank.cry(388).expect("read from the effects' folder").samples.len(), 64);
        assert!(s.bank.cry(389).is_none(), "not made: silent");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Z-8: eight at once, the ninth replaces the oldest, the same sound twice in one frame plays once.
    #[test]
    fn eight_at_once_the_ninth_replaces_the_oldest_and_a_duplicate_in_a_frame_is_one() {
        let c = clip(100_000, 32768);
        let mut m = Mixer::new();
        m.begin_frame();
        for k in 0..8 {
            assert_eq!(m.play(play(k, &c)), Played::Started);
            m.begin_frame();
        }
        assert_eq!(m.active(), 8);
        // The ninth: the one started first (key 0) goes.
        assert_eq!(m.play(play(100, &c)), Played::ReplacedOldest);
        assert_eq!(m.active(), 8);
        assert!(!m.voices.iter().any(|v| v.key == 0) && m.voices.iter().any(|v| v.key == 100) && m.voices.iter().any(|v| v.key == 1));
        // The same sound twice in this frame: once.
        assert_eq!(m.play(play(100, &c)), Played::Duplicate);
        assert_eq!(m.active(), 8);
        // In the next frame it starts again.
        m.begin_frame();
        assert_eq!(m.play(play(100, &c)), Played::ReplacedOldest);
        // A different sound in the same frame as another is not a duplicate.
        let mut m = Mixer::new();
        m.begin_frame();
        assert_eq!(m.play(play(1, &c)), Played::Started);
        assert_eq!(m.play(play(2, &c)), Played::Started);
        assert_eq!(m.active(), 2);
    }

    #[test]
    fn the_mixer_makes_the_samples_a_voice_holds_and_a_voice_ends() {
        let c = Arc::new(Clip { rate: 32768, channels: 1, samples: (0..1000).map(|i| i as i16).collect(), repeat: None });
        let mut m = Mixer::new();
        m.begin_frame();
        m.play(play(1, &c));
        let mut out = vec![0i16; 2 * 600];
        m.mix(&mut out);
        // Centre pan is full on both sides; the sample plays at its own rate.
        assert_eq!((out[0], out[1]), (0, 0));
        assert_eq!((out[2 * 10], out[2 * 10 + 1]), (10, 10));
        assert_eq!(m.active(), 1);
        let mut out = vec![0i16; 2 * 600];
        m.mix(&mut out);
        assert_eq!(out[2 * 399], 999);
        assert_eq!(out[2 * 400], 0, "after the sample's end: nothing");
        assert_eq!(m.active(), 0, "a finished voice is gone");
        // An octave up is twice as fast; reverse starts at the end.
        let mut m = Mixer::new();
        m.begin_frame();
        m.play(Play { semitones: 12.0, ..play(1, &c) });
        let mut out = vec![0i16; 2 * 4];
        m.mix(&mut out);
        assert_eq!((out[2], out[4]), (2, 4));
        let mut m = Mixer::new();
        m.begin_frame();
        m.play(Play { reverse: true, ..play(1, &c) });
        let mut out = vec![0i16; 2 * 3];
        m.mix(&mut out);
        assert_eq!((out[0], out[2], out[4]), (999, 998, 997));
        // Sounds add, and saturate rather than wrap.
        let loud = Arc::new(Clip { rate: 32768, channels: 1, samples: vec![30000; 10], repeat: None });
        let mut m = Mixer::new();
        m.begin_frame();
        m.play(play(1, &loud));
        m.play(play(2, &loud));
        let mut out = vec![0i16; 2 * 2];
        m.mix(&mut out);
        assert_eq!(out[0], 32767);
        // A hard pan to one side.
        let mut m = Mixer::new();
        m.begin_frame();
        m.play(Play { pan: 63, ..play(1, &loud) });
        let mut out = vec![0i16; 2];
        m.mix(&mut out);
        assert!(out[0].abs() < 2000 && out[1] > 25000, "{out:?}");
    }

    #[test]
    fn a_cry_is_held_for_its_length_then_faded_by_its_release() {
        let c = clip(32768 * 10, 32768);
        // length 3 sixtieths = 1638 frames, release 0: cut.
        let mut m = Mixer::new();
        m.begin_frame();
        m.play(Play { hold: Some(3), release: 0, ..play(1, &c) });
        let mut out = vec![0i16; 2 * 2000];
        m.mix(&mut out);
        assert_eq!(out[2 * 1637], 8000);
        assert_eq!(out[2 * 1640], 0);
        assert_eq!(m.active(), 0);
        // A release of 128 halves it every sixtieth (546 frames).
        let mut m = Mixer::new();
        m.begin_frame();
        m.play(Play { hold: Some(3), release: 128, ..play(1, &c) });
        let mut out = vec![0i16; 2 * 4000];
        m.mix(&mut out);
        let at = |f: usize| i32::from(out[2 * f]);
        assert_eq!(at(1000), 8000);
        assert!((at(1638 + 546) - 4000).abs() < 150, "{}", at(1638 + 546));
        assert!(at(1638 + 3 * 546) < 1100);
    }

    #[test]
    fn the_pitch_numbers_are_the_players_not_the_plain_reading() {
        assert_eq!(cry_semitones(15360, None), 0.0);
        // Faint, 14440: key 56 and tune 52: 56 - 60 semitones and 52 x 4 / 256 of one.
        let faint = cry_semitones(14440, None);
        assert!((faint - (-3.1875)).abs() < 1e-9, "{faint}");
        assert_ne!(faint, (14440.0 - 15360.0) / 256.0);
        // The second voice of ENCOUNTER sits above the first.
        assert!(cry_semitones(15600, Some(20)) > cry_semitones(15600, None));
        assert!(cry_semitones(15800, None) > 0.0);
    }

    /// A sound asked for whose file is not in the installed set is counted once (and said once); with no set installed at all
    /// nothing is a gap; a sound with its file is not counted; a pan slide of a sound that is not sounding changes nothing.
    #[test]
    fn a_sound_with_no_file_in_an_installed_set_is_counted_once() {
        let (mut s, dir) = sounds_with(&[("se-5.wav", vec![1000; 64], 8000)]);
        s.effect_number_at(5, 0);
        s.effect_number_at(6, -64);
        s.effect_number_at(6, 63);
        s.effect_number_at(7, 0);
        assert_eq!(s.missing_sounds().iter().copied().collect::<Vec<_>>(), [6, 7]);
        s.set_effect_pan(6, 10);
        assert_eq!(s.requests().len(), 4, "every ask is logged");
        let _ = std::fs::remove_dir_all(dir);
        let mut none = Sounds::new(None);
        none.effect_number_at(6, 0);
        assert!(none.missing_sounds().is_empty(), "no set installed: no gap to count");
    }

    fn sounds_with(files: &[(&str, Vec<i16>, u32)]) -> (Sounds, crate::TestPath) {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let dir = crate::TestPath::new(format!("fr3d-sound-{}-{}", crate::test_run_id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for (name, samples, rate) in files {
            let mut b = Vec::new();
            b.extend(b"RIFF");
            b.extend((36 + samples.len() as u32 * 2).to_le_bytes());
            b.extend(b"WAVEfmt ");
            b.extend(16u32.to_le_bytes());
            b.extend(1u16.to_le_bytes());
            b.extend(1u16.to_le_bytes());
            b.extend(rate.to_le_bytes());
            b.extend((rate * 2).to_le_bytes());
            b.extend(2u16.to_le_bytes());
            b.extend(16u16.to_le_bytes());
            b.extend(b"data");
            b.extend((samples.len() as u32 * 2).to_le_bytes());
            for s in samples {
                b.extend(s.to_le_bytes());
            }
            std::fs::write(dir.join(name), b).unwrap();
        }
        (Sounds::new(Some(dir.to_path_buf())), dir)
    }

    /// A made move's own wave: read from its file, asked for by its path and played with the effects' volume; one that is
    /// not there is silence.
    #[test]
    fn a_moves_own_wave_is_played_from_its_file() {
        let (mut s, dir) = sounds_with(&[("made.wav", vec![1000; 800], 8000)]);
        let path = dir.join("made.wav").to_string_lossy().into_owned();
        s.wave(&path);
        s.wave("nowhere.wav");
        assert_eq!(s.requests(), [Request::Wave(path), Request::Wave("nowhere.wav".into())]);
        assert_eq!(s.mixer().active_of(Kind::Effect), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// BILL's scene lays Let's Go's waves over one another, each mastered at full scale: at a move's level they were cut off.
    #[test]
    fn two_full_waves_of_the_cell_scene_laid_over_one_another_are_not_cut_off() {
        let (mut s, dir) = sounds_with(&[("cry.wav", vec![32000; 48000], 48000), ("machine.wav", vec![32000; 48000], 48000)]);
        for name in ["cry.wav", "machine.wav"] {
            s.wave_at(&dir.join(name).to_string_lossy(), SCENE_WAVE_LEVEL);
        }
        let mut out = [0i16; 2048];
        s.mixer().mix(&mut out);
        let peak = out.iter().copied().max().unwrap();
        assert!(peak > 12000 && peak < 30000, "{peak}");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_hushed_effect_is_noted_and_not_heard_while_a_wave_of_ones_own_is() {
        let pin = song_number("SE_PIN").unwrap();
        let (mut s, dir) = sounds_with(&[(&format!("se-{pin}.wav"), vec![1000; 800], 8000), ("own.wav", vec![1000; 800], 8000)]);
        s.hush_effects(true);
        s.effect("SE_PIN");
        assert!(s.mixer().active_of(Kind::Effect) == 0 && !s.effect_waiting() && s.requests() == [Request::Effect(pin)]);
        s.wave(&dir.join("own.wav").to_string_lossy());
        assert_eq!(s.mixer().active_of(Kind::Effect), 1);
        s.hush_effects(false);
        s.effect("SE_PIN");
        assert_eq!(s.mixer().active_of(Kind::Effect), 2);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Z-3: the music is held, the fanfare plays, "wait for the fanfare" waits exactly the table's length, and the
    /// music comes back. Driven on a clock the test owns.
    #[test]
    fn the_fanfare_rule_on_a_clock_the_test_drives() {
        let heal = song_number("MUS_HEAL").unwrap();
        let (mut s, dir) = sounds_with(&[(&format!("se-{heal}.wav"), vec![1000; 32768 * 2], 32768)]);
        assert!(!s.fanfare_waiting() && !s.music_held());
        s.fanfare(heal);
        assert!(s.fanfare_waiting() && s.music_held());
        // The table's 160 sixtieths, to the step.
        for i in 0..159 {
            s.step();
            assert!(s.fanfare_waiting() && s.music_held(), "step {i}");
        }
        s.step();
        assert!(!s.fanfare_waiting() && !s.music_held());
        assert_eq!(s.requests(), [Request::Fanfare(heal)]);
        assert_eq!(s.waits, [FanfareWait { song: heal, started: 0, ended: 160 }]);
        // The same by the game's own seconds: 160 sixtieths is 2.667 s.
        let mut s = Sounds::new(None);
        s.fanfare(heal);
        let mut elapsed = 0.0f64;
        while s.fanfare_waiting() {
            s.advance(1.0 / 144.0);
            elapsed += 1.0 / 144.0;
        }
        assert!((elapsed - 160.0 / 60.0).abs() < 1.0 / 60.0 + 1.0 / 144.0, "{elapsed}");
        // A song that is not in the table is the first fanfare (80).
        let mut s = Sounds::new(None);
        s.fanfare(song_number("SE_SELECT").unwrap());
        assert_eq!(s.requests(), [Request::Fanfare(song_number("MUS_LEVEL_UP").unwrap())]);
        for _ in 0..79 {
            s.step();
        }
        assert!(s.fanfare_waiting());
        s.step();
        assert!(!s.fanfare_waiting());
        // Held confirm cuts it to the first half second.
        let mut s = Sounds::new(None);
        s.fanfare(heal);
        s.set_skip(true);
        let mut n = 0;
        while s.fanfare_waiting() {
            s.step();
            n += 1;
        }
        assert_eq!(n, SKIPPED_FANFARE_FRAMES);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The Pokemon Center's heal: a ball sound for each of three Pokemon 25 sixtieths apart, the fanfare 32 after the last
    /// (82 in all), and the nurse waits until the fanfare's 160 are over.
    #[test]
    fn the_heal_effect_plays_its_balls_and_then_the_fanfare() {
        let ball = song_number("SE_BALL").unwrap();
        let heal = song_number("MUS_HEAL").unwrap();
        let mut s = Sounds::new(None);
        s.heal_effect(3);
        assert_eq!(s.requests(), [Request::Effect(ball)]);
        let mut at = Vec::new();
        let mut waited = 0;
        while s.heal_effect_waiting() {
            let before = s.requests().len();
            s.step();
            waited += 1;
            if s.requests().len() > before {
                at.push((waited, s.requests().last().cloned().unwrap()));
            }
            assert!(waited < 1000);
        }
        assert_eq!(at, [(25, Request::Effect(ball)), (50, Request::Effect(ball)), (82, Request::Fanfare(heal))]);
        assert_eq!(waited, 82 + 160);
        assert!(!s.heal_effect_waiting() && !s.fanfare_waiting());
        // One Pokemon: the ball, then the fanfare 32 later.
        let mut s = Sounds::new(None);
        s.heal_effect(1);
        for _ in 0..31 {
            s.step();
        }
        assert_eq!(s.requests().len(), 1);
        s.step();
        assert_eq!(s.requests().last(), Some(&Request::Fanfare(heal)));
    }

    #[test]
    fn a_cry_turns_the_music_down_while_it_plays_and_back_after() {
        let (mut s, dir) = sounds_with(&[("cry-0.wav", vec![5000; 10512], 10512)]);
        assert_eq!(s.music_gain(), 1.0);
        s.cry(1, CryMode::Normal, 25);
        assert!(s.cry_waiting());
        assert!((s.music_gain() - 85.0 / 256.0).abs() < 1e-6);
        // The sample is one second at its own pitch: about 60 sixtieths.
        let mut n = 0;
        while s.cry_waiting() {
            s.step();
            n += 1;
        }
        assert!((59..=61).contains(&n), "{n}");
        assert_eq!(s.music_gain(), 1.0);
        // DOUBLES does not turn it down; the volume row scales the music.
        s.cry(1, CryMode::Doubles, 0);
        assert_eq!(s.music_gain(), 1.0);
        s.music_volume = 5;
        assert_eq!(s.music_gain(), 0.5);
        s.music_volume = 0;
        assert_eq!(s.music_gain(), 0.0);
        // Without the cry's file: asked for (a test sees it), silent, nothing to wait for.
        let mut s = Sounds::new(Some(dir.clone()));
        s.cry(2, CryMode::Faint, 25);
        assert_eq!(s.requests(), [Request::Cry { species: 2, mode: CryMode::Faint, pan: 25 }]);
        assert!(!s.cry_waiting() && s.music_gain() == 1.0 && s.mixer().active() == 0);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Without the recorded sounds: silence, no error, nothing to wait for but the fanfare's own table length.
    #[test]
    fn without_the_files_everything_is_quiet() {
        for dir in [None, Some(PathBuf::from("this/folder/is/not/there"))] {
            let mut s = Sounds::new(dir);
            assert!(!s.has_files());
            s.effect("SE_SELECT");
            s.effect_number(5);
            s.cry(25, CryMode::Normal, 0);
            assert_eq!(s.mixer().active(), 0);
            assert_eq!(s.requests().len(), 3);
        }
    }

    /// Z-6: the sound volume scales effects, fanfares and cries; both rows run from 0 to 10.
    #[test]
    fn the_sound_volume_row_scales_what_is_heard() {
        let (mut s, dir) = sounds_with(&[("se-5.wav", vec![10000; 100], 32768)]);
        let level = |s: &mut Sounds| {
            s.advance(1.0 / 60.0);
            s.effect_number(5);
            let mut out = vec![0i16; 2];
            s.mixer().mix(&mut out);
            s.mixer().clear();
            out[0]
        };
        s.sound_volume = 10;
        assert_eq!(level(&mut s), 10000);
        s.sound_volume = 5;
        assert_eq!(level(&mut s), 5000);
        s.sound_volume = 0;
        assert_eq!(level(&mut s), 0);
        assert_eq!(volume_gain(10), 1.0);
        assert_eq!(volume_gain(99), 1.0);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// MU-15 on the mixer: the opening once, then the repeat, with no gap; held, the song keeps its place; the level
    /// follows the music row and a cry, smoothly.
    #[test]
    fn the_song_plays_its_opening_once_then_its_repeat_and_holds_its_place() {
        let clip = Arc::new(Clip { rate: 32768, channels: 1, samples: (0..100).map(|i| (i * 100) as i16).collect(), repeat: None });
        let mut m = Mixer::new();
        m.set_song_level(1.0);
        m.set_song(clip.clone(), 20..100);
        m.song_level = 1.0;
        let mut out = vec![0i16; 2 * 300];
        m.mix(&mut out);
        assert_eq!(out[2 * 50], 5000);
        assert_eq!(out[2 * 99], 9900);
        // The repeat: frame 100 is frame 20 again, with no gap.
        assert_eq!(out[2 * 100], 2000);
        assert_eq!(out[2 * 179], 9900);
        assert_eq!(out[2 * 180], 2000);
        assert!(m.song_playing());
        // Held: nothing sounds and it keeps its place.
        let at = m.song_position().unwrap();
        m.hold_song(true);
        let mut out = vec![0i16; 2 * 50];
        m.mix(&mut out);
        assert!(out.iter().all(|v| *v == 0));
        assert_eq!(m.song_position(), Some(at));
        m.hold_song(false);
        m.mix(&mut out);
        assert!(out.iter().any(|v| *v != 0));
        // The level changes smoothly: a full change takes 2048 frames.
        let long = Arc::new(Clip { rate: 32768, channels: 1, samples: vec![10000; 30000], repeat: None });
        let mut m = Mixer::new();
        m.set_song_level(1.0);
        m.set_song(long, 0..0);
        let mut out = vec![0i16; 2 * 4];
        m.mix(&mut out);
        assert_eq!(out[0], 10000);
        m.set_song_level(0.0);
        let mut out = vec![0i16; 2 * 4096];
        m.mix(&mut out);
        assert!(out[2] > 9000 && out[2 * 1024] > 4000 && out[2 * 1024] < 6000 && out[2 * 2100] == 0, "{} {} {}", out[2], out[2 * 1024], out[2 * 2100]);
        // A song with no repeat ends at its end.
        let short = Arc::new(Clip { rate: 32768, channels: 1, samples: vec![1000; 10], repeat: None });
        let mut m = Mixer::new();
        m.set_song_level(1.0);
        m.set_song(short, 0..0);
        let mut out = vec![0i16; 2 * 20];
        m.mix(&mut out);
        assert!(!m.song_playing());
    }

    /// The music row and a cry decide the song's level; a fanfare holds it.
    #[test]
    fn the_music_row_the_cry_and_the_fanfare_drive_the_song() {
        let heal = format!("se-{}.wav", song_number("MUS_HEAL").unwrap());
        let (mut s, dir) = sounds_with(&[(&heal, vec![100; 100], 32768), ("cry-0.wav", vec![1000; 40000], 32768)]);
        let long = Arc::new(Clip { rate: 32768, channels: 1, samples: vec![10000; 200_000], repeat: None });
        s.start_song(long, 0..200_000);
        let sample = |s: &mut Sounds, frames: usize| {
            let mut out = vec![0i16; 2 * frames];
            s.render(&mut out);
            out[2 * (frames - 1)]
        };
        assert_eq!(sample(&mut s, 4096), 10000);
        s.music_volume = 5;
        assert_eq!(sample(&mut s, 4096), 5000);
        s.cry(1, CryMode::Normal, 0);
        let ducked = sample(&mut s, 4096);
        // 5 of 10 times 85/256 of 10000, plus the cry's own samples.
        assert!(ducked > 1500 && ducked < 3500, "{ducked}");
        s.mixer().stop_kind(Kind::Cry);
        s.music_volume = 10;
        s.fanfare(song_number("MUS_HEAL").unwrap());
        // Held: the song is silent and keeps its place; the fanfare itself is heard.
        let mut out = vec![0i16; 2 * 50];
        s.render(&mut out);
        assert!(out.iter().all(|v| (-110..=110).contains(v)), "only the fanfare's 100s");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// WS-8: an effect whose song loops (its `se-N.loop.json`) sounds until it is stopped, going back to its repeat's start; one without a mark
    /// plays once; a mark that does not fit its file is ignored.
    /// `waitse` waits for the effect (scrcmd.c ScrCmd_waitse: IsSEPlaying), for exactly the effect's length on the sound clock; a silent install has nothing to wait for.
    #[test]
    fn an_effect_is_waited_for_for_its_length_and_a_missing_one_is_not() {
        let samples: Vec<i16> = (0..OUT_RATE as usize / 2).map(|i| (i % 100) as i16).collect();
        let (mut s, dir) = sounds_with(&[("se-5.wav", samples, OUT_RATE)]);
        assert!(!s.effect_waiting());
        s.effect_number(5);
        assert!(s.effect_waiting(), "the effect has just begun");
        for _ in 0..29 {
            s.step();
        }
        assert!(s.effect_waiting(), "half a second is 30 sixtieths: still sounding at 29");
        s.step();
        assert!(!s.effect_waiting(), "over at its length");
        s.effect_number(6);
        assert!(!s.effect_waiting(), "no file for it: nothing to wait for");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn an_effect_with_a_repeat_sounds_until_it_is_stopped() {
        let samples: Vec<i16> = (0..100).map(|i| (i * 100) as i16).collect();
        let (s, dir) = sounds_with(&[("se-1.wav", samples.clone(), OUT_RATE), ("se-2.wav", samples.clone(), OUT_RATE), ("se-3.wav", samples, OUT_RATE)]);
        let mark = |start: usize, end: usize, rate: u32| format!(r#"{{"repeat_start": {start}, "repeat_end": {end}, "sample_rate": {rate}}}"#);
        std::fs::write(dir.join("se-1.loop.json"), mark(20, 100, OUT_RATE)).unwrap();
        std::fs::write(dir.join("se-3.loop.json"), mark(20, 500, OUT_RATE)).unwrap();
        let mut bank = Bank::new(Some(dir.clone()));
        assert_eq!(bank.effect(1).unwrap().repeat, Some(20..100));
        assert_eq!(bank.effect(2).unwrap().repeat, None, "no mark, no loop");
        assert_eq!(bank.effect(3).unwrap().repeat, None, "a mark past the file's end is ignored");
        // On the mixer: frame 100 is frame 20 again, and it still sounds long after the file's length, until stopped.
        let mut m = Mixer::new();
        let play = |clip: Arc<Clip>| Play { key: 1, kind: Kind::Effect, clip, gain: 1.0, pan: 0, semitones: 0.0, chorus: None, hold: None, release: 0, reverse: false };
        m.play(play(bank.effect(1).unwrap()));
        let mut out = vec![0i16; 2 * 1000];
        m.mix(&mut out);
        assert!(out[2 * 99] > 5000 && out[2 * 100] < out[2 * 99], "the repeat starts over at its start");
        assert_eq!(out[2 * 100], out[2 * 20], "frame 100 is frame 20");
        assert_eq!(out[2 * 180], out[2 * 20], "and again after one more pass");
        assert_ne!(out[2 * 990], 0, "still sounding 10 passes on");
        m.stop_key(1);
        let mut after = vec![0i16; 2 * 10];
        m.mix(&mut after);
        assert!(after.iter().all(|v| *v == 0), "stopped");
        // Without a mark it ends.
        let mut once = Mixer::new();
        once.play(play(bank.effect(2).unwrap()));
        let mut out = vec![0i16; 2 * 1000];
        once.mix(&mut out);
        assert_eq!(out[2 * 500], 0);
        drop(s);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_wav_is_read_and_anything_else_is_refused() {
        let (s, dir) = sounds_with(&[("se-1.wav", vec![1, -2, 3], 8000)]);
        let mut bank = Bank::new(Some(dir.clone()));
        assert_eq!(bank.effect(1).as_deref(), Some(&Clip { rate: 8000, channels: 1, samples: vec![1, -2, 3], repeat: None }));
        assert_eq!(bank.effect(2), None);
        assert_eq!(Clip::from_wav(b"RIFF"), None);
        assert_eq!(Clip::from_wav(&[]), None);
        drop(s);
        let _ = std::fs::remove_dir_all(dir);
    }
}
