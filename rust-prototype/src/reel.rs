//! `--reel <shot> --promo <dir> --fps <n>`: one shot of the showcase reel filmed, hidden and silent (marketing, D-1256; plan
//! FB\promo\1.1.0\PLAN.md section b). A tool of the pictures agent, modelled on bill_smoke's take: RED (with PIKACHU following him where the
//! shot says) is set down on a map at the cell the shot starts at, then walked from waypoint to waypoint by the game's own way-finding
//! (route.rs, the arrows held as a player holds them: nothing is teleported, map borders are crossed by walking), and every frame is saved as
//! `<dir>/frame-NNNNN.png` (1920 x 1080; a frame the fade covers wholly is not saved: it is black). Each frame is 1/fps s of game time,
//! whatever a frame costs to draw and save. The HUD (the place chip and the prompt bar) is hidden; text boxes are not. The hour is the
//! shot's (`--hour` on the command line still wins). The run ends when the last waypoint is reached and the shot's tail has been filmed,
//! once every frame asked for is on disk; a frame that could not be saved, or a shot that does not end in time, fails it (the result is
//! `reel-result.json`, exit 1).
//!
//! A shot is a table entry (`SHOTS`). The battle, trade and gym shots of the plan are not scripted yet (the plan is under review): they
//! are named in `UNSCRIPTED` and refused, named.
use super::bill_smoke::{arrow, film_dir, hold, walk, ARROWS, PROMO_SIZE};
use super::{field_screen, persistence, Simulation};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use firered_native_prototype::core::{OtId, Pokemon};
use firered_native_prototype::route::{route, At};
use firered_native_prototype::{Cell, World};
use std::path::PathBuf;

/// A place a shot walks to: a map and a cell on it.
pub(super) type Spot = (&'static str, Cell);

/// The two layers of the reel's sound (REVIEW-REFERENCE.md: one unbroken tune under many cuts, never one tune per shot).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Sound {
    /// Every picture shot: the game's sounds and cries at their normal level, its music off.
    Effects,
    /// The music take: the tune of the map RED stands on, at its normal level, the sounds off; its pictures are not saved.
    Music,
}

/// One shot of the reel. The shot is filmed as a whole take (it ends when it has walked its last waypoint, turned and filmed `tail` more
/// frames) and cut by `frames.txt`; `cut_seconds` is the length the cut keeps (the sum with the cards and BILL's is checked against 60 to 90 s).
pub(super) struct Shot {
    pub name: &'static str,
    /// Where RED is set down, and the places he then walks to, in order (each by the game's own way-finding, across map borders too).
    pub start: Spot,
    pub waypoints: &'static [Spot],
    /// The game's hour (0 to 24) held for the run.
    pub hour: f32,
    /// The species of the Pokemon that follows him, if one does.
    pub follower: Option<&'static str>,
    /// Wild Pokemon walk in the grass (the setting `roaming`); no battle is ever started (`wild_encounters` stays off).
    pub roaming: bool,
    /// After the last waypoint the camera turns: the key a player turns it with (E or Q, p.orbit) held for this many frames.
    pub turn: Option<(KeyCode, u32)>,
    /// Frames filmed after the last waypoint is reached (and the turn is over).
    pub tail: u32,
    pub cut_seconds: u32,
    /// What the take's sound is: the sounds and cries of the walk (the music off), or the music alone (a quiet scene filmed for its tune, no pictures).
    pub sound: Sound,
    /// The run fails when it has not ended after this many frames of the game's own (a shot that never arrives is named, not waited on).
    pub max_frames: u32,
}

/// The shots whose script is settled. Pallet's pond: RED on the east bank walks west along it (the hero cells of the pond cameras). Four
/// Island: RED walks up to the cliff wall (the sevii-terrace camera's cell). Route 1: from Pallet over the border into the grass.
pub(super) const SHOTS: [Shot; 7] = [
    Shot {
        name: "pallet-pond",
        start: ("pallet", Cell(12, 18)),
        // East bank to the north bank, round the pond's west end and back east along the row above it (the hero cells of the pond cameras).
        waypoints: &[("pallet", Cell(8, 15)), ("pallet", Cell(5, 17)), ("pallet", Cell(3, 15)), ("pallet", Cell(11, 15))],
        hour: 8.,
        follower: Some("SPECIES_PIKACHU"),
        roaming: false,
        turn: None,
        tail: 30,
        cut_seconds: 6,
        sound: Sound::Effects,
        max_frames: 4000,
    },
    Shot {
        name: "route1-wild",
        start: ("pallet", Cell(12, 2)),
        waypoints: &[("route1", Cell(15, 8))],
        hour: 12.,
        follower: Some("SPECIES_PIKACHU"),
        roaming: true,
        turn: None,
        tail: 30,
        cut_seconds: 5,
        sound: Sound::Effects,
        max_frames: 6000,
    },
    // The headline of 1.1, the sea: down Vermilion's quay with the harbour on his right (the water-vermilion-harbour camera's cell is (8, 21)).
    Shot {
        name: "vermilion-pier",
        start: ("vermilion", Cell(9, 18)),
        waypoints: &[("vermilion", Cell(9, 22)), ("vermilion", Cell(9, 27))],
        hour: 12.,
        follower: Some("SPECIES_PIKACHU"),
        roaming: false,
        turn: None,
        tail: 60,
        cut_seconds: 5,
        sound: Sound::Effects,
        max_frames: 4000,
    },
    // A second follower walk in another place: Cerulean's street, from the south road up to the row of the Pokemon Center and east along it.
    Shot {
        name: "cerulean-walk",
        start: ("cerulean", Cell(12, 29)),
        waypoints: &[("cerulean", Cell(12, 22)), ("cerulean", Cell(30, 22))],
        hour: 12.,
        follower: Some("SPECIES_PIKACHU"),
        roaming: false,
        turn: None,
        tail: 30,
        cut_seconds: 5,
        sound: Sound::Effects,
        max_frames: 4000,
    },
    Shot {
        name: "sevii",
        start: ("four_island", Cell(9, 12)),
        // North along the west edge of the plateau to (9, 10), then east along it to (17, 10): ten steps by the game's own way-finding
        // (read from a probe of the real world data, 12-18), the cliff wall south of him.
        waypoints: &[("four_island", Cell(17, 10))],
        hour: 12.,
        follower: Some("SPECIES_PIKACHU"),
        roaming: false,
        // Half a turn (pi radians at 1.6 radians a second is 59 frames at 30) so the camera looks at the wall from the plateau: a first guess,
        // the pictures agent says if the wall's top and lip are not the picture.
        turn: Some((KeyCode::KeyE, 59)),
        tail: 60,
        cut_seconds: 6,
        sound: Sound::Effects,
        max_frames: 4000,
    },
    // The music takes (one unbroken tune under the reel's cuts; the owner picks which, PLAN.md section b): RED stands on a map and the game plays
    // its tune, 80 s (a reel of 61 s and a tail), sounds off, no pictures. Pallet's tune is the town tune that opens the reel.
    Shot {
        name: "music-pallet",
        start: ("pallet", Cell(12, 18)),
        waypoints: &[],
        hour: 8.,
        follower: None,
        roaming: false,
        turn: None,
        tail: 80 * 30,
        cut_seconds: 0,
        sound: Sound::Music,
        max_frames: 3000,
    },
    Shot {
        name: "music-route1",
        start: ("route1", Cell(15, 8)),
        waypoints: &[],
        hour: 12.,
        follower: None,
        roaming: false,
        turn: None,
        tail: 80 * 30,
        cut_seconds: 0,
        sound: Sound::Music,
        max_frames: 3000,
    },
];

