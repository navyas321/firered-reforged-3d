//! The quest log's playback (FireRed's QL_STATE_PLAYBACK): the saved scenes shown one after another as the walk they recorded. This is the model of it, with no screen and no
//! game in it: it holds a copy of the scenes, counts ticks, and says for any moment what the field screen is to show (the map of the scene, RED's place along his recorded
//! places, the sentence that is up, the banner). It never ticks `Game` and never touches the live session, so nothing it shows can drift and nothing is written back.
//!
//! FireRed's own order: "Previously on your quest..." over the first scene; every scene in grey with the two bars; a sentence in the message box at its moment; B or START ends
//! the scene that plays (A does nothing); the last scene (QL_STATE_PLAYBACK_LAST) ends where the save stands and gives the hands back.
use crate::quest_log::{Gait, Place, QuestLog, Scene, UNIT};
use crate::quest_log_text::PREVIOUSLY;

/// The banner over the first scene, in ticks (two seconds).
pub const BANNER_TICKS: u32 = 120;
/// A sentence stays up at least this long (three seconds) once its moment is come; the next sentence replaces it.
pub const LINE_TICKS: u32 = 180;
/// The last scene's grey fades to colour over this many ticks at its end, as the hands are given back.
pub const FADE_TICKS: u32 = 30;

/// What the field screen shows at one moment.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    /// The map the scene was on.
    pub map: String,
    /// RED's place (sixteenths of a cell), between the recorded places.
    pub place: Place,
    /// The sentence in the message box, if one is up.
    pub line: Option<String>,
    /// "Previously on your quest..." while the banner is up.
    pub banner: Option<&'static str>,
    /// Which scene (from 0) and whether it is the last.
    pub scene: usize,
    pub last: bool,
    /// How grey the picture is, from 1.0 (all grey) to 0.0 (colour: the last scene's fade at its end).
    pub grey: f32,
}

pub struct Playback {
    scenes: Vec<Scene>,
    index: usize,
    tick: u32,
    finished: bool,
}

/// How long a scene plays: its recorded ticks, or the end of its last sentence (held `LINE_TICKS`) if that is later.
fn length(s: &Scene) -> u32 {
    let last_line = s.lines.last().map_or(0, |l| l.at + LINE_TICKS);
    s.ticks.max(last_line).max(1)
}

/// RED's place at `tick` of the scene: along the written places, by the sixteenth, facing and gait those of the place he is walking to.
fn place_at(s: &Scene, tick: u32) -> Place {
    let places = s.places();
    let mut prev = places[0];
    for (t, p) in places.iter().skip(1) {
        if tick >= *t {
            prev = (*t, *p);
            continue;
        }
        let (t0, p0) = prev;
        let span = (*t - t0).max(1) as i32;
        let done = (tick - t0) as i32;
        return Place { x: p0.x + (p.x - p0.x) * done / span, y: p0.y + (p.y - p0.y) * done / span, facing: p.facing, gait: p.gait };
    }
    prev.1
}

impl Playback {
    /// The playback of a saved log; `None` for a log with no scene (an older save, or a new game): nothing is played and the game goes on.
    pub fn new(log: &QuestLog) -> Option<Playback> {
        if log.is_empty() {
            return None;
        }
        Some(Playback { scenes: log.scenes.clone(), index: 0, tick: 0, finished: false })
    }

    /// Time goes on by `ticks`: a scene that has played to its end gives way to the next; the last one's end finishes the playback.
    pub fn advance(&mut self, ticks: u32) {
        if self.finished {
            return;
        }
        self.tick += ticks;
        while !self.finished && self.tick >= length(&self.scenes[self.index]) {
            self.next_scene();
        }
    }

    /// B or START: the scene that plays ends now. A does nothing, so it has no call here.
    pub fn skip(&mut self) {
        if !self.finished {
            self.next_scene();
        }
    }

