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
//! A shot is a table entry (`SHOTS`): a start, waypoints, and an `Event` after them (the chase of a wild Pokemon and its battle, a talk that
//! starts a trade or a trainer's battle). A battle shot's first move is chosen by the key a player presses; frames.txt marks `hit` where the move's
//! look reaches its hit, the frame the cut is made on.
use super::bill_smoke::{arrow, film_dir, hold, walk, ARROWS, PROMO_SIZE};
use super::{battle_director, battle_screen, evolution_screen, field_screen, persistence, team_screen, Simulation};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use firered_native_prototype::core::{OtId, Pokemon};
use firered_native_prototype::route::{route, At};
use firered_native_prototype::{Cell, World, EAST, NORTH, SOUTH, WEST};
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

/// What a shot does after its waypoints.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Event {
    /// Nothing: the camera turn and the tail.
    None,
    /// A wild Pokemon is put in the grass and RED chases it by its live cell (route.rs asked again every frame: it moves); the battle starts
    /// on contact, the first move is chosen by key, and the shot's cut is made on the move's hit (`hit` in frames.txt).
    Chase { species: &'static str, level: u8, at: Cell },
    /// RED walks to `stand`, turns to `face` and talks (A): a trainer's battle (then as above) or a script: REYLEY's trade, whose scene is
    /// marked `scene-start` and `scene-end` in frames.txt.
    Talk { stand: Cell, face: Cell },
    /// The A/B films of D-1764: RED stands, and the battle of the FireRed trainer named is begun as the map's nearest shown person would start it.
    Trainer { trainer: &'static str },
    /// The closing-card take (`card`): the game's own closing card (closing_card.rs) is put on screen from the first frame, with the release's one line
    /// and its link under the name; RED stands, nothing is walked.
    Card,
}

/// How a battle take ends (REEL-2-PLAN section 6): the marks it writes to frames.txt are `hit-N` (the lead's Nth hit), `foe-hit-N`, `faint-N` and `battle-won`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum End {
    /// The lead's first hit (the first reel's take).
    Hit,
    /// The first Pokemon to faint.
    Faint,
    /// The battle is won (the foe has no Pokemon left).
    Won,
}

/// One shot of the reel. The shot is filmed as a whole take (it ends when it has walked its last waypoint, turned and filmed `tail` more
/// frames) and cut by `frames.txt`; `cut_seconds` is the length the cut keeps (the sum with the cards and BILL's is checked against 60 to 90 s).
#[derive(Clone)]
pub(super) struct Shot {
    pub name: &'static str,
    /// Where RED is set down, and the places he then walks to, in order (each by the game's own way-finding, across map borders too).
    pub start: Spot,
    pub waypoints: &'static [Spot],
    /// The game's hour (0 to 24) held for the run.
    pub hour: f32,
    /// The species of the Pokemon that follows him, if one does.
    pub follower: Option<&'static str>,
    /// Wild Pokemon walk in the grass (the setting `roaming`, which runs only with `wild_encounters` on: no wild battle starts but by touching one).
    pub roaming: bool,
    /// After the last waypoint the camera turns: the key a player turns it with (E or Q, p.orbit) held for this many frames.
    pub turn: Option<(KeyCode, u32)>,
    /// Frames filmed after the last waypoint is reached (and the turn is over).
    pub tail: u32,
    pub cut_seconds: u32,
    pub event: Event,
    /// A Pokemon put in the team after the follower (the trade's ABRA).
    pub party_extra: Option<&'static str>,
    /// The lead's moves, in the order a battle plays them (one a turn, then round again; the lead is given exactly these, key Digit1 to Digit4); empty
    /// leaves the moves of its level and plays the first.
    pub moves: &'static [&'static str],
    /// A Pokemon (species, level) made by the game's own wild-Pokemon maker and put FIRST in the team: the one that fights. None: the follower leads.
    pub lead: Option<(&'static str, u8)>,
    /// How a battle take ends: at the lead's first hit, at the first faint, or when the battle is won.
    pub end: End,
    /// The camera's angle (radians round the player, 0 behind him looking north) and pitch (0.05 low to 1.2 high; the game's own 0.42) the take is filmed from;
    /// None keeps the game's own. Set once with the take's preferences (`set_prefs`).
    pub camera: Option<(f32, f32)>,
    /// Frames the event may take (the chase, the battle's opening, the trade's scene): counted in the take's bound.
    pub event_frames: u32,
    /// A battle's shot (a wild one, a gym's): the reel's Gym Leader theme starts on the cut into the first of them.
    pub battle: bool,
    /// Frames the battle screen is held up with no input before the first move is chosen (the wild-freeze take: bystanders must have time to walk). 0: none.
    pub hold: u32,
    /// What the take's sound is: the sounds and cries of the walk (the music off), or the music alone (a quiet scene filmed for its tune, no pictures).
    pub sound: Sound,
    /// The run fails when it has not ended after this many frames of the game's own (a shot that never arrives is named, not waited on).
    pub max_frames: u32,
}

/// The shots whose script is settled. Pallet's pond: RED on the east bank walks west along it (the hero cells of the pond cameras). Four
/// Island: RED walks up to the cliff wall (the sevii-terrace camera's cell). Route 1: from Pallet over the border into the grass.
pub(super) const SHOTS: [Shot; 9] = [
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
        event: Event::None,
        party_extra: None,
        moves: &[],
        lead: None,
        end: End::Hit,
        camera: None,
        event_frames: 0,
        battle: false,
        hold: 0,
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
        event: Event::None,
        party_extra: None,
        moves: &[],
        lead: None,
        end: End::Hit,
        camera: None,
        event_frames: 0,
        battle: false,
        hold: 0,
        max_frames: 6000,
    },
    // The headline of 1.1, the sea: down Vermilion's quay with the harbour on his right (the water-vermilion-harbour camera's cell is (8, 21)).
    Shot {
        name: "vermilion-pier",
        // The quay north of the dock gate (a sailor turns back a walker without the ticket; row 24 is blocked): the way never goes past row 23.
        start: ("vermilion", Cell(9, 15)),
        waypoints: &[("vermilion", Cell(9, 19)), ("vermilion", Cell(9, 23))],
        hour: 12.,
        follower: Some("SPECIES_PIKACHU"),
        roaming: false,
        turn: None,
        tail: 60,
        cut_seconds: 5,
        sound: Sound::Effects,
        event: Event::None,
        party_extra: None,
        moves: &[],
        lead: None,
        end: End::Hit,
        camera: None,
        event_frames: 0,
        battle: false,
        hold: 0,
        max_frames: 4000,
    },
    // A second follower walk in another place: Cerulean's street, from the south road up to the row of the Pokemon Center and east along it.
    Shot {
        name: "cerulean-walk",
        // 1.3.0: along row 22 only, from x 13 east to the wall at x 38 (the old way came up x 12 and looked north at the ledge bank (11,16),(12,16), which
        // 1.3.0 still draws as a flat slab with no drop: fails-1221.md). Signs (20,25) and (27,21), house fronts, the Center's roof and door on the way.
        start: ("cerulean", Cell(13, 22)),
        waypoints: &[("cerulean", Cell(37, 22))],
        hour: 12.,
        follower: Some("SPECIES_PIKACHU"),
        roaming: false,
        turn: None,
        tail: 60,
        cut_seconds: 5,
        sound: Sound::Effects,
        event: Event::None,
        party_extra: None,
        moves: &[],
        lead: None,
        end: End::Hit,
        camera: None,
        event_frames: 0,
        battle: false,
        hold: 0,
        max_frames: 4000,
    },
    // The trade of Route 2's house (the scene of PR #525, as team_smoke plays it): an ABRA in the team, RED talks to REYLEY (A), answers YES,
    // picks the ABRA, the scene runs and its last line ends it.
    Shot {
        name: "trade",
        start: ("route2_house", Cell(7, 6)),
        waypoints: &[],
        hour: 12.,
        follower: Some("SPECIES_PIKACHU"),
        roaming: false,
        turn: None,
        tail: 30,
        cut_seconds: 6,
        sound: Sound::Effects,
        event: Event::Talk { stand: Cell(7, 3), face: NORTH },
        party_extra: Some("ABRA"),
        moves: &[],
        lead: None,
        end: End::Hit,
        camera: None,
        event_frames: 2400,
        battle: false,
        hold: 0,
        max_frames: 4000,
    },
    // The wild battle of Route 1: a PIDGEY put in the grass, RED chases its live cell, the battle opens where they meet, the first move is chosen
    // by key; frames.txt marks the move's hit.
    Shot {
        name: "route1-battle",
        start: ("route1", Cell(15, 14)),
        waypoints: &[],
        hour: 12.,
        follower: Some("SPECIES_PIKACHU"),
        roaming: true,
        turn: None,
        tail: 45,
        cut_seconds: 8,
        sound: Sound::Effects,
        event: Event::Chase { species: "Pidgey", level: 3, at: Cell(15, 10) },
        party_extra: None,
        moves: &[],
        lead: None,
        end: End::Hit,
        camera: None,
        event_frames: 1800,
        battle: true,
        hold: 0,
        max_frames: 6000,
    },
    // A gym battle with the pool beside it: Cerulean's gym, the swimmer LUIS at (10, 12) is talked to from (9, 12); the lead has WATER GUN only;
    // frames.txt marks the move's hit.
    Shot {
        name: "gym-move",
        start: ("cerulean_gym", Cell(8, 17)),
        waypoints: &[],
        hour: 12.,
        follower: Some("SPECIES_PIKACHU"),
        roaming: false,
        turn: None,
        tail: 45,
        cut_seconds: 5,
        sound: Sound::Effects,
        event: Event::Talk { stand: Cell(9, 12), face: EAST },
        party_extra: None,
        moves: &["MOVE_WATER_GUN"],
        lead: None,
        end: End::Hit,
        camera: None,
        event_frames: 2400,
        battle: true,
        hold: 0,
        max_frames: 5000,
    },
    Shot {
        name: "sevii",
        // (9, 12), where the first probe put him, is a cell the map blocks (the plateau's wall): he stood inside it. (10, 12) is open (found by the
        // table's own check against the world data, 12-18): north along the west edge of the plateau to (10, 10), then east along it to (17, 10): nine
        // steps by the game's own way-finding, the cliff wall south of him.
        start: ("four_island", Cell(10, 12)),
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
        event: Event::None,
        party_extra: None,
        moves: &[],
        lead: None,
        end: End::Hit,
        camera: None,
        event_frames: 0,
        battle: false,
        hold: 0,
        max_frames: 4000,
    },
    // The music take (the reel's tunes are the game's own, D-1266: the Title theme under the world shots, the Gym Leader battle theme from the
    // cut into the battles): RED stands on a map and the game's own sound engine is asked for the song named by `--song MUS_...` (`song_command`), for
    // `--seconds` seconds, sounds off, no pictures. The song's file must be rendered (the music import's MAP_SONGS names MUS_TITLE and MUS_VS_GYM_LEADER).
    Shot {
        name: "music",
        start: ("pallet", Cell(12, 18)),
        waypoints: &[],
        hour: 8.,
        follower: None,
        roaming: false,
        turn: None,
        tail: 0,
        cut_seconds: 0,
        sound: Sound::Music,
        event: Event::None,
        party_extra: None,
        moves: &[],
        lead: None,
        end: End::Hit,
        camera: None,
        event_frames: 0,
        battle: false,
        hold: 0,
        max_frames: 6000,
    },
];

/// Round the table's shots in the reel (cut lengths from the reference study, REVIEW-REFERENCE.md: no shot over 8 s): the game's own closing
/// card (3 s, closing_card.rs; the name is drawn over the pond shot, no title card) and the BILL take's cut (12 s, three cuts of 4 s,
/// bill_smoke's own mode).
#[cfg(test)]
const OTHER_SECONDS: u32 = 3 + 12;
/// The pitch the pond takes are filmed at: low, so the water fills the picture (the game's own is 0.42, its lowest 0.05).
pub(super) const POND_PITCH: f32 = 0.16;
/// Frames a second of the reel (the film's `--fps`). Not test-only: `planned_frames` and `shot_problems` use it in the game.
const REEL_FPS: u32 = 30;

/// A film asked for: the shot and the folder its frames go to.
pub(super) struct Film {
    pub shot: &'static Shot,
    pub dir: PathBuf,
    /// A music take's song (its number in the game's song table, from `--song MUS_...`) and its length in frames (`--seconds`).
    pub song: Option<u16>,
    pub tail_frames: Option<u32>,
    /// The closing-card take's link line (from `--card-link` or `--card-link-file`).
    pub card_link: Option<String>,
}

/// The music take's `--song <MUS_...>` and `--seconds <n>`: both come with the music shot and with no other, the song is one of FireRed's own
/// (the song table's name), the length is a whole number of seconds from 1 to 150 (the take's frame bound).
pub(super) fn music_args(args: &[String], shot: &Shot, fps: f64) -> Result<(Option<u16>, Option<u32>), String> {
    let value = |flag: &str| args.iter().position(|a| a == flag).map(|i| args.get(i + 1).filter(|v| !v.starts_with("--")).cloned());
    let (song, seconds) = (value("--song"), value("--seconds"));
    if shot.sound != Sound::Music {
        return if song.is_some() || seconds.is_some() { Err(format!("--reel {}: --song and --seconds are the music take's (--reel music)", shot.name)) } else { Ok((None, None)) };
    }
    let name = song.ok_or("--reel music: no --song <MUS_name> (the song the game's sound engine plays)")?.ok_or("--song: no song name after it")?;
    let number = firered_native_prototype::sound::song_number(&name).filter(|_| name.starts_with("MUS_")).ok_or_else(|| format!("--song {name}: not one of FireRed's songs (MUS_...)"))?;
    let seconds = seconds.ok_or("--reel music: no --seconds <n> (how long the take is)")?.ok_or("--seconds: no number after it")?;
    let seconds: u32 = seconds.parse().ok().filter(|n| (1..=150).contains(n)).ok_or_else(|| format!("--seconds {seconds}: not a whole number of seconds from 1 to 150"))?;
    Ok((Some(number), Some((f64::from(seconds) * fps).round() as u32)))
}

/// The words of the closing-card take under the game's own name art, the two sentences of FB\promo\next\TEXTS.md section 4 ("One line"), one
/// to a row; the link is read at run time (`card_args`), so no rebuild is needed when the owner gives it.
pub(super) const CARD_LINES: [&str; 2] = ["FireRed, remade from scratch in 3D for Windows.", "Free, made on your own computer from your own games."];

/// The closing-card take's link line: `--card-link <text>` or `--card-link-file <path>` (its first line), one of the two, for the closing-card take
/// and for no other. The placeholder `<link>` is a text like any other: the take is a few seconds, filmed again when the link is known.
pub(super) fn card_args(args: &[String], shot: &Shot) -> Result<Option<String>, String> {
    let value = |flag: &str| args.iter().position(|a| a == flag).map(|i| args.get(i + 1).filter(|v| !v.starts_with("--")).cloned());
    let (text, file) = (value("--card-link"), value("--card-link-file"));
    if shot.event != Event::Card {
        return if text.is_some() || file.is_some() { Err(format!("--card-link and --card-link-file are the closing-card take's (--reel closing-card), not {}'s", shot.name)) } else { Ok(None) };
    }
    let link = match (text, file) {
        (Some(_), Some(_)) => return Err("--card-link and --card-link-file together: give one".into()),
        (None, None) => return Err("no --card-link <text> or --card-link-file <path>: the link line of the card".into()),
        (Some(text), None) => text.ok_or("--card-link: no text after it")?,
        (None, Some(path)) => {
            let path = path.ok_or("--card-link-file: no path after it")?;
            std::fs::read_to_string(&path).map_err(|e| format!("--card-link-file {path}: {e}"))?
        }
    };
    let link = link.trim_start_matches('\u{feff}').trim();
    if link.is_empty() || link.contains('\n') {
        return Err(format!("the link line must be one line of text, not {link:?}"));
    }
    Ok(Some(link.to_string()))
}

/// Seconds on the card's own clock for the frame asked: the card begins black with the first frame.
pub(super) fn card_seconds(asked: u32) -> f32 {
    asked as f32 / REEL_FPS as f32
}

/// How much of the take's own lines shows: they come in as the black of the game's card lifts, never over it.
pub(super) fn card_alpha(seconds: f32) -> f32 {
    1. - super::closing_card::black(seconds)
}

/// What the music take asks of the game's sound engine: the song played at once (a script's `playbgm`, not saved: the save's own song stays
/// as it was, so the engine's map-sync leaves the playing song alone), which the music system plays as FireRed's overworld keeps a script's song.
pub(super) fn song_command(song: u16) -> super::script_music::Cmd {
    super::script_music::Cmd::Play { song, save: false }
}

/// Ticks the song files count in a beat (MIDI ppqn of mus_title.mid and mus_vs_gym_leader.mid, sound/songs/midi), four beats a bar (both songs
/// are 4/4, one tempo from tick 0), the length of a beat in microseconds (the files' only tempo event): Title 140 beats a minute, Gym Leader 186.
pub(super) const TICKS_PER_BEAT: u32 = 24;
pub(super) const BEATS_PER_BAR: u32 = 4;
pub(super) const TITLE_BEAT_MICROS: u32 = 428_571;
pub(super) const GYM_LEADER_BEAT_MICROS: u32 = 322_580;

/// Seconds a number of the song's ticks last at a beat of `beat_micros` microseconds.
pub(super) fn ticks_seconds(ticks: u32, beat_micros: u32) -> f64 {
    f64::from(ticks) * f64::from(beat_micros) / 1e6 / f64::from(TICKS_PER_BEAT)
}