/// The plan's other shots, named so that asking for one says why it does not run.
const UNSCRIPTED: [&str; 3] = ["route1-battle", "trade", "gym-move"];

/// Round the table's shots in the reel (cut lengths from the reference study, REVIEW-REFERENCE.md: no shot over 8 s): the game's own closing
/// card (3 s, closing_card.rs; the name is drawn over the pond shot, no title card), the BILL take's cut (12 s, three cuts of 4 s, bill_smoke's own
/// mode), and the trade (6 s), the gym move (5 s) and the wild battle (8 s), whose shots are not scripted yet.
#[cfg(test)]
const OTHER_SECONDS: u32 = 3 + 12 + 6 + 5 + 8;
/// Frames a second of the reel (the film's `--fps`).
#[cfg(test)]
const REEL_FPS: u32 = 30;

/// A film asked for: the shot and the folder its frames go to.
pub(super) struct Film {
    pub shot: &'static Shot,
    pub dir: PathBuf,
}

/// `--reel <shot>`: None without it. The shot must be one of SHOTS; `--promo <folder>` and `--fps <a number above 0>` must come with it
/// (bill_smoke::film_dir), and each way of asking wrongly is an error, named.
pub(super) fn film(args: &[String]) -> Result<Option<Film>, String> {
    let Some(i) = args.iter().position(|a| a == "--reel") else { return Ok(None) };
    let name = args.get(i + 1).filter(|a| !a.starts_with("--")).ok_or("--reel: no shot name after it")?;
    if UNSCRIPTED.contains(&name.as_str()) {
        return Err(format!("--reel {name}: the shot is not scripted yet (the plan is under review); scripted: {:?}", SHOTS.map(|s| s.name)));
    }
    let shot = SHOTS.iter().find(|s| s.name == name).ok_or_else(|| format!("--reel {name}: no such shot; scripted: {:?}", SHOTS.map(|s| s.name)))?;
    let dir = film_dir(args, &[]).map_err(|e| format!("--reel {name}: {e}"))?.ok_or_else(|| format!("--reel {name}: no --promo <folder> to put the frames in"))?;
    Ok(Some(Film { shot, dir }))
}

/// The frame's file: five digits from 1.
pub(super) fn frame_file(n: u32) -> String {
    format!("frame-{n:05}.png")
}

/// The seconds of game time one frame is at `--fps`.
#[cfg(test)]
pub(super) fn step_seconds(fps: f64) -> f64 {
    1. / fps
}

/// The settings a shot is filmed with, on top of the hidden run's: the HUD hidden (the place chip and the prompt bar; text boxes stay), the
/// third-person camera, the Let's Go scenery, wild Pokemon walking only where the shot says and never a battle.
pub(super) fn set_prefs(prefs: &mut super::Preferences, shot: &Shot) {
    hide_hud_when_filming(prefs, true);
    // The take's sound is the game's own (`--sound`), in two layers: a picture shot has its sounds and cries at the scale's top (10) and its music
    // at 0; the music take the other way round.
    prefs.music = true;
    (prefs.music_volume, prefs.sound_volume) = match shot.sound {
        Sound::Effects => (0, 10),
        Sound::Music => (10, 0),
    };
    // Grid movement (route.rs gives cell steps), the scripts on, no menu, no starter to choose.
    (prefs.free_move, prefs.menu, prefs.quick_start) = (false, false, false);
    prefs.third_person = true;
    prefs.letsgo_scenery = true;
    prefs.roaming = shot.roaming;
    prefs.wild_encounters = false;
}

/// Every take (BILL's too) is filmed with the HUD hidden (the place chip and the prompt bar; text boxes stay); a run not filming keeps its own.
pub(super) fn hide_hud_when_filming(prefs: &mut super::Preferences, filming: bool) {
    prefs.hud_hidden = filming || prefs.hud_hidden;
}