    fn next_scene(&mut self) {
        if self.index + 1 >= self.scenes.len() {
            self.finished = true;
        } else {
            self.index += 1;
            self.tick = 0;
        }
    }

    /// The hands are given back: the last scene has played, or been skipped.
    pub fn finished(&self) -> bool {
        self.finished
    }

    /// What is on the screen now; the last scene's frame once finished.
    pub fn frame(&self) -> Frame {
        let s = &self.scenes[self.index];
        let t = self.tick.min(length(s));
        let line = s.lines.iter().rev().find(|l| l.at <= t && t < l.at + LINE_TICKS).map(|l| l.text.clone());
        let last = self.index + 1 == self.scenes.len();
        let end = length(s);
        let grey = if last && t + FADE_TICKS > end { ((end - t) as f32 / FADE_TICKS as f32).clamp(0.0, 1.0) } else { 1.0 };
        Frame {
            map: s.map.clone(),
            place: place_at(s, t),
            line,
            banner: (self.index == 0 && t < BANNER_TICKS).then_some(PREVIOUSLY),
            scene: self.index,
            last,
            grey,
        }
    }

    /// RED's cell now (for the tests and for the people's drawing).
    pub fn cell(&self) -> crate::Cell {
        self.frame().place.cell()
    }
}

/// A place of the walk as a whole number of cells on each axis, when it stands exactly on one: what a view that draws a grid step reads.
pub fn on_a_cell(p: &Place) -> Option<crate::Cell> {
    (p.x % UNIT == 0 && p.y % UNIT == 0).then(|| crate::Cell(p.x / UNIT, p.y / UNIT))
}