/// A bar's seconds at a beat of `beat_micros` microseconds (four beats of 24 ticks).
pub(super) fn bar_seconds(beat_micros: u32) -> f64 {
    ticks_seconds(BEATS_PER_BAR * TICKS_PER_BEAT, beat_micros)
}

/// The bar line nearest to `seconds` (a whole number of bars from the song's start).
pub(super) fn nearest_bar_line(seconds: f64, bar: f64) -> f64 {
    (seconds / bar).round() * bar
}

/// The frame count nearest to a bar line when the reel's world shots would end at `frames` (at `fps` frames a second): the cut into the battles
/// is made there, so the Title theme ends on a bar line within half a frame.
pub(super) fn join_frames(frames: u32, fps: u32, bar: f64) -> u32 {
    (nearest_bar_line(f64::from(frames) / f64::from(fps), bar) * f64::from(fps)).round() as u32
}

/// The release tour's two scripted takes (promo/next/tour-takes.md): not reel shots (no cut, no card), filmed by name with `--reel` like them.
/// door-open-anim: from two cells south of the Viridian Center's door (26,26) in, to the cell inside two rows above its exit warps (6..8,8), and back out
/// to the cell south of the door. battle-wild-freeze: Route 1's battle (as route1-battle) with the battle screen held up 240 frames before the first move.
pub(super) const TAKES: [Shot; 35] = [
    // The A/B films of D-1764, one take for each of the ten battles, both arms by FR3D_BATTLE_STAGE: the opening, the menu up 5 seconds, then
    // THUNDERBOLT and its cameras. The made cells are in the cells file.
    Shot { name: "ab-1", start: ("pallet", Cell(8, 3)), waypoints: &[], hour: 12., follower: None, roaming: true, turn: None, tail: 90, cut_seconds: 20,
        sound: Sound::Effects, event: Event::Chase { species: "Rattata", level: 4, at: Cell(12, 3) }, party_extra: None, moves: &["MOVE_THUNDERBOLT"], lead: Some(("PIKACHU", 50)), end: End::Hit,
        camera: None, event_frames: 9000, battle: true, hold: 0, max_frames: 12000 },
    Shot { name: "ab-2", start: ("route6", Cell(10, 17)), waypoints: &[], hour: 12., follower: None, roaming: false, turn: None, tail: 90, cut_seconds: 20,
        sound: Sound::Effects, event: Event::Trainer { trainer: "TRAINER_PICNICKER_NANCY" }, party_extra: None, moves: &["MOVE_THUNDERBOLT"], lead: Some(("PIKACHU", 50)), end: End::Hit,
        camera: None, event_frames: 9000, battle: true, hold: 0, max_frames: 12000 },
    Shot { name: "ab-3", start: ("route24", Cell(11, 28)), waypoints: &[], hour: 12., follower: None, roaming: false, turn: None, tail: 90, cut_seconds: 20,
        sound: Sound::Effects, event: Event::Trainer { trainer: "TRAINER_LASS_RELI" }, party_extra: None, moves: &["MOVE_THUNDERBOLT"], lead: Some(("PIKACHU", 50)), end: End::Hit,
        camera: None, event_frames: 9000, battle: true, hold: 0, max_frames: 12000 },
    Shot { name: "ab-4", start: ("route3", Cell(17, 3)), waypoints: &[], hour: 12., follower: None, roaming: false, turn: None, tail: 90, cut_seconds: 20,
        sound: Sound::Effects, event: Event::Trainer { trainer: "TRAINER_BUG_CATCHER_COLTON" }, party_extra: None, moves: &["MOVE_THUNDERBOLT"], lead: Some(("PIKACHU", 50)), end: End::Hit,
        camera: None, event_frames: 9000, battle: true, hold: 0, max_frames: 12000 },
    Shot { name: "ab-5", start: ("mt_moon_1f", Cell(36, 33)), waypoints: &[], hour: 12., follower: None, roaming: false, turn: None, tail: 90, cut_seconds: 20,
        sound: Sound::Effects, event: Event::Trainer { trainer: "TRAINER_LASS_IRIS" }, party_extra: None, moves: &["MOVE_THUNDERBOLT"], lead: Some(("PIKACHU", 50)), end: End::Hit,
        camera: None, event_frames: 9000, battle: true, hold: 0, max_frames: 12000 },
    Shot { name: "ab-6", start: ("route19", Cell(35, 11)), waypoints: &[], hour: 12., follower: None, roaming: false, turn: None, tail: 90, cut_seconds: 20,
        sound: Sound::Effects, event: Event::Trainer { trainer: "TRAINER_SWIMMER_MALE_TONY" }, party_extra: None, moves: &["MOVE_THUNDERBOLT"], lead: Some(("PIKACHU", 50)), end: End::Hit,
        camera: None, event_frames: 9000, battle: true, hold: 0, max_frames: 12000 },
    Shot { name: "ab-7", start: ("cerulean_gym", Cell(14, 7)), waypoints: &[], hour: 12., follower: None, roaming: false, turn: None, tail: 90, cut_seconds: 20,
        sound: Sound::Effects, event: Event::Trainer { trainer: "TRAINER_LEADER_MISTY" }, party_extra: None, moves: &["MOVE_THUNDERBOLT"], lead: Some(("PIKACHU", 50)), end: End::Hit,
        camera: None, event_frames: 9000, battle: true, hold: 0, max_frames: 12000 },
    Shot { name: "ab-8", start: ("celadon_gym", Cell(23, 13)), waypoints: &[], hour: 12., follower: None, roaming: false, turn: None, tail: 90, cut_seconds: 20,
        sound: Sound::Effects, event: Event::Trainer { trainer: "TRAINER_LEADER_ERIKA" }, party_extra: None, moves: &["MOVE_THUNDERBOLT"], lead: Some(("PIKACHU", 50)), end: End::Hit,
        camera: None, event_frames: 9000, battle: true, hold: 0, max_frames: 12000 },
    Shot { name: "ab-9", start: ("cerulean", Cell(24, 4)), waypoints: &[], hour: 12., follower: None, roaming: false, turn: None, tail: 90, cut_seconds: 20,
        sound: Sound::Effects, event: Event::Trainer { trainer: "TRAINER_RIVAL_CERULEAN_CHARMANDER" }, party_extra: None, moves: &["MOVE_THUNDERBOLT"], lead: Some(("PIKACHU", 50)), end: End::Hit,
        camera: None, event_frames: 9000, battle: true, hold: 0, max_frames: 12000 },
    Shot { name: "ab-10", start: ("ssanne_deck", Cell(11, 7)), waypoints: &[], hour: 12., follower: None, roaming: false, turn: None, tail: 90, cut_seconds: 20,
        sound: Sound::Effects, event: Event::Trainer { trainer: "TRAINER_SAILOR_TREVOR" }, party_extra: None, moves: &["MOVE_THUNDERBOLT"], lead: Some(("PIKACHU", 50)), end: End::Hit,
        camera: None, event_frames: 9000, battle: true, hold: 0, max_frames: 12000 },
    // The reel's opening (owner 12-25: a BLUE battle in the place of the short MISTY one): the Champion's room, BLUE's BLASTOISE first (the take puts
    // it first), PIKACHU's THUNDERBOLT; the take ends 3 seconds after the hit.
    Shot { name: "blue-bolt", start: ("league_champion", Cell(6, 19)), waypoints: &[], hour: 12., follower: None, roaming: false, turn: None, tail: 90, cut_seconds: 3,
        sound: Sound::Effects, event: Event::Talk { stand: Cell(6, 9), face: NORTH }, party_extra: None, moves: &["MOVE_THUNDERBOLT"], lead: Some(("PIKACHU", 70)), end: End::Hit,
        camera: None, event_frames: 9000, battle: true, hold: 0, max_frames: 12000 },
    // pictures agent, local filming tool: RED walks the lawn above Pallet's pond at dusk while the camera goes round him in one even sweep.
    Shot { name: "pallet-orbit", start: ("pallet", Cell(3, 15)), waypoints: &[("pallet", Cell(20, 15))], hour: 18.5, follower: Some("SPECIES_PIKACHU"), roaming: false, turn: None, tail: 0, cut_seconds: 4,
        sound: Sound::Effects, event: Event::None, party_extra: None, moves: &[], lead: None, end: End::Hit, camera: Some((0., 0.35)), event_frames: 0, battle: false, hold: 0, max_frames: 4000 },
    // pictures agent, local filming tool: the title, RED on LAPRAS swims east off Route 19's beach.
    Shot { name: "title-lapras", start: ("route19", Cell(21, 36)), waypoints: &[("route19", Cell(31, 36))], hour: 12., follower: None, roaming: false, turn: None, tail: 0, cut_seconds: 5,
        sound: Sound::Effects, event: Event::None, party_extra: None, moves: &[], lead: None, end: End::Hit, camera: Some((0., 0.14)), event_frames: 0, battle: false, hold: 0, max_frames: 4000 },
    // pictures agent, local filming tool: the title, RED on ARCANINE comes west along Route 4 and stops before Mt. Moon's mouth.
    Shot { name: "title-arcanine", start: ("route4", Cell(26, 6)), waypoints: &[("route4", Cell(21, 6))], hour: 12., follower: None, roaming: false, turn: None, tail: 180, cut_seconds: 5,
        sound: Sound::Effects, event: Event::None, party_extra: None, moves: &[], lead: None, end: End::Hit, camera: Some((0., 0.22)), event_frames: 0, battle: false, hold: 0, max_frames: 4000 },
    // pictures agent, local filming tool: RED walks up Nugget Bridge until a trainer sees him and the battle opens (on the map, then the opening).
    Shot { name: "nugget-people", start: ("route24", Cell(10, 39)), waypoints: &[("route24", Cell(10, 29))], hour: 12., follower: Some("SPECIES_PIKACHU"), roaming: false, turn: None, tail: 150, cut_seconds: 6,
        sound: Sound::Effects, event: Event::None, party_extra: None, moves: &[], lead: None, end: End::Hit, camera: None, event_frames: 600, battle: false, hold: 0, max_frames: 4000 },
    // pictures agent, local filming tool (not on the line): the README's title view, RED facing the camera at Cerulean's Center door.
    Shot { name: "cerulean-hero", start: ("cerulean", Cell(24, 22)), waypoints: &[], hour: 12., follower: Some("SPECIES_PIKACHU"), roaming: false, turn: None, tail: 180, cut_seconds: 5,
        sound: Sound::Effects, event: Event::None, party_extra: None, moves: &[], lead: None, end: End::Hit, camera: Some((0., 0.32)), event_frames: 0, battle: false, hold: 0, max_frames: 4000 },
    // The road to BILL (reports/reel-cut.md, bill-132 take 1): from twelve steps out east along Route 25 to the cell below the Sea Cottage's door.
    Shot {
        name: "bill-road",
        start: ("route25", Cell(40, 6)),
        waypoints: &[("route25", Cell(51, 5))],
        hour: 12.,
        follower: Some("SPECIES_PIKACHU"),
        roaming: false,
        turn: None,
        tail: 60,
        cut_seconds: 4,
        sound: Sound::Effects,
        event: Event::None,
        party_extra: None,
        moves: &[],
        lead: None,
        end: End::Hit,
        camera: None,
        event_frames: 0,
        battle: false,
        hold: 0,
        max_frames: 4000,
    },
    // reports/moves-140.md: the seven moves a player sees up to the third badge, one a turn (runs/tour-next/move-scenes-140.json). Not of the reel: for
    // the pictures agent. A foe that lasts several turns, so each move is played.
    Shot {
        name: "moves-grass-bug",
        start: ("route1", Cell(15, 14)),
        waypoints: &[],
        hour: 12.,
        follower: None,
        roaming: true,
        turn: None,
        tail: 45,
        cut_seconds: 8,
        sound: Sound::Effects,
        event: Event::Chase { species: "Snorlax", level: 30, at: Cell(15, 10) },
        party_extra: None,
        moves: &["MOVE_SWEET_SCENT", "MOVE_BULLET_SEED", "MOVE_LEAFAGE", "MOVE_WORRY_SEED"],
        lead: Some(("BULBASAUR", 30)),
        end: End::Faint,
        camera: None,
        event_frames: 12000,
        battle: true,
        hold: 0,
        max_frames: 15000,
    },
    // reports/moves-140.md: the seven moves a player sees up to the third badge, one a turn (runs/tour-next/move-scenes-140.json). Not of the reel: for
    // the pictures agent. A foe that lasts several turns, so each move is played.
    Shot {
        name: "moves-face-cut",
        start: ("route1", Cell(15, 14)),
        waypoints: &[],
        hour: 12.,
        follower: None,
        roaming: true,
        turn: None,
        tail: 45,
        cut_seconds: 8,
        sound: Sound::Effects,
        event: Event::Chase { species: "Snorlax", level: 30, at: Cell(15, 10) },
        party_extra: None,
        moves: &["MOVE_SCARY_FACE", "MOVE_BUG_BITE", "MOVE_FURY_CUTTER"],
        lead: Some(("BULBASAUR", 30)),
        end: End::Faint,
        camera: None,
        event_frames: 12000,
        battle: true,
        hold: 0,
        max_frames: 15000,
    },
    Shot {
        name: "door-open-anim",
        start: ("viridian", Cell(26, 28)),
        waypoints: &[("viridian_center", Cell(7, 5)), ("viridian", Cell(26, 27))],
        hour: 12.,
        follower: None,
        roaming: false,
        turn: None,
        tail: 12,
        cut_seconds: 4,
        sound: Sound::Effects,
        event: Event::None,
        party_extra: None,
        moves: &[],
        lead: None,
        end: End::Hit,
        camera: None,
        event_frames: 0,
        battle: false,
        hold: 0,
        max_frames: 3000,
    },
    Shot {
        name: "battle-wild-freeze",
        start: ("route1", Cell(15, 14)),
        waypoints: &[],
        hour: 12.,
        follower: Some("SPECIES_PIKACHU"),
        roaming: true,
        turn: None,
        tail: 45,
        cut_seconds: 10,
        sound: Sound::Effects,
        event: Event::Chase { species: "Pidgey", level: 3, at: Cell(15, 10) },
        party_extra: None,
        moves: &[],
        lead: None,
        end: End::Hit,
        camera: None,
        event_frames: 1800,
        battle: true,
        hold: 240,
        max_frames: 6000,
    },
    // The reel's closing card (promo/next/tour-takes.md): the card lifts out of black over 1.2 s and is held, 240 frames in all (the cut runs on into the hold); the cut is the
    // held part (the pictures agent crossfades the last Sevii frames into the lifted card).
    Shot {
        name: "closing-card",
        start: ("cinnabar_island", Cell(8, 12)),
        waypoints: &[],
        hour: 12.,
        follower: None,
        roaming: false,
        turn: None,
        tail: 240,
        cut_seconds: 4,
        sound: Sound::Effects,
        event: Event::Card,
        party_extra: None,
        moves: &[],
        lead: None,
        end: End::Hit,
        camera: None,
        event_frames: 0,
        battle: false,
        hold: 0,
        max_frames: 1500,
    },
    // The reel's door shot (1.3.0): RED walks up Viridian's Center road to its door, the two leaves swing apart, he goes in and across the floor to the
    // counter (upright furniture, the healing machine, the monitor). Cells: (26,27) is open, row 30 is walled from x 23 on; he stands three steps from the door,
    // facing north, so nothing south of the Center (the lime squares of the south entry (24,37), the pond's white teeth) is in the picture.
    Shot {
        name: "center-door",
        start: ("viridian", Cell(26, 29)),
        waypoints: &[("viridian_center", Cell(7, 5))],
        hour: 12.,
        follower: None,
        roaming: false,
        turn: None,
        tail: 30,
        cut_seconds: 5,
        sound: Sound::Effects,
        event: Event::None,
        party_extra: None,
        moves: &[],
        lead: None,
        end: End::Hit,
        camera: None,
        event_frames: 0,
        battle: false,
        hold: 0,
        max_frames: 3000,
    },
    // The README's Nugget Bridge picture: RED on the bridge talks to ETHAN (12, 19) from (12, 20), facing north, and the battle opens. He is set down
    // at (12, 21), NOT at (12, 22): the lass RELI at (10, 22) faces east and sees two cells (11, 22) and (12, 22), so a RED on that row is stopped by her
    // before the stand (`nugget_bridge_start_and_stand_are_out_of_every_other_trainers_sight`). ETHAN faces west: the column x = 12 below him is not in his sight.
    Shot {
        name: "nugget-bridge",
        start: ("route24", Cell(12, 21)),
        waypoints: &[],
        hour: 12.,
        follower: Some("SPECIES_PIKACHU"),
        roaming: false,
        turn: None,
        tail: 45,
        cut_seconds: 5,
        sound: Sound::Effects,
        event: Event::Talk { stand: Cell(12, 20), face: NORTH },
        party_extra: None,
        moves: &[],
        lead: None,
        end: End::Hit,
        camera: None,
        event_frames: 2400,
        battle: true,
        hold: 0,
        max_frames: 5000,
    },
    // README slot 3 (pictures agent): the same bridge with THUNDERBOLT led. RED stands NORTH of ETHAN (12, 19) at (12, 18), facing south, so the battle camera looks
    // down the bridge and the banks fall out of the picture; set down one cell north of the stand, (12, 17). Shane (5, 21) looks north along x = 5; the lass RELI (10, 22) and the rest
    // look east or west two cells from x = 10 or 12 on rows 22 to 31: nobody sees (12, 17) or (12, 18) (`nugget_bridge_start_and_stand_are_out_of_every_other_trainers_sight`).
    Shot {
        name: "nugget-bridge-bolt",
        start: ("route24", Cell(12, 17)),
        waypoints: &[],
        hour: 12.,
        follower: Some("SPECIES_PIKACHU"),
        roaming: false,
        turn: None,
        tail: 90,
        cut_seconds: 5,
        sound: Sound::Effects,
        event: Event::Talk { stand: Cell(12, 18), face: SOUTH },
        party_extra: None,
        moves: &["MOVE_THUNDERBOLT"],
        lead: None,
        end: End::Hit,
        camera: None,
        event_frames: 2400,
        battle: true,
        hold: 0,
        max_frames: 5000,
    },
    // REEL 2 (design/REEL-2-PLAN.md section 2): the takes of the second reel. Battle takes lead the moves of section 5, one a turn.
    // The gym: MISTY (8, 6) faces south and the swimmer LUIS (10, 12) faces west with sight 1, the picnicker DIANA (4, 7) faces east with sight 4 (cells 5 to 8 of
    // row 7): the stand is BESIDE MISTY at (9, 6), facing west, row 6 is in nobody's sight; the way there goes round the pool where nobody looks
    // (`gym_misty_way_is_out_of_every_other_trainers_sight`): row 13 west, up column 4 to row 10, east along row 10, up column 12, west along row 7 to (9, 7).
    Shot {
        name: "gym-misty",
        start: ("cerulean_gym", Cell(8, 17)),
        waypoints: &[("cerulean_gym", Cell(4, 13)), ("cerulean_gym", Cell(4, 10)), ("cerulean_gym", Cell(12, 10)), ("cerulean_gym", Cell(12, 7)), ("cerulean_gym", Cell(9, 7))],
        hour: 12.,
        follower: Some("SPECIES_PIKACHU"),
        roaming: false,
        turn: None,
        tail: 150,
        cut_seconds: 30,
        sound: Sound::Effects,
        event: Event::Talk { stand: Cell(9, 6), face: WEST },
        party_extra: None,
        moves: &["MOVE_THUNDERBOLT", "MOVE_IRON_TAIL", "MOVE_THUNDER"],
        lead: None,
        end: End::Won,
        camera: None,
        event_frames: 9000,
        battle: true,
        hold: 0,
        max_frames: 16000,
    },
    // Route 1 at dusk: CHARIZARD's FLAMETHROWER on a wild RATTATA in the grass, the foe faints (REEL-2-PLAN B5).
    Shot {
        name: "route1-flame",
        start: ("pallet", Cell(8, 3)),
        waypoints: &[],
        hour: 18.5,
        follower: None,
        roaming: true,
        turn: None,
        tail: 60,
        cut_seconds: 8,
        sound: Sound::Effects,
        event: Event::Chase { species: "Rattata", level: 12, at: Cell(12, 3) },
        party_extra: None,
        moves: &["MOVE_FLAMETHROWER"],
        lead: Some(("CHARIZARD", 40)),
        end: End::Faint,
        camera: Some((-std::f32::consts::FRAC_PI_2, 0.42)),
        event_frames: 1800,
        battle: true,
        hold: 0,
        max_frames: 6000,
    },
    // The same cells at night: DRAGONITE's HYPER BEAM (B6).
    Shot {
        name: "route1-beam",
        start: ("pallet", Cell(8, 3)),
        waypoints: &[],
        hour: 21.,
        follower: None,
        roaming: true,
        turn: None,
        tail: 60,
        cut_seconds: 8,
        sound: Sound::Effects,
        event: Event::Chase { species: "Rattata", level: 12, at: Cell(12, 3) },
        party_extra: None,
        moves: &["MOVE_HYPER_BEAM"],
        lead: Some(("DRAGONITE", 55)),
        end: End::Faint,
        camera: Some((-std::f32::consts::FRAC_PI_2, 0.42)),
        event_frames: 1800,
        battle: true,
        hold: 0,
        max_frames: 6000,
    },
    // Nugget Bridge, as nugget-bridge: BLASTOISE's HYDRO PUMP on ETHAN's Pokemon, the river beside (B7); ends 100 frames after the hit (the cut runs 78 past it).
    Shot {
        name: "nugget-pump",
        start: ("route24", Cell(12, 21)),
        waypoints: &[],
        hour: 12.,
        follower: None,
        roaming: false,
        turn: None,
        tail: 100,
        cut_seconds: 8,
        sound: Sound::Effects,
        event: Event::Talk { stand: Cell(12, 20), face: NORTH },
        party_extra: None,
        moves: &["MOVE_HYDRO_PUMP"],
        lead: Some(("BLASTOISE", 40)),
        end: End::Hit,
        camera: None,
        event_frames: 2400,
        battle: true,
        hold: 0,
        max_frames: 5000,
    },
    // Cerulean's street at night (W8): the cerulean-walk way, PIKACHU following.
    Shot {
        name: "cerulean-night",
        start: ("cinnabar_island", Cell(8, 12)),
        waypoints: &[("cinnabar_island", Cell(20, 12))],
        hour: 21.,
        follower: Some("SPECIES_PIKACHU"),
        roaming: false,
        turn: None,
        tail: 30,
        cut_seconds: 4,
        sound: Sound::Effects,
        event: Event::None,
        party_extra: None,
        moves: &[],
        lead: None,
        end: End::Hit,
        camera: None,
        event_frames: 0,
        battle: false,
        hold: 0,
        max_frames: 4000,
    },
    // Four Island at dusk (W9): the sevii way and the camera's turn.
    Shot {
        name: "sevii-dusk",
        start: ("cape_brink", Cell(8, 17)),
        waypoints: &[("cape_brink", Cell(16, 17))],
        hour: 18.5,
        follower: Some("SPECIES_PIKACHU"),
        roaming: false,
        turn: Some((KeyCode::KeyE, 59)),
        tail: 60,
        cut_seconds: 6,
        sound: Sound::Effects,
        event: Event::None,
        party_extra: None,
        moves: &[],
        lead: None,
        end: End::Hit,
        camera: Some((-std::f32::consts::FRAC_PI_2, 0.42)),
        event_frames: 0,
        battle: false,
        hold: 0,
        max_frames: 4000,
    },
    // README slot 1 / reel 2 W1 (pictures agent): pallet-pond's camera shows houses with the pond a sliver at the bottom. The same walk with the camera LOWERED
    // (pitch POND_PITCH, the game's own is 0.42) and turned onto the pond so the water fills most of the picture; three turns, the pictures agent picks by eye:
    // half a turn (looking south over the pond from the north bank), and a quarter either way (looking west or east along it).
    // pallet-pond-low: the camera turned half a turn.
    Shot {
        name: "pallet-pond-low",
        start: ("pallet", Cell(12, 18)),
        waypoints: &[("pallet", Cell(8, 15)), ("pallet", Cell(5, 17)), ("pallet", Cell(3, 15)), ("pallet", Cell(11, 15))],
        hour: 8.,
        follower: Some("SPECIES_PIKACHU"),
        roaming: false,
        turn: None,
        tail: 30,
        cut_seconds: 6,
        sound: Sound::Effects,
        event: Event::None,
        party_extra: None,
        moves: &[],
        lead: None,
        end: End::Hit,
        camera: Some((std::f32::consts::PI, POND_PITCH)),
        event_frames: 0,
        battle: false,
        hold: 0,
        max_frames: 4000,
    },
    // pallet-pond-low-e: the camera turned a quarter (the E key's way).
    Shot {
        name: "pallet-pond-low-e",
        start: ("pallet", Cell(12, 18)),
        waypoints: &[("pallet", Cell(8, 15)), ("pallet", Cell(5, 17)), ("pallet", Cell(3, 15)), ("pallet", Cell(11, 15))],
        hour: 8.,
        follower: Some("SPECIES_PIKACHU"),
        roaming: false,
        turn: None,
        tail: 30,
        cut_seconds: 6,
        sound: Sound::Effects,
        event: Event::None,
        party_extra: None,
        moves: &[],
        lead: None,
        end: End::Hit,
        camera: Some((std::f32::consts::FRAC_PI_2, POND_PITCH)),
        event_frames: 0,
        battle: false,
        hold: 0,
        max_frames: 4000,
    },
    // pallet-pond-low-w: the camera turned a quarter the other way (the Q key's way).
    Shot {
        name: "pallet-pond-low-w",
        start: ("pallet", Cell(12, 18)),
        waypoints: &[("pallet", Cell(8, 15)), ("pallet", Cell(5, 17)), ("pallet", Cell(3, 15)), ("pallet", Cell(11, 15))],
        hour: 8.,
        follower: Some("SPECIES_PIKACHU"),
        roaming: false,
        turn: None,
        tail: 30,
        cut_seconds: 6,
        sound: Sound::Effects,
        event: Event::None,
        party_extra: None,
        moves: &[],
        lead: None,
        end: End::Hit,
        camera: Some((-std::f32::consts::FRAC_PI_2, POND_PITCH)),
        event_frames: 0,
        battle: false,
        hold: 0,
        max_frames: 4000,
    },
    // reel 2 W1: the water take. The Pallet pond's banks are torn on 1.3.2 (the pictures agent's tour): it stands on the river at the foot of
    // Nugget Bridge instead, which was seen right (pierdeck-route24-nugget-10-38). The six takes moved 12-22 keep their names.
    Shot {
        name: "pallet-pond-water",
        start: ("route24", Cell(10, 39)),
        waypoints: &[("route24", Cell(10, 38))],
        hour: 12.,
        follower: Some("SPECIES_PIKACHU"),
        roaming: false,
        turn: None,
        tail: 240,
        cut_seconds: 5,
        sound: Sound::Effects,
        event: Event::None,
        party_extra: None,
        moves: &[],
        lead: None,
        end: End::Hit,
        camera: Some((0., 0.35)),
        event_frames: 0,
        battle: false,
        hold: 0,
        max_frames: 4000,
    },
];