/// The hour of the run: `--hour` where given, else the shot's.
pub(super) fn hour(args: &[String], shot: Option<&Shot>) -> Option<f32> {
    super::daynight_scene::HourPin::from_args(args).0.or(shot.map(|s| s.hour))
}

/// The length of the whole reel in frames, the table's shots plus the cards and BILL's cut.
#[cfg(test)]
pub(super) fn reel_frames() -> u32 {
    (SHOTS.iter().filter(|s| s.sound == Sound::Effects).map(|s| s.cut_seconds).sum::<u32>() + OTHER_SECONDS) * REEL_FPS
}

/// `frames.txt` of a take: one line a mark, `<what> <frame number>`, for the cut (ffmpeg's `-start_number` and `-frames:v`).
pub(super) fn frames_txt(marks: &[(String, u32)]) -> String {
    marks.iter().map(|(what, n)| format!("{what} {n}\n")).collect()
}

/// `--sound` (with `--promo`): the game's own sound of a take, written beside its frames as `<dir>/sound.wav` (stereo, 16 bit, the mixer's
/// own rate). The sound is NOT recorded from a device: the game's mixer (sound.rs, the one the device is fed from) is rendered by the take's
/// own fixed step, so it stays in step however slowly the frames are drawn and saved. Every game frame renders `through(g) - through(g - 1)`
/// stereo frames (g counts the game's frames since the take began; `through(n)` is n x rate / fps rounded down, so 30 frames of a 30 fps take
/// are exactly one second of samples and a frame is 1092 or 1093 of them at 32768 Hz). A frame the take films keeps its block; a frame it
/// does not (the fade covers it, files are loading) is rendered, so the voices go on in game time, and dropped, so the file holds exactly
/// the frames the pictures hold: the sound of frame N of the take is the Nth block, at second (N - 1) / fps. The game's own music IS in it
/// (owner D-1263: FireRed's music as the game plays it, at its normal level, with the effects, fanfares and cries). The header of the file is right after every block (a take that
/// dies leaves a whole file).
#[derive(Resource, Default)]
pub(super) struct SoundCapture {
    file: Option<PathBuf>,
    fps: f64,
    /// The game's frames since the take began (every one, filmed or not).
    game_frames: u64,
    /// The take's frame the current game frame films: set by the take's drive, taken by `block`.
    film: Option<u32>,
    /// Stereo frames in the file.
    pub written: u64,
}

/// Stereo frames of sound up to and including frame `n` of a take at `fps`: n x rate / fps, rounded down.
pub(super) fn samples_through(n: u64, rate: u32, fps: f64) -> u64 {
    ((n as f64) * f64::from(rate) / fps + 1e-6).floor() as u64
}

/// The 44 bytes of a WAV file of `data_bytes` of stereo 16-bit samples at `rate`.
pub(super) fn wav_header(data_bytes: u32, rate: u32) -> [u8; 44] {
    let mut h = [0u8; 44];
    h[0..4].copy_from_slice(b"RIFF");
    h[4..8].copy_from_slice(&(36 + data_bytes).to_le_bytes());
    h[8..16].copy_from_slice(b"WAVEfmt ");
    h[16..20].copy_from_slice(&16u32.to_le_bytes());
    h[20..22].copy_from_slice(&1u16.to_le_bytes());
    h[22..24].copy_from_slice(&2u16.to_le_bytes());
    h[24..28].copy_from_slice(&rate.to_le_bytes());
    h[28..32].copy_from_slice(&(rate * 4).to_le_bytes());
    h[32..34].copy_from_slice(&4u16.to_le_bytes());
    h[34..36].copy_from_slice(&16u16.to_le_bytes());
    h[36..40].copy_from_slice(b"data");
    h[40..44].copy_from_slice(&data_bytes.to_le_bytes());
    h
}

impl SoundCapture {
    /// `--sound`: needs `--promo <folder>` (the file goes there) and `--fps`; None without `--sound` (the capture then stays off).
    pub fn from_args(args: &[String], dir: Option<&PathBuf>) -> Result<Self, String> {
        if !args.iter().any(|a| a == "--sound") {
            return Ok(Self::default());
        }
        let dir = dir.ok_or("--sound: no --promo <folder> to put sound.wav in")?;
        let fps = args.iter().position(|a| a == "--fps").and_then(|i| args.get(i + 1)).and_then(|v| v.parse::<f64>().ok()).filter(|f| f.is_finite() && *f > 0.).ok_or("--sound: no --fps")?;
        let file = dir.join("sound.wav");
        std::fs::write(&file, wav_header(0, firered_native_prototype::sound::OUT_RATE)).map_err(|e| format!("{}: {e}", file.display()))?;
        Ok(Self { file: Some(file), fps, ..default() })
    }
    pub fn active(&self) -> bool {
        self.file.is_some()
    }
    /// The take's drive: this game frame films frame `n` of the take.
    pub fn film(&mut self, n: u32) {
        self.film = Some(n);
    }
    /// A game frame begins: the stereo frames to render for it.
    pub fn block(&mut self) -> usize {
        self.game_frames += 1;
        let rate = firered_native_prototype::sound::OUT_RATE;
        (samples_through(self.game_frames, rate, self.fps) - samples_through(self.game_frames - 1, rate, self.fps)) as usize
    }
    /// The block rendered for this game frame: kept when the frame is filmed, dropped otherwise. A failed write is named on stderr and the
    /// capture stops (the take's result then says the sound is missing).
    pub fn keep(&mut self, samples: &[i16]) {
        if self.film.take().is_none() {
            return;
        }
        let Some(file) = self.file.clone() else { return };
        let written = (|| -> std::io::Result<()> {
            use std::io::{Seek, SeekFrom, Write};
            let mut f = std::fs::OpenOptions::new().write(true).open(&file)?;
            f.seek(SeekFrom::Start(44 + self.written * 4))?;
            let bytes: Vec<u8> = samples.iter().flat_map(|v| v.to_le_bytes()).collect();
            f.write_all(&bytes)?;
            self.written += (samples.len() / 2) as u64;
            f.seek(SeekFrom::Start(0))?;
            f.write_all(&wav_header((self.written * 4) as u32, firered_native_prototype::sound::OUT_RATE))
        })();
        if let Err(e) = written {
            eprintln!("[reel] sound.wav: {e}; the sound capture stops");
            self.file = None;
        }
    }
}