/// Whether the gait is one that moves him (the walk's picture and its sound).
pub fn moving(g: Gait) -> bool {
    !matches!(g, Gait::Still)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quest_log::{Line, Person};
    use crate::{Cell, SOUTH};

    fn scene(map: &str, from: Cell, to: Cell, ticks: u32, lines: &[(u32, &str)]) -> Scene {
        let mut log = QuestLog::default();
        log.begin(map, Place::grid(from, SOUTH, Gait::Still), Vec::<Person>::new());
        log.sample(ticks, Place::grid(to, SOUTH, Gait::Walk), true);
        for (at, text) in lines {
            log.say(*at, text);
        }
        log.end();
        log.scenes.remove(0)
    }

    fn log_of(scenes: Vec<Scene>) -> QuestLog {
        QuestLog { scenes }
    }

    /// A log with no scene plays nothing: an older save, or a new game, goes straight on.
    #[test]
    fn an_empty_log_plays_nothing() {
        assert!(Playback::new(&QuestLog::default()).is_none());
    }

    /// RED is where the scene began, and halfway through a recorded step he is halfway between the two places, facing and walking as the place he walks to.
    #[test]
    fn he_walks_along_the_recorded_places() {
        let mut p = Playback::new(&log_of(vec![scene("pallet", Cell(5, 5), Cell(5, 7), 60, &[])])).unwrap();
        assert_eq!(p.frame().place, Place::grid(Cell(5, 5), SOUTH, Gait::Still));
        p.advance(30);
        let f = p.frame();
        assert_eq!((f.place.x, f.place.y), (5 * UNIT, 6 * UNIT), "halfway down the two cells");
        assert_eq!(f.place.gait, Gait::Walk);
        assert_eq!(f.map, "pallet");
    }

    /// A sentence is up from its moment, for at least three seconds, and the next one takes its place.
    #[test]
    fn a_sentence_is_up_from_its_moment_and_the_next_replaces_it() {
        let lines = [(10, "He healed."), (300, "He bought a POTION.")];
        let mut p = Playback::new(&log_of(vec![scene("pallet", Cell(1, 1), Cell(1, 2), 60, &lines), scene("viridian", Cell(2, 2), Cell(2, 3), 60, &[])])).unwrap();
        assert_eq!(p.frame().line, None);
        p.advance(10);
        assert_eq!(p.frame().line.as_deref(), Some("He healed."));
        p.advance(100);
        assert_eq!(p.frame().line.as_deref(), Some("He healed."), "still up");
        p.advance(200);
        assert_eq!(p.frame().line.as_deref(), Some("He bought a POTION."), "the next one has come");
    }

    /// The banner is over the first scene's first two seconds only; the later scenes have none.
    #[test]
    fn the_banner_is_over_the_first_scene_only() {
        let mut p = Playback::new(&log_of(vec![scene("a", Cell(0, 0), Cell(0, 1), 300, &[]), scene("b", Cell(0, 0), Cell(0, 1), 300, &[])])).unwrap();
        assert_eq!(p.frame().banner, Some(PREVIOUSLY));
        p.advance(BANNER_TICKS);
        assert_eq!(p.frame().banner, None);
        p.skip();
        assert_eq!((p.frame().scene, p.frame().banner), (1, None));
    }

    /// B or START ends the scene that plays and the next begins at its start; on the last scene it gives the hands back.
    #[test]
    fn skipping_goes_to_the_next_scene_and_the_last_gives_the_hands_back() {
        let mut p = Playback::new(&log_of(vec![scene("a", Cell(0, 0), Cell(0, 1), 300, &[]), scene("b", Cell(3, 3), Cell(3, 4), 300, &[])])).unwrap();
        p.advance(50);
        p.skip();
        let f = p.frame();
        assert_eq!((f.scene, f.map.as_str(), f.last), (1, "b", true));
        assert_eq!(f.place.cell(), Cell(3, 3), "the scene begins at its start");
        assert!(!p.finished());
        p.skip();
        assert!(p.finished());
    }

    /// A scene that plays to its end gives way to the next of itself; the last one's end finishes the playback; time after that changes nothing.
    #[test]
    fn scenes_play_to_their_ends_and_the_last_finishes() {
        let mut p = Playback::new(&log_of(vec![scene("a", Cell(0, 0), Cell(0, 1), 60, &[]), scene("b", Cell(0, 0), Cell(0, 1), 60, &[])])).unwrap();
        p.advance(60);
        assert_eq!(p.frame().scene, 1);
        p.advance(59);
        assert!(!p.finished());
        p.advance(1);
        assert!(p.finished());
        let after = p.frame();
        p.advance(1000);
        assert_eq!(p.frame(), after);
    }

    /// The picture is grey all through but the last scene's last half second, when it fades to colour as the hands are given back.
    #[test]
    fn the_picture_is_grey_until_the_last_scene_fades_out() {
        let mut p = Playback::new(&log_of(vec![scene("a", Cell(0, 0), Cell(0, 1), 100, &[])])).unwrap();
        assert_eq!(p.frame().grey, 1.0);
        p.advance(100 - FADE_TICKS / 2);
        assert!(p.frame().grey > 0.0 && p.frame().grey < 1.0);
    }

    /// The playback holds a copy: the log it was made from is the same after it plays, and so is the log's own order of scenes.
    #[test]
    fn the_playback_leaves_the_saved_log_as_it_was() {
        let log = log_of(vec![scene("a", Cell(0, 0), Cell(0, 1), 60, &[(5, "x")]), scene("b", Cell(0, 0), Cell(0, 1), 60, &[])]);
        let kept = log.clone();
        let mut p = Playback::new(&log).unwrap();
        p.advance(200);
        p.skip();
        assert_eq!(log, kept);
    }

    /// A place exactly on a cell is a cell; one between two is not.
    #[test]
    fn a_place_on_a_cell_is_a_cell() {
        assert_eq!(on_a_cell(&Place::grid(Cell(4, 9), SOUTH, Gait::Still)), Some(Cell(4, 9)));
        assert_eq!(on_a_cell(&Place { x: 4 * UNIT + 3, y: 9 * UNIT, facing: 0, gait: Gait::Walk }), None);
        assert!(moving(Gait::Run) && !moving(Gait::Still));
        let _ = Line { at: 0, text: String::new() };
    }
}