/// What a cells file may also say of a take's view (film only, so that a new path needs no new build): "girl": true films GREEN; "yaw":
/// [degrees at frame 0, degrees a frame, the frame it starts from]; "boom": cells; "camera": [angle, pitch] in radians.
#[derive(Clone, Copy, Default)]
struct FilmView {
    girl: bool,
    yaw: Option<(f32, f32, u32)>,
    boom: Option<f32>,
}

static FILM_VIEW: std::sync::OnceLock<FilmView> = std::sync::OnceLock::new();

/// `--reel-cells <file>`: the shot's places as the made world's layers hand them in, in the place of the table's: {"<shot>": {"start":
/// [map, x, y], "waypoints": [[map, x, y]], "stand": [x, y], "face": [x, y], "at": [x, y]}}. Every place the shot has is given.
fn on_made_cells(shot: &'static Shot, cells: &serde_json::Value) -> Result<&'static Shot, String> {
    let name = shot.name;
    let row = cells.get(name).ok_or_else(|| format!("--reel {name}: the cells file has no made cells for it"))?;
    let cell = |v: &serde_json::Value, from: usize, what: &str| match (v.get(from).and_then(|x| x.as_i64()), v.get(from + 1).and_then(|y| y.as_i64())) {
        (Some(x), Some(y)) => Ok(Cell(x as i32, y as i32)),
        _ => Err(format!("--reel {name}: {what}: no cell in the cells file")),
    };
    // (a film's run holds its take to the end: the few names are kept for as long)
    let spot = |v: &serde_json::Value, what: &str| -> Result<Spot, String> {
        let map = v.get(0).and_then(|m| m.as_str()).ok_or_else(|| format!("--reel {name}: {what}: no map in the cells file"))?;
        Ok((&*Box::leak(map.to_owned().into_boxed_str()), cell(v, 1, what)?))
    };
    let number = |v: &serde_json::Value, i: usize| v.get(i).and_then(|x| x.as_f64()).map(|x| x as f32);
    let mut made = shot.clone();
    if let (Some(a), Some(p)) = (number(&row["camera"], 0), number(&row["camera"], 1)) {
        made.camera = Some((a, p));
    }
    let _ = FILM_VIEW.set(FilmView {
        girl: row["girl"].as_bool() == Some(true),
        yaw: number(&row["yaw"], 0).zip(number(&row["yaw"], 1)).map(|(a, b)| (a, b, number(&row["yaw"], 2).unwrap_or(0.) as u32)),
        boom: row["boom"].as_f64().map(|b| b as f32),
    });
    made.start = spot(&row["start"], "start")?;
    let waypoints = row["waypoints"].as_array().filter(|w| w.len() == shot.waypoints.len())
        .ok_or_else(|| format!("--reel {name}: waypoints: the take walks to {} places", shot.waypoints.len()))?;
    made.waypoints = Box::leak(waypoints.iter().map(|w| spot(w, "waypoints")).collect::<Result<Vec<_>, _>>()?.into_boxed_slice());
    made.event = match shot.event {
        Event::Chase { species, level, .. } => Event::Chase { species, level, at: cell(&row["at"], 0, "at")? },
        Event::Talk { .. } => Event::Talk { stand: cell(&row["stand"], 0, "stand")?, face: cell(&row["face"], 0, "face")? },
        other => other,
    };
    Ok(Box::leak(Box::new(made)))
}

/// A film's foe: `species` moved to the front of `trainer`'s team, the rest in their order.
fn ace_first(data: &mut firered_native_prototype::core::Data, trainer: &str, species: &str) -> Result<(), String> {
    let id = *data.ids.get(trainer).ok_or_else(|| format!("no {trainer} in the data"))?;
    let kind = *data.ids.get(species).ok_or_else(|| format!("no {species} in the data"))?;
    let team = &mut data.trainers.get_mut(&id.to_string()).ok_or_else(|| format!("no team for {trainer}"))?.party;
    let at = team.iter().position(|m| m.0 == kind).ok_or_else(|| format!("{trainer} has no {species}"))?;
    team[..=at].rotate_right(1);
    Ok(())
}

/// Frames an A/B take's menu stands before its move is chosen: 5 seconds (game frames, 60 a second).
const AB_MENU_FRAMES: u32 = 300;

fn menu_held(name: &str, t: u32, menu_from: Option<u32>) -> bool {
    name.starts_with("ab-") && menu_from.is_some_and(|from| t < from + AB_MENU_FRAMES)
}

/// Begins an A/B take's trainer battle where RED stands, 30 frames after the walk's end (the place's people stand a little after he does).
pub(super) fn ab_begin(
    mut rs: ResMut<ReelState>,
    mut s: ResMut<Simulation>,
    mut session: ResMut<persistence::Session>,
    mut field: ResMut<field_screen::Field>,
    mut battle: ResMut<battle_screen::Screen>,
    mut exit: MessageWriter<AppExit>,
) {
    let Some(path) = rs.result.clone() else { return };
    let rs = &mut *rs;
    let Some((shot, _)) = rs.film.clone() else { return };
    let Event::Trainer { trainer } = shot.event else { return };
    if !rs.counted || rs.stage != Stage::Talk || battle.active || rs.ab_begun.is_some_and(|at| at == u32::MAX) {
        return;
    }
    let at = *rs.ab_begun.get_or_insert(rs.t);
    if rs.t < at + 30 {
        return;
    }
    rs.ab_begun = Some(u32::MAX);
    let cell = (s.game.position.0, s.game.position.1);
    let shown = field.actors.actors.iter().filter(|a| a.present && a.visible && !firered_native_prototype::actors::Data::is_inanimate(&a.object.graphics));
    let person = super::trainer_look::nearest(shown.map(|a| (a.object.local_id, a.at.0, a.at.1)), cell);
    let begun = session.data.ids.get(trainer).copied().ok_or_else(|| format!("no {trainer} in the data"))
        .and_then(|id| field_screen::begin_trainer_battle_from_person_for_smoke(id, person, false, &mut field, &mut s, &mut session, &mut battle));
    if let Err(e) = begun {
        rs.check("the take's trainer battle begins", false, e);
        finish(rs, &path, &session, &mut exit);
    }
}

/// The shot or take called `name`.
pub(super) fn shot_named(name: &str) -> Option<&'static Shot> {
    SHOTS.iter().chain(TAKES.iter()).find(|s| s.name == name)
}

