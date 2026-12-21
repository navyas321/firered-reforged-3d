//! The quest log's recorder (FireRed's "Previously on your quest..."): the last four scenes of play, kept as the walk itself.
//!
//! A scene holds where RED stood when it began (`start`), the people on the map as they stood then (`people`), his places a few times a second
//! (`steps`, each written as the change from the one before) and the sentences of what happened with their moment (`lines`). Nothing here runs the
//! game: a playback reads these and draws; it never ticks `Game`, so nothing it shows can drift and nothing is written back.
//!
//! A place is written the same for the grid and for a free controller: x and y in sixteenths of a cell (a cell is 16), the way he faces (0 down, 1 up,
//! 2 left, 3 right) and his gait. The grid's step is a place on a cell corner; a place between two cells (a step half done, a free controller) is any
//! sixteenth. The moment of a step or a line is the tick of the scene (`Scene::ticks` counts from its start, 60 to a second).
use crate::Cell;
use serde::{Deserialize, Serialize};

/// FireRed keeps this many scenes (QUEST_LOG_SCENE_COUNT); the oldest is dropped for a fifth.
pub const SCENES: usize = 4;
/// A place is written this often: four times a second at 60 ticks.
pub const SAMPLE_TICKS: u32 = 15;
/// Sixteenths of a cell: what x and y of a `Place` count in.
pub const UNIT: i32 = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Gait {
    Still,
    Walk,
    Run,
    Bike,
    Surf,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    pub x: i32,
    pub y: i32,
    pub facing: u8,
    pub gait: Gait,
}

impl Place {
    /// The way he faces as a number: 0 down (south), 1 up, 2 left, 3 right. A facing that is none of the four is down.
    pub fn facing_code(f: Cell) -> u8 {
        match (f.0.signum(), f.1.signum()) {
            (0, -1) => 1,
            (-1, 0) => 2,
            (1, 0) => 3,
            _ => 0,
        }
    }

    /// Standing on a cell.
    pub fn grid(cell: Cell, facing: Cell, gait: Gait) -> Place {
        Place { x: cell.0 * UNIT, y: cell.1 * UNIT, facing: Self::facing_code(facing), gait }
    }

    /// Partway from one cell to the next: `done` of `of` ticks of the step gone (the grid's step in the middle of its walk).
    pub fn between(from: Cell, to: Cell, done: u32, of: u32, facing: Cell, gait: Gait) -> Place {
        let of = of.max(1) as i32;
        let done = (done as i32).min(of);
        Place {
            x: from.0 * UNIT + (to.0 - from.0) * UNIT * done / of,
            y: from.1 * UNIT + (to.1 - from.1) * UNIT * done / of,
            facing: Self::facing_code(facing),
            gait,
        }
    }

    /// A free controller's place: x and y in cells, rounded to the sixteenth.
    pub fn free(x: f32, y: f32, facing: Cell, gait: Gait) -> Place {
        Place { x: (x * UNIT as f32).round() as i32, y: (y * UNIT as f32).round() as i32, facing: Self::facing_code(facing), gait }
    }

    /// The cell he is on or nearest.
    pub fn cell(&self) -> Cell {
        Cell((self.x + UNIT / 2).div_euclid(UNIT), (self.y + UNIT / 2).div_euclid(UNIT))
    }
}

/// One written place: the change from the one before, and `after` ticks later than it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    pub after: u16,
    pub dx: i16,
    pub dy: i16,
    pub facing: u8,
    pub gait: Gait,
}

/// A person on the map as the scene began: his script (what the map's event names him by), the cell and the way he faced.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Person {
    pub script: String,
    pub at: [i32; 2],
    pub facing: u8,
}

/// A sentence of what happened, and the tick of the scene it happened on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    pub at: u32,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Scene {
    pub map: String,
    pub start: Place,
    pub people: Vec<Person>,
    pub steps: Vec<Step>,
    pub lines: Vec<Line>,
    /// Ticks from the scene's start to its last written place.
    pub ticks: u32,
    /// The last written place (`start` plus every step): what the next step is the change from.
    pub end: Place,
    /// A scene that has ended; the last of the log is open until it is closed.
    pub closed: bool,
}