/// The arrow of the first step from `start` toward the shot's first waypoint (what RED faces when he is set down), or the error, named.
fn first_step(world: &World, shot: &Shot) -> Result<Option<Cell>, String> {
    let (map, cell) = shot.start;
    let at = At { map: map.to_string(), cell, elevation: world.map(map).elevation(cell) };
    // A shot that only stands (the music takes) faces as he is set down.
    let Some((to_map, to_cell)) = shot.waypoints.first().copied() else { return Ok(None) };
    route(world, &at, to_map, Some(to_cell)).and_then(|w| w.first().copied()).map(Some).ok_or_else(|| format!("no way from {map} {cell:?} to {to_map} {to_cell:?}"))
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
enum Stage {
    #[default]
    Setup,
    /// RED is set down; the frames begin once his map is drawn.
    Drawn,
    Walk,
    Turn,
    Tail,
    Done,
}

#[derive(Resource, Default)]
pub(super) struct ReelState {
    film: Option<(&'static Shot, PathBuf)>,
    result: Option<PathBuf>,
    stage: Stage,
    t: u32,
    clock: super::smoke_clock::Frames,
    held: Option<KeyCode>,
    /// The index of the waypoint walked to now.
    at_waypoint: usize,
    turn_left: u32,
    tail_left: u32,
    /// Frames asked for, frames on disk, and the ones that could not be saved (each fails the run).
    asked: u32,
    saved: u32,
    unsaved: Vec<String>,
    checks: Vec<serde_json::Value>,
    /// Where the take's pieces are, by frame number, for the cut: `frames.txt`.
    marks: Vec<(String, u32)>,
}

impl ReelState {
    pub fn new(film: Option<&Film>, result: PathBuf) -> Self {
        Self { film: film.map(|f| (f.shot, f.dir.clone())), result: film.map(|_| result), ..default() }
    }
    fn check(&mut self, name: &str, ok: bool, detail: String) {
        if !ok {
            eprintln!("[reel] FAIL {name}: {detail}");
        }
        self.checks.push(serde_json::json!({ "check": name, "passed": ok, "detail": detail }));
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
    mut c: Commands,
    mut rs: ResMut<ReelState>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut s: ResMut<Simulation>,
    mut session: ResMut<persistence::Session>,
    field: Res<field_screen::Field>,
    prefs: Res<super::Preferences>,
    mut exit: MessageWriter<AppExit>,
    (loaded, fade): (Res<super::scenery_loaded::SceneryLoaded>, Res<super::fade::Fade>),
    loading: super::smoke_clock::Loading,
    mut sound: ResMut<SoundCapture>,
) {
    let Some(path) = rs.result.clone() else { return };
    let rs = &mut *rs;
    let Some((shot, dir)) = rs.film.clone() else { return };
    if rs.stage == Stage::Done {
        return;
    }
    // The frame bounds count the game's own frames: a frame with files or people still loading is not one (smoke_clock.rs, D-946).
    if !rs.clock.counts(loading.pending(), "scene files and people") {
        return;
    }
    rs.t += 1;
    for k in ARROWS {
        keys.release(k);
    }
    let was = rs.held.take();
    if rs.t > shot.max_frames {
        let detail = format!("stopped in {:?} on {} at {:?}, waypoint {}: frames {} asked, {} saved", rs.stage, s.game.map, s.game.position, rs.at_waypoint, rs.asked, rs.saved);
        rs.check("the shot ends in time", false, detail);
        finish(rs, &path, &session, &mut exit);
        return;
    }
    // Every frame of the shot from the first drawn one is saved, but one the fade covers wholly.
    if matches!(rs.stage, Stage::Walk | Stage::Turn | Stage::Tail) && fade.alpha() < 1. {
        rs.asked += 1;
        sound.film(rs.asked);
        if shot.sound == Sound::Music {
            // The music take keeps its sound only: no picture is made, so none is waited for.
            rs.saved += 1;
        } else {
            c.spawn(Screenshot::primary_window()).observe(save_frame::<ReelState>(dir.join(frame_file(rs.asked))));
        }
    }
    match rs.stage {
        Stage::Setup => {
            if rs.t < 5 {
                return;
            }
            // A Story game as a player who has walked out of Pallet has it: OAK's trigger on Pallet's north edge is done (VAR 3), the first
            // two badges are won; the follower chosen as FOLLOW chooses it; RED set down facing his first step.
            session.state.play = Some(firered_native_prototype::core::Play::Story);
            let persistence::Session { state, data, .. } = &mut *session;
            let done = state.events.var_set(OAK_SCENE_VAR, 3).and_then(|_| {
                for badge in 0..2 {
                    state.events.flag_set(super::trainer_card::FIRST_BADGE_FLAG + badge);
                }
                shot.follower.map_or(Ok(()), |species| {
                    let id = *data.ids.get(species).ok_or_else(|| format!("no {species} in the data"))?;
                    let pokemon = Pokemon::create(&*data, &mut state.rng, id, 20, 31, None, OtId::Player, state.trainer_id)?;
                    state.party.push(pokemon);
                    let slot = state.party.len() - 1;
                    match firered_native_prototype::follower::choose(&mut state.party, slot) {
                        Some(firered_native_prototype::follower::Chosen::Follows) => Ok(()),
                        other => Err(format!("FOLLOW gave {other:?}")),
                    }
                })
            });
            let start = first_step(&s.world, shot).and_then(|face| done.map(|()| face));
            match start {
                Ok(face) => {
                    rs.check("the shot is set up: story state, follower, start cell", true, format!("{:?} facing {face:?}", shot.start));
                    s.place(shot.start.0, shot.start.1, face);
                    rs.stage = Stage::Drawn;
                }
                Err(e) => {
                    rs.check("the shot is set up: story state, follower, start cell", false, e);
                    finish(rs, &path, &session, &mut exit);
                }
            }
        }
        // The frames start once the start map is drawn.
        Stage::Drawn => {
            if loaded.settled(shot.start.0) && !s.dirty && field.taken_in == shot.start.0 {
                rs.marks.push(("start".into(), rs.asked + 1));
                rs.stage = Stage::Walk;
            }
        }
        Stage::Walk => {
            let Some(&(map, cell)) = shot.waypoints.get(rs.at_waypoint) else {
                (rs.turn_left, rs.tail_left) = (shot.turn.map_or(0, |t| t.1), shot.tail);
                rs.stage = if rs.turn_left > 0 { Stage::Turn } else { Stage::Tail };
                return;
            };
            if s.game.map == map && s.game.position == cell && !s.game.busy() {
                rs.at_waypoint += 1;
                rs.marks.push((format!("waypoint-{} {map}-{}-{}", rs.at_waypoint, cell.0, cell.1), rs.asked));
                return;
            }
            match walk(&s, &prefs, map, Some(cell)) {
                Ok(k) => hold(&mut keys, was, &mut rs.held, k),
                Err(e) => {
                    rs.check("the shot walks to each waypoint", false, e);
                    finish(rs, &path, &session, &mut exit);
                }
            }
        }
        // The camera turned by the key a player turns it with, held; the game turns it by its own rate (main.rs: 1.6 radians a second).
        Stage::Turn => {
            if let Some((key, _)) = shot.turn {
                keys.press(key);
            }
            rs.turn_left = rs.turn_left.saturating_sub(1);
            if rs.turn_left == 0 {
                keys.release(shot.turn.map_or(KeyCode::KeyE, |t| t.0));
                rs.stage = Stage::Tail;
            }
        }
        Stage::Tail => {
            rs.tail_left = rs.tail_left.saturating_sub(1);
            if rs.tail_left == 0 && rs.saved + rs.unsaved.len() as u32 == rs.asked {
                rs.check("every frame of the shot is on disk", rs.unsaved.is_empty() && rs.saved > 0, format!("{} saved of {}: {:?}", rs.saved, rs.asked, rs.unsaved));
                rs.marks.push(("end".into(), rs.asked));
                let written = std::fs::write(dir.join("frames.txt"), frames_txt(&rs.marks)).map_err(|e| e.to_string());
                rs.check("frames.txt is written", written.is_ok(), format!("{written:?}"));
                finish(rs, &path, &session, &mut exit);
            }
        }
        Stage::Done => {}
    }
}

/// VAR_MAP_SCENE_PALLET_TOWN_OAK (include/constants/vars.h 0x4050): OAK's trigger on Pallet's north edge fires while it is 0.
const OAK_SCENE_VAR: u16 = 0x4050;

fn finish(rs: &mut ReelState, path: &std::path::Path, session: &persistence::Session, exit: &mut MessageWriter<AppExit>) {
    let passed = rs.checks.iter().all(|c| c["passed"] == true) && !rs.checks.is_empty();
    let json = serde_json::json!({
        "passed": passed,
        "shot": rs.film.as_ref().map(|(s, _)| s.name),
        "checks": rs.checks,
        "frames_asked": rs.asked,
        "frames_saved": rs.saved,
        "error": (!session.error.is_empty()).then(|| session.error.clone()),
    });
    let _ = crate::smoke_report::write(path, serde_json::to_string_pretty(&json).unwrap_or_default());
    println!("reel: {}", if passed { "PASS" } else { "FAIL" });
    rs.stage = Stage::Done;
    exit.write(if passed { AppExit::Success } else { AppExit::error() });
}

/// What a take counts of its frames, the BILL take's (bill_smoke.rs) and the reel's: the one saver below counts into either.
pub(super) trait FrameCount: Resource {
    fn saved(&mut self);
    fn lost(&mut self, why: String);
}

impl FrameCount for ReelState {
    fn saved(&mut self) {
        self.saved += 1;
    }
    fn lost(&mut self, why: String) {
        self.unsaved.push(why);
    }
}

/// A frame of the wrong size is lost, named, without being saved; the right size is saved by `save`.
fn frame_outcome(size: (u32, u32), save: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
    if size == PROMO_SIZE {
        save()
    } else {
        Err(format!("{} x {}, not {} x {}", size.0, size.1, PROMO_SIZE.0, PROMO_SIZE.1))
    }
}

/// Saves one frame; a frame that cannot be saved, or is not PROMO_SIZE, is named and fails the run (bevy's own save_to_disk only logs it).
pub(super) fn save_frame<R: FrameCount>(file: PathBuf) -> impl FnMut(On<ScreenshotCaptured>, ResMut<R>) {
    move |captured, mut counts| {
        let size = (captured.image.width(), captured.image.height());
        let saved = frame_outcome(size, || captured.image.clone().try_into_dynamic().map_err(|e| e.to_string()).and_then(|img| img.to_rgb8().save(&file).map_err(|e| e.to_string())));
        match saved {
            Ok(()) => counts.saved(),
            Err(e) => counts.lost(format!("{}: {e}", file.display())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(a: &[&str]) -> Vec<String> {
        std::iter::once("game").chain(a.iter().copied()).map(|a| a.to_string()).collect()
    }

    /// A reel asked for wrongly stops the run, named: no shot, an unknown shot, a shot of the plan not scripted yet, no `--promo` folder, no
    /// `--fps`, an `--fps` that is not a finite number above 0. Right, it answers the shot and the folder; without `--reel`, none.
    #[test]
    fn a_reel_without_promo_or_fps_or_with_an_unknown_shot_is_refused() {
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-reel-dir-test-{}", firered_native_prototype::test_run_id()));
        let d = dir.to_string_lossy().to_string();
        assert!(film(&args(&[])).unwrap().is_none());
        assert!(film(&args(&["--reel"])).is_err_and(|e| e.contains("no shot name")));
        assert!(film(&args(&["--reel", "--promo", &d, "--fps", "30"])).is_err_and(|e| e.contains("no shot name")));
        assert!(film(&args(&["--reel", "nowhere", "--promo", &d, "--fps", "30"])).is_err_and(|e| e.contains("no such shot")));
        for name in UNSCRIPTED {
            assert!(film(&args(&["--reel", name, "--promo", &d, "--fps", "30"])).is_err_and(|e| e.contains("not scripted yet")), "{name}");
        }
        assert!(film(&args(&["--reel", "pallet-pond", "--fps", "30"])).is_err_and(|e| e.contains("no --promo")));
        assert!(film(&args(&["--reel", "pallet-pond", "--promo", &d])).is_err_and(|e| e.contains("no --fps")));
        for bad in ["abc", "0", "inf", "NaN"] {
            assert!(film(&args(&["--reel", "pallet-pond", "--promo", &d, "--fps", bad])).is_err_and(|e| e.contains("--fps")), "{bad}");
        }
        let f = film(&args(&["--reel", "pallet-pond", "--promo", &d, "--fps", "30"])).unwrap().unwrap();
        assert_eq!((f.shot.name, f.dir), ("pallet-pond", dir.to_path_buf()));
    }

    /// Every cell a shot names is one the game's own way-finding walks: from the start through every waypoint (across map borders too)
    /// there is a way, and the first step is one it can turn to. The Route 1 wild Pokemon of the plan stand in the grass there.
    #[test]
    fn every_shots_waypoints_are_walkable_in_the_games_own_way_finding() {
        let world = World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        assert_eq!(SHOTS.len(), 7);
        for shot in &SHOTS {
            let (mut map, mut cell) = shot.start;
            for (to_map, to_cell) in shot.waypoints {
                let at = At { map: map.to_string(), cell, elevation: world.map(map).elevation(cell) };
                let way = route(&world, &at, to_map, Some(*to_cell));
                assert!(way.as_ref().is_some_and(|w| !w.is_empty()), "{}: no way from {map} {cell:?} to {to_map} {to_cell:?}", shot.name);
                (map, cell) = (to_map, *to_cell);
            }
            assert!(first_step(&world, shot).is_ok_and(|f| f.is_some() == !shot.waypoints.is_empty()), "{}", shot.name);
        }
    }

    /// The reel is 60 to 90 s: the table's seconds, the closing card, BILL's cut and the three shots still to script, at 30 frames a second, are 1800 to 2700 frames; and no shot's
    /// own seconds are nothing.
    #[test]
    fn the_reel_adds_up_to_between_sixty_and_ninety_seconds() {
        assert!((1800..=2700).contains(&reel_frames()), "{} frames", reel_frames());
        for shot in SHOTS.iter().filter(|s| s.sound == Sound::Effects) {
            assert!((1..=8).contains(&shot.cut_seconds) && shot.max_frames > shot.cut_seconds * REEL_FPS, "{}", shot.name);
        }
    }

    /// A shot's settings: the HUD hidden (text boxes are not touched by it), the third-person camera, the Let's Go scenery, wild Pokemon only
    /// where the shot says and never a battle; the hour is the shot's, and `--hour` wins when given.
    #[test]
    fn a_shots_setup_hides_the_hud_keeps_text_boxes_and_sets_the_hour() {
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-reel-prefs-test-{}", firered_native_prototype::test_run_id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(!SHOTS.is_empty());
        for shot in &SHOTS {
            let mut p = super::super::Preferences::load(dir.join("config.ini"));
            (p.hud_hidden, p.third_person, p.letsgo_scenery, p.roaming, p.wild_encounters) = (false, false, false, !shot.roaming, true);
            (p.free_move, p.menu, p.quick_start) = (true, true, true);
            (p.music, p.music_volume, p.sound_volume) = (false, 0, 0);
            set_prefs(&mut p, shot);
            let (music, sounds) = if shot.sound == Sound::Music { (10, 0) } else { (0, 10) };
            assert!(p.music && p.music_volume == music && p.sound_volume == sounds, "{}: one layer at its normal level, the other off", shot.name);
            assert!(!p.free_move && !p.menu && !p.quick_start, "{}: grid movement, no menu, no starter to choose", shot.name);
            assert!(p.hud_hidden && p.third_person && p.letsgo_scenery && !p.wild_encounters, "{}", shot.name);
            assert_eq!(p.roaming, shot.roaming, "{}", shot.name);
            assert_eq!(hour(&args(&[]), Some(shot)), Some(shot.hour));
            assert_eq!(hour(&args(&["--hour", "6.5"]), Some(shot)), Some(6.5));
        }
        assert_eq!(SHOTS.iter().find(|s| s.name == "pallet-pond").map(|s| s.hour), Some(8.));
        assert_eq!(hour(&args(&[]), None), None);
    }

    /// A take of BILL's scene is filmed with the HUD hidden too: filming hides it (text boxes are not the HUD's), not filming leaves the
    /// run's own setting alone.
    #[test]
    fn a_take_hides_the_hud_and_a_run_not_filming_leaves_it() {
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-reel-hud-test-{}", firered_native_prototype::test_run_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut p = super::super::Preferences::load(dir.join("config.ini"));
        p.hud_hidden = false;
        hide_hud_when_filming(&mut p, false);
        assert!(!p.hud_hidden);
        hide_hud_when_filming(&mut p, true);
        assert!(p.hud_hidden);
    }

    /// One saver serves both takes: a frame of the wrong size is lost, named, and its file is never written; a frame of the right size is
    /// written by the saver; whichever take's counts (the reel's and BILL's) are asked, both are FrameCount.
    #[test]
    fn one_saver_counts_into_either_take_and_loses_a_frame_of_the_wrong_size() {
        fn counts<R: FrameCount>(r: &mut R, size: (u32, u32)) {
            let mut wrote = false;
            match frame_outcome(size, || {
                wrote = true;
                Ok(())
            }) {
                Ok(()) => r.saved(),
                Err(e) => r.lost(e),
            }
            assert_eq!(wrote, size == PROMO_SIZE);
        }
        let mut reel = ReelState::default();
        counts(&mut reel, PROMO_SIZE);
        counts(&mut reel, (1280, 720));
        assert_eq!((reel.saved, reel.unsaved.len()), (1, 1));
        assert!(reel.unsaved[0].contains("1280 x 720") && reel.unsaved[0].contains("1920 x 1080"), "{:?}", reel.unsaved);
        let mut bill = super::super::bill_smoke::BillSmoke::default();
        counts(&mut bill, PROMO_SIZE);
        counts(&mut bill, (0, 0));
        counts(&mut bill, (1920, 1081));
        assert!(frame_outcome(PROMO_SIZE, || Err("disk full".into())).is_err_and(|e| e == "disk full"));
    }

    /// The take's frames.txt: one line a mark, the name then the frame number, in the order the take met them.
    #[test]
    fn frames_txt_names_each_mark_and_its_frame() {
        let marks = vec![("start".to_string(), 1), ("waypoint-1 pallet-8-15".to_string(), 140), ("end".to_string(), 312)];
        assert_eq!(frames_txt(&marks), "start 1\nwaypoint-1 pallet-8-15 140\nend 312\n");
        assert_eq!(frames_txt(&[]), "");
    }

    /// Each shot is a take that fits its bound: the way through its waypoints at the walk's pace (3 cells a second, bill_smoke's own
    /// note), the camera's turn and the tail are all inside `max_frames`, and the cut keeps no more than the take holds.
    #[test]
    fn every_shots_walk_fits_inside_its_take_and_its_cut_inside_the_walk() {
        let world = World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        assert!(!SHOTS.is_empty());
        for shot in &SHOTS {
            let (mut map, mut cell) = shot.start;
            let mut steps = 0usize;
            for (to_map, to_cell) in shot.waypoints {
                let at = At { map: map.to_string(), cell, elevation: world.map(map).elevation(cell) };
                steps += route(&world, &at, to_map, Some(*to_cell)).unwrap().len();
                (map, cell) = (to_map, *to_cell);
            }
            let take = steps as u32 * REEL_FPS / 3 + shot.turn.map_or(0, |t| t.1) + shot.tail;
            assert!(take < shot.max_frames, "{}: {steps} steps, a take of about {take} frames, the bound {}", shot.name, shot.max_frames);
            assert!(shot.cut_seconds * REEL_FPS <= take + REEL_FPS, "{}: the cut {} s is longer than the take of {take} frames", shot.name, shot.cut_seconds);
        }
    }

    /// The sound of a take is stepped by the frame count, not by a clock: 30 frames of a 30 fps take are exactly a second of samples, and
    /// every frame is 1092 or 1093 of them at the mixer's 32768 Hz; any run of frames is `through(n)`, whatever fps (24, 30, 60).
    #[test]
    fn the_sound_of_a_take_has_the_samples_of_its_frames_by_count() {
        let rate = firered_native_prototype::sound::OUT_RATE;
        assert_eq!(samples_through(30, rate, 30.), u64::from(rate));
        assert_eq!(samples_through(0, rate, 30.), 0);
        let mut total = 0;
        for n in 1..=3000u64 {
            let block = samples_through(n, rate, 30.) - samples_through(n - 1, rate, 30.);
            assert!(block == 1092 || block == 1093, "frame {n}: {block}");
            total += block;
        }
        assert_eq!(total, samples_through(3000, rate, 30.));
        assert_eq!(total, 100 * u64::from(rate));
        for fps in [24., 60.] {
            assert_eq!(samples_through(fps as u64 * 7, rate, fps), 7 * u64::from(rate));
        }
    }

    /// The WAV header: RIFF, the sizes (36 + data, data), PCM, 2 channels, the rate, bytes a second, 4 bytes a frame, 16 bits.
    #[test]
    fn the_wav_header_is_a_stereo_16_bit_pcm_file_of_the_given_length() {
        let h = wav_header(4400, 32768);
        assert_eq!(&h[0..4], b"RIFF");
        assert_eq!(u32::from_le_bytes(h[4..8].try_into().unwrap()), 4436);
        assert_eq!(&h[8..16], b"WAVEfmt ");
        assert_eq!(u32::from_le_bytes(h[16..20].try_into().unwrap()), 16);
        assert_eq!(u16::from_le_bytes(h[20..22].try_into().unwrap()), 1);
        assert_eq!(u16::from_le_bytes(h[22..24].try_into().unwrap()), 2);
        assert_eq!(u32::from_le_bytes(h[24..28].try_into().unwrap()), 32768);
        assert_eq!(u32::from_le_bytes(h[28..32].try_into().unwrap()), 131072);
        assert_eq!(u16::from_le_bytes(h[32..34].try_into().unwrap()), 4);
        assert_eq!(u16::from_le_bytes(h[34..36].try_into().unwrap()), 16);
        assert_eq!(&h[36..40], b"data");
        assert_eq!(u32::from_le_bytes(h[40..44].try_into().unwrap()), 4400);
    }

    /// The capture writes only the frames the take films, and the file is whole after each: three filmed frames and one not (dropped)
    /// give a file whose header says exactly the samples of the three, in order.
    #[test]
    fn the_capture_keeps_the_filmed_frames_blocks_and_leaves_the_file_whole() {
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-reel-sound-test-{}", firered_native_prototype::test_run_id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(SoundCapture::from_args(&args(&["--reel", "sevii"]), Some(&dir.to_path_buf())).unwrap().file.is_none(), "without --sound it is off");
        assert!(SoundCapture::from_args(&args(&["--sound", "--fps", "30"]), None).is_err_and(|e| e.contains("--promo")));
        assert!(SoundCapture::from_args(&args(&["--sound", "--promo", "x"]), Some(&dir.to_path_buf())).is_err_and(|e| e.contains("--fps")));
        let mut cap = SoundCapture::from_args(&args(&["--sound", "--fps", "30"]), Some(&dir.to_path_buf())).unwrap();
        assert!(cap.active());
        let mut want: Vec<i16> = vec![];
        for (frame, filmed) in [(1u32, true), (2, false), (3, true), (4, true)] {
            let n = cap.block();
            assert!(n == 1092 || n == 1093);
            let block: Vec<i16> = (0..n * 2).map(|i| (frame as i16) * 100 + (i % 7) as i16).collect();
            if filmed {
                cap.film(frame);
                want.extend(&block);
            }
            cap.keep(&block);
            let bytes = std::fs::read(dir.join("sound.wav")).unwrap();
            assert_eq!(bytes.len(), 44 + want.len() * 2, "after frame {frame}");
            assert_eq!(&bytes[..44], &wav_header((want.len() * 2) as u32, firered_native_prototype::sound::OUT_RATE)[..]);
        }
        let bytes = std::fs::read(dir.join("sound.wav")).unwrap();
        let got: Vec<i16> = bytes[44..].chunks(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect();
        assert_eq!(got, want);
        assert_eq!(cap.written * 2, want.len() as u64);
    }

    /// PIKACHU follows RED in every shot that has a follower: FOLLOW chooses him from a party of one.
    #[test]
    fn the_reel_chooses_pikachu_to_follow() {
        let data = firered_native_prototype::core::Data::source();
        assert!(!SHOTS.is_empty());
        for shot in SHOTS.iter().filter(|s| s.sound == Sound::Effects) {
            assert_eq!(shot.follower, Some("SPECIES_PIKACHU"), "{}", shot.name);
            let mut rng = firered_native_prototype::core::Rng { state: 1, calls: 0 };
            let id = *data.ids.get("SPECIES_PIKACHU").unwrap();
            let mut party = vec![Pokemon::create(&data, &mut rng, id, 20, 31, None, OtId::Player, 1).unwrap()];
            assert_eq!(firered_native_prototype::follower::choose(&mut party, 0), Some(firered_native_prototype::follower::Chosen::Follows));
        }
    }

    /// A frame is a file of five digits from 1, and a step of the game's time is 1 / fps seconds.
    #[test]
    fn frame_names_are_five_digits_and_a_step_is_one_over_fps() {
        assert_eq!(frame_file(1), "frame-00001.png");
        assert_eq!(frame_file(123), "frame-00123.png");
        assert_eq!(frame_file(54321), "frame-54321.png");
        assert!((step_seconds(30.) - 1. / 30.).abs() < 1e-12 && (step_seconds(60.) - 1. / 60.).abs() < 1e-12);
    }

    /// The reel's sound is in two layers: every picture shot has its sounds and cries and no music; the music takes (one unbroken tune under the
    /// cuts) have the music and no sounds, stand where they are set down, and last longer than the whole reel.
    #[test]
    fn the_music_is_its_own_take_and_the_picture_shots_carry_none() {
        let music: Vec<_> = SHOTS.iter().filter(|s| s.sound == Sound::Music).collect();
        assert!(music.len() >= 1 && SHOTS.iter().any(|s| s.sound == Sound::Effects));
        for shot in music {
            assert!(shot.waypoints.is_empty() && shot.follower.is_none() && shot.cut_seconds == 0, "{}", shot.name);
            assert!(shot.tail > reel_frames() + 3 * REEL_FPS && shot.max_frames > shot.tail, "{}: a tune longer than the reel", shot.name);
        }
    }

    /// A shot's camera turn is a key a player turns the camera with and less than a whole turn at the game's rate (1.6 radians a second, one
    /// frame is 1 / fps s).
    #[test]
    fn a_camera_turn_is_a_players_key_and_less_than_a_whole_turn() {
        assert!(SHOTS.iter().any(|s| s.turn.is_some()), "a shot turns the camera");
        for shot in SHOTS.iter().filter(|s| s.turn.is_some()) {
            let (key, frames) = shot.turn.unwrap();
            assert!(key == KeyCode::KeyE || key == KeyCode::KeyQ, "{}", shot.name);
            let radians = f64::from(frames) * 1.6 * step_seconds(f64::from(REEL_FPS));
            assert!(radians > 0. && radians < std::f64::consts::TAU, "{}: {radians}", shot.name);
        }
    }

    /// A shot that never arrives does not wait forever: its frame bound is named in the table and is more than its own length.
    #[test]
    fn a_shot_that_never_arrives_is_stopped_by_its_frame_bound_not_waited_on() {
        assert!(!SHOTS.is_empty());
        for shot in &SHOTS {
            assert!(shot.max_frames >= shot.cut_seconds * REEL_FPS * 4, "{}: the bound {} is too tight for {} s", shot.name, shot.max_frames, shot.cut_seconds);
            assert!(shot.max_frames <= 60 * 60 * 2, "{}: the bound is longer than two minutes of frames at 60", shot.name);
        }
    }
}