/// `--reel <shot>`: None without it. The shot must be one of SHOTS; `--promo <folder>` and `--fps <a number above 0>` must come with it
/// (bill_smoke::film_dir), and each way of asking wrongly is an error, named.
pub(super) fn film(args: &[String]) -> Result<Option<Film>, String> {
    let Some(i) = args.iter().position(|a| a == "--reel") else { return Ok(None) };
    let name = args.get(i + 1).filter(|a| !a.starts_with("--")).ok_or("--reel: no shot name after it")?;
    let shot = shot_named(name).ok_or_else(|| format!("--reel {name}: no such shot; scripted: {:?}", SHOTS.iter().chain(TAKES.iter()).map(|s| s.name).collect::<Vec<_>>()))?;
    let shot = match args.iter().position(|a| a == "--reel-cells").map(|i| args.get(i + 1)) {
        None => shot,
        Some(file) => {
            let file = file.ok_or("--reel-cells: no file after it")?;
            let text = std::fs::read_to_string(file).map_err(|e| format!("--reel-cells {file}: {e}"))?;
            on_made_cells(shot, &serde_json::from_str(&text).map_err(|e| format!("--reel-cells {file}: {e}"))?)?
        }
    };
    let dir = film_dir(args, &[]).map_err(|e| format!("--reel {name}: {e}"))?.ok_or_else(|| format!("--reel {name}: no --promo <folder> to put the frames in"))?;
    let fps = args.iter().position(|a| a == "--fps").and_then(|i| args.get(i + 1)).and_then(|v| v.parse::<f64>().ok()).unwrap_or(30.);
    let (song, tail_frames) = music_args(args, shot, fps)?;
    let card_link = card_args(args, shot).map_err(|e| format!("--reel {name}: {e}"))?;
    Ok(Some(Film { shot, dir, song, tail_frames, card_link }))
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
    if let Some((angle, pitch)) = shot.camera {
        (prefs.angle, prefs.pitch) = (angle, pitch.clamp(0.05, 1.2));
    }
    prefs.roaming = shot.roaming;
    // Roaming runs only with wild encounters on (roaming.rs); no wild battle starts but by touching a roaming Pokemon.
    prefs.wild_encounters = shot.roaming;
    // The scripts and the people's scenes are on, as a player has them (the trade is a script, the gym's trainers see him).
    (prefs.field_scripts, prefs.actor_scenes) = (true, true);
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
pub(super) enum Stage {
    #[default]
    Setup,
    /// RED is set down; the frames begin once his map is drawn.
    Drawn,
    Walk,
    /// The shot's event (reel::act): the chase of a roamer, a talk, then a battle or the trade's scene.
    Chase,
    Talk,
    Battle,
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
    /// The frames the shot is planned to take (0 until its way is known).
    planned: u32,
    /// Frames asked for, frames on disk, and the ones that could not be saved (each fails the run).
    asked: u32,
    saved: u32,
    unsaved: Vec<String>,
    checks: Vec<serde_json::Value>,
    /// Where the take's pieces are, by frame number, for the cut: `frames.txt`.
    marks: Vec<(String, u32)>,
    /// The arrow held last frame (act continues the hold), whether this frame counts (not a loading one), the roamer chased, the move chosen,
    /// the talk begun, the trade scene seen.
    was: Option<KeyCode>,
    /// The music take's song, asked of the sound engine once, and its length in frames.
    song: Option<u16>,
    tail_frames: Option<u32>,
    /// The closing-card take's link line.
    card_link: Option<String>,
    counted: bool,
    /// The frame number (`t`) the frames began at: the start map was drawn (Drawn -> Walk).
    started: Option<u32>,
    chase: Option<u32>,
    /// The frame (`t`) the battle began on.
    battle_from: Option<u32>,
    /// What the door log has seen of the game's sound requests and door sequences (`DoorWatch`).
    door: DoorWatch,
    /// A move was asked for in this choosing (cleared when the menu is not up), the turns played, and the marks' counters.
    picked: bool,
    asked_song: Option<(u16, u32)>,
    song_checked: bool,
    turns: u32,
    hits: u32,
    foe_hits: u32,
    faints: u32,
    last_hit: u32,
    faints_seen: [u32; 4],
    won_at: Option<u32>,
    won: bool,
    talked: bool,
    /// The frame the menu was first up (an A/B take waits there) and whether its battle was begun.
    menu_from: Option<u32>,
    ab_begun: Option<u32>,
    scene: bool,
}

impl ReelState {
    pub fn new(film: Option<&Film>, result: PathBuf) -> Self {
        Self { film: film.map(|f| (f.shot, f.dir.clone())), result: film.map(|_| result), song: film.and_then(|f| f.song), tail_frames: film.and_then(|f| f.tail_frames), card_link: film.and_then(|f| f.card_link.clone()), ..default() }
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
    (loaded, fade, battle, mut roamers): (Res<super::scenery_loaded::SceneryLoaded>, Res<super::fade::Fade>, Res<battle_screen::Screen>, ResMut<super::roaming::Roamers>),
    loading: super::smoke_clock::Loading,
    sounds: Res<super::sound_device::SoundPlayer>,
    mut sound: ResMut<SoundCapture>,
    mut view: ResMut<super::world_shots::ViewOverride>,
    mut follow: ResMut<super::follow_field::Follow>,
    mut clock: ResMut<Time<Virtual>>,
) {
    let Some(path) = rs.result.clone() else { return };
    let rs = &mut *rs;
    rs.counted = false;
    let Some((shot, dir)) = rs.film.clone() else { return };
    if rs.stage == Stage::Done {
        return;
    }
    // The frame bounds count the game's own frames: a frame with files or people still loading is not one (smoke_clock.rs, D-946).
    if !rs.clock.counts(loading.pending(), "scene files and people") {
        return;
    }
    rs.t += 1;
    rs.counted = true;
    if shot.name == "title-arcanine" && rs.stage != Stage::Setup {
        static RIDDEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        view.boom = Some(6.);
        view.pan = -1.3;
        if !RIDDEN.swap(true, std::sync::atomic::Ordering::Relaxed) {
            let Simulation { game, world, .. } = &mut *s;
            if let Err(e) = super::world_shots::on_land(&mut session, "ARCANINE", game, world) {
                eprintln!("[reel] title-arcanine: {e}");
            }
        }
    }
    if shot.name == "title-lapras" && rs.stage != Stage::Setup {
        static AFLOAT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        // The place and view of the README picture the title was picked from. FR3D_FILM_SPEED slows the game's clock for the take.
        view.boom = Some(7.);
        if let Some(speed) = std::env::var("FR3D_FILM_SPEED").ok().and_then(|v| v.parse::<f32>().ok()) {
            clock.set_relative_speed(speed);
        }
        if !AFLOAT.swap(true, std::sync::atomic::Ordering::Relaxed) {
            let Simulation { game, world, .. } = &mut *s;
            if let Err(e) = super::world_shots::on_water(&mut session, "LAPRAS", game, world) {
                eprintln!("[reel] title-lapras: {e}");
            }
        }
    }
    if shot.name == "pallet-orbit" && rs.stage != Stage::Setup {
        // 155 degrees over the walk's 155 frames, turning from the first to the last; it starts east of him and ends west, so the camera stays over the town's middle.
        view.yaw = (75. - rs.asked as f32).to_radians();
    }
    // His walk ends inside a long cut: from frame 129 the camera goes on round him, so it is still moving when the cut ends.
    if shot.name == "cerulean-night" && rs.asked > 129 { view.yaw = ((rs.asked - 129) as f32 * 0.5).to_radians(); }
    if let Some(asked) = FILM_VIEW.get().filter(|_| rs.stage != Stage::Setup) {
        if asked.girl {
            session.state.girl = true;
        }
        if let Some((from, a_frame, after)) = asked.yaw {
            view.yaw = (from + a_frame * rs.asked.saturating_sub(after) as f32).to_radians();
        }
        if asked.boom.is_some() {
            view.boom = asked.boom;
        }
    }
    if shot.name == "cerulean-hero" && rs.stage != Stage::Setup {
        view.boom = Some(5.);
        s.free.yaw = super::world_shots::camera_angle(180.) + std::f32::consts::PI;
        s.game.facing = Cell(0, 1);
        let (map, at) = (s.game.map.clone(), s.free.position);
        let _ = super::world_shots::with_follower(&mut session, "PIKACHU", &mut follow.trail, &map, at, 0.);
    }
    // The door log (harness only: it reads the game's sound requests and its door sequences, and changes neither).
    {
        let requests = sounds.sounds.requests();
        let new: Vec<u16> = requests.get(rs.door.seen..).unwrap_or(&[]).iter().filter_map(|r| if let firered_native_prototype::sound::Request::Effect(n) = r { Some(*n) } else { None }).collect();
        rs.door.seen = requests.len();
        let door = s.game.door_warp.as_ref().map(|d| d.cell).or(s.game.door_exit.as_ref().map(|d| d.cell));
        let t = rs.t;
        for line in rs.door.frame(t, &s.game.map, door, &new) {
            eprintln!("[reel] {line}");
        }
    }
    for k in ARROWS.into_iter().chain([KeyCode::Space, KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4]) {
        keys.release(k);
    }
    let was = rs.held.take();
    rs.was = was;
    if shot.name != "nugget-people" && stray_battle(rs.stage, &shot.event, battle.active) {
        let detail = format!("a wild Pokemon touched the player on {} at {:?}, waypoint {}, in a shot with no battle: frames {} asked, {} saved", s.game.map, s.game.position, rs.at_waypoint, rs.asked, rs.saved);
        rs.check("no battle starts in a shot with none", false, detail);
        finish(rs, &path, &session, &mut exit);
        return;
    }
    if rs.t > shot.max_frames || overran_since(rs.t, rs.started, rs.planned) {
        let waits = if rs.stage == Stage::Drawn { format!("; waiting for the start map: {}", drawn_waits(loaded.settled(shot.start.0), s.dirty, &field.taken_in, shot.start.0)) } else { String::new() };
        let detail = format!("stopped in {:?} on {} at {:?}, waypoint {}, frame {} of a plan of {}: frames {} asked, {} saved{waits}", rs.stage, s.game.map, s.game.position, rs.at_waypoint, rs.t, rs.planned, rs.asked, rs.saved);
        rs.check("the shot ends in time", false, detail);
        finish(rs, &path, &session, &mut exit);
        return;
    }
    // Every frame of the shot from the first drawn one is saved, but one the fade covers wholly.
    if asks_a_frame(rs.stage, rs.tail_left) && fade.alpha() < 1. {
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
            let done = state.events.var_set(OAK_SCENE_VAR, 3).and_then(|_| state.events.var_set(FOUR_ISLAND_SCENE_VAR, 1)).and_then(|_| {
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
            })
            .and_then(|()| {
                // The road to BILL: Route 25's trainers are beaten, so none stops him (as BILL's own take has it).
                if shot.name == "bill-road" {
                    for (_, flag) in super::bill_smoke::route25_trainers(&field.actor_data, &field.data)? {
                        state.events.flag_set(flag);
                    }
                }
                // The opening's foe: BLUE's team with BLASTOISE first (VAR_STARTER_MON 2: the player chose CHARMANDER, so BLUE has the SQUIRTLE line).
                if shot.name == "blue-bolt" {
                    state.events.var_set(firered_native_prototype::starter::VAR_STARTER_MON, 2)?;
                    ace_first(data, "TRAINER_CHAMPION_FIRST_SQUIRTLE", "SPECIES_BLASTOISE")?;
                }
                // The trade's ABRA, after the follower; the lead's only move, where the shot says.
                if let Some(name) = shot.party_extra {
                    let mon = firered_native_prototype::encounter::create_land_mon(data, state, name, 8)?;
                    state.party.push(mon);
                }
                // The Pokemon that fights (REEL-2-PLAN): made as a wild one of its level is, put first; then the moves it plays, in order.
                if let Some((species, level)) = shot.lead {
                    let mon = firered_native_prototype::encounter::create_land_mon(data, state, species, level)?;
                    state.party.insert(0, mon);
                }
                // A take that names moves has them land: no miss roll (the reel shows the move, never "its attack missed!").
                firered_native_prototype::battle::set_reel_lead_lands(take_lands_its_moves(shot));
                if !shot.moves.is_empty() {
                    let mut ids = [0; 4];
                    for (slot, mv) in shot.moves.iter().take(4).enumerate() {
                        ids[slot] = *data.ids.get(*mv).ok_or_else(|| format!("no {mv} in the data"))?;
                    }
                    state.party.first_mut().ok_or("no lead")?.set_moves(data, ids);
                }
                Ok(())
            });
            let start = first_step(&s.world, shot).and_then(|face| done.map(|()| face));
            match start {
                Ok(face) => {
                    rs.check("the shot is set up: story state, follower, start cell", true, format!("{:?} facing {face:?}", shot.start));
                    roamers.no_touch = contact_off(shot);
                    s.place(shot.start.0, shot.start.1, face);
                    rs.planned = walk_steps(&s.world, shot).0.map_or(0, |steps| planned_frames(steps, shot, rs.tail_frames));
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
                rs.started = Some(rs.t);
                rs.stage = Stage::Walk;
            }
        }
        Stage::Walk => {
            if shot.name == "nugget-people" {
                if battle.active {
                    rs.tail_left = shot.tail;
                    rs.stage = Stage::Tail;
                    return;
                }
                if s.game.dialogue.is_some() || s.game.script_locked {
                    if field.waits_for_button() && rs.t % 45 == 0 {
                        keys.press(KeyCode::Space);
                    }
                    return;
                }
            }
            let Some(&(map, cell)) = shot.waypoints.get(rs.at_waypoint) else {
                (rs.turn_left, rs.tail_left) = (shot.turn.map_or(0, |t| t.1), rs.tail_frames.unwrap_or(shot.tail));
                rs.stage = stage_after_walk(&shot.event, rs.turn_left);
                return;
            };
            match leg_state(&s.game.map, s.game.position, s.game.busy(), map, cell) {
                Leg::Arrived => {
                    rs.at_waypoint += 1;
                    rs.marks.push((format!("waypoint-{} {map}-{}-{}", rs.at_waypoint, cell.0, cell.1), rs.asked));
                    return;
                }
                // His cell is the waypoint's but the step into it is still being walked: no key this frame, and no way asked of a place he is at.
                Leg::Settling => return,
                Leg::Walking => {}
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
        // The event's stages are `act`'s.
        Stage::Chase | Stage::Talk | Stage::Battle => {}
        Stage::Tail => {
            rs.tail_left = rs.tail_left.saturating_sub(1);
            if take_ends(rs.tail_left, rs.saved + rs.unsaved.len() as u32, rs.asked) {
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

/// The stage after the last waypoint: the event's own, the camera's turn when the shot has one, else the tail.
pub(super) fn stage_after_walk(event: &Event, turn_left: u32) -> Stage {
    match event {
        Event::Chase { .. } => Stage::Chase,
        Event::Talk { .. } | Event::Trainer { .. } => Stage::Talk,
        Event::None if turn_left > 0 => Stage::Turn,
        Event::None | Event::Card => Stage::Tail,
    }
}

/// Where the player is on the leg to a waypoint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Leg {
    /// On the waypoint's cell and still: the leg is done.
    Arrived,
    /// On the waypoint's cell (the game's position is the step's end from its first frame) while the step is still being walked: the leg is
    /// done as soon as he stands. The way is not asked: from where he is to where he is there is no step (BUG reel-ways, pallet-pond and cerulean-walk).
    Settling,
    /// Not on it yet: the way is asked and its first step held.
    Walking,
}

/// The wild-freeze take: the battle screen is held up (no key pressed) for `hold` frames from the frame the battle began on.
pub(super) fn battle_held(t: u32, battle_from: Option<u32>, hold: u32) -> bool {
    battle_from.is_some_and(|from| t < from + hold)
}

/// A roamers line is logged every 60 frames while a battle is up, counted from the battle's first frame (`since` frames ago): frame 0, 60, 120, ...
pub(super) fn roamers_due(since: u32) -> bool {
    since % 60 == 0
}

/// The log line of the roamers' cells: "roamers <map>: (x,z) (x,z) ...", in cell order (a roamer that moves changes the line).
pub(super) fn roamers_line(map: &str, cells: &[Cell]) -> String {
    let mut c: Vec<Cell> = cells.to_vec();
    c.sort_by_key(|c| (c.0, c.1));
    format!("roamers {map}: {}", c.iter().map(|c| format!("({},{})", c.0, c.1)).collect::<Vec<_>>().join(" "))
}

/// A roamer on RED's cell while the battle runs. The game does not start a second battle for it (roaming.rs `contact_may_start` needs no battle
/// running), and the take only says so: "roamer touches the player during the battle at (x,z)" (None when none is on his cell).
pub(super) fn touch_line(cells: &[Cell], red: Cell) -> Option<String> {
    cells.contains(&red).then(|| format!("roamer touches the player during the battle at ({},{})", red.0, red.1))
}

/// SE_DOOR and SE_SLIDING_DOOR as numbers, the way the sound engine's request log holds them.
fn door_effects() -> [(u16, &'static str); 2] {
    let n = |name: &str| firered_native_prototype::sound::song_number(name).unwrap_or(u16::MAX);
    [(n("SE_DOOR"), "SE_DOOR"), (n("SE_SLIDING_DOOR"), "SE_SLIDING_DOOR")]
}

/// What the door log has seen: where a door sequence began, which sound requests it has read, the map it last saw.
#[derive(Default)]
pub(super) struct DoorWatch {
    pub seen: usize,
    begun: Option<(String, Cell, u32)>,
    /// The sequence under way has had its line: no new one begins until the door sequence is over.
    said: bool,
    map: String,
}

impl DoorWatch {
    /// One frame: `door` is the cell of the door sequence under way (the one he walks into, or the one he comes out of), `effects` the sound
    /// requests made since the last frame. Lines: "door opened <map> (x,z) frame N, sound <SE> frame M" when the door's sound is asked (N the frame
    /// the sequence began on), and "warp frame K" when the map changes. A door take passes when N and M come before K.
    pub fn frame(&mut self, frame: u32, map: &str, door: Option<Cell>, effects: &[u16]) -> Vec<String> {
        let mut lines = vec![];
        if door.is_none() {
            self.said = false;
        }
        if self.begun.is_none() && !self.said {
            if let Some(cell) = door {
                self.begun = Some((map.to_string(), cell, frame));
            }
        }
        for e in effects {
            if let Some((_, name)) = door_effects().into_iter().find(|(n, _)| n == e) {
                if let Some((m, c, n)) = self.begun.take() {
                    self.said = true;
                    lines.push(format!("door opened {m} ({},{}) frame {n}, sound {name} frame {frame}", c.0, c.1));
                }
            }
        }
        if !self.map.is_empty() && self.map != map {
            lines.push(format!("warp frame {frame}"));
        }
        self.map = map.to_string();
        lines
    }
}

/// The state of the leg to the waypoint (`map`, `cell`) for a player on (`at_map`, `at_cell`), `busy` while a step, turn or script holds him.
pub(super) fn leg_state(at_map: &str, at_cell: Cell, busy: bool, map: &str, cell: Cell) -> Leg {
    match (at_map == map && at_cell == cell, busy) {
        (true, false) => Leg::Arrived,
        (true, true) => Leg::Settling,
        (false, _) => Leg::Walking,
    }
}

/// The steps of a shot's way: start, each waypoint, then the event's cell (the roamer's cell, the spot beside the person). None when a
/// leg has no way.
pub(super) fn walk_steps(world: &World, shot: &Shot) -> (Option<usize>, (&'static str, Cell)) {
    let (mut map, mut cell) = shot.start;
    let mut steps = 0usize;
    let mut legs: Vec<Spot> = shot.waypoints.to_vec();
    match shot.event {
        Event::None | Event::Card | Event::Trainer { .. } => {}
        Event::Chase { at, .. } => legs.push((shot.start.0, at)),
        Event::Talk { stand, .. } => legs.push((shot.start.0, stand)),
    }
    for (to_map, to_cell) in legs {
        let at = At { map: map.to_string(), cell, elevation: world.map(map).elevation(cell) };
        match route(world, &at, to_map, Some(to_cell)) {
            Some(w) => steps += w.len(),
            None => return (None, (map, cell)),
        }
        (map, cell) = (to_map, to_cell);
    }
    (Some(steps), (map, cell))
}


/// Whether the frame of this tick is asked of the screen. Every filmed stage asks one, but the tail's last tick: once the tail is filmed no
/// more are asked, so the saver can catch up with the frames already asked (it lags a few; asking one every tick kept it behind for ever
/// and the take never ended).
pub(super) fn asks_a_frame(stage: Stage, tail_left: u32) -> bool {
    matches!(stage, Stage::Walk | Stage::Chase | Stage::Talk | Stage::Battle | Stage::Turn | Stage::Tail) && !(stage == Stage::Tail && tail_left == 0)
}

/// The take ends when its tail is filmed and every frame asked is on disk or lost.
pub(super) fn take_ends(tail_left: u32, answered: u32, asked: u32) -> bool {
    tail_left == 0 && answered == asked
}

/// What is wrong with a shot's table row against the world's data (empty: ok): the start and every waypoint a cell RED can stand on, a way
/// from each to the next by the game's own way-finding, the plan's seconds at the walk's pace holding the cut, and the plan inside the bound.
pub(super) fn shot_problems(world: &World, shot: &Shot) -> Vec<String> {
    let mut bad = vec![];
    let mut cells: Vec<Spot> = vec![shot.start];
    cells.extend(shot.waypoints.iter().copied());
    for (map, cell) in &cells {
        let m = world.map(map);
        if !m.in_bounds(*cell) || !m.walkable(*cell) {
            bad.push(format!("{map} {cell:?} is not a cell the player can stand on"));
        }
    }
    // A leg whose start is its target has no step: refused here, where the table is read, not when the shot is filmed.
    for (i, pair) in cells.windows(2).enumerate() {
        if pair[0] == pair[1] {
            bad.push(format!("leg {} starts on its own target {} {:?} (a leg with no step)", i + 1, pair[1].0, pair[1].1));
        }
    }
    match walk_steps(world, shot).0 {
        None => bad.push(format!("no way through the waypoints, stopped at {:?}", walk_steps(world, shot).1)),
        Some(steps) => {
            let planned = planned_frames(steps, shot, None);
            if shot.cut_seconds * REEL_FPS > planned + REEL_FPS {
                bad.push(format!("the cut {} s is longer than the plan of {planned} frames ({steps} steps)", shot.cut_seconds));
            }
            if planned + OVERRUN_FRAMES > shot.max_frames {
                bad.push(format!("the plan of {planned} frames and its allowed overrun pass the bound {}", shot.max_frames));
            }
        }
    }
    bad
}

/// The film mode's own setting: a shot with no battle in its plan is filmed with roamer contact off (a touch would open a battle the shot
/// has no part for and stop the walk under it); a battle shot keeps it, its battle opens by a touch.
/// Whether a take's lead never misses: when the take names the moves it plays (REEL-2-PLAN section 5), the film shows each one land.
pub(super) fn take_lands_its_moves(shot: &Shot) -> bool {
    !shot.moves.is_empty() /*RED*/
}

pub(super) fn contact_off(shot: &Shot) -> bool {
    !shot.battle
}

/// The frames a shot is planned to take: its way at the walk's pace (3 cells a second), the camera's turn, the event and the tail.
pub(super) fn planned_frames(steps: usize, shot: &Shot, tail_frames: Option<u32>) -> u32 {
    steps as u32 * REEL_FPS / 3 + shot.turn.map_or(0, |t| t.1) + tail_frames.unwrap_or(shot.tail) + shot.event_frames
}

/// A take that runs this long past its plan is stopped by itself (a broken take fills the disk at about 2 MB a frame).
pub(super) const OVERRUN_FRAMES: u32 = 10 * REEL_FPS;

/// Whether the take, `t` frames old, has run more than a few seconds past its plan (`planned` 0 is not known yet).
pub(super) fn overran(t: u32, planned: u32) -> bool {
    planned > 0 && t > planned + OVERRUN_FRAMES
}

/// `overran`, the take's age counted from the frame the frames began at (`started`, set when the start map is drawn): the plan is the frames of
/// the walk and its tail, so the wait for the map to be drawn (a first load of the scenery and its pictures, which the table's `max_frames` bounds)
/// is no part of it. Before the frames begin nothing has overrun.
pub(super) fn overran_since(t: u32, started: Option<u32>, planned: u32) -> bool {
    started.is_some_and(|at| overran(t.saturating_sub(at), planned))
}

/// What the stop line says the start map is still waited for by: each of the three conditions of `Stage::Drawn`, by name.
pub(super) fn drawn_waits(settled: bool, dirty: bool, taken_in: &str, start: &str) -> String {
    format!("scenery drawn and uploaded {settled}, simulation dirty {dirty}, field taken in {taken_in:?} (want {start:?})")
}

/// A battle running in a shot that has none: a roaming Pokemon touched RED on his walk, and the walk cannot go on under it.
pub(super) fn stray_battle(stage: Stage, event: &Event, battle_active: bool) -> bool {
    battle_active && matches!(event, Event::None | Event::Card) && matches!(stage, Stage::Walk | Stage::Turn | Stage::Tail)
}

/// The move's look has reached its hit (the frame the cut of a battle shot is made on): its own clock is running (the attacker's clip has let
/// it go) and has passed the row's hit (`Look::hit_secs`, ML-12).
pub(super) fn look_hit(l: &battle_director::Look) -> bool {
    l.delay <= 0. && l.t >= l.hit_secs
}

/// The cell a roaming Pokemon is on as it is drawn (`Roamer::pos`, in tiles): the nearest one.
pub(super) fn roamer_cell(pos: [f32; 2]) -> Cell {
    Cell(pos[0].round() as i32, pos[1].round() as i32)
}

/// Whether the sound engine plays the song the music take asked for, and plays it as asked (a command, not the map's own).
pub(super) fn plays_the_asked_song(playing: (u16, bool), asked: u16) -> bool {
    playing == (asked, true)
}

/// The key that chooses the lead's move on `turn`: the moves in order, one a turn, round again (Digit1 to Digit4); no list plays the first.
pub(super) fn move_key(moves: usize, turn: u32) -> KeyCode {
    [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4][(turn as usize) % moves.clamp(1, 4)]
}

/// The mark of a hit: `hit-N` for the lead's (side 0), `foe-hit-N` for the foe's.
pub(super) fn hit_mark(side: usize, n: u32) -> String {
    if side == 0 { format!("hit-{n}") } else { format!("foe-hit-{n}") }
}

/// Whether the win has been SHOWN: `at` keeps the foe's faints shown when the core first said won; the win is on screen once one more has been.
fn won_shown(at: &mut Option<u32>, won: bool, foe_faints: u32) -> bool {
    won && foe_faints > *at.get_or_insert(foe_faints)
}

/// Whether the battle's take is over: at the lead's first hit, the first faint, or the win (REEL-2-PLAN section 6).
pub(super) fn battle_over(end: End, hits: u32, faints: u32, won: bool) -> bool {
    match end {
        End::Hit => hits > 0,
        End::Faint => faints > 0,
        End::Won => won,
    }
}

/// The shot's event: the chase of a roamer, a talk (a trainer's battle or REYLEY's trade), the battle's first move by key, the trade's scene.
/// It runs after `drive` and only on the frames `drive` counted.
#[allow(clippy::too_many_arguments)]
pub(super) fn act(
    mut rs: ResMut<ReelState>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    s: Res<Simulation>,
    session: Res<persistence::Session>,
    field: Res<field_screen::Field>,
    prefs: Res<super::Preferences>,
    mut roamers: ResMut<super::roaming::Roamers>,
    (battle, director, evo, team): (Res<battle_screen::Screen>, Res<battle_director::Director>, Res<evolution_screen::Evolution>, Res<team_screen::Team>),
    mut exit: MessageWriter<AppExit>,
    mut music: ResMut<super::script_music::ScriptMusic>,
) {
    let Some(path) = rs.result.clone() else { return };
    let rs = &mut *rs;
    let Some((shot, _)) = rs.film.clone() else { return };
    // The music take asks the engine for its song once its walk has begun.
    if rs.counted {
        if let Some(song) = rs.song.take() {
            music.command(song_command(song), s.world.map(&s.game.map).music);
            rs.asked_song = Some((song, rs.t));
        }
        // M1 (REEL-2-PLAN): the take fails when the song the sound engine plays is not the one asked for (a map's own song once passed for the Title theme).
        if let Some((song, at)) = rs.asked_song.filter(|&(_, at)| !rs.song_checked && rs.t >= at + 30) {
            let playing = music.field_song(s.world.map(&s.game.map).music);
            rs.song_checked = true;
            let _ = at;
            rs.check("the engine plays the song the take asked for", plays_the_asked_song(playing, song), format!("asked {song}, the engine plays {playing:?}"));
        }
    }
    if !rs.counted || !matches!(rs.stage, Stage::Chase | Stage::Talk | Stage::Battle) {
        return;
    }
    let was = rs.was;
    // A battle, once it has begun, from either start (a roamer touched, a trainer talked to).
    if battle.active && matches!(rs.stage, Stage::Chase | Stage::Talk) {
        rs.marks.push(("battle-start".into(), rs.asked));
        rs.battle_from = Some(rs.t);
        rs.stage = Stage::Battle;
    }
    // While a battle is up: the roamers' cells every 60 frames (the bystanders must be seen to move), and a roamer on RED's cell is said.
    if let (true, Some(from)) = (battle.active, rs.battle_from) {
        if roamers_due(rs.t - from) {
            let cells: Vec<Cell> = roamers.state.roamers.iter().map(|r| roamer_cell(r.pos())).collect();
            eprintln!("[reel] {}", roamers_line(&s.game.map, &cells));
            if let Some(line) = touch_line(&cells, s.game.position) {
                eprintln!("[reel] {line}");
            }
        }
    }
    match rs.stage {
        Stage::Chase => {
            let Event::Chase { species, level, at } = shot.event else { return };
            // The roamer is put in the grass once (the rules let it walk on from there), then chased by the cell it is on now.
            let Some(id) = rs.chase else {
                rs.chase = Some(roamers.state.place(species, level, at, firered_native_prototype::roam::Movement::Walk(1.5)));
                return;
            };
            let Some(cell) = roamers.state.get(id).map(|r| roamer_cell(r.pos())) else {
                rs.check("the roamer is there to chase", false, format!("roamer {id} is gone"));
                finish(rs, &path, &session, &mut exit);
                return;
            };
            if s.game.position != cell {
                match walk(&s, &prefs, shot.start.0, Some(cell)) {
                    Ok(k) => hold(&mut keys, was, &mut rs.held, k),
                    Err(e) => {
                        rs.check("the chase finds a way to the roamer", false, e);
                        finish(rs, &path, &session, &mut exit);
                    }
                }
            }
        }
        Stage::Talk => {
            let Event::Talk { stand, face } = shot.event else { return };
            // REYLEY's trade, from the first line on: A passes a line or answers YES, the chooser's cursor goes down to the ABRA, the scene runs
            // and its last line waits for A.
            if team.open && team.mode == team_screen::Mode::Choose {
                let abra = session.state.party.len().saturating_sub(1);
                keys.press(if team.cursor != abra { KeyCode::ArrowDown } else { KeyCode::Space });
                return;
            }
            if let Some(run) = &evo.run {
                if !rs.scene {
                    rs.scene = true;
                    rs.marks.push(("scene-start".into(), rs.asked));
                }
                if matches!(run.phase, evolution_screen::Phase::Done) && rs.t % 8 == 0 {
                    keys.press(KeyCode::Space);
                }
                return;
            }
            if rs.scene && s.game.dialogue.is_none() && !s.game.script_locked {
                rs.marks.push(("scene-end".into(), rs.asked));
                rs.stage = Stage::Tail;
                return;
            }
            if s.game.dialogue.is_some() || s.game.script_locked {
                if field.waits_for_button() && rs.t % 8 == 0 {
                    keys.press(KeyCode::Space);
                }
                return;
            }
            if s.game.busy() || field.active() || field.entering() {
                return;
            }
            // Walk to the spot, turn to the person, and talk (A, again every half second until the talk begins).
            if s.game.position != stand {
                match walk(&s, &prefs, shot.start.0, Some(stand)) {
                    Ok(k) => hold(&mut keys, was, &mut rs.held, k),
                    Err(e) => {
                        rs.check("the shot walks to the person it talks to", false, e);
                        finish(rs, &path, &session, &mut exit);
                    }
                }
            } else if s.game.facing != face {
                match arrow(face, &prefs) {
                    Ok(k) => hold(&mut keys, was, &mut rs.held, k),
                    Err(e) => {
                        rs.check("the shot turns to the person it talks to", false, e);
                        finish(rs, &path, &session, &mut exit);
                    }
                }
            } else if !rs.talked || rs.t % 15 == 0 {
                rs.talked = true;
                keys.press(KeyCode::Space);
            }
        }
        Stage::Battle => {
            // The wild-freeze take holds the battle screen up with no input for `hold` frames.
            if battle_held(rs.t, rs.battle_from, shot.hold) {
                return;
            }
            // FireRed's own text waits on a press; the first move is chosen by its key once the buttons are up; the cut is made on the hit.
            if director.waiting_for_button() && rs.t % 8 == 0 {
                keys.press(KeyCode::Space);
            }
            let choosing = battle.active && director.player.choosing();
            if choosing && rs.menu_from.is_none() {
                rs.menu_from = Some(rs.t);
                rs.marks.push(("menu".into(), rs.asked));
            }
            if choosing && !rs.picked && !menu_held(shot.name, rs.t, rs.menu_from) {
                rs.picked = true;
                keys.press(move_key(shot.moves.len(), rs.turns));
                rs.turns += 1;
                rs.marks.push((if rs.turns == 1 { "move-chosen".into() } else { format!("move-chosen-{}", rs.turns) }, rs.asked));
            } else if !choosing {
                rs.picked = false;
            }
            // The marks of REEL-2-PLAN: each Pokemon's hit (a look reaches its target once), each faint, the win.
            if let Some(look) = director.player.look.as_ref().filter(|l| look_hit(l)) {
                if look.serial != rs.last_hit {
                    rs.last_hit = look.serial;
                    if look.side == 0 {
                        rs.hits += 1;
                        if rs.hits == 1 {
                            rs.marks.push(("hit".into(), rs.asked));
                        }
                    } else {
                        rs.foe_hits += 1;
                    }
                    let n = if look.side == 0 { rs.hits } else { rs.foe_hits };
                    rs.marks.push((hit_mark(look.side, n), rs.asked));
                }
            }
            for side in 0..4 {
                while rs.faints_seen[side] < director.player.faints_shown[side] {
                    rs.faints_seen[side] += 1;
                    rs.faints += 1;
                    rs.marks.push((format!("faint-{}", rs.faints), rs.asked));
                }
            }
            if !rs.won && won_shown(&mut rs.won_at, battle.battle.winner == Some(0), director.player.faints_shown[1]) {
                rs.won = true;
                rs.marks.push(("battle-won".into(), rs.asked));
            }
            if battle_over(shot.end, rs.hits, rs.faints, rs.won) {
                rs.tail_left = shot.tail;
                rs.stage = Stage::Tail;
            }
        }
        _ => {}
    }
}

/// VAR_MAP_SCENE_PALLET_TOWN_OAK (include/constants/vars.h 0x4050): OAK's trigger on Pallet's north edge fires while it is 0.
const OAK_SCENE_VAR: u16 = 0x4050;
/// VAR_MAP_SCENE_FOUR_ISLAND (include/constants/vars.h 0x4086): the rival's arrival scene (FourIsland_OnFrame) locks the player and waits for a key
/// on its message while it is 0; the sevii take stood in it 500 frames (12-21). 1 is the value the scene itself sets when it ends.
const FOUR_ISLAND_SCENE_VAR: u16 = 0x4086;

/// A line of the closing-card take's own words (card), with the colour it shows at full strength.
#[derive(Component)]
pub(super) struct CardText(Color);

/// The closing-card take (harness only: it reads the take's state and draws over the game's own card; nothing a player's game does changes). From the
/// frames' start the game's closing card (closing_card.rs) is on screen at the second of the frames asked, and the take's lines, the two sentences and
/// the link, come in under the name as its black lifts.
/// The closing-card take's card is on screen only once the frames have begun (Walk, Tail): while the start map is waited for (Drawn) the card's black covers the
/// world, the scenery is never counted as drawn and the take stops in Drawn with no frame (seen 12-21, closing-card: 1501 frames in Drawn).
pub(super) fn card_on(stage: Stage) -> bool {
    matches!(stage, Stage::Walk | Stage::Tail)
}

pub(super) fn card(
    rs: Res<ReelState>,
    mut field: ResMut<field_screen::Field>,
    fonts: Option<Res<super::ui_tokens::Fonts>>,
    mut c: Commands,
    lines: Query<Entity, With<CardText>>,
    mut colors: Query<(&CardText, &mut TextColor)>,
) {
    use super::ui_tokens::{self as t, Type};
    let Some((shot, _)) = rs.film.as_ref() else { return };
    if rs.result.is_none() || shot.event != Event::Card || !card_on(rs.stage) {
        return;
    }
    let seconds = card_seconds(rs.asked);
    field.show_card(seconds);
    for (CardText(full), mut color) in &mut colors {
        color.0 = full.with_alpha(card_alpha(seconds));
    }
    let (Some(fonts), true) = (fonts, lines.is_empty()) else { return };
    let words = Type { bold: false, size: 30. };
    let link = Type { bold: true, size: 38. };
    let column = Node { position_type: PositionType::Absolute, top: percent(70.), width: percent(100.), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(10.), ..default() };
    c.spawn((column, GlobalZIndex(t::MENU_Z + 51))).with_children(|p| {
        for line in CARD_LINES {
            p.spawn((Text::new(line), fonts.font(words), TextColor(t::PAPER.with_alpha(0.)), CardText(t::PAPER)));
        }
        p.spawn((Node { margin: UiRect::top(px(14.)), ..default() }, Text::new(rs.card_link.clone().unwrap_or_default()), fonts.font(link), TextColor(t::FLAME_2.with_alpha(0.)), CardText(t::FLAME_2)));
    });
}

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

    /// A take's cells are the made world's, which `shot_problems` cannot see (it walks data/world.json). What is wrong with a take on the
    /// made zone its places stand in: `zone` is zones/<zone>.json, `layer` its layers/<zone>.json. The start, the waypoints and where he
    /// stands or is chased must be open ('.' or a ledge 'v'; water '~' for a surf take), no person on them, with a way from each to the next.
    fn made_problems(made: &dyn Fn(&str) -> Option<(serde_json::Value, serde_json::Value)>, shot: &Shot, surf: bool) -> Vec<String> {
        // Each place is read on its own map's made zone (a take that walks through a door ends in another one: center-door).
        let open_on = |map: &str, c: Cell| {
            let Some((zone, layer)) = made(map) else { return false };
            let grid: Vec<Vec<char>> = zone["cells"].as_array().into_iter().flatten().map(|row| match row.as_str() {
                Some(text) => text.chars().collect(),
                None => row.as_array().into_iter().flatten().filter_map(|c| c.as_str().and_then(|c| c.chars().next())).collect(),
            }).collect();
            let people: Vec<Cell> = layer["cells"].as_object().into_iter().flatten().filter(|(key, _)| key.starts_with("npc:"))
                .filter_map(|(_, c)| Some(Cell(c[0].as_i64()? as i32, c[1].as_i64()? as i32))).collect();
            let kind = usize::try_from(c.1).ok().and_then(|y| grid.get(y)).and_then(|row| usize::try_from(c.0).ok().and_then(|x| row.get(x)));
            kind.is_some_and(|&k| if surf { k == '~' } else { k == '.' || k == 'v' }) && !people.contains(&c)
        };
        let mut places = vec![shot.start];
        places.extend(shot.waypoints.iter().copied());
        match shot.event {
            Event::Chase { at, .. } => places.push((shot.start.0, at)),
            Event::Talk { stand, .. } => places.push((shot.start.0, stand)),
            Event::None | Event::Card | Event::Trainer { .. } => {}
        }
        let mut bad: Vec<String> = places.iter().filter(|(map, c)| !open_on(map, *c)).map(|(map, c)| format!("{map} {c:?} is shut in the made zone")).collect();
        for pair in places.windows(2).filter(|pair| pair[0].0 == pair[1].0) {
            let (from, to) = (pair[0].1, pair[1].1);
            let open = |c: Cell| open_on(pair[0].0, c);
            let (mut seen, mut next) = (vec![from], vec![from]);
            while let Some(c) = next.pop() {
                for n in [Cell(c.0 + 1, c.1), Cell(c.0 - 1, c.1), Cell(c.0, c.1 + 1), Cell(c.0, c.1 - 1)] {
                    if open(n) && !seen.contains(&n) {
                        seen.push(n);
                        next.push(n);
                    }
                }
            }
            if !seen.contains(&to) {
                bad.push(format!("{} no way from {from:?} to {to:?} in the made zone", pair[0].0));
            }
        }
        bad
    }

    #[test]
    fn a_shut_made_cell_turns_a_take_red() {
        let zone = serde_json::json!({"cells": ["....#", ".##.#", "~~~.#"]});
        let layer = serde_json::json!({"cells": {"npc:1": [1, 0], "sign:0": [0, 1]}});
        let take = shot_named("pallet-orbit").unwrap();
        let made = |map: &str| (map == "pallet").then(|| (zone.clone(), layer.clone()));
        let at = |start: (i32, i32), to: (i32, i32)| {
            let cells = serde_json::json!({ take.name: {"start": ["pallet", start.0, start.1], "waypoints": [["pallet", to.0, to.1]]} });
            on_made_cells(take, &cells).unwrap()
        };
        assert_eq!(made_problems(&made, at((2, 0), (3, 2)), false), Vec::<String>::new());
        assert!(made_problems(&made, at((2, 0), (4, 0)), false).iter().any(|p| p.contains("is shut")), "a wall");
        assert!(made_problems(&made, at((2, 0), (1, 0)), false).iter().any(|p| p.contains("is shut")), "a person");
        assert!(made_problems(&made, at((2, 0), (0, 0)), false).iter().any(|p| p.contains("no way")), "the person stands in the only way");
        assert_eq!(made_problems(&made, at((0, 2), (2, 2)), true), Vec::<String>::new(), "a surf take rides the water");
        // A take that ends behind a door: its last cell is read on that map's zone, not on the street's.
        let inside = serde_json::json!({"cells": ["#####", "#####", "##.##"]});
        let two = |map: &str| match map {
            "pallet" => Some((zone.clone(), layer.clone())),
            "house" => Some((inside.clone(), serde_json::json!({}))),
            _ => None,
        };
        let cells = serde_json::json!({ take.name: {"start": ["pallet", 2, 0], "waypoints": [["house", 2, 2]]} });
        assert_eq!(made_problems(&two, on_made_cells(take, &cells).unwrap(), false), Vec::<String>::new(), "open inside, shut on the street");
    }

    /// Where FR3D_WORLD_ZONES names a made world and FR3D_REEL_CELLS the reel's cells file: every take of the file, on its made zone.
    #[test]
    fn the_reels_made_cells_are_open_in_the_made_world() {
        let (Some(world), Some(file)) = (std::env::var_os("FR3D_WORLD_ZONES").map(std::path::PathBuf::from), std::env::var_os("FR3D_REEL_CELLS")) else {
            eprintln!("skipped: FR3D_WORLD_ZONES and FR3D_REEL_CELLS are not both set");
            return;
        };
        let read = |path: &std::path::Path| -> serde_json::Value { serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap() };
        let layers: Vec<serde_json::Value> = std::fs::read_dir(world.join("layers")).unwrap().map(|f| read(&f.unwrap().path())).collect();
        let cells = read(std::path::Path::new(&file));
        let made = |map: &str| {
            let layer = layers.iter().find(|l| l["firered"] == map)?;
            Some((read(&world.join("zones").join(format!("{}.json", layer["zone"].as_str()?))), layer.clone()))
        };
        let mut bad = vec![];
        for name in cells.as_object().unwrap().keys() {
            let Some(take) = shot_named(name) else { continue };
            let take = on_made_cells(take, &cells).unwrap();
            bad.extend(made_problems(&made, take, name == "title-lapras" || name == "ab-6").into_iter().map(|p| format!("{name}: {p}")));
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }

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
        for name in ["route1-battle", "trade", "gym-move"] {
            assert!(film(&args(&["--reel", name, "--promo", &d, "--fps", "30"])).is_ok_and(|f| f.is_some_and(|f| f.shot.name == name)), "{name}");
        }
        assert!(film(&args(&["--reel", "pallet-pond", "--fps", "30"])).is_err_and(|e| e.contains("no --promo")));
        assert!(film(&args(&["--reel", "pallet-pond", "--promo", &d])).is_err_and(|e| e.contains("no --fps")));
        for bad in ["abc", "0", "inf", "NaN"] {
            assert!(film(&args(&["--reel", "pallet-pond", "--promo", &d, "--fps", bad])).is_err_and(|e| e.contains("--fps")), "{bad}");
        }
        let f = film(&args(&["--reel", "pallet-pond", "--promo", &d, "--fps", "30"])).unwrap().unwrap();
        assert_eq!((f.shot.name, f.dir), ("pallet-pond", dir.to_path_buf()));
    }

    /// The move's look is at its hit when its own clock runs (the attacker's clip has let it go) and has passed the row's hit; not before, not
    /// while the delay is still counting down.
    #[test]
    fn a_looks_hit_is_when_its_own_clock_has_passed_the_rows_hit() {
        let look = |t: f32, delay: f32| battle_director::Look { serial: 1, side: 0, target: 1, move_id: "MOVE_WATER_GUN".into(), at_self: false, charging: false, turn: 0, t, length: 1.2, row_length: 1.2, hit_secs: 0.5, delay };
        assert!(!look_hit(&look(0.49, 0.)));
        assert!(look_hit(&look(0.5, 0.)));
        assert!(look_hit(&look(0.9, 0.)));
        assert!(!look_hit(&look(0.9, 0.3)), "the delay is still counting");
    }

    /// The roamer is chased by the cell it is drawn on: the nearest tile of its position between two.
    #[test]
    fn a_roamers_cell_is_the_nearest_tile_of_where_it_is_drawn() {
        assert_eq!(roamer_cell([15., 10.]), Cell(15, 10));
        assert_eq!(roamer_cell([15.4, 9.6]), Cell(15, 10));
        assert_eq!(roamer_cell([15.6, 9.4]), Cell(16, 9));
    }

    /// A talk starts where the person is: the person of the shot's map stands on the spot RED stands at, one step toward the way he faces
    /// (REYLEY north of (7, 3), the swimmer east of (9, 12)); the trade has its ABRA to offer and the gym shot its water move.
    #[test]
    fn a_talk_is_at_the_person_it_faces_and_the_trade_has_its_abra() {
        let people = firered_native_prototype::actors::Data::source();
        let mut talks = 0;
        for shot in &SHOTS {
            let Event::Talk { stand, face } = shot.event else { continue };
            talks += 1;
            let map = people.maps.get(shot.start.0).unwrap_or_else(|| panic!("no people on {}", shot.start.0));
            let there = Cell(stand.0 + face.0, stand.1 + face.1);
            assert!(map.objects.iter().any(|o| o.at == there), "{}: nobody stands at {there:?} on {}", shot.name, shot.start.0);
        }
        assert_eq!(talks, 2);
        let trade = SHOTS.iter().find(|s| s.name == "trade").unwrap();
        assert_eq!(trade.party_extra, Some("ABRA"));
        assert!(people.maps["route2_house"].objects.iter().any(|o| o.at == Cell(7, 2) && o.script == "Route2_House_EventScript_Reyley"));
        assert_eq!(SHOTS.iter().find(|s| s.name == "gym-move").unwrap().moves, ["MOVE_WATER_GUN"]);
        assert!(SHOTS.iter().filter(|s| matches!(s.event, Event::Chase { .. })).count() == 1 && SHOTS.iter().any(|s| s.roaming && matches!(s.event, Event::Chase { .. })), "the chase runs where roaming is on");
    }

    /// Every cell a shot names is one the game's own way-finding walks: from the start through every waypoint (across map borders too)
    /// there is a way, and the first step is one it can turn to. The Route 1 wild Pokemon of the plan stand in the grass there.
    #[test]
    fn every_shots_waypoints_are_walkable_in_the_games_own_way_finding() {
        let world = World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        assert_eq!(SHOTS.len(), 9);
        for shot in &SHOTS {
            let (steps, end) = walk_steps(&world, shot);
            assert!(steps.is_some(), "{}: a way through every waypoint and to the event's cell", shot.name);
            assert!(first_step(&world, shot).is_ok_and(|f| f.is_some() == !shot.waypoints.is_empty()), "{}", shot.name);
            let _ = end;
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
            assert!(p.hud_hidden && p.third_person && p.letsgo_scenery && p.wild_encounters == shot.roaming, "{}", shot.name);
            assert!(p.field_scripts && p.actor_scenes, "{}: the scripts and the people's scenes are on", shot.name);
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
            let steps = walk_steps(&world, shot).0.unwrap();
            let take = steps as u32 * REEL_FPS / 3 + shot.turn.map_or(0, |t| t.1) + shot.tail + shot.event_frames;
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

    /// The reel's sound is in two layers: every picture shot has its sounds and cries and no music; the music take has the music and no sounds,
    /// stands where it is set down, and its song and length are asked for by `--song` and `--seconds`, never by the table.
    #[test]
    fn the_music_is_its_own_take_and_the_picture_shots_carry_none() {
        let music: Vec<_> = SHOTS.iter().filter(|s| s.sound == Sound::Music).collect();
        assert_eq!(music.len(), 1);
        assert!(SHOTS.iter().filter(|s| s.sound == Sound::Effects).count() == SHOTS.len() - 1);
        for shot in music {
            assert!(shot.waypoints.is_empty() && shot.follower.is_none() && shot.cut_seconds == 0 && shot.tail == 0, "{}", shot.name);
            assert!(shot.max_frames >= 150 * REEL_FPS, "{}: the longest take (150 s) fits the bound", shot.name);
        }
    }

    /// The music take plays a NAMED song through the game's own sound engine: `--song MUS_TITLE` is that song's number in the table, the command
    /// given to the engine plays it at once, and the engine then answers it for the field (script_music.rs), whatever the map's own song is.
    #[test]
    fn the_music_take_asks_the_sound_engine_for_the_song_it_is_named_by() {
        let shot = SHOTS.iter().find(|s| s.name == "music").unwrap();
        let (song, frames) = music_args(&args(&["--song", "MUS_TITLE", "--seconds", "40"]), shot, 30.).unwrap();
        assert_eq!(song, firered_native_prototype::sound::song_number("MUS_TITLE"));
        assert_eq!(frames, Some(1200));
        let gym = music_args(&args(&["--song", "MUS_VS_GYM_LEADER", "--seconds", "22"]), shot, 30.).unwrap().0.unwrap();
        assert_ne!(gym, song.unwrap());
        let mut engine = super::super::script_music::ScriptMusic::new();
        engine.sync("pallet", 301, false, 0);
        assert_eq!(engine.field_song(301), (301, false), "before the command the map's own song plays");
        engine.command(song_command(gym), 301);
        engine.sync("pallet", 301, false, 0);
        assert_eq!(engine.field_song(301), (gym, true), "the engine plays the named song, not the map's 301");
        for bad in [&["--seconds", "40"][..], &["--song", "MUS_TITLE"], &["--song", "NOT_A_SONG", "--seconds", "9"], &["--song", "SE_SELECT", "--seconds", "9"], &["--song", "MUS_TITLE", "--seconds", "0"], &["--song", "MUS_TITLE", "--seconds", "151"], &["--song", "MUS_TITLE", "--seconds", "x"]] {
            assert!(music_args(&args(bad), shot, 30.).is_err(), "{bad:?}");
        }
        let walk = SHOTS.iter().find(|s| s.name == "pallet-pond").unwrap();
        assert!(music_args(&args(&["--song", "MUS_TITLE"]), walk, 30.).is_err(), "a picture shot has no song of its own");
        assert_eq!(music_args(&args(&[]), walk, 30.).unwrap(), (None, None));
    }

    /// The bar arithmetic of the join (D-1267): the songs' files give 24 ticks a beat, four beats a bar and the beat's microseconds; the Title
    /// theme's bar is 1.714284 s and the Gym Leader theme's 1.290320 s; a cut point rounds to the nearest bar line, and the reel's world
    /// shots (every shot before the first battle, BILL's 12 s with them) end on one, within half a frame.
    #[test]
    fn a_cut_is_put_on_the_nearest_bar_line_of_the_title_theme() {
        assert!((ticks_seconds(24, TITLE_BEAT_MICROS) - 0.428_571).abs() < 1e-9);
        assert!((bar_seconds(TITLE_BEAT_MICROS) - 1.714_284).abs() < 1e-9);
        assert!((bar_seconds(GYM_LEADER_BEAT_MICROS) - 1.290_32).abs() < 1e-9);
        let bar = bar_seconds(TITLE_BEAT_MICROS);
        assert_eq!(nearest_bar_line(0., bar), 0.);
        assert!((nearest_bar_line(39., bar) - 23. * bar).abs() < 1e-9, "39 s is 22.75 bars: the 23rd line");
        assert!((nearest_bar_line(1.2, bar) - bar).abs() < 1e-9 && nearest_bar_line(0.8, bar) == 0.);
        let world = SHOTS.iter().take_while(|s| !s.battle).map(|s| s.cut_seconds).sum::<u32>() + 12;
        assert_eq!(world, 39, "the world shots and BILL's cut");
        let frames = join_frames(world * REEL_FPS, REEL_FPS, bar);
        assert_eq!(frames, 1183);
        assert!((f64::from(frames) / 30. - 23. * bar).abs() <= 0.5 / 30., "the cut is within half a frame of the bar line");
        let pond = SHOTS.iter().find(|s| s.name == "pallet-pond").unwrap();
        assert!(pond.cut_seconds * REEL_FPS + (frames - world * REEL_FPS) <= 8 * REEL_FPS, "the pond takes the extra frames and stays under 8 s");
    }

    /// The reel's order: the world shots (Title theme), then every battle shot together and what follows to the closing card (Gym Leader
    /// theme), so the switch of tunes is the one cut into the first battle.
    #[test]
    fn the_battle_shots_sit_together_after_the_world_shots() {
        let names: Vec<_> = SHOTS.iter().filter(|s| s.sound == Sound::Effects).map(|s| s.name).collect();
        let first = SHOTS.iter().position(|s| s.battle).unwrap();
        assert!(SHOTS[..first].iter().all(|s| !s.battle));
        assert_eq!(&names[first..], ["route1-battle", "gym-move", "sevii"], "the battles, then the Sevii shot the closing card lifts out of");
        assert_eq!(&names[..first], ["pallet-pond", "route1-wild", "vermilion-pier", "cerulean-walk", "trade"]);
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

    /// The take that never ended (pallet-pond, route1-wild's tail): a frame was asked every tick, so the saver, a few frames behind, never
    /// caught up with the count. After the tail's last frame no more are asked, and the take ends once the saver has answered the ones asked.
    #[test]
    fn a_take_ends_after_its_tail_even_when_the_saver_lags_a_few_frames() {
        assert!(asks_a_frame(Stage::Walk, 0) && asks_a_frame(Stage::Tail, 1) && asks_a_frame(Stage::Turn, 0));
        assert!(!asks_a_frame(Stage::Tail, 0), "the tail is filmed: no more frames");
        assert!(!asks_a_frame(Stage::Setup, 0) && !asks_a_frame(Stage::Drawn, 0) && !asks_a_frame(Stage::Done, 0));
        const LAG: u32 = 3;
        let (mut asked, mut tail_left, mut ended_at) = (0u32, 30u32, None);
        let mut asked_at: Vec<u32> = vec![];
        for tick in 1..=200u32 {
            if asks_a_frame(Stage::Tail, tail_left) {
                asked += 1;
                asked_at.push(tick);
            }
            tail_left = tail_left.saturating_sub(1);
            // The saver answers every frame LAG ticks after it was asked.
            let saved = asked_at.iter().filter(|t| **t + LAG <= tick).count() as u32;
            if take_ends(tail_left, saved, asked) {
                ended_at = Some(tick);
                break;
            }
        }
        let tick = ended_at.expect("the take never ended");
        assert_eq!(asked, 30, "the tail's own frames and no more");
        assert!(tick <= 30 + LAG, "ended at tick {tick}");
    }

    /// A take that runs more than a few seconds past its plan stops itself, so a broken one cannot fill the disk.
    #[test]
    fn the_wait_for_the_start_map_to_be_drawn_is_no_part_of_the_plans_overrun() {
        // reel-stall-drawn: every take of the 1.2.1 copy "stopped in Drawn at waypoint 0, frame 621 of a plan of 320": 320 + 300 = 620, the
        // overrun bound ran out while the start map's scenery was still loading in, before one frame was asked.
        let planned = 320;
        assert!(!overran_since(planned + OVERRUN_FRAMES + 1, None, planned), "before the frames begin nothing has overrun");
        assert!(!overran_since(planned + OVERRUN_FRAMES + 500, Some(501), planned), "the age counts from the first frame");
        assert!(overran_since(501 + planned + OVERRUN_FRAMES + 1, Some(501), planned));
        assert!(!overran_since(501 + planned + OVERRUN_FRAMES, Some(501), planned));
    }

    #[test]
    fn a_take_past_its_plan_by_ten_seconds_stops_itself() {
        let world = World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let pond = SHOTS.iter().find(|s| s.name == "pallet-pond").unwrap();
        let steps = walk_steps(&world, pond).0.unwrap();
        let planned = planned_frames(steps, pond, None);
        assert_eq!(planned, steps as u32 * REEL_FPS / 3 + pond.tail);
        assert!(!overran(0, 0) && !overran(u32::MAX, 0), "a plan not known yet bounds nothing");
        assert!(drawn_waits(false, true, "pallet", "cerulean").contains("uploaded false") && drawn_waits(false, true, "pallet", "cerulean").contains("dirty true"));
        assert!(!overran(planned + 10 * REEL_FPS, planned));
        assert!(overran(planned + 10 * REEL_FPS + 1, planned));
        for shot in &SHOTS {
            let steps = walk_steps(&world, shot).0.unwrap();
            assert!(planned_frames(steps, shot, None) + OVERRUN_FRAMES <= shot.max_frames, "{}: the plan's own stop comes before the table's bound", shot.name);
        }
    }

    /// route1-wild: a roaming Pokemon touched RED in the grass, a wild battle opened over the walk, and the walk (arrows) waited under it for
    /// ever. A battle in a shot with none is named at once.
    #[test]
    fn a_battle_in_a_shot_without_one_is_named_a_stray() {
        assert!(stray_battle(Stage::Walk, &Event::None, true) && stray_battle(Stage::Tail, &Event::None, true));
        assert!(!stray_battle(Stage::Walk, &Event::None, false));
        assert!(!stray_battle(Stage::Walk, &Event::Chase { species: "SPECIES_PIDGEY", level: 3, at: Cell(15, 10) }, true));
        assert!(!stray_battle(Stage::Battle, &Event::None, true));
    }

    /// Under --reel a shot with no battle runs with roamer contact off (route1-wild: a RATTATA touched RED and a battle covered the walk);
    /// the shots with a battle keep contact, and the roamers still roam where the shot asks.
    #[test]
    fn a_shot_without_a_battle_films_with_contact_off_and_a_battle_shot_keeps_it() {
        for shot in &SHOTS {
            assert_eq!(contact_off(shot), !shot.battle, "{}", shot.name);
        }
        let by = |n: &str| SHOTS.iter().find(|s| s.name == n).unwrap();
        assert!(contact_off(by("route1-wild")) && contact_off(by("pallet-pond")));
        assert!(!contact_off(by("route1-battle")) && !contact_off(by("gym-move")));
        assert!(by("route1-wild").roaming, "the wild Pokemon still roam in the grass");
    }

    /// Every shot's row of the table holds against the world's own data (cells standable, a way through, the plan holds the cut and fits the
    /// bound); run with --nocapture the test prints one line a shot.
    #[test]
    fn every_shots_row_holds_against_the_worlds_data() {
        let world = World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut all = vec![];
        for shot in &SHOTS {
            let bad = shot_problems(&world, shot);
            let steps = walk_steps(&world, shot).0;
            println!("SHOTROW {} | steps {steps:?} | plan {:?} frames | cut {} s | {}", shot.name, steps.map(|n| planned_frames(n, shot, None)), shot.cut_seconds, if bad.is_empty() { "ok".to_string() } else { bad.join("; ") });
            all.extend(bad.into_iter().map(|b| format!("{}: {b}", shot.name)));
        }
        assert!(all.is_empty(), "{all:?}");
    }

    /// reel-ways (pallet-pond, cerulean-walk): the game's position is the end of a step from the step's first frame, so a player on a waypoint's
    /// cell can still be walking into it. The leg is then settling (no way is asked: from a cell to itself there is no step), done when he stands.
    #[test]
    fn a_player_walking_into_the_waypoint_is_settling_not_asked_a_way() {
        let (map, cell) = ("pallet", Cell(8, 15));
        assert_eq!(leg_state("pallet", Cell(8, 15), true, map, cell), Leg::Settling);
        assert_eq!(leg_state("pallet", Cell(8, 15), false, map, cell), Leg::Arrived);
        assert_eq!(leg_state("pallet", Cell(9, 15), true, map, cell), Leg::Walking);
        assert_eq!(leg_state("pallet", Cell(9, 15), false, map, cell), Leg::Walking);
        assert_eq!(leg_state("route1", Cell(8, 15), false, map, cell), Leg::Walking, "the same cell of another map is not the waypoint");
    }

    /// reel-ways: a table row whose waypoint is the cell the leg starts from (a zero-length leg) is refused when the table is read.
    #[test]
    fn a_leg_that_starts_on_its_target_is_refused_when_the_table_is_read() {
        let world = World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let bad = Shot { name: "zero", waypoints: &[("pallet", Cell(12, 18)), ("pallet", Cell(8, 15))], ..SHOTS[0] };
        let problems = shot_problems(&world, &bad);
        assert!(problems.iter().any(|p| p.contains("starts on its own target")), "{problems:?}");
        let twice = Shot { name: "twice", waypoints: &[("pallet", Cell(8, 15)), ("pallet", Cell(8, 15))], ..SHOTS[0] };
        assert!(shot_problems(&world, &twice).iter().any(|p| p.contains("starts on its own target")));
    }

    /// reel-ways (vermilion-pier): the cells (9,22) and (9,27) lie either side of a blocked row (z 24, x 8 to 13), and the only way between them is
    /// east round the dock's gate (19,24): the sailor there turns a walker without the ticket back, so the take stopped with "no way". The shot
    /// keeps to the quay north of the gate: no step of its way is on or past row 24.
    #[test]
    fn the_pier_shot_keeps_to_the_quay_north_of_the_dock_gate() {
        let world = World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let shot = SHOTS.iter().find(|s| s.name == "vermilion-pier").unwrap();
        let (mut map, mut cell) = shot.start;
        let mut legs: Vec<Spot> = shot.waypoints.to_vec();
        legs.reverse();
        let mut seen = 0;
        while let Some((to_map, to_cell)) = legs.pop() {
            let at = At { map: map.to_string(), cell, elevation: world.map(map).elevation(cell) };
            for d in route(&world, &at, to_map, Some(to_cell)).expect("a way") {
                cell = cell.offset(d);
                seen += 1;
                assert!(cell.1 < 24, "the way steps on {cell:?}, on or past the dock gate's row");
            }
            (map, cell) = (to_map, to_cell);
        }
        assert!(seen >= 6, "{seen} steps");
    }

    /// tour-takes-harness: the wild-freeze take holds the battle screen with no input for its `hold` frames from the battle's first frame, and a
    /// take with no hold (every reel shot) never holds.
    #[test]
    fn the_battle_screen_is_held_for_the_takes_hold_frames_and_no_more() {
        let take = shot_named("battle-wild-freeze").unwrap();
        assert!(take.hold > 0 && take.battle);
        assert!(!battle_held(100, None, take.hold), "no battle yet: nothing is held");
        assert!(battle_held(100, Some(100), take.hold) && battle_held(100 + take.hold - 1, Some(100), take.hold));
        assert!(!battle_held(100 + take.hold, Some(100), take.hold), "the hold is over: the first move is chosen");
        assert!(SHOTS.iter().all(|s| s.hold == 0), "a reel shot never holds");
    }

    /// tour-takes-harness: the roamers line is "roamers <map>: (x,z) ..." in cell order, every 60 frames of the battle from its first frame; a
    /// roamer on RED's cell is said once per line.
    #[test]
    fn the_roamers_line_names_the_map_and_the_cells_every_sixty_frames() {
        assert_eq!(roamers_line("route1", &[Cell(16, 12), Cell(15, 10)]), "roamers route1: (15,10) (16,12)");
        assert_eq!(roamers_line("route1", &[]), "roamers route1: ");
        assert_ne!(roamers_line("route1", &[Cell(15, 10)]), roamers_line("route1", &[Cell(15, 11)]), "a roamer that moved changes the line");
        assert!(roamers_due(0) && roamers_due(60) && roamers_due(120) && !roamers_due(1) && !roamers_due(59));
        assert_eq!(touch_line(&[Cell(3, 4), Cell(15, 14)], Cell(15, 14)).as_deref(), Some("roamer touches the player during the battle at (15,14)"));
        assert_eq!(touch_line(&[Cell(3, 4)], Cell(15, 14)), None);
    }

    /// tour-takes-harness: the door log. Walking into a door: the sequence begins (frame 10), its sound is asked (frame 35), the map changes (frame 80):
    /// "door opened viridian (26,26) frame 10, sound SE_DOOR frame 35" then "warp frame 80". Other sounds say nothing; a door sound with no door
    /// sequence under way says nothing.
    #[test]
    fn the_door_log_names_the_door_its_sound_and_the_warp() {
        let door = firered_native_prototype::sound::song_number("SE_DOOR").unwrap();
        let other = door.wrapping_add(1);
        let mut w = DoorWatch::default();
        assert!(w.frame(9, "viridian", None, &[]).is_empty());
        assert!(w.frame(10, "viridian", Some(Cell(26, 26)), &[]).is_empty());
        assert!(w.frame(20, "viridian", Some(Cell(26, 26)), &[other]).is_empty(), "another sound is not the door's");
        assert_eq!(w.frame(35, "viridian", Some(Cell(26, 26)), &[door]), vec!["door opened viridian (26,26) frame 10, sound SE_DOOR frame 35"]);
        assert!(w.frame(60, "viridian", Some(Cell(26, 26)), &[]).is_empty());
        assert_eq!(w.frame(80, "viridian_center", None, &[]), vec!["warp frame 80"]);
        assert!(w.frame(90, "viridian_center", None, &[door]).is_empty(), "a door sound with no sequence under way says nothing");
    }

    /// tour-takes-harness: the two takes are in the table, are NOT reel shots, and each row holds against the world's data.
    #[test]
    fn the_closing_card_take_is_a_take_of_the_games_own_card_held_four_seconds() {
        let world = World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        assert!(SHOTS.iter().all(|s| s.name != "closing-card"), "not one of the reel's shots: the pictures agent joins it");
        let take = shot_named("closing-card").expect("the take is found by name");
        assert_eq!((take.event, take.waypoints.len(), take.follower, take.battle), (Event::Card, 0, None, false));
        assert_eq!(shot_problems(&world, take), Vec::<String>::new());
        // The card lifts out of black, then is held for the cut: the take films both.
        assert!(f64::from(take.tail) / f64::from(REEL_FPS) >= f64::from(super::super::closing_card::LIFT) + f64::from(take.cut_seconds), "{} frames", take.tail);
        assert_eq!(take.cut_seconds, 4, "the plan holds it 4 s");
        assert_eq!(stage_after_walk(&take.event, 0), Stage::Tail, "no walk: the frames are the tail");
        assert_eq!((stage_after_walk(&Event::None, 5), stage_after_walk(&Event::None, 0)), (Stage::Turn, Stage::Tail));
        assert_eq!(stage_after_walk(&Event::Talk { stand: Cell(1, 1), face: NORTH }, 0), Stage::Talk);
        assert!(stray_battle(Stage::Tail, &Event::Card, true), "a battle under the card is a stray like any in a shot with none");
    }

    /// The link is read at run time from an argument or a file (no rebuild when the owner gives it), is one line, and belongs to this take alone.
    #[test]
    fn the_cards_link_comes_from_an_argument_or_a_file_for_the_card_take_alone() {
        let card = shot_named("closing-card").unwrap();
        let ok = |a: &[&str]| card_args(&args(a), card);
        assert_eq!(ok(&["--card-link", "<link>"]), Ok(Some("<link>".into())));
        assert_eq!(ok(&["--card-link", "  https://example.test/x  "]), Ok(Some("https://example.test/x".into())));
        let file = std::env::temp_dir().join(format!("reel-card-link-{}.txt", std::process::id()));
        std::fs::write(&file, "\u{feff}https://example.test/y\r\n").unwrap();
        assert_eq!(ok(&["--card-link-file", file.to_str().unwrap()]), Ok(Some("https://example.test/y".into())));
        std::fs::write(&file, "a\nb\n").unwrap();
        assert!(ok(&["--card-link-file", file.to_str().unwrap()]).is_err(), "two lines are not a link line");
        std::fs::remove_file(&file).unwrap();
        assert!(ok(&["--card-link-file", file.to_str().unwrap()]).is_err(), "a missing file is named");
        for bad in [&[][..], &["--card-link"], &["--card-link", "--fps"], &["--card-link", " "], &["--card-link", "a", "--card-link-file", "b"], &["--card-link-file"]] {
            assert!(ok(bad).is_err(), "{bad:?}");
        }
        let walk = shot_named("cerulean-walk").unwrap();
        assert_eq!(card_args(&args(&[]), walk), Ok(None));
        assert!(card_args(&args(&["--card-link", "x"]), walk).is_err() && card_args(&args(&["--card-link-file", "x"]), walk).is_err());
        let dir = std::env::temp_dir();
        let film_args = |extra: &[&str]| args(&[&["--reel", "closing-card", "--promo", dir.to_str().unwrap(), "--fps", "30"][..], extra].concat());
        assert!(film(&film_args(&[])).is_err(), "the card take asks for its link");
        assert_eq!(film(&film_args(&["--card-link", "<link>"])).unwrap().unwrap().card_link.as_deref(), Some("<link>"));
    }

    /// The card's own words are the release texts' (TEXTS.md section 4), and come in with the card, never over its black.
    #[test]
    fn the_cards_lines_are_the_texts_words_and_come_in_as_its_black_lifts() {
        // "games": the look comes from the player's Let's Go, the sprites and music from their FireRed (coordinator, 12-21).
        assert_eq!(CARD_LINES.join(" "), "FireRed, remade from scratch in 3D for Windows. Free, made on your own computer from your own games.");
        assert_eq!((card_seconds(0), card_seconds(30), card_seconds(45)), (0., 1., 1.5));
        assert_eq!(card_alpha(0.), 0.);
        assert_eq!(card_alpha(super::super::closing_card::LIFT), 1.);
        assert_eq!(card_alpha(card_seconds(150)), 1.);
        assert!(card_alpha(0.3) > 0. && card_alpha(0.3) < card_alpha(0.9));
        let mut field = field_screen::Field::new(0);
        assert_eq!(field.card(), None);
        field.show_card(1.5);
        assert_eq!(field.card(), Some(1.5));
    }

    #[test]
    fn the_card_stays_off_while_the_start_map_is_waited_for() {
        assert!(!card_on(Stage::Drawn));
        assert!(card_on(Stage::Walk) && card_on(Stage::Tail));
    }

    #[test]
    fn the_tour_takes_are_found_by_name_and_their_rows_hold() {
        let world = World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        for name in ["door-open-anim", "battle-wild-freeze", "nugget-bridge", "nugget-bridge-bolt", "gym-misty", "route1-flame", "route1-beam", "nugget-pump", "cerulean-night", "sevii-dusk", "pallet-pond-low", "pallet-pond-low-e", "pallet-pond-low-w", "pallet-pond-water"] {
            assert!(SHOTS.iter().all(|s| s.name != name) && TAKES.iter().any(|s| s.name == name), "{name}");
            let take = shot_named(name).unwrap();
            assert_eq!(shot_problems(&world, take), Vec::<String>::new(), "{name}");
        }
        let door = shot_named("door-open-anim").unwrap();
        assert_eq!((door.start, door.waypoints[0].0), (("viridian", Cell(26, 28)), "viridian_center"));
    }
    /// REEL-2-PLAN section 5: no reel battle take leads a move of the smallest size or a status move; each move has a row; a take with a lead has no follower.
    #[test]
    fn no_reel_battle_take_leads_a_small_move_or_a_status_move() {
        let looks = firered_native_prototype::move_looks::looks();
        let status = ["aura", "heal", "protect", "screen", "stat_up", "stat_down", "charge", "weather"];
        let mut seen = 0;
        for shot in SHOTS.iter().chain(TAKES.iter()).filter(|s| s.battle && s.name != "battle-wild-freeze" && s.name != "route1-battle" && s.name != "gym-move" && s.name != "nugget-bridge" && !s.name.starts_with("moves-")) {
            assert!(!shot.moves.is_empty(), "{}: a battle take of the second reel names its moves", shot.name);
            for mv in shot.moves {
                let row = looks.row(mv).unwrap_or_else(|| panic!("{}: no row for {mv}", shot.name));
                assert!(row.size != "small" && !status.contains(&row.recipe.as_str()), "{}: {mv} is {} {} (a small move or a status move)", shot.name, row.size, row.recipe);
                seen += 1;
            }
            assert!(shot.lead.is_none() || shot.follower.is_none(), "{}: the lead is put first and no follower walks behind it", shot.name);
        }
        assert!(seen >= 7, "{seen} moves read");
    }

    /// The takes the pictures agent asked for (12-22): the road to BILL has a way, and the move takes name the seven moves once each.
    #[test]
    fn the_road_to_bill_has_a_way_and_the_move_takes_play_the_seven_moves() {
        let world = World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let road = shot_named("bill-road").unwrap();
        let steps = walk_steps(&world, road).0.expect("a way to BILL's door");
        assert!(steps >= 10, "{steps} steps");
        assert!(road.cut_seconds * REEL_FPS <= steps as u32 * REEL_FPS / 3 + road.tail + REEL_FPS);
        let played: Vec<&str> = ["moves-grass-bug", "moves-face-cut"].iter().flat_map(|n| shot_named(n).unwrap().moves.iter().copied()).collect();
        assert_eq!(played.len(), 7);
        assert_eq!(played.iter().collect::<std::collections::HashSet<_>>().len(), 7);
    }

    /// The opening take: BLUE's BLASTOISE is put first, the five others keep their order, and PIKACHU's THUNDERBOLT is what hits it.
    #[test]
    fn the_blue_bolt_take_has_blastoise_first_and_thunderbolt() {
        let take = shot_named("blue-bolt").unwrap();
        assert_eq!((take.moves, take.lead, take.end, take.tail), (&["MOVE_THUNDERBOLT"][..], Some(("PIKACHU", 70)), End::Hit, 3 * REEL_FPS));
        let mut data = firered_native_prototype::core::Data::source();
        let id = data.ids["TRAINER_CHAMPION_FIRST_SQUIRTLE"].to_string();
        let was: Vec<u16> = data.trainers[&id].party.iter().map(|m| m.0).collect();
        ace_first(&mut data, "TRAINER_CHAMPION_FIRST_SQUIRTLE", "SPECIES_BLASTOISE").unwrap();
        let now: Vec<u16> = data.trainers[&id].party.iter().map(|m| m.0).collect();
        assert_eq!(now[0], data.ids["SPECIES_BLASTOISE"]);
        assert_eq!(now[1..].to_vec(), was.iter().copied().filter(|k| *k != now[0]).collect::<Vec<_>>());
    }

    /// REEL-2-PLAN section 2: each new take's hour.
    #[test]
    fn the_second_reels_takes_have_the_plans_hours() {
        for (name, hour) in [("blue-bolt", 12.), ("gym-misty", 12.), ("route1-flame", 18.5), ("route1-beam", 21.), ("nugget-pump", 12.), ("cerulean-night", 21.), ("sevii-dusk", 18.5), ("nugget-bridge-bolt", 12.)] {
            let take = TAKES.iter().find(|s| s.name == name).unwrap_or_else(|| panic!("no take {name}"));
            assert_eq!(take.hour, hour, "{name}");
            assert!(shot_named(name).is_some());
        }
    }

    /// The cells of the way a shot walks, leg by leg by the game's own way-finding (the start excluded, the stand of a talk and the cell of a chase included).
    fn walk_cells(world: &World, shot: &Shot) -> Vec<Cell> {
        let (mut map, mut cell) = shot.start;
        let mut legs: Vec<Spot> = shot.waypoints.to_vec();
        if let Event::Talk { stand, .. } = shot.event {
            legs.push((shot.start.0, stand));
        }
        let mut cells = vec![];
        for (to_map, to_cell) in legs {
            let at = At { map: map.to_string(), cell, elevation: world.map(map).elevation(cell) };
            for step in route(world, &at, to_map, Some(to_cell)).expect("a way") {
                cell = Cell(cell.0 + step.0, cell.1 + step.1);
                cells.push(cell);
            }
            (map, cell) = (to_map, to_cell);
        }
        cells
    }

    /// The gym take: RED stands beside MISTY and goes round the pool; no other trainer of the gym sees the start, a cell of the way or the stand.
    #[test]
    fn gym_misty_way_is_out_of_every_other_trainers_sight() {
        let people = firered_native_prototype::actors::Data::source();
        let world = World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let take = shot_named("gym-misty").unwrap();
        let Event::Talk { stand, face } = take.event else { panic!("a talk") };
        let map = people.maps.get(take.start.0).expect("the gym's people");
        let misty = Cell(stand.0 + face.0, stand.1 + face.1);
        assert!(map.objects.iter().any(|o| o.at == misty && o.script == "CeruleanCity_Gym_EventScript_Misty"), "the stand faces MISTY");
        let mut way = walk_cells(&world, take);
        way.push(take.start.1);
        let mut watchers = 0;
        for o in map.objects.iter().filter(|o| o.trainer_type != 0) {
            let dir = match o.movement {
                7 => Cell(0, -1),
                8 => Cell(0, 1),
                9 => Cell(-1, 0),
                10 => Cell(1, 0),
                other => panic!("{}: movement {other} is not a fixed facing", o.script),
            };
            watchers += 1;
            let seen: Vec<Cell> = (1..=i32::from(o.trainer_sight)).map(|k| Cell(o.at.0 + dir.0 * k, o.at.1 + dir.1 * k)).collect();
            for cell in &way {
                assert!(!seen.contains(cell), "{} at {:?} sees {cell:?} on the way", o.script, o.at);
            }
        }
        assert!(watchers >= 2, "the gym's trainers were read: {watchers}");
    }

    /// The marks, the keys and the ends of a battle take.
    #[test]
    fn a_battle_takes_keys_marks_and_ends_follow_its_moves() {
        assert_eq!([move_key(3, 0), move_key(3, 1), move_key(3, 2), move_key(3, 3)], [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit1]);
        assert_eq!((move_key(0, 5), move_key(1, 7)), (KeyCode::Digit1, KeyCode::Digit1), "no list, or one move: the first");
        assert_eq!((hit_mark(0, 2), hit_mark(1, 1)), ("hit-2".to_string(), "foe-hit-1".to_string()));
        assert!(!battle_over(End::Hit, 0, 0, false) && battle_over(End::Hit, 1, 0, false));
        assert!(!battle_over(End::Faint, 3, 0, false) && battle_over(End::Faint, 0, 1, false));
        assert!(!battle_over(End::Won, 3, 2, false) && battle_over(End::Won, 0, 0, true));
        assert!(plays_the_asked_song((278, true), 278) && !plays_the_asked_song((296, true), 278), "another tune");
        assert!(!plays_the_asked_song((278, false), 278), "the map's own song, not asked for");
    }

    /// The core resolves a whole turn when the move is chosen: a win is the take's only when the last faint has been SHOWN, else the take ended before the finisher.
    #[test]
    fn a_win_is_marked_when_its_faint_has_been_shown_not_when_the_turn_is_resolved() {
        let mut at = None;
        assert!(!won_shown(&mut at, false, 1));
        assert!(!won_shown(&mut at, true, 1), "resolved: the first Pokemon's faint was shown turns ago, the last one's not yet");
        assert!(!won_shown(&mut at, true, 1));
        assert!(won_shown(&mut at, true, 2), "the last faint is on screen");
    }

    /// Each cut of edit-reel2.json after a mark fits in what its take films after that mark: the frames from the mark to the cut's end.
    #[test]
    fn a_takes_tail_holds_the_cuts_made_after_its_mark() {
        for (take, after) in [("nugget-pump", 78), ("gym-misty", 107)] {
            let tail = shot_named(take).unwrap().tail;
            assert!(tail >= after, "{take}: the cut runs {after} frames past the mark the take ends on, the tail is {tail}");
        }
    }

    /// reel 2 W1: the pond takes walk pallet-pond's way with the camera lowered and turned; their preferences carry it, and the other takes leave the camera alone.
    #[test]
    fn the_pond_takes_lower_and_turn_the_camera_and_the_others_leave_it() {
        let pond = shot_named("pallet-pond").unwrap();
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-reel-pond-test-{}", firered_native_prototype::test_run_id()));
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["pallet-pond-low", "pallet-pond-low-e", "pallet-pond-low-w"] {
            let take = shot_named(name).unwrap();
            assert_eq!((take.start, take.waypoints, take.hour), (pond.start, pond.waypoints, pond.hour), "{name}: the same walk");
            let mut prefs = super::super::Preferences::load(dir.join("config.ini"));
            set_prefs(&mut prefs, take);
            let (angle, _) = take.camera.unwrap();
            assert!(prefs.pitch == POND_PITCH && prefs.pitch < 0.42 && prefs.angle == angle && angle != 0., "{name}");
        }
        let mut prefs = super::super::Preferences::load(dir.join("config.ini"));
        let own = (prefs.angle, prefs.pitch);
        set_prefs(&mut prefs, pond);
        assert_eq!((prefs.angle, prefs.pitch), own, "a take with no camera keeps the game's own");
    }

    /// The takes that name the lead's moves have them land (no miss roll): every battle take of the second reel names its moves, the walking takes none.
    #[test]
    fn a_take_that_names_moves_has_them_land() {
        for shot in SHOTS.iter() {
            assert_eq!(take_lands_its_moves(shot), !shot.moves.is_empty(), "{}", shot.name);
        }
        for name in ["route1-beam", "route1-flame", "nugget-pump", "nugget-bridge-bolt"] {
            assert!(take_lands_its_moves(shot_named(name).unwrap()), "{name}");
        }
        assert!(!take_lands_its_moves(shot_named("pallet-pond-water").unwrap()));
    }

    /// The six takes moved onto places the 1.3.2 tour saw right (card `marketing`): where each stands, which way it looks, and that its way is walkable.
    #[test]
    fn the_moved_takes_stand_on_the_places_seen_right() {
        let world = World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let west = -std::f32::consts::FRAC_PI_2;      // the camera looking east
        for (name, map, camera) in [
            ("pallet-pond-water", "route24", Some((0., 0.35))),
            ("closing-card", "cinnabar_island", None),
            ("cerulean-night", "cinnabar_island", None),
            ("sevii-dusk", "cape_brink", Some((west, 0.42))),
            ("route1-flame", "pallet", Some((west, 0.42))),
            ("route1-beam", "pallet", Some((west, 0.42))),
        ] {
            let take = shot_named(name).unwrap();
            assert_eq!((take.start.0, take.camera), (map, camera), "{name}");
            assert!(walk_steps(&world, take).0.is_some(), "{name}: no way through");
            let m = world.map(map);
            assert!(m.walkable(take.start.1) && take.waypoints.iter().all(|w| m.walkable(w.1)), "{name}");
        }
        let water = shot_named("pallet-pond-water").unwrap();
        assert!(walk_steps(&world, water).0.unwrap() as u32 * REEL_FPS / 3 + water.tail >= 154 + 30, "the cut's 154 frames lie inside the take");
    }

    /// The Nugget Bridge take: RED is set down and walks to his stand without any trainer but ETHAN being able to see him (a trainer sees
    /// `trainer_sight` cells straight ahead of the way he faces, FireRed's sight rule), so nobody stops him before the talk.
    #[test]
    fn nugget_bridge_start_and_stand_are_out_of_every_other_trainers_sight() {
        for name in ["nugget-bridge", "nugget-bridge-bolt"] {
            nugget_take_is_out_of_sight(name);
        }
    }
    /// README slot 3 (pictures agent): the same bridge, THUNDERBOLT led, RED north of ETHAN (the column x = 12, z 16 to 24) so the banks fall out of the battle camera.
    #[test]
    fn the_bolt_take_leads_thunderbolt_on_the_bridges_column_and_holds_the_move() {
        let take = shot_named("nugget-bridge-bolt").unwrap();
        let plain = shot_named("nugget-bridge").unwrap();
        assert_eq!(take.moves, ["MOVE_THUNDERBOLT"]);
        let Event::Talk { stand, .. } = take.event else { panic!("a talk") };
        assert!(stand.0 == 12 && (16..=24).contains(&stand.1) && take.start.0 == "route24" && take.start.1 .0 == 12 && (16..=24).contains(&take.start.1 .1));
        assert!(take.battle && take.tail >= 45 && take.event_frames >= plain.event_frames && take.party_extra == plain.party_extra);
    }
    fn nugget_take_is_out_of_sight(name: &str) {
        let people = firered_native_prototype::actors::Data::source();
        let take = shot_named(name).unwrap();
        let Event::Talk { stand, face } = take.event else { panic!("a talk") };
        let map = people.maps.get(take.start.0).expect("Route 24's people");
        let ethan = Cell(stand.0 + face.0, stand.1 + face.1);
        assert!(map.objects.iter().any(|o| o.at == ethan && o.script == "Route24_EventScript_Ethan"), "the stand faces ETHAN");
        let mut others = 0;
        for o in map.objects.iter().filter(|o| o.trainer_type != 0 && o.script != "Route24_EventScript_Ethan") {
            // MOVEMENT_TYPE_FACE_UP 7, DOWN 8, LEFT 9, RIGHT 10 (event_object_movement.h).
            let dir = match o.movement {
                7 => Cell(0, -1),
                8 => Cell(0, 1),
                9 => Cell(-1, 0),
                10 => Cell(1, 0),
                other => panic!("{}: movement {other} is not a fixed facing", o.script),
            };
            others += 1;
            let seen: Vec<Cell> = (1..=i32::from(o.trainer_sight)).map(|k| Cell(o.at.0 + dir.0 * k, o.at.1 + dir.1 * k)).collect();
            for cell in [take.start.1, stand] {
                assert!(!seen.contains(&cell), "{} at {:?} sees {cell:?}", o.script, o.at);
            }
        }
        assert!(others >= 5, "the other trainers were read: {others}");
    }

    /// A take filmed on the made world stands on the cells the layers hand in, every one of them; a take the file does not hold, or holds
    /// with a place short, is refused by name.
    #[test]
    fn a_take_is_filmed_on_the_made_cells_handed_in() {
        let walk = shot_named("cerulean-walk").unwrap();
        let places: Vec<serde_json::Value> = walk.waypoints.iter().enumerate().map(|(n, w)| serde_json::json!([w.0, 40 + n, 50])).collect();
        let cells = serde_json::json!({"cerulean-walk": {"start": ["cerulean", 10, 17], "waypoints": places}});
        let made = on_made_cells(walk, &cells).expect("every place given");
        assert_eq!((made.start, made.waypoints.len(), made.waypoints[0].1), (("cerulean", Cell(10, 17)), walk.waypoints.len(), Cell(40, 50)));
        assert_eq!((made.name, made.tail, made.cut_seconds), (walk.name, walk.tail, walk.cut_seconds), "nothing else of the take moves");
        assert!(on_made_cells(walk, &serde_json::json!({})).err().is_some_and(|e| e.contains("cerulean-walk")));
        let short = serde_json::json!({"cerulean-walk": {"start": ["cerulean", 10, 17], "waypoints": []}});
        assert!(on_made_cells(walk, &short).err().is_some_and(|e| e.contains("waypoints")));
    }
}