impl Scene {
    /// Every place of the scene with its tick, from the start: what a playback walks along.
    pub fn places(&self) -> Vec<(u32, Place)> {
        let mut at = 0u32;
        let mut p = self.start;
        let mut out = vec![(0, p)];
        for s in &self.steps {
            at += u32::from(s.after);
            p = Place { x: p.x + i32::from(s.dx), y: p.y + i32::from(s.dy), facing: s.facing, gait: s.gait };
            out.push((at, p));
        }
        out
    }
}

/// The save's field (`core::State::quest_log`): the scenes, the oldest first. An older save has none.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestLog {
    pub scenes: Vec<Scene>,
}

impl QuestLog {
    pub fn is_empty(&self) -> bool {
        self.scenes.is_empty()
    }

    /// A scene begins where `place` is on `map`, with `people` as they stand; the one before it, if open, ends. The fifth scene drops the oldest.
    pub fn begin(&mut self, map: &str, place: Place, people: Vec<Person>) {
        self.end();
        if self.scenes.len() == SCENES {
            self.scenes.remove(0);
        }
        self.scenes.push(Scene { map: map.to_string(), start: place, people, steps: vec![], lines: vec![], ticks: 0, end: place, closed: false });
    }

    /// The open scene, if there is one.
    fn open(&mut self) -> Option<&mut Scene> {
        self.scenes.last_mut().filter(|s| !s.closed)
    }

    /// `place` at `tick` ticks into the open scene. Written when a sample is due (`SAMPLE_TICKS` since the last written place) and he has moved, turned or
    /// changed his gait since; `force` writes it whatever the time (a scene's last place).
    pub fn sample(&mut self, tick: u32, place: Place, force: bool) {
        let Some(s) = self.open() else { return };
        let due = tick >= s.ticks + SAMPLE_TICKS;
        if (!due && !force) || place == s.end || tick < s.ticks {
            return;
        }
        let step = Step {
            after: (tick - s.ticks).min(u32::from(u16::MAX)) as u16,
            dx: (place.x - s.end.x).clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16,
            dy: (place.y - s.end.y).clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16,
            facing: place.facing,
            gait: place.gait,
        };
        s.ticks = tick;
        s.end = Place { x: s.end.x + i32::from(step.dx), y: s.end.y + i32::from(step.dy), facing: place.facing, gait: place.gait };
        s.steps.push(step);
    }

    /// A sentence of the open scene, at `tick`.
    pub fn say(&mut self, tick: u32, text: &str) {
        if let Some(s) = self.open() {
            s.lines.push(Line { at: tick, text: text.to_string() });
        }
    }

    /// The open scene ends with its last place written.
    pub fn end(&mut self) {
        if let Some(s) = self.open() {
            s.closed = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EAST, NORTH, SOUTH};

    fn log_of_a_walk() -> QuestLog {
        // Three cells south on the grid, a step taking 16 ticks, then a turn east and a run of one cell in 8.
        let mut log = QuestLog::default();
        log.begin("pallet", Place::grid(Cell(5, 5), SOUTH, Gait::Still), vec![Person { script: "Pallet_Girl".into(), at: [7, 5], facing: 0 }]);
        for tick in 0..=48u32 {
            let (from, to, done) = (Cell(5, 5 + (tick / 16) as i32), Cell(5, 6 + (tick / 16) as i32), tick % 16);
            log.sample(tick, Place::between(from, to, done, 16, SOUTH, Gait::Walk), false);
        }
        log.say(50, "RED used a POTION");
        log.sample(60, Place::grid(Cell(5, 8), EAST, Gait::Still), false);
        log
    }

    #[test]
    fn red_s_places_are_written_as_the_change_from_the_one_before_four_times_a_second() {
        let log = log_of_a_walk();
        let s = &log.scenes[0];
        assert_eq!(s.start, Place { x: 80, y: 80, facing: 0, gait: Gait::Still });
        let first = s.steps[0];
        assert_eq!((first.after, first.dx, first.dy, first.facing, first.gait), (15, 0, 15, 0, Gait::Walk), "15 ticks into the first step: 15 sixteenths south");
        assert!(s.steps.iter().all(|s| s.after == 15), "a place each 15 ticks while he moves, none faster");
        assert_eq!(s.steps.iter().map(|s| u32::from(s.after)).sum::<u32>(), s.ticks);
        let places = s.places();
        assert_eq!(places.last().unwrap().1, Place { x: 80, y: 8 * UNIT, facing: 3, gait: Gait::Still }, "the last place is where he stood, turned east");
        assert_eq!(places.last().unwrap().1, s.end, "decoding the steps gives the place the scene kept");
        assert_eq!(places.last().unwrap().1.cell(), Cell(5, 8));
        assert_eq!(s.lines, vec![Line { at: 50, text: "RED used a POTION".into() }], "the sentence with its moment");
        assert_eq!(s.people[0].script, "Pallet_Girl", "the people as they stood at the start");
    }

    #[test]
    fn a_free_controllers_place_is_written_the_same_way() {
        let mut log = QuestLog::default();
        log.begin("route1", Place::free(10.0, 20.0, NORTH, Gait::Still), vec![]);
        log.sample(15, Place::free(10.25, 19.5, NORTH, Gait::Run), false);
        let s = &log.scenes[0];
        assert_eq!((s.steps[0].dx, s.steps[0].dy, s.steps[0].facing, s.steps[0].gait), (4, -8, 1, Gait::Run), "a quarter cell east, half a cell north, in sixteenths");
        assert_eq!(s.places()[1].1.cell(), Cell(10, 20), "the cell he is nearest");
    }

    #[test]
    fn nothing_is_written_while_he_stands_still_and_a_forced_place_ends_a_scene() {
        let mut log = QuestLog::default();
        let at = Place::grid(Cell(1, 1), SOUTH, Gait::Still);
        log.begin("a", at, vec![]);
        for tick in 0..120 {
            log.sample(tick, at, false);
        }
        assert!(log.scenes[0].steps.is_empty(), "standing still writes nothing");
        log.sample(121, Place::grid(Cell(1, 2), SOUTH, Gait::Walk), true);
        assert_eq!(log.scenes[0].steps.len(), 1, "a forced place is written before the sampling is due");
    }

    #[test]
    fn the_fifth_scene_drops_the_oldest_and_a_scene_ends_when_the_next_begins() {
        let mut log = QuestLog::default();
        for (i, map) in ["a", "b", "c", "d", "e"].iter().enumerate() {
            log.begin(map, Place::grid(Cell(i as i32, 0), SOUTH, Gait::Still), vec![]);
        }
        assert_eq!(log.scenes.iter().map(|s| s.map.as_str()).collect::<Vec<_>>(), ["b", "c", "d", "e"], "four are kept, the oldest gone");
        assert_eq!(log.scenes.iter().map(|s| s.closed).collect::<Vec<_>>(), [true, true, true, false], "only the last is open");
        log.sample(15, Place::grid(Cell(9, 9), SOUTH, Gait::Walk), false);
        assert_eq!(log.scenes[3].steps.len(), 1);
        log.end();
        log.sample(40, Place::grid(Cell(9, 8), SOUTH, Gait::Walk), false);
        assert_eq!(log.scenes[3].steps.len(), 1, "a closed scene is not written to");
    }

    #[test]
    fn a_log_survives_json_and_an_older_save_without_the_field_has_none() {
        let log = log_of_a_walk();
        let json = serde_json::to_string(&log).unwrap();
        assert_eq!(serde_json::from_str::<QuestLog>(&json).unwrap(), log);
        #[derive(Deserialize)]
        struct Save {
            #[serde(default)]
            quest_log: QuestLog,
        }
        assert!(serde_json::from_str::<Save>("{}").unwrap().quest_log.is_empty(), "an older save plays nothing");
    }
}
